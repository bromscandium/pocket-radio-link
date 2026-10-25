use std::path::{Path, PathBuf};

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::HSTRING;

const APP_ID: &str = "1643320";
const SPOTIFY_LUA: &str = include_str!("../mod/spotify.lua");
const MARKER: &str = "require(\"spotify\")";
const BACKUP: &str = ".prl-backup";

enum At {
    Before,
    After,
}

struct Edit {
    file: &'static str,
    anchor: &'static str,
    at: At,
    text: &'static str,
}

const EDITS: &[Edit] = &[
    Edit {
        file: "config.lua",
        anchor: "        playlist(\"The Barge\",             UNIQUE, \"E01_MQ01_Barge\", { full = true, dry = true }),\n",
        at: At::After,
        text: "        { name = \"Spotify\", class = BASE, spotify = true },\n",
    },
    Edit {
        file: "main.lua",
        anchor: "    if ok and valid(ak) then ak:SetOutputBusVolume(volume * gain) end\n",
        at: At::Before,
        text: "    if radioStation and stations[radioStation] and stations[radioStation].spotify then\n        if ok and valid(ak) then ak:SetOutputBusVolume(0) end\n        require(\"spotify\").setVolume(volume * gain)\n        return\n    end\n",
    },
    Edit {
        file: "main.lua",
        anchor: "    -- The radio's own \"frequency switch\" (same as tapping use on a real radio)\n",
        at: At::After,
        text: "    if stations[station].spotify and isOn and not muted then\n        log(\"spotify: next track\")\n        require(\"spotify\").send(\"next\")\n        if gui.isOpen() then gui.notice(\"SPOTIFY  >>>  next track\", 1.5) else status(\"ON\", \"NEXT TRACK\") end\n        return\n    end\n",
    },
    Edit {
        file: "main.lua",
        anchor: "timer.loop(\"ms\", 250, function()\n",
        at: At::After,
        text: "    pcall(function()\n        local sp = require(\"spotify\")\n        local onSpotify = stations[station].spotify == true\n        local live = inGame and isOn and not muted and onSpotify and valid(radio) and radioStation == station\n            and not sp.paused(radio)\n        sp.setPlaying(live)\n        if live and sp.startCapture(radio) then\n            applyVolume()\n        else\n            sp.setVolume(0)\n            sp.stopCapture()\n        end\n        if gui.setTicker then gui.setTicker(onSpotify and sp.ticker() or nil) end\n    end)\n",
    },
    Edit {
        file: "gui.lua",
        anchor: "function M.isOpen()\n",
        at: At::Before,
        text: "function M.setTicker(text)\n    local TICKER_DEFAULT = \"CEZ  //  30 KM  //  FREE BROADCAST  //  MIND THE ANOMALIES  //  \"\n    local str = text or TICKER_DEFAULT\n    if not ui or not ui.tickerCopies or ui.tickerStr == str then return end\n    if ui.tickerStr == nil and str == TICKER_DEFAULT then\n        ui.tickerStr = str\n        return\n    end\n    ui.tickerStr = str\n    for _, t in ipairs(ui.tickerCopies) do pcall(function() t:SetText(FText(str)) end) end\n    ui.tickerW, ui.tickerTries, ui.tickerX = nil, 0, 0\nend\n\n",
    },
];

#[derive(Debug, Clone, Default)]
pub struct GameInfo {
    pub dir: Option<PathBuf>,
    pub ue4ss: bool,
    pub pocketradio: Option<String>,
    pub installed: bool,
}

impl GameInfo {
    pub fn scripts(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(r"Stalker2\Binaries\Win64\ue4ss\Mods\PocketRadio\Scripts"))
    }
}

fn steam_path() -> Option<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(r"Software\Valve\Steam"),
            &HSTRING::from("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len]).replace('/', "\\")))
    }
}

fn quoted_value(line: &str, key: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.strip_prefix(&format!("\"{key}\""))?.trim();
    let v = rest.strip_prefix('"')?.strip_suffix('"')?;
    Some(v.replace("\\\\", "\\"))
}

fn find_game() -> Option<PathBuf> {
    let steam = steam_path()?;
    let mut libraries = vec![steam.clone()];
    if let Ok(text) = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")) {
        for line in text.lines() {
            if let Some(p) = quoted_value(line, "path") {
                libraries.push(PathBuf::from(p));
            }
        }
    }
    for lib in libraries {
        let manifest = lib.join("steamapps").join(format!("appmanifest_{APP_ID}.acf"));
        let Ok(text) = std::fs::read_to_string(&manifest) else { continue };
        let dir = text.lines().find_map(|l| quoted_value(l, "installdir"))?;
        let game = lib.join(r"steamapps\common").join(dir);
        if game.exists() {
            return Some(game);
        }
    }
    None
}

pub fn detect() -> GameInfo {
    let mut info = GameInfo { dir: find_game(), ..Default::default() };
    let Some(dir) = info.dir.clone() else { return info };
    let win64 = dir.join(r"Stalker2\Binaries\Win64");
    info.ue4ss = win64.join(r"ue4ss\UE4SS.dll").exists() || win64.join("UE4SS.dll").exists();
    let scripts = info.scripts().unwrap();
    if let Ok(main) = std::fs::read_to_string(scripts.join("main.lua")) {
        let version = main
            .lines()
            .find_map(|l| l.trim().strip_prefix("local VERSION = \"").and_then(|r| r.split('"').next()))
            .unwrap_or("?")
            .to_string();
        info.pocketradio = Some(version);
        info.installed = main.contains(MARKER) && scripts.join("spotify.lua").exists();
    }
    info
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn install(info: &GameInfo) -> Result<String, String> {
    let scripts = info.scripts().ok_or("STALKER 2 not found")?;
    if info.pocketradio.is_none() {
        return Err("PocketRadio is not installed".into());
    }
    let mut files: Vec<(&str, String)> = Vec::new();
    for name in ["config.lua", "main.lua", "gui.lua"] {
        files.push((name, read(&scripts.join(name))?.replace("\r\n", "\n")));
    }
    if !files.iter().any(|(n, t)| *n == "main.lua" && t.contains(MARKER)) {
        for edit in EDITS {
            let (_, text) = files.iter_mut().find(|(n, _)| *n == edit.file).unwrap();
            if text.matches(edit.anchor).count() != 1 {
                return Err(format!("this PocketRadio version is not supported ({})", edit.file));
            }
            let pos = text.find(edit.anchor).unwrap();
            let at = match edit.at {
                At::Before => pos,
                At::After => pos + edit.anchor.len(),
            };
            text.insert_str(at, edit.text);
        }
        for (name, text) in &files {
            let path = scripts.join(name);
            let backup = scripts.join(format!("{name}{BACKUP}"));
            if !backup.exists() {
                std::fs::copy(&path, &backup).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(scripts.join("spotify.lua"), SPOTIFY_LUA).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(scripts.join("..").join("link"));
    Ok("Spotify station installed. Restart the game.".into())
}

pub fn uninstall(info: &GameInfo) -> Result<String, String> {
    let scripts = info.scripts().ok_or("STALKER 2 not found")?;
    for name in ["config.lua", "main.lua", "gui.lua"] {
        let backup = scripts.join(format!("{name}{BACKUP}"));
        if backup.exists() {
            std::fs::copy(&backup, scripts.join(name)).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&backup);
        } else {
            let path = scripts.join(name);
            let mut text = read(&path)?.replace("\r\n", "\n");
            for edit in EDITS.iter().filter(|e| e.file == name) {
                text = text.replacen(edit.text, "", 1);
            }
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_file(scripts.join("spotify.lua"));
    Ok("Spotify station removed. Restart the game.".into())
}
