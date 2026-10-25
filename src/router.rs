use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use crate::devices::{self, Device, Flow};
use crate::settings::Settings;

pub const GAME_EXE: &str = "stalker2-win64-shipping.exe";
pub const SPOTIFY_EXE: &str = "spotify.exe";

#[derive(Debug, Clone, Default)]
pub struct RouteState {
    pub game_running: bool,
    pub spotify_running: bool,
    pub routed: bool,
    pub message: String,
}

pub fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                out.push((entry.th32ProcessID, name));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn is_hifi(n: &str) -> bool {
    n.contains("hi-fi") || n.contains("hifi")
}

pub fn cable_output(devices: &[Device]) -> Option<&Device> {
    devices.iter().find(|d| {
        let n = d.name.to_lowercase();
        n.contains("cable output") && !n.contains("16ch") && !is_hifi(&n)
    })
}

pub fn cable_input(devices: &[Device]) -> Option<&Device> {
    devices.iter().find(|d| {
        let n = d.name.to_lowercase();
        n.contains("cable input") && !n.contains("16ch") && !is_hifi(&n)
    })
}

pub fn hifi_output(devices: &[Device]) -> Option<&Device> {
    devices.iter().find(|d| {
        let n = d.name.to_lowercase();
        is_hifi(&n) && n.contains("output")
    })
}

pub fn hifi_input(devices: &[Device]) -> Option<&Device> {
    devices.iter().find(|d| {
        let n = d.name.to_lowercase();
        is_hifi(&n) && n.contains("input")
    })
}

pub fn game_source(devices: &[Device]) -> Option<&Device> {
    hifi_output(devices).or_else(|| cable_output(devices))
}

fn pick(id: &str, devices: &[Device], fallback: Option<&Device>) -> Option<String> {
    if !id.is_empty() && devices.iter().any(|d| d.id == id) {
        return Some(id.to_string());
    }
    fallback.map(|d| d.id.clone())
}

pub fn spawn(settings: Arc<Mutex<Settings>>, state: Arc<Mutex<RouteState>>) {
    std::thread::spawn(move || {
        devices::com_init();
        let mut saved_input: Option<String> = None;
        let mut saved_spotify: Option<String> = None;
        let mut skip: std::collections::HashSet<u32> = std::collections::HashSet::new();
        loop {
            let procs = processes();
            let game = procs.iter().any(|(_, n)| n == GAME_EXE);
            let spotify: Vec<u32> = procs.iter().filter(|(_, n)| n == SPOTIFY_EXE).map(|(p, _)| *p).collect();
            let cfg = settings.lock().unwrap().clone();
            let mut st = state.lock().unwrap().clone();
            st.game_running = game;
            st.spotify_running = !spotify.is_empty();

            if game && cfg.auto_route {
                let captures = devices::list(Flow::Capture);
                let renders = devices::list(Flow::Render);
                let input = pick(&cfg.game_input, &captures, game_source(&captures));
                let output = pick(&cfg.spotify_output, &renders, cable_input(&renders));
                if !st.routed {
                    saved_input = devices::default_id(Flow::Capture);
                    saved_spotify = spotify.iter().find_map(|p| devices::app_device(*p, Flow::Render).ok());
                    st.routed = true;
                    log::info!("game started, routing audio");
                }
                let mut problems = Vec::new();
                match &input {
                    Some(id) if devices::default_id(Flow::Capture).as_deref() != Some(id) => {
                        if let Err(e) = devices::set_default(id) {
                            problems.push(format!("input: {e}"));
                        }
                    }
                    None => problems.push("no VB-CABLE input".to_string()),
                    _ => {}
                }
                match &output {
                    Some(id) => {
                        let mut routed = 0;
                        let mut last_error = None;
                        let todo: Vec<u32> = spotify.iter().copied().filter(|p| !skip.contains(p)).collect();
                        for pid in &todo {
                            if devices::app_device(*pid, Flow::Render).ok().as_deref() == Some(id.as_str()) {
                                routed += 1;
                                continue;
                            }
                            match devices::set_app_device(*pid, Flow::Render, id) {
                                Ok(()) => routed += 1,
                                Err(e) => {
                                    skip.insert(*pid);
                                    last_error = Some(e);
                                }
                            }
                        }
                        if routed == 0 && !spotify.is_empty() {
                            if let Some(e) = last_error {
                                problems.push(format!("spotify output: {e}"));
                            }
                        }
                    }
                    None => problems.push("no VB-CABLE output".to_string()),
                }
                st.message = if problems.is_empty() { "Audio routed for the game".into() } else { problems.join("; ") };
            } else if st.routed {
                if cfg.restore {
                    let input_back = if cfg.after_input.is_empty() { saved_input.take() } else { Some(cfg.after_input.clone()) };
                    if let Some(id) = input_back {
                        let _ = devices::set_default(&id);
                    }
                    let spotify_back = match cfg.after_spotify.as_str() {
                        "" => saved_spotify.take(),
                        "default" => Some(String::new()),
                        id => Some(id.to_string()),
                    };
                    saved_input = None;
                    saved_spotify = None;
                    if let Some(id) = spotify_back {
                        for pid in &spotify {
                            let _ = devices::set_app_device(*pid, Flow::Render, &id);
                        }
                    }
                    log::info!("game closed, audio restored");
                    st.message = "Game closed, audio restored".into();
                } else {
                    st.message = "Game closed".into();
                }
                st.routed = false;
            } else if !game {
                st.message = String::new();
            }
            *state.lock().unwrap() = st;
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
