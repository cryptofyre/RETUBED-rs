# `recomp-rs` — Native Rust Recompiler & `egui` Installer (Phase 1 + 2 + 3)

`recomp-rs` is a pure-Rust Cargo workspace (11 crates) providing RETUBED's native recompiler pipeline, compile-gate cache, **84 native patches**, full UnityFS/TypeTree serialization, native ASTC→BC7/RGBAHalf content transcoding + `mipgroups` tagging, a shared cancellable pipeline orchestrator, and a cross-platform `egui`/`eframe 0.38` installer/converter GUI.

## Workspace Layout

| Crate | Purpose | Replaces |
|---|---|---|
| `crates/retubed-core` | Streaming SHA-256/`tree_digest` (uppercase hex, parallel via `rayon`), resumable `manifest.json`, `supported.json`/`assemblies.json` configs, Windows memory watchdog (`procmon`, cancellable), Roslyn/CodeGen builders, `PatchEffects`, structured `ProgressEvent`/`ProgressSink`/`CancelToken` | `recomp/recomplib/{manifest,procmon,dotnet,codegen,effects}.py` |
| `crates/retubed-formats` | Unified zero-copy ECMA-335 PE/CLI metadata reader (`ecma335.rs`), UnityFS v6–8 reader & LZ4 writer (`unityfs.rs`), `SerializedFile` v22 TypeTree read/write engine (`typetree.rs`) + `relayout_v22`, ELF64 + `global-metadata.dat` literal reader (`il2cpp.rs`), `.hdog` reader & deterministic writer (`hdog.rs`), SMOL-V↔SPIR-V codec (`smolv.rs`), and Forward+ light-tile shader clamper (`tiles_clamp.rs`) | `recomp/derive/{ecma335,unityfs}.py`, `recomp/player/{pe_meta,hdog}.py`, `recomp/h3mod.py` (UnityFS/TypeTree), `port/unity_test_kit/tools/{smolv,tiles_clamp}.py` |
| `crates/retubed-derive` | Regenerates all 7 game-data tables from APK + Rewind DLLs | `recomp/derive/tables.py` |
| `crates/retubed-sanitize` | Parallel C# lexer/sanitizer with `regex` + `fancy-regex` and CRLF→LF normalization matching Python's `open().read()` | `_analysis/compile_gate/sanitize.py` |
| `crates/retubed-patch` | In-memory VFS (`SourceTree`), `_lib` anchors (`A1:...`), `block_end`, `relift`, `sirenix_tables.rs`, `technie_tables.rs`, `_handedits`, persistent DAG-parallel `RoslynGate` (`<tmp>/gc` cache compatible with `ugate_shim.py`), **84 native patches** (21 from Phase 1+2 + 63 in Phase 3 covering 100% of global tree walks, 100% of assembly walks, and 100% of derived/reference/ELF patches), and persistent Python worker client (`patch_worker.py`) for the remaining ~232 targeted single-file hand repairs | `recomp/recomplib/{patchrun,ugate_shim}.py`, `port/patches/{_lib,_handedits,_sirenix_tables,_technie_tables}.py`, all global/asm/table/ugate patches |
| `crates/retubed-compile` | DAG-parallel Roslyn `csc.dll` compilation, parallel `IlppHost` + `MetaSurface` across assemblies, parallel `QuietStubs` | `recomp/recomplib/compile.py`, `convert.py` (`compile`, `ilpp`, `stubs`) |
| `crates/retubed-content` | Native bundle transcoder (`transcode.rs`: `texture2ddecoder` LDR ASTC decode + `ctt-intel-texture-compressor` ISPC 4-channel BC7 encode + `ctt-astcenc` ARM HDR ASTC → `RGBAHalf` + `tiles_clamp`), multi-file 3.75 GiB HDOG splitter/packer (`bundles.rs`), native audio bank key verifier (`audio_key.rs`), and 100% native `mipgroups.rs` (`textures` stage). Delegates only `resources` & `loadingscene` (TypeTree-less `data.unity3d` TPK extraction) to `convert_content.py` | `recomp/player/{convert_content,mipgroups}.py`, `port/unity_test_kit/tools/{build_test_content,pc_transcode,fmod_key}.py` |
| `crates/retubed-assemble` | Native player copy, ECMA-335 validation, `ScriptingAssemblies.json` & `RuntimeInitializeOnLoads.json` generation, hard-link placement, parallel SHA-256 verification, native `game_settings.rs` (`ensure_texture_groups`, in-place `PlayerSettings` version patch, `relayout_v22`, clean fallback to `game_settings.py` when player TypeTrees are stripped) | `recomp/player/{assemble,game_settings}.py` |
| `crates/retubed-pipeline` | Shared 12-stage orchestrator (`STAGES`, `ConvertConfig`, `run_convert`), structured `ProgressSink` & `CancelToken` threading, machine/disk/path preflight checks (`preflight.rs`), and advisory `setup.lock` (`LockGuard`) | `recomp/convert.py`, `recomp/release/rl_build.py` (preflight & lock) |
| `crates/retubed-cli` | Thin `retubed-recomp` binary over `retubed-pipeline`: drop-in `convert` (with `--content-backend` / `--textures-backend`) + standalone `sanitize`, `derive`, `patch`, `content`, `textures`, `assemble` | `recomp/convert.py` |
| `crates/retubed-gui` | Cross-platform `egui`/`eframe 0.38` (`glow` backend) + `rfd 0.18` installer/converter GUI (`retubed-gui.exe`): RETUBED dark monochrome theme, drag-and-drop overlay, preflight banner, Setup / Building / Ready / Error views, live 12-stage progress + ring-buffered log drawer, close-request guard, and wrong-build liability confirmation modal | Lean converter shell for `recomp/release/launcher/Retubed.cs` |

## Native Patch Coverage (84 / 316)

- **Core / Phase 1+2 (21)**: `000`, `004`, `005`, `006`, `010`, `013`, `019`, `022`, `028`, `029`, `030`, `032`, `033`, `035`, `036`, `054`, `055`, `056`, `058`, `082`, `099` (includes all 11 compiler-guided `ugate` patches).
- **`b01_global_early` (18)**: `007`, `008`, `009`, `011`, `012`, `021`, `023`, `024`, `027`, `034`, `037`, `038`, `039`, `040`, `041`, `042`, `046`, `047`.
- **`b02_global_late` (26)**: `051`, `052`, `060`, `061`, `062`, `063`, `065`, `066`, `067`, `070`, `071`, `075`, `076`, `078`, `080`, `081`, `083`, `084`, `085`, `086`, `087`, `100`, `105`, `107`, `110`, `114`.
- **`b03_tables_refs` (14)**: `050`, `064`, `073` (ELF64 `PT_LOAD` `rodata` `f32`), `134`, `135`, `137`, `138`, `150`, `151`, `180`, `181`, `184`, `185`, `284`.
- **`b04_asm_walks` (5)**: `057`, `101`, `102`, `222`, `550`.

The remaining ~232 targeted 1–6-file hand repairs stay in the single persistent Python worker (`recomp/recomplib/patch_worker.py`) in `hybrid` mode so upstream repair commits keep working automatically without duplicating game-specific edits.

## Building & Testing

```powershell
# Run all unit + cross-language parity tests (requires python on PATH)
cargo test --manifest-path recomp-rs/Cargo.toml

# Build optimized CLI + GUI binaries
cargo build --release --manifest-path recomp-rs/Cargo.toml

# Existing Python regression suite (test_texture_group_settings requires UnityPy)
python -m unittest recomp.tests.test_recomp recomp.tests.test_speed recomp.tests.test_mipgroups

# Public leak scan
python recomp/export/scan_public.py recomp-rs/crates --no-game-src --no-local-identity
```

## Usage

```powershell
# Launch the cross-platform egui installer/converter GUI
.\recomp-rs\target\release\retubed-gui.exe

# Full pipeline CLI (drop-in for recomp/convert.py)
.\recomp-rs\target\release\retubed-recomp.exe convert <apk> `
    --data <footlong.base.hdog> --work <work> --out <out> `
    --tools <tools.json> --empty-player <RETUBED player> `
    --patch-mode hybrid --content-backend native --textures-backend native

# Standalone stages
.\recomp-rs\target\release\retubed-recomp.exe sanitize --src <recover/src> --dst <sanitize/src>
.\recomp-rs\target\release\retubed-recomp.exe derive --apk <apk> --rewind <recover> --out <derive> --check <py_derive>
.\recomp-rs\target\release\retubed-recomp.exe patch --src <tree> --port-root . --mode hybrid
.\recomp-rs\target\release\retubed-recomp.exe content <apk> --container <footlong.base.hdog> --out <work/content>
.\recomp-rs\target\release\retubed-recomp.exe textures <work/content> --game <out/Content>
```

`--patch-mode` accepts: `hybrid` (default), `native-only`, `python-worker`, or `python-subprocess`.
`--content-backend` and `--textures-backend` accept: `native` (default) or `python`.

## Remaining Follow-Ups
- Port `resources` and `loadingscene` extraction from `convert_content.py` (would require bundled Unity 6000.3 TPK TypeTree definitions).
- Optional: port Mods (`modman.py`) and Saves (`headset.py`) tabs into `retubed-gui` once their Python backends are ported.
