# Changelog

## 1.0.0

First release: Spotify plays from PocketRadio's radio in S.T.A.L.K.E.R. 2, through a walkie-talkie filter.

```
Spotify -> VB-CABLE -> Pocket Radio Link (radio filter) -> Hi-Fi Cable -> the game (PocketRadio)
```

### The app (Pocket Radio Link)

| Where | What |
| --- | --- |
| `src/main.rs` | Window: now playing, STATUS, SETTINGS, AFTER THE GAME CLOSES. Height fits the content. Red warning when a virtual cable is the Windows default output. Level meters for what comes in from Spotify and what the game hears. Tray icon with Show / Quit; closing the window hides it or quits (setting). A second launch shows the running window. `--minimized` start. |
| `src/audio.rs` | Radio processor: captures VB-CABLE Output, filters (two 320 Hz high-pass and two 3.4 kHz low-pass biquads, +5 dB at 1.6 kHz, tanh overdrive, slow fade, band-limited hiss, random crackle), writes to Hi-Fi Cable Input. Effect and static sliders apply live. Both devices can be chosen; streams are rebuilt when they change. Level monitor on the game's input device. |
| `src/media.rs` | Track, artist, album and play state from Windows' media transport controls. Play / pause / next / previous are sent to Spotify's main window as `WM_APPCOMMAND`, because Spotify ignores transport-control requests. Play and pause only toggle when the state differs. |
| `src/router.rs` | While `Stalker2-Win64-Shipping.exe` runs: Spotify's per-app output to VB-CABLE Input, Windows default input (console and multimedia roles) to Hi-Fi Cable Output. When the game closes: back to what it was, or to the devices chosen in the app. Spotify helper processes that refuse a per-app device are skipped. |
| `src/devices.rs` | Audio device list, default device, `IPolicyConfig::SetDefaultEndpoint`, `IAudioPolicyConfigFactory` per-app endpoints (Windows 10 21H2+ layout). The communications device is never changed. |
| `src/install.rs` | Finds STALKER 2 through Steam, detects UE4SS and PocketRadio, installs or removes the Spotify station (see the mod section), with `*.prl-backup` copies. |
| `src/bridge.rs` | Exchanges files with the mod in `ue4ss\Mods\PocketRadio\link\`: writes `status.txt` every 150 ms, reads `command.txt`, logs every command. |
| `src/settings.rs` | `%APPDATA%\PocketRadioLink\config.txt`; Start with Windows in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\PocketRadioLink`. |
| `src/window.rs`, `src/icon.rs`, `build.rs` | Window find/show/hide, the radio icon (window, tray, exe). |

### The mod (PocketRadio 1.0.6b, `ue4ss\Mods\PocketRadio\`)

Only additions; nothing in PocketRadio is removed or rewritten. The app's Install button makes exactly these changes; `mod/pocketradio-spotify.patch` has the same diff.

| File | Lines | What |
| --- | --- | --- |
| `Scripts/config.lua` | +1 | A "Spotify" station at the end of the station list (station numbers of the game stations stay the same). |
| `Scripts/main.lua` | +5 in `applyVolume` | On the Spotify station the game radio is muted and the radio volume (with PocketRadio's ducking) goes to the Spotify sound instead. |
| `Scripts/main.lua` | +6 in `tune` | "Next song" on the Spotify station skips the Spotify track. |
| `Scripts/main.lua` | +14 in the 250 ms loop | Plays or pauses Spotify from the radio state (on, station, pause menu), starts or stops the in-game sound, updates the ticker. |
| `Scripts/gui.lua` | +13 | `gui.setTicker`, to show the track in the radio's ticker. |
| `Scripts/spotify.lua` | new | The game side: bridge files, Unreal `AudioCaptureComponent` on PocketRadio's radio, pause and slow-motion detection, line traces for the space around the player (open, room, hall, cave), master-submix reverb from that, muffling in slow motion. When the app is not processing, a fallback radio tone in Unreal (EQ, compressor, limiter, low-pass). |
| `link/` | new folder | Bridge files. The game process cannot write into `%APPDATA%`, so the bridge lives next to the mod. |

### Windows changes the app makes

- Spotify's output device (Settings > System > Sound > Volume mixer), only while the game runs.
- The default input device (console and multimedia roles), only while the game runs.
- `HKCU\...\Run\PocketRadioLink`, only if Start with Windows is on.
- Files in `%APPDATA%\PocketRadioLink` (settings, log) and in the mod's `link` folder.

Drivers are not installed by the app: VB-CABLE and Hi-Fi Cable come from VB-Audio (see [GUIDE.md](GUIDE.md)).

### How it got here

- A Spotify Connect device built on librespot (Rust), then go-librespot: both fail for newer Spotify accounts, which never get audio keys (librespot issue 1649, go-librespot issue 279). go-librespot also has no pipe output on Windows.
- Capturing the official Spotify client through VB-CABLE instead: works with any account.
- Playing the sound in the game: the game's media player has no backends, Wwise needs a custom live-input bank, but Unreal's `AudioCaptureComponent` is compiled in and records a Windows input device.
- Unreal's built-in effects have no distortion or noise, so the radio filter stays in the app, and the second cable carries the filtered sound to the game.
