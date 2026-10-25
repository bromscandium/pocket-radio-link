use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Copy)]
pub enum Cmd {
    PlayPause,
    Play,
    Pause,
    Next,
    Prev,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub connected: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
}

pub struct Shared {
    pub status: Mutex<Status>,
    pub cmd: Mutex<Option<Sender<Cmd>>>,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            status: Mutex::new(Status::default()),
            cmd: Mutex::new(None),
        }
    }

    pub fn send(&self, c: Cmd) {
        if let Some(tx) = self.cmd.lock().unwrap().as_ref() {
            let _ = tx.send(c);
        }
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut Status)) {
        f(&mut self.status.lock().unwrap());
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("PocketRadioLink");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
