# Setup guide

## Tested with

| Part | Version |
| --- | --- |
| Windows | Windows 11 IoT Enterprise, 26H2, build 26300.9711, 64-bit |
| S.T.A.L.K.E.R. 2: Heart of Chornobyl | Steam build 25382007 (updated 18 Oct 2026), Unreal Engine 5.5, Wwise 2024.1.10 |
| UE4SS | v3.0.1 Beta (e3ba1016) |
| PocketRadio | 1.0.6b, [Nexus Mods](https://www.nexusmods.com/stalker2heartofchornobyl/mods/2910) |
| VB-CABLE | Driver Pack 45, driver 3.3.1.7 |
| Hi-Fi Cable | 1.0.0.7 |
| Spotify | Desktop app for Windows, free or Premium |

PocketRadio and the patch are written in Lua (UE4SS Lua scripting, Lua 5.4). The app is written in Rust.

## 1. Install the two virtual cables

Both are free from VB-Audio. Pocket Radio Link only finds them; it does not install drivers.

1. VB-CABLE: download https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip, unzip it, right-click `VBCABLE_Setup_x64.exe`, choose Run as administrator and click Install Driver.
2. Hi-Fi Cable: download https://download.vb-audio.com/Download_CABLE/HiFiCableAsioBridgeSetup_v1007.zip, unzip it, run `HiFiCableAsioBridgeSetup_x64.exe` as administrator and click Install Audio Driver.
3. Restart Windows.
4. Settings > System > Sound: set your output back to your speakers or headphones. The Hi-Fi Cable installer makes "Hi-Fi Cable Input" the default output, and then the game plays into the cable instead of your ears (and hears itself). Pocket Radio Link shows a red warning while a cable is the default output.
5. Hi-Fi Cable does not convert sample rates, so both of its ends must match. Win+R, `mmsys.cpl`:
   - Playback tab, Hi-Fi Cable Input, Properties, Advanced: 2 channel, 24 bit, 48000 Hz.
   - Recording tab, Hi-Fi Cable Output, Properties, Advanced: 2 channel, 24 bit, 48000 Hz.
   If they differ, nothing comes through and the game hears silence.
6. Leave the default communications device alone (it does not have to be a cable). If it is your Bluetooth headset's microphone, opening it switches the headset to hands-free mode and everything sounds bad.

The VB-Audio page with both downloads: https://vb-audio.com/Cable/

## 2. Install UE4SS and PocketRadio

Follow the PocketRadio page: https://www.nexusmods.com/stalker2heartofchornobyl/mods/2910

## 3. Run Pocket Radio Link

1. Download `pocket-radio-link.exe` from the releases, or build it (below), and run it.
2. Check STATUS: VB-CABLE, Hi-Fi Cable, Spotify and Radio sound should all show `+`.
3. Click Install Spotify station. The app finds the game through Steam, adds the station to PocketRadio and keeps a backup of the three files it touches. Remove puts them back.
4. Leave "Switch audio while STALKER 2 runs" on. While the game runs, the app sends Spotify into VB-CABLE and makes Hi-Fi Cable the game's input; when the game closes it puts both back, or to the devices you pick under AFTER THE GAME CLOSES.
5. Optional: Start with Windows, and what closing the window does (hide to the tray or quit).

## 4. Play

1. Start Spotify and Pocket Radio Link, then the game.
2. Open the radio and go to the last station, Spotify, and switch it on.
3. Radio off, another station or the pause menu: Spotify pauses. Back on: it plays on.
4. "Next song" (SONG > in the radio window, End by default) skips the Spotify track.
5. The radio's volume sets the loudness, with PocketRadio's ducking for dialogue, cutscenes, emissions and underground. Keep Spotify itself at 100.
6. The echo follows the space around you: dry outside, short in rooms, long in big halls, caves and tunnels. Slow motion (the weapon wheel) muffles the sound.
7. The Radio sound sliders in the app (effect, static) work live.

If the ticker on the radio says `LINK OFFLINE`, Pocket Radio Link is not running.

## Troubleshooting

- No sound in the game: in Pocket Radio Link, Radio sound should be `+ running`, and with the game running STALKER 2 should say `audio routed`. Settings > System > Sound > Volume mixer should show Spotify's output as CABLE Input.
- The app log is `%APPDATA%\PocketRadioLink\log.txt`. The mod writes its lines, starting with `[PocketRadio] spotify:`, to `ue4ss\UE4SS.log`.
- The app and the mod talk through `ue4ss\Mods\PocketRadio\link\` (`status.txt` from the app, `command.txt` from the game).

## Build

```bash
rustup default stable-x86_64-pc-windows-gnu
cargo build --release
```

The GNU toolchain needs MinGW (`dlltool`, `windres`) on `PATH`, for example WinLibs (`winget install BrechtSanders.WinLibs.POSIX.UCRT`). Built with Rust 1.99.1.

## Undo

- Mod: Remove in Pocket Radio Link, or reinstall PocketRadio.
- Audio: if something is left switched, Settings > System > Sound > Volume mixer, set Spotify back to Default, and pick your microphone as the input.
- App data: delete `%APPDATA%\PocketRadioLink`, and turn off Start with Windows first.
