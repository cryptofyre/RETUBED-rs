"""Build the Windows Inno Setup installer for RETUBED.

Produces: <out>/RETUBED-Setup-v<version>-Windows-x64.exe

usage:
  python recomp-rs/installer/build_setup.py [--version 0.2.19] [--out <dir>]
         [--fetch-release] [--cache-dir <dir>]
         [--release-dir <unpacked build_release.py dir or release .zip>] [--skip-cargo] [--keep-stage] [--iscc <path>]
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
RECOMP_RS = os.path.normpath(os.path.join(HERE, '..'))
ROOT = os.path.normpath(os.path.join(RECOMP_RS, '..'))
RECOMP = os.path.join(ROOT, 'recomp')
ICON_FILE = os.path.join(HERE, 'retubed.ico')
UPSTREAM_BASE_REPO = 'TimBuckrue/RETUBED'
ISS_FILE = os.path.join(HERE, 'retubed.iss')
SKIP_CONVERTER_PREFIXES = ('torrents/', 'docs/media/', '.github/')


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(8 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def find_iscc(explicit=None):
    candidates = []
    if explicit:
        candidates.append(explicit)
    env_iscc = os.environ.get('INNO_ISCC')
    if env_iscc:
        candidates.append(env_iscc)
    which = shutil.which('ISCC') or shutil.which('iscc')
    if which:
        candidates.append(which)
    pf86 = os.environ.get('ProgramFiles(x86)', '')
    pf = os.environ.get('ProgramFiles', '')
    local = os.environ.get('LOCALAPPDATA', '')
    if pf86:
        candidates.append(os.path.join(pf86, 'Inno Setup 6', 'ISCC.exe'))
    if pf:
        candidates.append(os.path.join(pf, 'Inno Setup 6', 'ISCC.exe'))
    if local:
        candidates.append(os.path.join(local, 'Programs', 'Inno Setup 6', 'ISCC.exe'))
    for c in candidates:
        if c and os.path.isfile(c):
            return os.path.abspath(c)
    raise SystemExit(
        'Inno Setup 6 compiler (ISCC.exe) not found. '
        'Install Inno Setup 6 or pass --iscc <path> / set INNO_ISCC.'
    )


def build_rust_binaries():
    cmd = [
        'cargo', 'build', '--release',
        '--manifest-path', os.path.join(RECOMP_RS, 'Cargo.toml'),
        '-p', 'retubed-cli',
        '-p', 'retubed-gui',
    ]
    print('Running:', ' '.join(cmd), flush=True)
    subprocess.run(cmd, check=True)


def write_standalone_readme(top, version):
    example_dir = 'C:' + '\\RETUBED'
    lines = [
        f'RETUBED {version} (Native Rust Overlay Edition)',
        '',
        'What is included:',
        '- RETUBED.exe                 Native Rust desktop launcher & guided setup window',
        '- app/retubed-recomp.exe      Native Rust recompiler & 318/318 patch runner',
        '- app/converter/              Updated conversion scripts, patches, and Unity test kit',
        '',
        'How to install / upgrade:',
        f'- Upgrade an existing RETUBED release: install directly into your existing release folder (for example {example_dir}).',
        '  The installer preserves release.json and automatically refreshes RELEASE_FILES.tsv.',
        '- Build a standalone all-in-one installer from an official RETUBED release zip or folder:',
        '  python recomp-rs/installer/build_setup.py --release-dir <RETUBED-v0.2.20-Windows-x64.zip>',
        '',
        'Your saves are preserved on uninstall under your Windows user profile:',
        '  %USERPROFILE%\\AppData\\LocalLow\\RETUBED\\RETUBED',
        '',
        'Project page: https://github.com/cryptofyre/RETUBED-rs',
        'License and third-party notices are in app\\LICENSE and app\\NOTICE.md.',
    ]
    with open(os.path.join(top, 'README.txt'), 'w', encoding='utf-8', newline='\r\n') as f:
        f.write('\n'.join(lines) + '\n')


def copy_filtered_tree(src, dst, skip_dirs=('__pycache__', '.git', 'torrents'), skip_exts=('.pyc', '.pyo', '.log', '.rsp')):
    copied = 0
    for dp, dns, fns in os.walk(src):
        dns[:] = [d for d in dns if d not in skip_dirs]
        rel = os.path.relpath(dp, src)
        for fn in fns:
            if fn.endswith(skip_exts):
                continue
            dst_path = os.path.join(dst, fn) if rel == '.' else os.path.join(dst, rel, fn)
            os.makedirs(os.path.dirname(dst_path), exist_ok=True)
            shutil.copy2(os.path.join(dp, fn), dst_path)
            copied += 1
    return copied


def stage_converter(app_dir):
    dest = os.path.join(app_dir, 'converter')
    if os.path.isdir(dest):
        shutil.rmtree(dest)
    if os.path.isdir(os.path.join(RECOMP, 'docs')):
        sys.path.insert(0, os.path.join(RECOMP, 'export'))
        import export_public as exp  # noqa: E402

        allowlist = os.path.join(RECOMP, 'export', 'allowlist.txt')
        with open(allowlist, encoding='utf-8') as f:
            rules = exp.parse_allowlist(f.read())
        plan = exp.select(rules, exp.candidates(ROOT))
        copied = 0
        for src_rel, dst_rel in plan:
            if dst_rel.startswith(SKIP_CONVERTER_PREFIXES):
                continue
            dst = os.path.join(dest, *dst_rel.split('/'))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(os.path.join(ROOT, *src_rel.split('/')), dst)
            copied += 1
        print(f'Staged converter: {copied} files (allowlist)', flush=True)
        return

    # Public repository layout: LICENSE, NOTICE.md, README.md, docs/, LICENSES/ are at repo root.
    copied = 0
    for fn in ('LICENSE', 'NOTICE.md', 'README.md', 'play.py'):
        src = os.path.join(ROOT, fn)
        if os.path.isfile(src):
            os.makedirs(dest, exist_ok=True)
            shutil.copy2(src, os.path.join(dest, fn))
            copied += 1
    for rel_dir in ('recomp', 'port', 'LICENSES', '_analysis/compile_gate'):
        src_dir = os.path.join(ROOT, *rel_dir.split('/'))
        if os.path.isdir(src_dir):
            copied += copy_filtered_tree(src_dir, os.path.join(dest, *rel_dir.split('/')))
    docs_dir = os.path.join(ROOT, 'docs')
    if os.path.isdir(docs_dir):
        copied += copy_filtered_tree(
            docs_dir,
            os.path.join(dest, 'docs'),
            skip_dirs=('__pycache__', '.git', 'media', 'torrents'),
        )
    print(f'Staged converter: {copied} files (public repo layout)', flush=True)


def resolve_release_source(release_arg, extract_dir):
    """Return an unpacked release folder path (extracting a .zip into extract_dir if needed)."""
    src = os.path.abspath(release_arg)
    if os.path.isdir(src):
        return src, False
    if os.path.isfile(src) and zipfile.is_zipfile(src):
        if os.path.exists(extract_dir):
            shutil.rmtree(extract_dir)
        os.makedirs(extract_dir, exist_ok=True)
        print(f'Extracting release zip {src}...', flush=True)
        with zipfile.ZipFile(src, 'r') as zf:
            zf.extractall(extract_dir)
        # Support zips with or without a single wrapper top-level folder.
        if os.path.isdir(os.path.join(extract_dir, 'app')):
            return extract_dir, True
        entries = [os.path.join(extract_dir, e) for e in os.listdir(extract_dir)]
        dirs = [p for p in entries if os.path.isdir(p)]
        if len(dirs) == 1 and os.path.isdir(os.path.join(dirs[0], 'app')):
            return dirs[0], True
        raise SystemExit(f'Extracted zip {src} does not contain an app/ release folder')
    raise SystemExit(f'--release-dir not found or not a directory/zip: {src}')


def fetch_official_release(cache_dir):
    release_dir = os.path.join(RECOMP, 'release')
    if release_dir not in sys.path:
        sys.path.insert(0, release_dir)
    import update  # noqa: E402

    feed_url = os.environ.get('RETUBED_UPDATE_FEED') or update.FEED.format(repo=UPSTREAM_BASE_REPO)
    print(f'Querying official release feed: {feed_url}', flush=True)
    offer = update.find_offer(feed_url)
    if not offer:
        raise SystemExit(
            'No official RETUBED release carrying RETUBED-update.json was found. '
            'Pass --release-dir <zip-or-folder> instead.'
        )
    size_mb = int(offer.get('size') or 0) / (1024 * 1024)
    print(
        f"Resolved release v{offer.get('version')} (game build {offer.get('game_build')}, "
        f"{offer.get('zip')}, {size_mb:.1f} MB)",
        flush=True,
    )
    os.makedirs(cache_dir, exist_ok=True)
    last_pct = [-1]

    def on_progress(done, total):
        if total:
            pct = int(done * 100 / total)
            if pct >= last_pct[0] + 10 or pct == 100:
                last_pct[0] = pct
                print(f'  downloading: {pct}% ({done / (1024 * 1024):.1f}/{total / (1024 * 1024):.1f} MB)', flush=True)

    zip_path = update.download(offer, cache_dir, progress=on_progress)
    print(f'Using verified release archive: {zip_path}', flush=True)
    return zip_path, offer.get('version')


def fetch_burst_tgz(cache_dir, explicit_tgz=None):
    """Return a local path to com.unity.burst-<version>.tgz (downloading into cache_dir if needed)."""
    if explicit_tgz:
        src = os.path.abspath(explicit_tgz)
        if not os.path.isfile(src):
            raise SystemExit(f'--burst-tgz not found: {src}')
        print(f'Using local Burst package archive: {src}', flush=True)
        return src

    pins_path = os.path.join(RECOMP, 'pins.json')
    with open(pins_path, encoding='utf-8') as f:
        pins = json.load(f)
    # pins.json nests entries under "tools"
    pkgs = pins.get('tools') or pins.get('packages') or pins
    entry = pkgs.get('com.unity.burst')
    if not entry or not entry.get('url'):
        raise SystemExit('com.unity.burst entry missing from recomp/pins.json')
    version = entry.get('version', '1.8.27')
    url = entry['url']

    os.makedirs(cache_dir, exist_ok=True)
    cached = os.path.join(cache_dir, f'com.unity.burst-{version}.tgz')
    if os.path.isfile(cached) and os.path.getsize(cached) > 0:
        print(f'Using cached Burst package archive: {cached}', flush=True)
        return cached

    part = cached + '.part'
    print(f'Downloading com.unity.burst {version} from {url}...', flush=True)
    with urllib.request.urlopen(url) as resp, open(part, 'wb') as out:
        total = int(resp.headers.get('Content-Length') or 0)
        done = 0
        last_pct = -1
        while True:
            chunk = resp.read(1 << 20)
            if not chunk:
                break
            out.write(chunk)
            done += len(chunk)
            if total:
                pct = int(done * 100 / total)
                if pct >= last_pct + 20 or pct == 100:
                    last_pct = pct
                    print(f'  downloading burst: {pct}% ({done / (1024 * 1024):.1f}/{total / (1024 * 1024):.1f} MB)', flush=True)
    os.replace(part, cached)
    print(f'Cached Burst package archive: {cached}', flush=True)
    return cached


_BURST_HASHED_FILE_RE = re.compile(r'^[0-9A-Fa-f]{16,}(?:\..*)?$')
_BURST_SKIP_TOKENS = ('hostmac', 'hostlin', 'arm64', 'linux', 'osx', 'macos', 'dsymutil', 'llvm-lipo', 'vswhere', 'burstrtl_w32', 'burstrtl_wa64')
_BURST_SKIP_EXTS = ('.so', '.dylib', '.a', '.o', '.pdb')


def _keep_burst_relpath(rel_posix):
    if rel_posix in ('package.json', 'LICENSE.md'):
        return True
    if rel_posix.startswith('Unity.Burst.CodeGen/'):
        return rel_posix.endswith(('.cs', '.dll', '.asmdef'))
    if rel_posix.startswith('.Runtime/'):
        low = rel_posix.lower()
        if any(tok in low for tok in _BURST_SKIP_TOKENS):
            return False
        if low.endswith(_BURST_SKIP_EXTS):
            return False
        base = rel_posix.rsplit('/', 1)[-1]
        base_low = base.lower()
        if base_low.startswith('burst-llvm-') and base_low.endswith('.dll') and base_low != 'burst-llvm-19.dll':
            return False
        if _BURST_HASHED_FILE_RE.match(base):
            return False
        return True
    return False


def stage_burst_package(app_dir, tgz_path):
    """Extract only the slim Windows-x64 + LLVM-19 subset of com.unity.burst into app/tools/unity-packages/."""
    dest = os.path.join(app_dir, 'tools', 'unity-packages', 'com.unity.burst')
    if os.path.isdir(dest):
        shutil.rmtree(dest)
    os.makedirs(dest, exist_ok=True)
    dest_real = os.path.realpath(dest)
    count = 0
    total_bytes = 0
    with tarfile.open(tgz_path, 'r:gz') as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue
            name = member.name.replace('\\', '/')
            if name.startswith('./'):
                name = name[2:]
            if name.startswith('package/'):
                rel = name[len('package/'):]
            else:
                continue
            if not _keep_burst_relpath(rel):
                continue
            target = os.path.realpath(os.path.join(dest, *rel.split('/')))
            if not target.startswith(dest_real + os.sep):
                continue
            os.makedirs(os.path.dirname(target), exist_ok=True)
            src_f = tf.extractfile(member)
            if src_f is None:
                continue
            with src_f, open(target, 'wb') as out_f:
                shutil.copyfileobj(src_f, out_f)
            count += 1
            total_bytes += member.size

    required = [
        os.path.join(dest, '.Runtime', 'bcl.exe'),
        os.path.join(dest, '.Runtime', 'burst-llvm-19.dll'),
        os.path.join(dest, 'Unity.Burst.CodeGen', 'BurstILPostProcessor.cs'),
    ]
    missing = [p for p in required if not os.path.isfile(p)]
    if missing:
        raise SystemExit('Staged slim com.unity.burst is incomplete; missing: ' + ', '.join(missing))
    mb = total_bytes / (1024 * 1024)
    print(f'Staged slim com.unity.burst (Windows x64 LLVM-19): {count} files, {mb:.2f} MB', flush=True)
    return count, total_bytes


def verify_staged_release(app_dir):
    required_files = [
        os.path.join(app_dir, 'RELEASE_FILES.tsv'),
        os.path.join(app_dir, 'release.json'),
        os.path.join(app_dir, 'python', 'python.exe'),
        os.path.join(app_dir, 'dotnet', 'dotnet.exe'),
        os.path.join(app_dir, 'retubed-recomp.exe'),
    ]
    required_dirs = [
        os.path.join(app_dir, 'player'),
        os.path.join(app_dir, 'tools'),
        os.path.join(app_dir, 'vendor'),
        os.path.join(app_dir, 'converter'),
    ]
    missing = [p for p in required_files if not os.path.isfile(p)]
    missing += [p for p in required_dirs if not os.path.isdir(p)]
    if missing:
        raise SystemExit('Staged all-in-one release is incomplete; missing: ' + ', '.join(missing))

    release_dir = os.path.join(RECOMP, 'release')
    if release_dir not in sys.path:
        sys.path.insert(0, release_dir)
    import types  # noqa: E402
    import rl_build  # noqa: E402

    args = types.SimpleNamespace(install=app_dir, datadir=os.path.dirname(app_dir), verify_release=True)
    with open(os.devnull, 'w', encoding='utf-8') as sink:
        proto = rl_build.Protocol(out=sink)
        try:
            rl_build.Build(args, proto).check_release()
        finally:
            proto.close()
    print('Verified staged all-in-one release via rl_build.check_release(verify_release=True): PASS', flush=True)


def stage_files(stage, version, release_src, burst_tgz=None):
    if os.path.exists(stage):
        shutil.rmtree(stage)
    os.makedirs(stage, exist_ok=True)

    rel_bin = os.path.join(RECOMP_RS, 'target', 'release')
    gui_exe = os.path.join(rel_bin, 'retubed-gui.exe')
    recomp_exe = os.path.join(rel_bin, 'retubed-recomp.exe')
    for p in (gui_exe, recomp_exe):
        if not os.path.isfile(p):
            raise SystemExit(f'Missing built binary: {p} (run without --skip-cargo)')

    if release_src:
        shutil.copytree(release_src, stage, dirs_exist_ok=True)
        app_dir = os.path.join(stage, 'app')
        os.makedirs(app_dir, exist_ok=True)
        stage_converter(app_dir)
        if burst_tgz:
            stage_burst_package(app_dir, burst_tgz)
        shutil.copy2(gui_exe, os.path.join(stage, 'RETUBED.exe'))
        shutil.copy2(recomp_exe, os.path.join(app_dir, 'retubed-recomp.exe'))
        rel_json_path = os.path.join(app_dir, 'release.json')
        if os.path.isfile(rel_json_path):
            with open(rel_json_path, encoding='utf-8') as f:
                rel = json.load(f)
            rel['version'] = version
            with open(rel_json_path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(rel, f, indent=2)
                f.write('\n')
        print('Refreshing release manifest in staged all-in-one bundle...', flush=True)
        subprocess.run([recomp_exe, 'refresh-release', '--install', app_dir], check=True)
        verify_staged_release(app_dir)
        print(f'Staged all-in-one release bundle from {release_src}', flush=True)
        return False

    app_dir = os.path.join(stage, 'app')
    os.makedirs(app_dir, exist_ok=True)
    shutil.copy2(gui_exe, os.path.join(stage, 'RETUBED.exe'))
    shutil.copy2(recomp_exe, os.path.join(app_dir, 'retubed-recomp.exe'))
    for fn in ('LICENSE', 'NOTICE.md'):
        src = os.path.join(RECOMP, 'docs', fn)
        if not os.path.isfile(src):
            src = os.path.join(ROOT, fn)
        if os.path.isfile(src):
            shutil.copy2(src, os.path.join(app_dir, fn))
    stage_converter(app_dir)
    if burst_tgz:
        stage_burst_package(app_dir, burst_tgz)
    write_standalone_readme(stage, version)

    game_build = 'v200599'
    sup_path = os.path.join(RECOMP, 'supported.json')
    if os.path.isfile(sup_path):
        with open(sup_path, encoding='utf-8') as f:
            game_build = json.load(f).get('game', {}).get('build', game_build)
    rel_meta = {
        'name': 'RETUBED',
        'version': version,
        'game_build': game_build,
        'native_rust': True,
        'standalone_overlay': True,
        'layout': {
            'converter': 'converter',
            'recomp': 'retubed-recomp.exe',
        },
    }
    with open(os.path.join(app_dir, 'release.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(rel_meta, f, indent=2)
        f.write('\n')
    return True


def main(argv=None):
    ap = argparse.ArgumentParser(description='Build RETUBED Windows Setup installer with Inno Setup 6')
    ap.add_argument('--version', default=None)
    ap.add_argument('--out', default=os.path.join(RECOMP_RS, 'target', 'installer'))
    ap.add_argument('--fetch-release', action='store_true',
                    help='fetch and verify the official RETUBED release zip from GitHub into --cache-dir')
    ap.add_argument('--cache-dir', default=os.path.join(RECOMP_RS, 'target', 'installer', 'cache'),
                    help='cache directory for --fetch-release downloads')
    ap.add_argument('--release-dir', help='optional unpacked build_release.py directory or release .zip to bundle all-in-one')
    ap.add_argument('--no-burst', action='store_true',
                    help='omit bundling slim Windows-x64 com.unity.burst (Burst AOT compiler)')
    ap.add_argument('--burst-tgz', help='optional local path to com.unity.burst-1.8.27.tgz')
    ap.add_argument('--skip-cargo', action='store_true')
    ap.add_argument('--keep-stage', action='store_true')
    ap.add_argument('--iscc', help='explicit path to ISCC.exe')
    args = ap.parse_args(argv)

    iscc = find_iscc(args.iscc)
    if not args.skip_cargo:
        build_rust_binaries()

    out_dir = os.path.abspath(args.out)
    os.makedirs(out_dir, exist_ok=True)
    stage_dir = os.path.join(out_dir, 'stage')
    extract_dir = os.path.join(out_dir, '_release_extract')
    extracted = False
    version = args.version or '0.2.20'
    try:
        release_src = None
        release_arg = args.release_dir
        if not release_arg and args.fetch_release:
            release_arg, fetched_ver = fetch_official_release(os.path.abspath(args.cache_dir))
            if args.version is None and fetched_ver:
                version = fetched_ver
        if release_arg:
            release_src, extracted = resolve_release_source(release_arg, extract_dir)
        burst_tgz = None
        if not args.no_burst:
            burst_tgz = fetch_burst_tgz(os.path.abspath(args.cache_dir), args.burst_tgz)
        is_overlay = stage_files(stage_dir, version, release_src, burst_tgz=burst_tgz)

        cmd = [
            iscc,
            f'/DMyAppVersion={version}',
            f'/DStageDir={stage_dir}',
            f'/DOutDir={out_dir}',
            f'/DIconFile={ICON_FILE}',
            f'/DStandaloneOverlay={"1" if is_overlay else "0"}',
            ISS_FILE,
        ]
        print('Running:', ' '.join(cmd), flush=True)
        subprocess.run(cmd, check=True)
    finally:
        if not args.keep_stage and os.path.isdir(stage_dir):
            shutil.rmtree(stage_dir, ignore_errors=True)
        if extracted and os.path.isdir(extract_dir):
            shutil.rmtree(extract_dir, ignore_errors=True)

    setup_exe = os.path.join(out_dir, f'RETUBED-Setup-v{version}-Windows-x64.exe')
    if not os.path.isfile(setup_exe):
        raise SystemExit(f'Expected installer not produced: {setup_exe}')
    size_mb = os.path.getsize(setup_exe) / (1024 * 1024)
    digest = sha256_file(setup_exe)
    print(f'Built: {setup_exe} ({size_mb:.2f} MB, SHA-256 {digest})', flush=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())
