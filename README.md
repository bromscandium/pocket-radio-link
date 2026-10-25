# Pocket Radio Link

I love playing S.T.A.L.K.E.R. 2. I found [PocketRadio](https://www.nexusmods.com/stalker2heartofchornobyl/mods/2910), a UE4SS mod that lets you carry one of the Zone's radios around, and it is great. The catch: it only plays the game's own radio playlists, and I wanted my own music from my Spotify account, played by the radio in the game and sounding like it comes out of a cheap speaker in the Zone.

So this is a bridge between Spotify and that radio:

```
Spotify -> VB-CABLE -> Pocket Radio Link (radio filter) -> Hi-Fi Cable -> the game (PocketRadio)
```

- Spotify plays into a virtual audio cable.
- Pocket Radio Link takes the sound from that cable, turns it into a walkie-talkie: narrow speaker band, overdrive, hiss and the odd crackle, and sends it into a second virtual cable.
- The game records the second cable and plays it from the radio PocketRadio carries on you, through Unreal's audio engine.
- A small patch adds a "Spotify" station to PocketRadio. Switching the radio on plays Spotify; switching it off, tuning to another station or opening the pause menu pauses it; "next song" skips the track; the radio's volume (with the mod's ducking for dialogue, cutscenes, emissions and underground) sets the loudness; the ticker shows the track. The mod also feels the space around you (open ground, a building, a cave or tunnel) and adds matching echo, and muffles the sound in slow motion, like the weapon wheel.

I first tried [librespot](https://github.com/librespot-org/librespot) to make the app a Spotify Connect speaker of its own. It works for older accounts, but Spotify refuses the audio keys of newer ones ([librespot#1649](https://github.com/librespot-org/librespot/issues/1649)), so the app works with the official Spotify client instead. That also means it works with a free Spotify account and needs nothing unofficial.

## What you need

- Windows 10 or 11
- S.T.A.L.K.E.R. 2 with [UE4SS](https://github.com/UE4SS-RE/RE-UE4SS) and [PocketRadio](https://www.nexusmods.com/stalker2heartofchornobyl/mods/2910)
- The Spotify desktop app
- [VB-CABLE](https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip) and [Hi-Fi Cable](https://download.vb-audio.com/Download_CABLE/HiFiCableAsioBridgeSetup_v1007.zip), both free from [VB-Audio](https://vb-audio.com/Cable/)

[GUIDE.md](GUIDE.md) walks through the setup and lists the versions it was tested with.

## The app

- Shows the current Spotify track and the state of everything it needs (cables, Spotify, the game, the mod).
- Installs or removes the Spotify station in PocketRadio with one button. It finds the game through Steam.
- While STALKER 2 runs, it points Spotify at VB-CABLE and the game at Hi-Fi Cable, and puts your audio back when the game closes (or to the devices you choose).
- Radio sound on or off, with sliders for the effect and the static. They work live, while you play.
- Starts with Windows if you want, and closing the window can hide it to the tray or quit.

## What is in here

- `src/` - the app (Rust).
- `mod/` - the PocketRadio side (Lua): `spotify.lua` and the patch for PocketRadio 1.0.6b. The app installs both for you.
- [GUIDE.md](GUIDE.md) - setup.
- [AGENTS.md](AGENTS.md) - how the code is put together.
- [CHANGELOG.md](CHANGELOG.md) - what changed, and where.

## Note

This project is not affiliated with Spotify, GSC Game World, VB-Audio or the PocketRadio author.
