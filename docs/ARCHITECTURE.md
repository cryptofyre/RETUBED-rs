# Architecture

**RETUBED-rs** is organized around a root Cargo workspace (`crates/`, 11 crates) paired with a slim `runtime/` support directory (with automatic fallback to legacy `recomp/` installs), the Unity runtime kit & patch references in `port/`, and an Inno Setup 6 Windows installer builder in `installer/`.

## Workspace Crates

| Crate | Responsibility |
|---|---|
| `crates/retubed-core` | Streaming SHA-256 / parallel `tree_digest`, resumable `manifest.json`, `supported.json` / `assemblies.json` configs, Windows memory watchdog (`procmon`), Roslyn / `CodeGen` builders (including isolated `Unity.Burst.Cecil*` compilation for `Unity.Burst.CodeGen`), `runtime_dir()` layout helper (`runtime/` → legacy `recomp/` fallback), and `ProgressEvent` / `CancelToken` primitives |
| `crates/retubed-formats` | Unified ECMA-335 PE/CLI metadata reader (`ecma335.rs`), UnityFS v6–8 reader & LZ4 writer (`unityfs.rs`), `SerializedFile` v22 TypeTree engine (`typetree.rs`) + `relayout_v22`, ELF64 + `global-metadata.dat` reader (`il2cpp.rs`), `.hdog` reader/writer (`hdog.rs`), SMOL-V↔SPIR-V codec (`smolv.rs`), and Forward+ light-tile shader clamper (`tiles_clamp.rs`) |
| `crates/retubed-derive` | Regenerates derived game-data tables from APK + Rewind DLLs |
| `crates/retubed-sanitize` | Parallel C# lexer/sanitizer normalizing compiler-generated names and CRLF→LF |
| `crates/retubed-patch` | In-memory VFS (`SourceTree`), persistent DAG-parallel `RoslynGate` (`ugate.rs`), **`318 / 318` native Rust patches** (covering `#000`–`#583`), plus optional Python worker client (`py_worker.rs`) for compatibility |
| `crates/retubed-compile` | DAG-parallel Roslyn compilation (`compile.rs`), parallel `IlppHost` + `MetaSurface` (`ilpp.rs`, with automatic `Unity.Burst.CodeGen` `fallback` mode), parallel `QuietStubs` (`stubs.rs`), and **standalone Burst AOT compilation** (`burst.rs`) |
| `crates/retubed-content` | Native ASTC→BC7/RGBAHalf bundle transcoder (`transcode.rs`), `tiles_clamp` integration, 3.75 GiB `.hdog` packer (`bundles.rs`), audio bank key verifier (`audio_key.rs`), and native `mipgroups.rs` (`textures` stage) |
| `crates/retubed-assemble` | Player assembly, ECMA-335 validation, `ScriptingAssemblies.json` & `RuntimeInitializeOnLoads.json` generation, `lib_burst_generated.dll` placement (avoiding `UNITY_BURST_DISABLE_COMPILATION=1`), hard-link content placement, and `game_settings.rs` |
| `crates/retubed-pipeline` | Shared 12-stage orchestrator (`verify`, `unpack`, `recover`, `sanitize`, `derive`, `patch`, `compile`, `ilpp`, `stubs`, `content`, `textures`, `assemble`), background content conversion (`content_beside`), Burst AOT auto-wiring, preflight checks (`preflight.rs`), and advisory `setup.lock` |
| `crates/retubed-cli` | `retubed-recomp` binary exposing `convert`, `sanitize`, `derive`, `patch`, `content`, `textures`, `assemble`, and `refresh-release` |
| `crates/retubed-gui` | Native `egui` / `eframe 0.38` desktop launcher (`RETUBED.exe`): Setup / Building / Ready / Error flows, Mods & Saves views, in-launcher **Graphics / Physics / Haptics / Performance & Loading** editor (`recomp_settings.rs` + `settings_view.rs`), Safe Graphics launch mode, and drag-and-drop handling |

## Standalone Burst AOT (`#586`)

- `installer/build_setup.py` bundles a slim Windows-x64 LLVM-19 subset of `com.unity.burst` 1.8.27 (**56 files, 62.31 MB** uncompressed vs. the 483.7 MB tarball; drops macOS/Linux/ARM64/console backends, `dsymutil.exe`, `llvm-lipo.exe`, `vswhere.exe`, and non-x64 RTL libs).
- When `bcl.exe` and `Unity.Burst.CodeGen` are available and `--burst-aot` is `auto` (default) or `on`:
  1. `retubed-pipeline` upgrades `ilpp` to `fallback` mode (`UNITY_BURST_ENABLE_MANAGED_FALLBACKS_IN_PLAYER_BUILDS=1`) and compiles `Unity.Burst.CodeGen` against its own `Unity.Burst.Cecil*.dll` references.
  2. `retubed-compile::burst` stages player `Managed/*.dll`, vendor managed DLLs, and compiled user DLLs, invokes `bcl.exe +burstc @burst.rsp` (`--platform=Windows --backend=burst-llvm-19 --target=X64_SSE2 --target=AVX2 --opt-level=3 --float-precision=Standard --global-safety-checks-setting=Off --target-framework=NetFramework`), and caches `work/burst/lib_burst_generated.dll` under a SHA-256 fingerprint (`burst.fp`).
  3. `retubed-assemble` places `lib_burst_generated.dll` into `RETUBED_Data/Plugins/x86_64/` and registers `$BurstDirectCallInitializer` entries in `RuntimeInitializeOnLoads.json`.
- Empirically verified on `v200599`: **906 entry points** (`FootlongAI: 22`, `Footlong.Ballistics: 28`, `Footlong: 22`, packages: `834`) compiled with 0 `BC*` errors into a `2.94 MB` native DLL.

## `runtime/` Layout & Legacy Compatibility

The legacy `recomp/` directory has been replaced with a minimal 47-file `runtime/` directory containing only the assets and Python helpers actively invoked at runtime or for mod/save management:

- `runtime/{supported.json, assemblies.json, pins.json, headset.py, h3mod.py}`
- `runtime/derive/slots.v2005{84,96,99}.json`
- `runtime/tools/{MetaSurface.cs, QuietStubs.cs, ilpp/*.cs}`
- `runtime/player/{game_settings, hdog, launcher, convert_content, mipgroups, assemble, pe_meta, build_vendor, build_kit_game}.py` + `xr_layer/`
- `runtime/recomplib/{__init__, procmon, compile, dotnet, patch_worker, patchrun, ugate_shim}.py`
- `runtime/release/{gui, rl_build, rl_play, rl_debug, first_run, update, modman, mods, modbrowse, modupdate, bepcfg, vr_logs}.py` + `recomplauncher.json`, `release_pins.json`, `licenses/`

Every Rust crate (`retubed_core::util::runtime_dir`) as well as `runtime/player/launcher.py`, `runtime/release/rl_play.py`, `runtime/release/update.py`, and `app/RETUBED-headset.cmd` check `runtime/` first and automatically fall back to legacy `recomp/` when running against an older installation.

## Building & Testing

```powershell
cargo test
cargo build --release -p retubed-gui -p retubed-cli
python installer/build_setup.py --fetch-release
```

See [README.md](../README.md) for CLI flags and [REPAIRS.md](../port/REPAIRS.md) for the full patch log (`#001`–`#586`).
