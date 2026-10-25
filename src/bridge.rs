use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use std::sync::Mutex;

use crate::audio::AudioState;
use crate::settings::Settings;
use crate::shared::{Cmd, Shared, data_dir};

pub fn spawn(shared: Arc<Shared>, settings: Arc<Mutex<Settings>>, audio: Arc<Mutex<AudioState>>) {
    std::thread::spawn(move || {
        let mut dir = link_dir();
        let mut dir_checked = Instant::now();
        let mut last = String::new();
        let mut last_write = Instant::now() - Duration::from_secs(10);
        loop {
            if dir_checked.elapsed() > Duration::from_secs(10) {
                dir_checked = Instant::now();
                let fresh = link_dir();
                if fresh != dir {
                    log::info!("bridge folder: {}", fresh.display());
                    dir = fresh;
                    last.clear();
                }
            }
            let status_path = dir.join("status.txt");
            let tmp_path = dir.join("status.tmp");
            let cmd_path = dir.join("command.txt");
            let work_path = dir.join("command.work");
            if std::fs::rename(&cmd_path, &work_path).is_ok() {
                if let Ok(text) = std::fs::read_to_string(&work_path) {
                    for line in text.lines() {
                        apply(&shared, line);
                    }
                }
                let _ = std::fs::remove_file(&work_path);
            }

            let s = shared.status();
            let cfg = settings.lock().unwrap().clone();
            let body = format!(
                "connected={}\nplaying={}\ntitle={}\nartist={}\nalbum={}\nfx={}\nstrength={:.2}\nradio={}\n",
                s.connected as u8,
                s.playing as u8,
                clean(&s.title),
                clean(&s.artist),
                clean(&s.album),
                cfg.fx as u8,
                cfg.strength,
                audio.lock().unwrap().running as u8,
            );
            if body != last || last_write.elapsed() > Duration::from_secs(1) {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let full = format!("{body}heartbeat={now}\n");
                if std::fs::write(&tmp_path, full).is_ok()
                    && std::fs::rename(&tmp_path, &status_path).is_ok()
                {
                    last = body;
                    last_write = Instant::now();
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
}

fn clean(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

fn apply(shared: &Shared, line: &str) {
    if !line.trim().is_empty() {
        log::info!("bridge command: {}", line.trim());
    }
    match line.split_whitespace().next().unwrap_or("").to_ascii_lowercase().as_str() {
        "playpause" => shared.send(Cmd::PlayPause),
        "play" => shared.send(Cmd::Play),
        "pause" => shared.send(Cmd::Pause),
        "next" => shared.send(Cmd::Next),
        "prev" => shared.send(Cmd::Prev),
        "" => {}
        _ => log::warn!("unknown command: {line}"),
    }
}

pub fn link_dir() -> std::path::PathBuf {
    if let Some(scripts) = crate::install::detect().scripts() {
        if scripts.exists() {
            let link = scripts.join("..").join("link");
            if std::fs::create_dir_all(&link).is_ok() {
                return link;
            }
        }
    }
    data_dir()
}
