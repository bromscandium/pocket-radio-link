use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

use crate::shared::{Cmd, Shared};

pub fn spawn(shared: Arc<Shared>) {
    let (tx, rx) = mpsc::channel();
    *shared.cmd.lock().unwrap() = Some(tx);
    std::thread::spawn(move || {
        let mut manager: Option<Manager> = None;
        let mut last_poll = Instant::now() - Duration::from_secs(10);
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(cmd) => {
                    let playing = manager
                        .as_ref()
                        .and_then(spotify_session)
                        .and_then(|s| read(&s).ok())
                        .map(|(p, ..)| p);
                    let send = match (cmd, playing) {
                        (Cmd::Play, Some(true)) | (Cmd::Pause, Some(false)) => None,
                        (Cmd::Play, _) | (Cmd::Pause, _) | (Cmd::PlayPause, _) => Some(Cmd::PlayPause),
                        (other, _) => Some(other),
                    };
                    if let Some(c) = send {
                        let sent = app_command(c);
                        log::info!("{cmd:?} (playing={playing:?}) sent as {c:?} to {sent} Spotify window(s)");
                    }
                    last_poll = Instant::now() - Duration::from_secs(10);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if last_poll.elapsed() < Duration::from_millis(500) {
                continue;
            }
            last_poll = Instant::now();
            if manager.is_none() {
                manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
            }
            let session = manager.as_ref().and_then(spotify_session);
            match session.and_then(|s| read(&s).ok()) {
                Some((playing, title, artist, album)) => shared.update(|st| {
                    st.connected = true;
                    st.playing = playing;
                    st.title = title;
                    st.artist = artist;
                    st.album = album;
                }),
                None => shared.update(|st| {
                    st.connected = false;
                    st.playing = false;
                }),
            }
        }
    });
}

fn spotify_session(manager: &Manager) -> Option<Session> {
    let sessions = manager.GetSessions().ok()?;
    (0..sessions.Size().ok()?)
        .filter_map(|i| sessions.GetAt(i).ok())
        .find(|s| {
            s.SourceAppUserModelId()
                .map(|id| id.to_string().to_lowercase().contains("spotify"))
                .unwrap_or(false)
        })
}

fn read(s: &Session) -> windows::core::Result<(bool, String, String, String)> {
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == PlaybackStatus::Playing;
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    Ok((
        playing,
        props.Title()?.to_string(),
        props.Artist()?.to_string(),
        props.AlbumTitle()?.to_string(),
    ))
}

fn app_command(cmd: Cmd) -> usize {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_APPCOMMAND,
    };
    let code: isize = match cmd {
        Cmd::Next => 11,
        Cmd::Prev => 12,
        Cmd::PlayPause => 14,
        Cmd::Play => 46,
        Cmd::Pause => 47,
    };
    let pids: Vec<u32> = crate::router::processes()
        .into_iter()
        .filter(|(_, n)| n == crate::router::SPOTIFY_EXE)
        .map(|(p, _)| p)
        .collect();
    struct Ctx {
        pids: Vec<u32>,
        windows: Vec<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        unsafe {
            let ctx = &mut *(lparam.0 as *mut Ctx);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if ctx.pids.contains(&pid) && GetWindowTextLengthW(hwnd) > 0 {
                if IsWindowVisible(hwnd).as_bool() {
                    ctx.windows.insert(0, hwnd);
                } else {
                    ctx.windows.push(hwnd);
                }
            }
        }
        true.into()
    }
    let mut ctx = Ctx { pids, windows: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
        for hwnd in ctx.windows.iter().take(1) {
            let _ = PostMessageW(Some(*hwnd), WM_APPCOMMAND, WPARAM(0), LPARAM(code << 16));
        }
    }
    ctx.windows.len().min(1)
}
