# AGENTS.md

## Purpose

Pocket Radio Link bridges the Spotify desktop app and the in-game radio of the S.T.A.L.K.E.R. 2 mod PocketRadio.

```
Spotify -> VB-CABLE -> app (radio DSP) -> Hi-Fi Cable -> game (AudioCaptureComponent on PocketRadio's radio)
```

The app captures VB-CABLE Output, applies a walkie-talkie filter and plays into Hi-Fi Cable Input. In the game, the patched PocketRadio adds an Unreal `AudioCaptureComponent` to its hidden radio actor, which records the Windows default input (Hi-Fi Cable Output while the game runs) and plays it through Unreal's audio engine. The game's own sounds go through Wwise, which cannot take live input without a custom bank, so this audio does not get Wwise rooms; the mod approximates them.

## Layout

- `src/main.rs` - egui window (eframe, glow renderer), height fits the content, tray icon (tray-icon), single instance, startup.
- `src/shared.rs` - now-playing status and the command channel to the media thread.
- `src/settings.rs` - `%APPDATA%\PocketRadioLink\config.txt` (routing, after-game devices, close action, radio sound) and the Start with Windows registry value.
- `src/audio.rs` - the radio processor: cpal capture from VB-CABLE Output (or the chosen device), linear resampling, DSP (band-pass biquads, presence peak, tanh drive, slow fade, filtered hiss and crackle), cpal output to Hi-Fi Cable Input (or the chosen device). Rebuilt when the devices change.
- `src/media.rs` - reads Spotify's state from Windows' global media transport controls; sends play / pause / next / previous as `WM_APPCOMMAND` to Spotify's window, because Spotify ignores the transport-control requests. Play and pause become a toggle only when the state differs.
- `src/router.rs` - watches for `Stalker2-Win64-Shipping.exe` and `Spotify.exe`; while the game runs, sets Spotify's per-app output and the default capture device, and restores them afterwards.
- `src/devices.rs` - MMDevice enumeration, `IPolicyConfig` (default endpoint) and `IAudioPolicyConfigFactory` (per-app endpoint). Both are undocumented COM interfaces, the same ones EarTrumpet uses.
- `src/install.rs` - finds the game through Steam (`SteamPath`, `libraryfolders.vdf`, `appmanifest_1643320.acf`), detects UE4SS and PocketRadio, inserts the station edits at fixed anchors (refuses if an anchor is not found exactly once), keeps `*.prl-backup` copies, writes `spotify.lua` (embedded from `mod/`).
- `src/bridge.rs` - every 150 ms writes `status.txt` and consumes `command.txt` in `ue4ss\Mods\PocketRadio\link\`. The game process cannot write into `%APPDATA%`, so the bridge lives in the mod folder.
- `src/window.rs` - find, show and hide the app window by title (tray and single instance).
- `src/icon.rs` - the icon as RGBA, for the window, the tray and the embedded `.ico` (`build.rs`).
- `mod/spotify.lua` - the game side: bridge files, play/pause sync, pause and slow-motion detection, `AudioCaptureComponent` lifecycle and volume, master-submix EQ / compressor / limiter / reverb, line traces for the room around the player.
- `mod/pocketradio-spotify.patch` - the 39 lines added to PocketRadio 1.0.6b plus `spotify.lua`.

## Bridge format

`status.txt` (app to game): `connected`, `playing`, `title`, `artist`, `album`, `fx`, `strength`, `radio` (1 when the app's processor runs, then the mod leaves the tone to the app), `heartbeat` (unix seconds).

`command.txt` (game to app), one per line: `play`, `pause`, `playpause`, `next`, `prev`.

This format is a contract between the two sides: add keys or commands, do not rename or remove existing ones.

## Build

- Toolchain: `stable-x86_64-pc-windows-gnu`, with MinGW (`dlltool`, `windres`) on `PATH`.
- `eframe` uses the `glow` renderer; `wgpu` does not compile here because of conflicting `windows` crate versions.
- The UI thread must not be initialised as MTA (winit needs OLE); COM for device work is initialised on the worker threads.
- Release builds use `windows_subsystem = "windows"`. Logs go to `%APPDATA%\PocketRadioLink\log.txt` (appended).

## Conventions

- No comments in the code.
- One exe; everything it writes lives in `%APPDATA%\PocketRadioLink` or the mod's `link` folder.
- The PocketRadio patch only adds lines. No new top-level locals in `main.lua` or `gui.lua` (Lua's 200-local limit); reach the bridge with `require("spotify")`. The mod only pauses Spotify after it has started it, so a player who never picks the Spotify station is not affected.
