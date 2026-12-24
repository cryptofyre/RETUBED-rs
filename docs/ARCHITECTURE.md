# Architecture

Back to the [front page](../README.md).

**RETUBED-rs** is organized around a root Cargo workspace (`crates/`, 11 crates) paired with a slim `runtime/` support directory (with automatic fallback to legacy `recomp/` installs), the Unity runtime kit and patch references in `port/`, and an Inno Setup 6 Windows installer builder in `installer/`.

## Technical changes from upstream RETUBED

Compared with upstream `TimBuckrue/RETUBED` (0.2.22), RETUBED-rs replaces the Python converter and WinForms launcher with a native Rust toolchain and PC runtime changes:

| Area | Upstream RETUBED (0.2.22) | RETUBED-rs |
|---|---|---|
| **Recompiler pipeline** | Python orchestrator and patch scripts | 11-crate native Rust workspace (`retubed-recomp`) with parallel Roslyn compilation, native ASTC-to-BC7/RGBAHalf transcoding, native mipgroups, and all 320 patches in Rust |
| **Desktop launcher** | C# WinForms (`RETUBED.exe`) | Native Rust `egui`/`eframe` launcher (`RETUBED.exe`) with in-launcher graphics, display, haptics, physics, and loading settings, drag-and-drop mod installation, and safe graphics recovery |
| **Burst AOT compilation** | Disabled on Mono (game `[BurstCompile]` jobs run on Mono JIT) | Standalone Unity Burst AOT using a slim Windows-x64 `com.unity.burst` 1.8.27 LLVM-19 bundle (62 MB uncompressed), compiling 906 SSE2 and AVX2 entry points into `lib_burst_generated.dll` |
| **Physics and prop carrying** | Quest default physics | Configurable PhysX solver quality (`Quest`, `High`, `Ultra`), prop carrying on moving weapons, optional physics rate cap, and held-object contact compliance with magwell funneling |
| **Weapon VFX and lighting** | Quest muzzle flash and effects | Pooled world-space shell smoke trails and 6-light Forward+ raycast bounce muzzle lighting |
| **Loading and multithreading** | Default Unity loading priorities | Higher async upload and loading priority during transitions, pre-fade garbage collection behind loading screens, level-generation timing logs, and configurable job worker count |
| **Spectator and focus behavior** | Native-resolution spectator; pauses when unfocused | Resolution-selectable spectator camera to avoid 4K/8K overhead, and out-of-focus pausing disabled by default (re-enable with `-pcvr-focus-pause`) |
| **Controllers and haptics** | Standard OpenXR profiles | Tuned Valve Steam Frame (`Roy`) controller profile, ConfiguR Haptics and Graphics pages, master haptic gain and mode controls, and upstream 0.2.20 Wine/Proton PSVR2 Sense fallback |
| **Repository layout** | Legacy `recomp/`, `_analysis/`, `tests/`, torrents, and WinForms launcher | Root Cargo workspace (`crates/`, `installer/`, trimmed `runtime/`, `port/`, `docs/`) with automatic fallback for existing `recomp/` installs |

## Workspace crates

| Crate | Responsibility |
|---|---|
| `crates/retubed-core` | Streaming SHA-256 / parallel `tree_digest`, resumable `manifest.json`, `supported.json` / `assemblies.json` configs, Windows memory watchdog (`procmon`), Roslyn / `CodeGen` builders (including isolated `Unity.Burst.Cecil*` compilation for `Unity.Burst.CodeGen`), `runtime_dir()` layout helper (`runtime/` with legacy `recomp/` fallback), and `ProgressEvent` / `CancelToken` primitives |
| `crates/retubed-formats` | Unified ECMA-335 PE/CLI metadata reader (`ecma335.rs`), UnityFS v6 to v8 reader and LZ4 writer (`unityfs.rs`), `SerializedFile` v22 TypeTree engine (`typetree.rs`) + `relayout_v22`, ELF64 + `global-metadata.dat` reader (`il2cpp.rs`), `.hdog` reader/writer (`hdog.rs`), SMOL-V/SPIR-V codec (`smolv.rs`), and Forward+ light-tile shader clamper (`tiles_clamp.rs`) |
| `crates/retubed-derive` | Regenerates derived game-data tables from APK + Rewind DLLs |
| `crates/retubed-sanitize` | Parallel C# lexer/sanitizer normalizing compiler-generated names and CRLF to LF |
| `crates/retubed-patch` | In-memory VFS (`SourceTree`), persistent DAG-parallel `RoslynGate` (`ugate.rs`), canonical `ALL_PATCH_NAMES` table, 320/320 native Rust patches (`#000` to `#588`), and optional Python worker client (`py_worker.rs`) for compatibility |
| `crates/retubed-compile` | DAG-parallel Roslyn compilation (`compile.rs`), parallel `IlppHost` + `MetaSurface` (`ilpp.rs`, with automatic `Unity.Burst.CodeGen` `fallback` mode), parallel `QuietStubs` (`stubs.rs`), and standalone Burst AOT compilation (`burst.rs`) |
| `crates/retubed-content` | Native ASTC-to-BC7/RGBAHalf bundle transcoder (`transcode.rs`), `tiles_clamp` integration, 3.75 GiB `.hdog` packer (`bundles.rs`), audio bank key verifier (`audio_key.rs`), and native `mipgroups.rs` (`textures` stage) |
| `crates/retubed-assemble` | Player assembly, ECMA-335 validation, `ScriptingAssemblies.json` and `RuntimeInitializeOnLoads.json` generation, `lib_burst_generated.dll` placement (avoiding `UNITY_BURST_DISABLE_COMPILATION=1`), hard-link content placement, and `game_settings.rs` |
| `crates/retubed-pipeline` | Shared 12-stage orchestrator (`verify`, `unpack`, `recover`, `sanitize`, `derive`, `patch`, `compile`, `ilpp`, `stubs`, `content`, `textures`, `assemble`), background content conversion (`content_beside`), Burst AOT auto-wiring, preflight checks (`preflight.rs`), and advisory `setup.lock` |
| `crates/retubed-cli` | `retubed-recomp` binary exposing `convert`, `sanitize`, `derive`, `patch`, `content`, `textures`, `assemble`, and `refresh-release` |
| `crates/retubed-gui` | Native `egui` / `eframe 0.38` desktop launcher (`RETUBED.exe`): setup, building, ready, and error flows, mods and saves views, in-launcher graphics, physics, haptics, and loading editor (`recomp_settings.rs` + `settings_view.rs`), safe graphics launch mode, and drag-and-drop handling |

## Standalone Burst AOT

- `installer/build_setup.py` bundles a slim Windows-x64 LLVM-19 subset of `com.unity.burst` 1.8.27 (56 files, 62.31 MB uncompressed vs. the 483.7 MB tarball; drops macOS/Linux/ARM64/console backends, `dsymutil.exe`, `llvm-lipo.exe`, `vswhere.exe`, and non-x64 RTL libs).
- When `bcl.exe` and `Unity.Burst.CodeGen` are available and `--burst-aot` is `auto` (default) or `on`:
  1. `retubed-pipeline` upgrades `ilpp` to `fallback` mode (`UNITY_BURST_ENABLE_MANAGED_FALLBACKS_IN_PLAYER_BUILDS=1`) and compiles `Unity.Burst.CodeGen` against its own `Unity.Burst.Cecil*.dll` references.
  2. `retubed-compile::burst` stages player `Managed/*.dll`, vendor managed DLLs, and compiled user DLLs, invokes `bcl.exe +burstc @burst.rsp` (`--platform=Windows --backend=burst-llvm-19 --target=X64_SSE2 --target=AVX2 --opt-level=3 --float-precision=Standard --global-safety-checks-setting=Off --target-framework=NetFramework`), and caches `work/burst/lib_burst_generated.dll` under a SHA-256 fingerprint (`burst.fp`).
  3. `retubed-assemble` places `lib_burst_generated.dll` into `RETUBED_Data/Plugins/x86_64/` and registers `$BurstDirectCallInitializer` entries in `RuntimeInitializeOnLoads.json`.
- Verified on `v200609`: 906 entry points (`FootlongAI: 22`, `Footlong.Ballistics: 28`, `Footlong: 22`, packages: `834`) compiled with 0 `BC*` errors into a 2.94 MB native DLL.

## Runtime layout and legacy compatibility

The legacy `recomp/` directory has been replaced with a 47-file `runtime/` directory containing the assets and Python helpers used at runtime and for mod/save management. Obsolete Python patch scripts, Unity Editor test-kit projects, and dev harnesses have been removed from `port/`, leaving only `PortTest.Game`, the 19 patch data/C# files read by native Rust patches, the 9 content/FMOD Python helpers, and `REPAIRS.md`.

- `runtime/{supported.json, assemblies.json, pins.json, headset.py, h3mod.py}`
- `runtime/derive/slots.v200{584,596,599,609}.json`
- `runtime/tools/{MetaSurface.cs, QuietStubs.cs, ilpp/*.cs}`
- `runtime/player/{game_settings, hdog, launcher, convert_content, mipgroups, assemble, pe_meta, build_vendor, build_kit_game}.py` + `xr_layer/`
- `runtime/recomplib/{__init__, procmon, compile, dotnet, patch_worker, patchrun, ugate_shim}.py`
- `runtime/release/{gui, rl_build, rl_play, rl_debug, first_run, update, modman, mods, modbrowse, modupdate, bepcfg, vr_logs}.py` + `recomplauncher.json`, `release_pins.json`, `licenses/`

Every Rust crate (`retubed_core::util::runtime_dir`) along with `runtime/player/launcher.py`, `runtime/release/rl_play.py`, `runtime/release/update.py`, and `app/RETUBED-headset.cmd` check `runtime/` first and automatically fall back to legacy `recomp/` when running against an older installation.

## Building and testing

```powershell
cargo test --release
cargo build --release -p retubed-gui -p retubed-cli
python installer/build_setup.py --fetch-base
```

See [Building from source](BUILDING.md) for CLI flags, installer options, and base runtime refreshes, and [REPAIRS.md](../port/REPAIRS.md) for the patch log (`#001` to `#588`).
