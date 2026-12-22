# RETUBED-rs

**RETUBED-rs** is a PC-first, native Rust fork of [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED) — a native PC VR recompilation of the Meta Quest game *Hot Dogs, Horseshoes & Hand Grenades 2* (`v200599` / "Update 2 - Patch 3"). It is built locally on your PC from your own copy of the game and runs directly on **Vulkan + OpenXR** with **native Unity Burst AOT** compilation.

<p align="center">
  <img src="docs/media/retubed-facility.webp" alt="Gameplay from a Facility run" width="720">
</p>

## What's Different from Upstream RETUBED

RETUBED-rs stays synced with the **upstream `0.2.20` base** (including `RecompVisibilityMesh`, `RecompWine`, mod browser, and tracking/log fixes) while replacing the Python converter and WinForms launcher with a faster native Rust stack and PC-focused runtime upgrades:

| Area | Upstream RETUBED (`0.2.20`) | RETUBED-rs |
|---|---|---|
| **Recompiler pipeline** | Python orchestrator + Python patch scripts | **11-crate native Rust workspace** (`retubed-recomp`) with parallel Roslyn compilation, native ASTC→BC7/RGBAHalf transcoding, native `mipgroups`, and **`318 / 318` native Rust patches** |
| **Desktop launcher** | C# WinForms (`RETUBED.exe`) | **Native Rust `egui` / `eframe` launcher** (`RETUBED.exe`) with in-launcher Graphics, Physics, Haptics & Loading controls, drag-and-drop mod/file handling, and Safe Graphics + Boot Guard auto-recovery |
| **Burst AOT compilation** | Disabled on Mono (runs game `[BurstCompile]` jobs on Mono JIT) | **Standalone Unity Burst AOT (`#586`)** using a slim Windows-x64 `com.unity.burst` 1.8.27 LLVM-19 toolchain (`62 MB` uncompressed, no Unity Editor or MSVC) — compiles **906 SSE2 + AVX2 entry points** (`FootlongAI`, `Footlong.Ballistics`, `PROcclusionWorld`, DOTS/URP) into `lib_burst_generated.dll` |
| **Physics & prop carrying** | Quest default physics only | Scoped PhysX solver boost (`Quest / High / Ultra`) + **prop carrying** on moving weapons (`#581`) without destabilizing knives or hinged shotguns, optional **Physics Rate Cap** (`#580`), and **Source 2–style held-vs-held contact compliance & magwell funneling** (`#584`) |
| **Weapon VFX & lighting** | Quest muzzle flash / effects | Pooled world-space shell smoke trails with pool-teleport suppression + 6-light Forward+ raycast **bounce muzzle lighting** (`#582`) |
| **Loading & multithreading** | Default Unity loading priorities | **`RecompLoadBooster` (`#585`)** — dynamic `High` async upload/loading priority during transitions, pre-fade GC behind loading screens, `GridLevelGenerator` stage timing logs, and configurable `JobsUtility.JobWorkerCount` |
| **Spectator & focus behavior** | Native-res spectator; pauses when window loses focus | Resolution-selectable spectator camera to avoid 4K/8K GPU overhead; **out-of-focus pausing disabled by default** (`#583`, opt back in with `-pcvr-focus-pause`) |
| **Controllers & haptics** | Standard OpenXR profiles | Tuned **Valve Steam Frame (`Roy`)** controller profile, ConfiguR **Haptics** & **Graphics** menus, master haptic gain/mode controls, plus upstream `0.2.20` Wine/Proton PSVR2 Sense fallback (`#579`) |
| **Repository layout** | Large `recomp/`, `_analysis/`, `tests/`, torrents, WinForms launcher | Clean root Cargo workspace (`crates/`, `installer/`, trimmed `runtime/`, `port/`, `docs/`) — legacy `recomp/` installs remain supported automatically via fallback |

> Your game files stay on your machine. This repository and its releases contain tools and patches only — no game assets, keys, executables, or saves.

## Download & Install

Releases are published on [cryptofyre/RETUBED-rs/releases](https://github.com/cryptofyre/RETUBED-rs/releases).

1. **Run `RETUBED-Setup-v0.2.20-Windows-x64.exe`** (or extract to a short path such as `C:\RETUBED`).
2. **Launch `RETUBED.exe`** and pick **From my Quest** or **Coming from Venture?**.
3. **Wait for the build** (faster than upstream thanks to the native Rust pipeline; includes automatic Burst AOT compilation).
4. **Play** through Quest Link / Air Link, Virtual Desktop, or SteamVR.

Full setup instructions: [Installing](docs/INSTALL.md) · [Troubleshooting](docs/TROUBLESHOOTING.md).

## Requirements

- *Hot Dogs, Horseshoes & Hand Grenades 2* **build `v200599` (20261215C)**, "Update 2 - Patch 3" (in-game menu displays `20261210B`).
- Windows 10 or 11 (64-bit) with an OpenXR PC VR runtime (Quest Link / Air Link, Virtual Desktop, or SteamVR).
- VR-capable GPU, 16 GB RAM, and ~15 GB free disk space.

More detail: [Requirements](docs/REQUIREMENTS.md).

## Repository Layout

```text
RETUBED-rs/
├── Cargo.toml / Cargo.lock    # Root Rust workspace (11 crates)
├── crates/
│   ├── retubed-core           # Hashing, manifest, procmon, CodeGen, progress/cancel
│   ├── retubed-formats        # ECMA-335, UnityFS, TypeTree v22, ELF64/IL2CPP, .hdog, SMOL-V
│   ├── retubed-derive         # Derived game-data table generator
│   ├── retubed-sanitize       # Parallel C# lexer/sanitizer
│   ├── retubed-patch          # In-memory VFS, Roslyn compile gate, 318/318 native patches
│   ├── retubed-compile        # Parallel Roslyn, ILPP (Entities/Collections/Burst), QuietStubs, Burst AOT
│   ├── retubed-content        # Native ASTC→BC7/RGBAHalf transcoder, shader clamp, HDOG packer, mipgroups
│   ├── retubed-assemble       # Player assembly, RIOL/ScriptingAssemblies, Burst DLL placement, game settings
│   ├── retubed-pipeline       # Shared 12-stage orchestrator, preflight checks, setup.lock
│   ├── retubed-cli            # `retubed-recomp` CLI
│   └── retubed-gui            # Native `egui`/`eframe` desktop launcher (`RETUBED.exe`)
├── installer/                 # Inno Setup 6 builder (`build_setup.py`, `retubed.iss`, `retubed.ico`)
├── runtime/                   # Minimal runtime support files (data JSONs, Python launcher/mod/headset helpers, ILPP stubs)
├── port/                      # Patch reference scripts, Unity runtime kit (`PortTest.Game`), `REPAIRS.md`
├── docs/                      # Guides & architecture documentation
└── LICENSES/                  # Third-party license texts
```

## Building from Source

### Rust workspace (CLI + GUI)

```powershell
# Run all unit & integration tests across the 11 crates
cargo test

# Build optimized release binaries (target/release/retubed-gui.exe & retubed-recomp.exe)
cargo build --release -p retubed-gui -p retubed-cli
```

### Windows Setup Installer (Inno Setup 6)

```powershell
# All-in-one installer (bootstraps base empty player + slim Windows-x64 Burst 1.8.27)
python installer/build_setup.py --fetch-release

# Or reuse a local release zip/folder (and optionally omit Burst with --no-burst)
python installer/build_setup.py --release-dir <RETUBED-v0.2.20-Windows-x64.zip> --version 0.2.20
```

### Recompiler CLI

```powershell
.\target\release\retubed-recomp.exe convert <com.rustltd.h3vr2.apk> `
    --data <footlong.base.hdog> --work <work> --out <out> `
    --tools <tools.json> --empty-player <RETUBED player> `
    --burst-aot auto --patch-mode native-only `
    --content-backend native --textures-backend native
```

Flags:
- `--burst-aot auto|on|off` (default `auto`: auto-enables `Unity.Burst.CodeGen` ILPP in `fallback` mode and compiles `lib_burst_generated.dll` when `com.unity.burst/.Runtime/bcl.exe` is present).
- `--patch-mode native-only|hybrid|python-worker|python-subprocess`.
- `--content-backend native|python` and `--textures-backend native|python`.

## Guides

| Guide | Description |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Rust workspace crates, pipeline stages, Burst AOT, and `runtime/` layout |
| [Installing](docs/INSTALL.md) | Setup from Quest or Venture, and updating |
| [Requirements](docs/REQUIREMENTS.md) | Hardware, OS, and disk requirements |
| [RETUBED Settings](docs/SETTINGS.md) | VendOS ConfiguR & launcher Graphics, Physics, Haptics, and Performance options |
| [Saves](docs/SAVES.md) | Save manager (PC ↔ Quest ↔ Venture) |
| [Mods](docs/MODS.md) & [Modding](docs/MODDING.md) | BepInEx 5 plugins, Quest `.h3mod` mods, and [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods) |
| [Controllers](docs/CONTROLLERS.md) | Controller profiles (Steam Frame, Index, PSVR2, Touch, Vive, WMR, Pico) |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Launch flags, Safe Graphics, and debug logs |
| [Changelog](docs/CHANGELOG.md) | Version history |

## Known Issues

- Only game build `v200599` is supported.
- Online services (leaderboards / daily run) remain disabled on PC.
- Virtual Desktop forces 160 Hz haptics regardless of frequency requests; Link / SteamVR play tuned frequencies natively.

## Credits

RETUBED-rs is forked from upstream [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). *H3VR2* is made by RUST LTD. Code recovery uses the Rewind IL2CPP decompiler. Third-party components and licenses are listed in [NOTICE.md](NOTICE.md).

This is an unofficial, independent fan project, not affiliated with or endorsed by RUST LTD, Meta, or Unity. RETUBED-rs's own code is licensed under the [MIT License](LICENSE).

<p align="center">
  <img src="docs/media/retubed-range.webp" alt="Shooting at the indoor range" width="49%">
  <img src="docs/media/retubed-dynamic.webp" alt="Dynamic shooting course" width="49%">
</p>
