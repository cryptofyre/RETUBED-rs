# Building from source

Back to the [front page](../README.md).

[![Release Workflow](https://img.shields.io/github/actions/workflow/status/cryptofyre/RETUBED-rs/release.yml?branch=main&label=release%20workflow)](https://github.com/cryptofyre/RETUBED-rs/actions/workflows/release.yml)

## Repository layout

```text
RETUBED-rs/
├── Cargo.toml / Cargo.lock    # Root Rust workspace (11 crates)
├── crates/
│   ├── retubed-core           # Hashing, manifest, procmon, CodeGen, progress/cancel
│   ├── retubed-formats        # ECMA-335, UnityFS, TypeTree v22, ELF64/IL2CPP, .hdog, SMOL-V
│   ├── retubed-derive         # Derived game-data table generator
│   ├── retubed-sanitize       # Parallel C# lexer/sanitizer
│   ├── retubed-patch          # In-memory VFS, Roslyn compile gate, native patches
│   ├── retubed-compile        # Parallel Roslyn, ILPP (Entities/Collections/Burst), QuietStubs, Burst AOT
│   ├── retubed-content        # Native ASTC-to-BC7/RGBAHalf transcoder, shader clamp, HDOG packer, mipgroups
│   ├── retubed-assemble       # Player assembly, RIOL/ScriptingAssemblies, Burst DLL placement, game settings
│   ├── retubed-pipeline       # Shared 12-stage orchestrator, preflight checks, setup.lock
│   ├── retubed-cli            # `retubed-recomp` CLI
│   └── retubed-gui            # Native `egui`/`eframe` desktop launcher (`RETUBED.exe`)
├── installer/                 # Inno Setup 6 builder (`build_setup.py`, `make_base_runtime.py`, `base_runtime.json`, `retubed.iss`, `retubed.ico`)
├── runtime/                   # Runtime support files (data JSONs, Python launcher/mod/headset helpers, ILPP stubs)
├── port/                      # `PortTest.Game` runtime sources, patch data/C# files, content/FMOD helpers, `REPAIRS.md`
├── VERSION                    # Release version used by `installer/build_setup.py` and GitHub Releases
├── docs/                      # Guides and architecture documentation
└── LICENSES/                  # Third-party license texts
```

## Rust workspace (CLI and GUI)

```powershell
# Run all unit and integration tests across the 11 crates (shares target/release/deps with the build)
cargo test --release

# Build optimized release binaries (target/release/retubed-gui.exe and retubed-recomp.exe)
cargo build --release -p retubed-gui -p retubed-cli
```

## Windows setup installer (Inno Setup 6)

```powershell
# All-in-one installer (uses pinned base runtime from installer/base_runtime.json with pre-bundled slim Burst AOT)
python installer/build_setup.py --fetch-base

# Also write portable release zip, RETUBED-update.json, and SHA256SUMS.txt
python installer/build_setup.py --fetch-base --build-zip

# Or reuse a local release zip/folder (skip cargo rebuild with --skip-cargo, omit Burst with --no-burst)
python installer/build_setup.py --release-dir <release-zip-or-dir> --version <x.y.z>
```

To refresh the pinned base runtime archive when Unity, FMOD, Rewind, Roslyn, .NET, or Python pins change, run `installer/make_base_runtime.py`:

```powershell
python installer/make_base_runtime.py --source <release-zip-or-dir> --tag <base-runtime-tag> --out <dir>
```

Upload the resulting zip as a prerelease (without `RETUBED-update.json`) and update `installer/base_runtime.json` with the printed URL, byte size, and SHA-256.

## Recompiler CLI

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

Every stage checks its inputs by hash and can be re-run safely; stages whose inputs did not change are skipped.

## The OpenXR layer

With Quest Link / Air Link, the runtime can refuse the game's second request for the graphics device. RETUBED's optional OpenXR layer (`runtime/player/xr_layer`) answers the first request itself and is enabled only for that runtime. It is built automatically when Visual Studio's C++ compiler and the Windows SDK are installed; pass `--no-xr-layer` to omit it.

## Further reading

- [Architecture](ARCHITECTURE.md) — workspace crates, pipeline stages, Burst AOT, and upstream comparison
- [Contributing](CONTRIBUTING.md) — rules for patches and pull requests
- [REPAIRS.md](../port/REPAIRS.md) — full patch log
- [Changelog](CHANGELOG.md) — version history
