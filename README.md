# RETUBED-rs

**RETUBED-rs** is a PC-focused, native Rust fork of [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). It recompiles your local Meta Quest copy of *Hot Dogs, Horseshoes & Hand Grenades 2* (`v200599`, "Update 2 - Patch 3") into a native Windows PC VR build running on Vulkan, OpenXR, and Unity Burst AOT.

<p align="center">
  <img src="docs/media/retubed-facility.webp" alt="Gameplay from a Facility run" width="720">
</p>

## Changes from upstream RETUBED

Built on upstream RETUBED 0.2.20, replacing the Python converter and WinForms launcher with a native Rust toolchain and PC runtime changes:

| Area | Upstream RETUBED (0.2.20) | RETUBED-rs |
|---|---|---|
| **Recompiler pipeline** | Python orchestrator and patch scripts | 11-crate native Rust workspace (`retubed-recomp`) with parallel Roslyn compilation, native ASTC-to-BC7/RGBAHalf transcoding, native mipgroups, and all 318 patches in Rust |
| **Desktop launcher** | C# WinForms (`RETUBED.exe`) | Native Rust `egui`/`eframe` launcher (`RETUBED.exe`) with in-launcher graphics, display, haptics, physics, and loading settings, drag-and-drop mod installation, and safe graphics recovery |
| **Burst AOT compilation** | Disabled on Mono (game `[BurstCompile]` jobs run on Mono JIT) | Standalone Unity Burst AOT using a slim Windows-x64 `com.unity.burst` 1.8.27 LLVM-19 bundle (62 MB uncompressed), compiling 906 SSE2 and AVX2 entry points into `lib_burst_generated.dll` |
| **Physics and prop carrying** | Quest default physics | Configurable PhysX solver quality (`Quest`, `High`, `Ultra`), prop carrying on moving weapons, optional physics rate cap, and held-object contact compliance with magwell funneling |
| **Weapon VFX and lighting** | Quest muzzle flash and effects | Pooled world-space shell smoke trails and 6-light Forward+ raycast bounce muzzle lighting |
| **Loading and multithreading** | Default Unity loading priorities | Higher async upload and loading priority during transitions, pre-fade garbage collection behind loading screens, level-generation timing logs, and configurable job worker count |
| **Spectator and focus behavior** | Native-resolution spectator; pauses when unfocused | Resolution-selectable spectator camera to avoid 4K/8K overhead, and out-of-focus pausing disabled by default (re-enable with `-pcvr-focus-pause`) |
| **Controllers and haptics** | Standard OpenXR profiles | Tuned Valve Steam Frame (`Roy`) controller profile, ConfiguR Haptics and Graphics pages, master haptic gain and mode controls, and upstream 0.2.20 Wine/Proton PSVR2 Sense fallback |
| **Repository layout** | Legacy `recomp/`, `_analysis/`, `tests/`, torrents, and WinForms launcher | Root Cargo workspace (`crates/`, `installer/`, trimmed `runtime/`, `port/`, `docs/`) with automatic fallback for existing `recomp/` installs |

> Your game files stay on your machine. This repository and its releases contain only the tools and patches.

## Download and install

Releases are published on [cryptofyre/RETUBED-rs/releases](https://github.com/cryptofyre/RETUBED-rs/releases).

1. Run `RETUBED-Setup-v0.2.20-Windows-x64.exe` (or extract to a short path such as `C:\RETUBED`).
2. Launch `RETUBED.exe` and pick **From my Quest** or **Coming from Venture?**.
3. Wait for the build to finish. Burst AOT compilation runs automatically.
4. Play through Quest Link / Air Link, Virtual Desktop, or SteamVR.

Full setup instructions: [Installing](docs/INSTALL.md) · [Troubleshooting](docs/TROUBLESHOOTING.md).

## Requirements

- *Hot Dogs, Horseshoes & Hand Grenades 2* build `v200599` (20261215C), "Update 2 - Patch 3" (in-game menu displays `20261210B`).
- Windows 10 or 11 (64-bit) with an OpenXR PC VR runtime (Quest Link / Air Link, Virtual Desktop, or SteamVR).
- VR-capable GPU, 16 GB RAM, and about 15 GB free disk space.

More detail: [Requirements](docs/REQUIREMENTS.md).

## Repository layout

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
│   ├── retubed-content        # Native ASTC-to-BC7/RGBAHalf transcoder, shader clamp, HDOG packer, mipgroups
│   ├── retubed-assemble       # Player assembly, RIOL/ScriptingAssemblies, Burst DLL placement, game settings
│   ├── retubed-pipeline       # Shared 12-stage orchestrator, preflight checks, setup.lock
│   ├── retubed-cli            # `retubed-recomp` CLI
│   └── retubed-gui            # Native `egui`/`eframe` desktop launcher (`RETUBED.exe`)
├── installer/                 # Inno Setup 6 builder (`build_setup.py`, `retubed.iss`, `retubed.ico`)
├── runtime/                   # Runtime support files (data JSONs, Python launcher/mod/headset helpers, ILPP stubs)
├── port/                      # `PortTest.Game` runtime sources, patch data/C# files, content/FMOD helpers, `REPAIRS.md`
├── VERSION                    # Release version used by `installer/build_setup.py` and GitHub Releases
├── docs/                      # Guides and architecture documentation
└── LICENSES/                  # Third-party license texts
```

## Building from source

### Rust workspace (CLI and GUI)

```powershell
# Run all unit and integration tests across the 11 crates
cargo test

# Build optimized release binaries (target/release/retubed-gui.exe and retubed-recomp.exe)
cargo build --release -p retubed-gui -p retubed-cli
```

### Windows setup installer (Inno Setup 6)

```powershell
# All-in-one installer (bootstraps base empty player and slim Windows-x64 Burst 1.8.27)
python installer/build_setup.py --fetch-release

# Or reuse a local release zip/folder (omit Burst with --no-burst)
python installer/build_setup.py --release-dir <RETUBED-v0.2.20-Windows-x64.zip> --version 0.2.20

# Sign binaries and emit portable zip, RETUBED-update.json, and SHA256SUMS.txt
python installer/build_setup.py --fetch-release --sign --build-zip
```

### Signed releases

Updating `VERSION` and pushing to `main` triggers [.github/workflows/release.yml](.github/workflows/release.yml). The workflow runs `cargo test`, builds and signs `RETUBED.exe`, `retubed-recomp.exe`, and the Setup installer with Azure Artifact Signing (`dotnet tool sign`), verifies Authenticode signatures, packages the portable zip and `RETUBED-update.json`, and publishes a GitHub Release tagged `v<version>`. You can also trigger it manually via `workflow_dispatch` with `dry_run` enabled to test an unsigned build first.

Required repository secrets: `ARTIFACT_SIGNING_ENDPOINT`, `ARTIFACT_SIGNING_ACCOUNT`, `ARTIFACT_SIGNING_PROFILE`, `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, and `AZURE_CLIENT_SECRET`.

### Recompiler CLI

```powershell
.\target\release\retubed-recomp.exe convert <com.rustltd.h3vr2.apk> `
    --data <footlong.base.hdog> --work <work> --out <out> `
    --tools <tools.json> --empty-player <RETUBED player> `
    --burst-aot auto --patch-mode native-only `
    --content-backend native --textures-backend native
```

Flags:
- `--burst-aot auto|on|off` (default `auto`: enables `Unity.Burst.CodeGen` ILPP in `fallback` mode and compiles `lib_burst_generated.dll` when `com.unity.burst/.Runtime/bcl.exe` is present).
- `--patch-mode native-only|hybrid|python-worker|python-subprocess`.
- `--content-backend native|python` and `--textures-backend native|python`.

## Guides

| Guide | Description |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Rust workspace crates, pipeline stages, Burst AOT, and `runtime/` layout |
| [Installing](docs/INSTALL.md) | Setup from Quest or Venture, and updating |
| [Requirements](docs/REQUIREMENTS.md) | Hardware, OS, and disk requirements |
| [RETUBED settings](docs/SETTINGS.md) | VendOS ConfiguR and launcher graphics, physics, haptics, and performance options |
| [Saves](docs/SAVES.md) | Save manager (PC, Quest, and Venture) |
| [Mods](docs/MODS.md) and [Modding](docs/MODDING.md) | BepInEx 5 plugins, Quest `.h3mod` mods, and [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods) |
| [Controllers](docs/CONTROLLERS.md) | Controller profiles (Steam Frame, Index, PSVR2, Touch, Vive, WMR, Pico) |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Launch flags, safe graphics, and debug logs |
| [Changelog](docs/CHANGELOG.md) | Version history |

## Known issues

- Only game build `v200599` is supported.
- Online services (leaderboards and daily run) remain disabled on PC.
- Virtual Desktop forces 160 Hz haptics regardless of requested frequency; Link and SteamVR play tuned frequencies natively.

## Credits

RETUBED-rs is forked from upstream [TimBuckrue/RETUBED](https://github.com/TimBuckrue/RETUBED). *H3VR2* is made by RUST LTD. Code recovery uses the Rewind IL2CPP decompiler. Third-party components and licenses are listed in [NOTICE.md](NOTICE.md).

This is an unofficial, independent fan project, not affiliated with or endorsed by RUST LTD, Meta, or Unity. RETUBED-rs code is licensed under the [MIT License](LICENSE).

<p align="center">
  <img src="docs/media/retubed-range.webp" alt="Shooting at the indoor range" width="49%">
  <img src="docs/media/retubed-dynamic.webp" alt="Dynamic shooting course" width="49%">
</p>
