use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::shared::data_dir;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "PocketRadioLink";

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub autostart: bool,
    pub auto_route: bool,
    pub restore: bool,
    pub spotify_output: String,
    pub game_input: String,
    pub after_spotify: String,
    pub after_input: String,
    pub close_to_tray: bool,
    pub fx: bool,
    pub strength: f32,
    pub noise: f32,
    pub radio_from: String,
    pub radio_to: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            autostart: false,
            auto_route: true,
            restore: true,
            spotify_output: String::new(),
            game_input: String::new(),
            after_spotify: String::new(),
            after_input: String::new(),
            close_to_tray: true,
            fx: true,
            strength: 0.85,
            noise: 0.35,
            radio_from: String::new(),
            radio_to: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Settings::default();
        let Ok(text) = std::fs::read_to_string(data_dir().join("config.txt")) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim().to_string();
            match k.trim() {
                "autostart" => s.autostart = v == "1",
                "auto_route" => s.auto_route = v == "1",
                "restore" => s.restore = v == "1",
                "spotify_output" => s.spotify_output = v,
                "game_input" => s.game_input = v,
                "after_spotify" => s.after_spotify = v,
                "after_input" => s.after_input = v,
                "close_to_tray" => s.close_to_tray = v == "1",
                "fx" => s.fx = v == "1",
                "strength" => s.strength = v.parse().unwrap_or(0.85),
                "noise" => s.noise = v.parse().unwrap_or(0.35),
                "radio_from" => s.radio_from = v,
                "radio_to" => s.radio_to = v,
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let text = format!(
            "autostart={}\nauto_route={}\nrestore={}\nspotify_output={}\ngame_input={}\nafter_spotify={}\nafter_input={}\nclose_to_tray={}\nfx={}\nstrength={:.2}\nnoise={:.2}\nradio_from={}\nradio_to={}\n",
            self.autostart as u8,
            self.auto_route as u8,
            self.restore as u8,
            self.spotify_output,
            self.game_input,
            self.after_spotify,
            self.after_input,
            self.close_to_tray as u8,
            self.fx as u8,
            self.strength,
            self.noise,
            self.radio_from,
            self.radio_to
        );
        let _ = std::fs::write(data_dir().join("config.txt"), text);
    }
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(RUN_KEY), Some(0), KEY_SET_VALUE, &mut key)
            .ok()
            .map_err(|e| e.to_string())?;
        let name = HSTRING::from(RUN_NAME);
        let result = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = format!("\"{}\" --minimized", exe.display());
            let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(key, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes)).ok()
        } else {
            let r = RegDeleteValueW(key, PCWSTR(name.as_ptr()));
            if r.is_err() && r.0 != 2 { r.ok() } else { Ok(()) }
        };
        let _ = RegCloseKey(key);
        result.map_err(|e| e.to_string())
    }
}
