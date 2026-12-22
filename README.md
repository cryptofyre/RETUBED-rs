# RETUBED-rs

**RETUBED-rs** is a PC-first fork of [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED) — a native PC VR recompilation of the Meta Quest game *Hot Dogs, Horseshoes & Hand Grenades 2* — featuring a native Rust recompiler & launcher (`recomp-rs`), standalone Unity Burst AOT compilation (x64 SSE2 + AVX2), enhanced PC physics/haptics/graphics/loading options, and the full upstream **RETUBED 0.2.20** base. It is built on your PC from your own copy of the game, and plays in any OpenXR headset at your PC's resolution and frame rate.

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="docs/media/retubed-facility.webp" alt="Gameplay from a Facility run" width="720">
</p>
<!-- /gameplay -->

**Status: pre-release 0.2.20.** Tested on Nvidia with my Meta Quest 3 over Virtual Desktop and Steam Link. Other headsets and streaming options remain untested by me.

## Download

<!-- release-links: the current release's downloads (left out of the copy inside the zip) -->
Releases are published on [cryptofyre/RETUBED-rs/releases](https://github.com/cryptofyre/RETUBED-rs/releases).
To build a Windows installer from source:

```
python recomp-rs/installer/build_setup.py --fetch-release
```
<!-- /release-links -->

## Quick start

You need your own copy of the game, on your Quest or in the Venture emulator on your PC.

1. **Download** the zip and extract it to a short folder such as `C:\RETUBED`.
2. **Double-click `RETUBED.exe`.** Press **From my Quest** or **Coming from Venture?**.
3. **Wait for the build.** It takes 10 to 30 minutes depending on your hardware.
4. **Play.** Start your PC VR app (Quest Link, Virtual Desktop, or SteamVR), then press **Play**.

Full steps for Quest and Venture: [Installing](docs/INSTALL.md). Something not working? See [Troubleshooting](docs/TROUBLESHOOTING.md).

Your game files stay on your machine. This project and its downloads contain the tools, not the game.

## What you need

- H3VR2, installed and up to date, **version 20261215C (build v200599)**, "Update 2 - Patch 3". The game's own menu shows this version as 20261210B for some reason.
- Windows 10 or 11 (64-bit) with a PC VR setup: Quest Link / Air Link, Virtual Desktop, or SteamVR. Linux is untested as of right now, but there are reports of it working through Proton.
- A graphics card that runs PC VR, 16 GB of RAM, and about 15 GB of free disk. **Please update your graphics drivers if you are experiencing crashes.**

More detail: [Requirements](docs/REQUIREMENTS.md).

## What you get

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="docs/media/retubed-range.webp" alt="Shooting at the range: an AK, an M4 with a holo sight, a pistol, and a pile of shotgun shells" width="49%">
  <img src="docs/media/retubed-dynamic.webp" alt="A shooting course: paper targets around corners, finished with the END button" width="49%">
</p>
<!-- /gameplay -->

- **Native rendering.** The game is rendered using Vulkan and OpenXR with no emulation or translation layers.
- **RETUBED settings.** Three new pages in the VendOS ConfiguR menu for the desktop window, a spectator camera, and graphics. Everything that touches the picture in the headset defaults to the original game's behavior. [RETUBED settings](docs/SETTINGS.md)
- **Save manager.** Freely copy saves between your PC, your Quest, and Venture. [Saves](docs/SAVES.md)
- **Mods.** BepInEx 5 plugins and Quest `.h3mod` mods, managed from the RETUBED launcher. [Mods](docs/MODS.md) and [Making mods](docs/MODDING.md)
- **Controllers.** Built-in profiles for Valve Index, PSVR2, Vive wands, Windows MR / Reverb G2, Vive Cosmos and Focus 3, and Pico. [Controllers](docs/CONTROLLERS.md)
- **PlayStation VR2 extras (experimental).** Adaptive triggers for each firearm's own break and reset points as well as HMD vibration. [PSVR2 extras](docs/CONTROLLERS.md#playstation-vr2-extras-experimental)
- **Pre-order DLC.** If your game files include the pre-order DLC, RETUBED will automatically pull it from your Quest or Venture install.
- **Updates.** Updates are usually 2 to 3 MB and handled automatically. Your game files, saves, and settings are unaffected. [Updating](docs/INSTALL.md#updating)

Please issue a bug report if you notice any inconsistencies or weirdness with your specific setup. I will do my best to fix it as soon as possible.

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="docs/media/retubed-targets.webp" alt="Shooting paper targets at the indoor range" width="480">
</p>
<!-- /gameplay -->

## Mods

[![Browse the mod list](https://img.shields.io/badge/RETUBED--Mods-Browse%20and%20submit%20mods-8957e5?style=for-the-badge&logo=github)](https://github.com/TimBuckrue/RETUBED-Mods)

The **Mod browser** in RETUBED installs mods from [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods) with one click. Made a mod? Submit it there.

## Guides

| Page | Description |
|---|---|
| [Installing](docs/INSTALL.md) | Setup from a Quest or Venture, and updating |
| [Requirements](docs/REQUIREMENTS.md) | What's needed to run RETUBED |
| [RETUBED settings](docs/SETTINGS.md) | Additional settings in VendOS |
| [Saves](docs/SAVES.md) | The save manager |
| [Mods](docs/MODS.md) | Installing and managing mods |
| [Making mods](docs/MODDING.md) | Writing your own mods for RETUBED |
| [Mod list](https://github.com/TimBuckrue/RETUBED-Mods) | Every listed mod, and how to submit yours |
| [Controllers](docs/CONTROLLERS.md) | Supported controllers and exclusive features |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Fixes, launch options, and how to send a debug log |
| [Changelog](docs/CHANGELOG.md) | List of changes with each version |

## Known issues

- Only build v200599 of the game is supported. If your headset has an older or a newer build, update the game on the headset, or wait for a matching release.
- Online features are off, which means leaderboards and the daily run remain nonfunctional. This is something I might revisit in the future.
- Vibrations play at the wrong frequency (160 Hz) over Virtual Desktop, which is an issue with VD itself. The Quest version plays a gunshot at about 77 Hz, so it feels more rumbly. Playing over Meta Horizon Link should play vibrations correctly inside RETUBED, but I have not tested it.

For a freeze or a crash, hold Shift and press **Play (Debug)**. Please re-create the bug and then send the zip to the issue tracker using the **Zip my logs...** button with your report.

## For developers

The converter recovers C# from your APK, applies the repairs in [port/patches](port/patches), compiles the result for Windows, converts the game's asset bundles, and assembles them with a prebuilt player that contains no game code.

[Architecture](docs/ARCHITECTURE.md), [Building from this repository](docs/BUILDING.md), [Contributing](docs/CONTRIBUTING.md), and the [Changelog](docs/CHANGELOG.md).

## AI Use

AI was used heavily to speed up development. Some features pertaining to specific hardware remain untested, due to me not having the hardware available to test. Reports would be greatly appreciated.

**Models Used**:

- Claude Fable 5.2
- Claude Opus 5.5
- Qwen3.8-Flash-Next

## Credits

Forked from upstream [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). H3VR2 is made by RUST LTD. Code recovery uses the Rewind IL2CPP decompiler. Third-party code and its licenses are listed in [NOTICE.md](NOTICE.md).

RETUBED is an unofficial, independent fan project, not affiliated with or endorsed by RUST LTD, Meta, or Unity. No game files, keys, prebuilt game executables, or saves are distributed. RETUBED's own code is under the [MIT license](LICENSE).

<!-- gameplay: clips for the web page (left out of the copy inside the zip) -->
<p align="center">
  <img src="docs/media/retubed-more.webp" alt="A shotgun with far too many laser sights" width="480">
</p>
<!-- /gameplay -->
