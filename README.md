# RETUBED-rs

<p align="center">
  <a href="https://github.com/cryptofyre/RETUBED-rs/releases/latest"><img src="https://img.shields.io/github/v/release/cryptofyre/RETUBED-rs?label=release&color=2ea043" alt="Latest release"></a>
  <a href="runtime/supported.json"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fcryptofyre%2FRETUBED-rs%2Fmain%2Fruntime%2Fsupported.json&query=%24.game.build&label=H3VR2%20build&color=0969da" alt="Supported H3VR2 build"></a>
  <a href="runtime/supported.json"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fcryptofyre%2FRETUBED-rs%2Fmain%2Fruntime%2Fsupported.json&query=%24.game.version_name&label=game%20version&color=0969da" alt="Supported game version"></a>
  <a href="docs/REQUIREMENTS.md"><img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6" alt="Platform: Windows x64"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
</p>

**RETUBED-rs** is a PC-focused, native Windows fork of [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). It converts your local Meta Quest copy of *Hot Dogs, Horseshoes & Hand Grenades 2* into a native Windows PC VR game running on Vulkan, OpenXR, and Unity Burst AOT.

<p align="center">
  <img src="docs/media/retubed-facility.webp" alt="Gameplay from a Facility run" width="720">
</p>

## Download

<p align="center">
  <a href="https://github.com/cryptofyre/RETUBED-rs/releases/latest">
    <img src="https://img.shields.io/github/v/release/cryptofyre/RETUBED-rs?style=for-the-badge&label=Download%20RETUBED-rs&color=2ea043" alt="Download latest RETUBED-rs release">
  </a>
  <br>
  <sub>
    <strong>Requires your own copy of <em>Hot Dogs, Horseshoes &amp; Hand Grenades 2</em> on Meta Quest (or Venture).</strong><br>
    No game files are included — your game files stay on your machine.
  </sub>
</p>

Get the latest Windows installer (`RETUBED-Setup-*-Windows-x64.exe`) or portable `.zip` from the [Releases page](https://github.com/cryptofyre/RETUBED-rs/releases/latest).

1. Run the installer (or extract the portable `.zip` to a short folder like `C:\RETUBED`).
2. Launch `RETUBED.exe` and choose **From my Quest** or **Coming from Venture?**.
3. Wait for the one-time conversion to finish (Burst AOT compiles automatically).
4. Play through Quest Link / Air Link, Virtual Desktop, or SteamVR.

Full setup instructions: [Installing](docs/INSTALL.md) · [Troubleshooting](docs/TROUBLESHOOTING.md).

## What's different in RETUBED-rs

- **Native Windows launcher & faster conversion:** Built-in graphics, display, physics, haptics, and loading settings, drag-and-drop mod installs, and safe graphics recovery.
- **Ahead-of-time Burst compilation (Burst AOT):** Compiles Burst gameplay jobs to native x64 code automatically for smoother PC VR frame rates.
- **PC VR physics & weapon effects:** Configurable PhysX solver quality (`Quest`, `High`, `Ultra`), prop carrying on moving weapons, magwell funneling, shell smoke trails, and dynamic bounce muzzle lighting.
- **Faster loading & desktop view options:** Higher async loading priority during transitions, selectable spectator camera resolution, and out-of-focus pausing disabled by default.
- **Controller & haptics tuning:** In-game ConfiguR Graphics and Haptics pages, tuned Valve Steam Frame (`Roy`) controller profile, and PSVR2 Sense support.

*For a technical breakdown of differences from upstream RETUBED, see [Architecture](docs/ARCHITECTURE.md).*

## Requirements

- A local copy of *Hot Dogs, Horseshoes & Hand Grenades 2* matching the supported build shown in the badges above.
- Windows 10 or 11 (64-bit) with an OpenXR PC VR runtime (Quest Link / Air Link, Virtual Desktop, or SteamVR).
- VR-capable GPU, 16 GB RAM, and about 15 GB free disk space.

More detail: [Requirements](docs/REQUIREMENTS.md).

## Guides

| Guide | Description |
|---|---|
| [Installing](docs/INSTALL.md) | Setup from Quest or Venture, and updating |
| [Requirements](docs/REQUIREMENTS.md) | Hardware, OS, and disk requirements |
| [RETUBED settings](docs/SETTINGS.md) | VendOS ConfiguR and launcher graphics, physics, haptics, and performance options |
| [Saves](docs/SAVES.md) | Save manager (PC, Quest, and Venture) |
| [Mods](docs/MODS.md) and [Modding](docs/MODDING.md) | BepInEx 5 plugins, Quest `.h3mod` mods, and [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods) |
| [Controllers](docs/CONTROLLERS.md) | Controller profiles (Steam Frame, Index, PSVR2, Touch, Vive, WMR, Pico) |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Launch flags, safe graphics, and debug logs |
| [Changelog](docs/CHANGELOG.md) | Version history |
| [Developers](docs/BUILDING.md) | Building from source, CLI options, and [Architecture](docs/ARCHITECTURE.md) |

## Known issues

- Only the currently supported game build (see badges above) is supported.
- Online services (leaderboards and daily run) remain disabled on PC.
- Virtual Desktop forces 160 Hz haptics regardless of requested frequency; Quest Link and SteamVR play tuned frequencies natively.

## Credits

RETUBED-rs is forked from upstream [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). *H3VR2* is made by RUST LTD. Code recovery uses the Rewind IL2CPP decompiler. Third-party components and licenses are listed in [NOTICE.md](NOTICE.md).

This is an unofficial, independent fan project, not affiliated with or endorsed by RUST LTD, Meta, or Unity. RETUBED-rs code is licensed under the [MIT License](LICENSE).

<p align="center">
  <img src="docs/media/retubed-range.webp" alt="Shooting at the indoor range" width="49%">
  <img src="docs/media/retubed-dynamic.webp" alt="Dynamic shooting course" width="49%">
</p>
