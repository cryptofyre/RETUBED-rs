"""Build the Windows Inno Setup installer for RETUBED.

Produces: <out>/RETUBED-Setup-v<version>-Windows-x64.exe
With --build-zip (all-in-one mode): also produces
  <out>/RETUBED-v<version>-Windows-x64.zip
  <out>/RETUBED-update.json
  <out>/SHA256SUMS.txt

usage:
  python installer/build_setup.py [--version 0.2.23] [--out <dir>]
         [--fetch-base] [--cache-dir <dir>]
         [--release-dir <unpacked release dir or release .zip>] [--no-burst] [--burst-tgz <tgz>]
         [--sign] [--sign-cli <path>] [--build-zip] [--notes-file <path>]
         [--skip-cargo] [--keep-stage] [--iscc <path>]
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..'))
RUNTIME = os.path.join(ROOT, 'runtime')
ICON_FILE = os.path.join(HERE, 'retubed.ico')
VERSION_FILE = os.path.join(ROOT, 'VERSION')
TIMESTAMP_URL = 'http://timestamp.acs.microsoft.com/'
BASE_RUNTIME_PIN = os.path.join(HERE, 'base_runtime.json')
ISS_FILE = os.path.join(HERE, 'retubed.iss')
HEADSET_CMD_CONTENT = (
    '@echo off\r\n'
    'rem Double-click this file (or start RETUBED.exe --headset in the folder above).\r\n'
    'setlocal\r\n'
    'if exist "%~dp0converter\\runtime\\headset.py" (\r\n'
    '  "%~dp0python\\python.exe" -E -s "%~dp0converter\\runtime\\headset.py" %*\r\n'
    '  exit /b %errorlevel%\r\n'
    ')\r\n'
    '"%~dp0python\\python.exe" -E -s "%~dp0converter\\recomp\\headset.py" %*\r\n'
    'exit /b %errorlevel%\r\n'
)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(8 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def read_repo_version():
    if os.path.isfile(VERSION_FILE):
        with open(VERSION_FILE, encoding='utf-8') as f:
            ver = f.read().strip()
        if ver:
            return ver
    return '0.2.23'


def read_supported_game_build(default='v200609'):
    sup_path = os.path.join(RUNTIME, 'supported.json')
    if os.path.isfile(sup_path):
        with open(sup_path, encoding='utf-8') as f:
            return json.load(f).get('game', {}).get('build') or default
    return default


def read_notes_file(path):
    if not path:
        return []
    with open(path, encoding='utf-8') as f:
        lines = []
        for raw in f:
            line = raw.strip()
            if not line or line.startswith('#'):
                continue
            if line.startswith(('- ', '* ')):
                line = line[2:].strip()
            if line:
                lines.append(line)
            if len(lines) >= 8:
                break
    return lines


def sign_file(path, sign_cli=None):
    """Sign a Windows binary using Azure Artifact Signing via the dotnet `sign` CLI."""
    endpoint = os.environ.get('ARTIFACT_SIGNING_ENDPOINT', '').strip()
    account = os.environ.get('ARTIFACT_SIGNING_ACCOUNT', '').strip()
    profile = os.environ.get('ARTIFACT_SIGNING_PROFILE', '').strip()
    missing = [
        name for name, val in (
            ('ARTIFACT_SIGNING_ENDPOINT', endpoint),
            ('ARTIFACT_SIGNING_ACCOUNT', account),
            ('ARTIFACT_SIGNING_PROFILE', profile),
        ) if not val
    ]
    if missing:
        raise SystemExit(
            'Azure Artifact Signing is not configured; missing environment variable(s): '
            + ', '.join(missing)
        )

    abs_path = os.path.abspath(path)
    if not os.path.isfile(abs_path):
        raise SystemExit(f'File to sign does not exist: {abs_path}')

    cli = sign_cli or os.environ.get('SIGN_CLI_PATH') or shutil.which('sign') or 'sign'
    cmd = [
        cli,
        'code',
        'artifact-signing',
        '--artifact-signing-endpoint', endpoint,
        '--artifact-signing-account', account,
        '--artifact-signing-certificate-profile', profile,
        '--file-digest', 'SHA256',
        '--timestamp-url', TIMESTAMP_URL,
        '--timestamp-digest', 'SHA256',
        '--base-directory', os.path.dirname(abs_path),
        '--verbosity', 'Information',
        os.path.basename(abs_path),
    ]
    print(f'Signing {os.path.basename(abs_path)} with Azure Artifact Signing...', flush=True)
    subprocess.run(cmd, check=True)
    verify_signature(abs_path)


def verify_signature(path):
    """Verify a Windows binary has a Valid Authenticode signature."""
    abs_path = os.path.abspath(path)
    escaped = abs_path.replace("'", "''")
    ps = (
        f"$s = Get-AuthenticodeSignature -LiteralPath '{escaped}'; "
        "if ($s.Status -ne 'Valid') { "
        "Write-Error \"Signature status for $env:TARGET is $($s.Status): $($s.StatusMessage)\"; "
        "exit 1 }; "
        "$c = $s.SignerCertificate; "
        "Write-Output \"Valid signature: $($c.Subject) (Thumbprint $($c.Thumbprint))\""
    )
    env = dict(os.environ, TARGET=os.path.basename(abs_path))
    shell = shutil.which('pwsh') or 'powershell'
    res = subprocess.run(
        [shell, '-NoProfile', '-NonInteractive', '-Command', ps],
        capture_output=True,
        text=True,
        env=env,
    )
    if res.returncode != 0:
        raise SystemExit(
            f'Authenticode verification failed for {abs_path}:\n'
            + (res.stderr or res.stdout).strip()
        )
    print(f'  {os.path.basename(abs_path)}: {res.stdout.strip()}', flush=True)


def write_release_zip(stage_dir, zip_path):
    """Create a portable release zip with POSIX forward-slash entry paths."""
    stage_abs = os.path.abspath(stage_dir)
    if os.path.isfile(zip_path):
        os.remove(zip_path)
    file_count = 0
    with zipfile.ZipFile(zip_path, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=1) as zf:
        for dp, dns, fns in os.walk(stage_abs):
            dns.sort()
            fns.sort()
            rel_dir = os.path.relpath(dp, stage_abs)
            for fn in fns:
                full = os.path.join(dp, fn)
                arc = fn if rel_dir == '.' else os.path.join(rel_dir, fn).replace(os.sep, '/')
                zf.write(full, arc)
                file_count += 1
    size = os.path.getsize(zip_path)
    digest = sha256_file(zip_path)
    print(f'Built release zip: {zip_path} ({file_count} files, {size / (1024 * 1024):.2f} MB, SHA-256 {digest})', flush=True)
    return size, digest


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
        '--manifest-path', os.path.join(ROOT, 'Cargo.toml'),
        '-p', 'retubed-cli',
        '-p', 'retubed-gui',
    ]
    print('Running:', ' '.join(cmd), flush=True)
    subprocess.run(cmd, check=True)


def write_standalone_readme(top, version):
    example_dir = 'C:' + '\\RETUBED'
    lines = [
        f'RETUBED {version} (Rust overlay)',
        '',
        'Included files:',
        '- RETUBED.exe                 Rust desktop launcher and setup window',
        '- app/retubed-recomp.exe      Rust recompiler and patch runner (320 patches)',
        '- app/converter/              Conversion scripts, patches, and Unity test kit',
        '',
        'Installing or upgrading:',
        f'- To upgrade an existing release, install into your existing folder (for example {example_dir}).',
        '  The installer keeps release.json and refreshes RELEASE_FILES.tsv.',
        '- To build an all-in-one installer using the pinned base runtime:',
        '  python installer/build_setup.py --fetch-base',
        '',
        'Project page: https://github.com/cryptofyre/RETUBED-rs',
        'License and third-party notices: app\\LICENSE and app\\NOTICE.md.',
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
    copied = 0
    for fn in ('LICENSE', 'NOTICE.md', 'README.md'):
        src = os.path.join(ROOT, fn)
        if os.path.isfile(src):
            os.makedirs(dest, exist_ok=True)
            shutil.copy2(src, os.path.join(dest, fn))
            copied += 1
    for rel_dir in ('runtime', 'port', 'LICENSES'):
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
    print(f'Staged converter: {copied} files (runtime + port + docs)', flush=True)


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


def fetch_base_runtime(cache_dir):
    if not os.path.isfile(BASE_RUNTIME_PIN):
        raise SystemExit(
            f'Base runtime pin file not found: {BASE_RUNTIME_PIN}. '
            'Pass --release-dir <zip-or-folder> instead.'
        )
    with open(BASE_RUNTIME_PIN, encoding='utf-8') as f:
        pin = json.load(f)

    url = os.environ.get('RETUBED_BASE_RUNTIME_URL', '').strip() or str(pin.get('url') or '').strip()
    want_sha = (
        os.environ.get('RETUBED_BASE_RUNTIME_SHA256', '').strip()
        or str(pin.get('sha256') or '').strip()
    ).lower()
    raw_size = os.environ.get('RETUBED_BASE_RUNTIME_SIZE', '').strip()
    want_size = int(raw_size) if raw_size else int(pin.get('size') or 0)
    filename = os.path.basename(str(pin.get('filename') or '').strip() or url.rsplit('/', 1)[-1])

    if not url or not want_sha:
        raise SystemExit(
            f'{BASE_RUNTIME_PIN} must specify both "url" and "sha256" '
            '(or set RETUBED_BASE_RUNTIME_URL and RETUBED_BASE_RUNTIME_SHA256).'
        )

    os.makedirs(cache_dir, exist_ok=True)
    dst = os.path.join(cache_dir, filename)
    if os.path.isfile(dst):
        size_ok = not want_size or os.path.getsize(dst) == want_size
        if size_ok and sha256_file(dst) == want_sha:
            print(f'Using cached base runtime: {dst}', flush=True)
            return dst, pin.get('version')
        print(f'Cached base runtime failed verification; re-downloading: {dst}', flush=True)
        os.remove(dst)

    size_label = f', {want_size / (1024 * 1024):.1f} MB' if want_size else ''
    print(f'Downloading base runtime {pin.get("version") or filename} from {url}{size_label}...', flush=True)
    part = dst + '.part'
    req = urllib.request.Request(url, headers={'User-Agent': 'RETUBED-builder'})
    with urllib.request.urlopen(req, timeout=120) as resp, open(part, 'wb') as out:
        total = want_size or int(resp.headers.get('Content-Length') or 0)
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
                if pct >= last_pct + 10 or pct == 100:
                    last_pct = pct
                    print(f'  downloading: {pct}% ({done / (1024 * 1024):.1f}/{total / (1024 * 1024):.1f} MB)', flush=True)

    got_size = os.path.getsize(part)
    if want_size and got_size != want_size:
        os.remove(part)
        raise SystemExit(
            f'Downloaded base runtime size mismatch: expected {want_size} bytes, got {got_size} bytes'
        )
    got_sha = sha256_file(part)
    if got_sha != want_sha:
        os.remove(part)
        raise SystemExit(
            f'Downloaded base runtime SHA-256 mismatch: expected {want_sha}, got {got_sha}'
        )
    os.replace(part, dst)
    print(f'Using verified base runtime archive: {dst}', flush=True)
    return dst, pin.get('version')


def has_staged_burst(app_dir):
    required = [
        os.path.join(app_dir, 'tools', 'unity-packages', 'com.unity.burst', '.Runtime', 'bcl.exe'),
        os.path.join(app_dir, 'tools', 'unity-packages', 'com.unity.burst', '.Runtime', 'burst-llvm-19.dll'),
        os.path.join(app_dir, 'tools', 'unity-packages', 'com.unity.burst', 'Unity.Burst.CodeGen', 'BurstILPostProcessor.cs'),
    ]
    return all(os.path.isfile(p) for p in required)


def fetch_burst_tgz(cache_dir, explicit_tgz=None):
    """Return a local path to com.unity.burst-<version>.tgz (downloading into cache_dir if needed)."""
    if explicit_tgz:
        src = os.path.abspath(explicit_tgz)
        if not os.path.isfile(src):
            raise SystemExit(f'--burst-tgz not found: {src}')
        print(f'Using local Burst package archive: {src}', flush=True)
        return src

    pins_path = os.path.join(RUNTIME, 'pins.json')
    with open(pins_path, encoding='utf-8') as f:
        pins = json.load(f)
    # pins.json nests entries under "tools"
    pkgs = pins.get('tools') or pins.get('packages') or pins
    entry = pkgs.get('com.unity.burst')
    if not entry or not entry.get('url'):
        raise SystemExit('com.unity.burst entry missing from runtime/pins.json')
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

    release_dir = os.path.join(RUNTIME, 'release')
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


def stage_files(stage, version, release_src, burst_tgz=None, sign=False, sign_cli=None, strip_burst=False):
    if os.path.exists(stage):
        shutil.rmtree(stage)
    os.makedirs(stage, exist_ok=True)

    rel_bin = os.path.join(ROOT, 'target', 'release')
    gui_exe = os.path.join(rel_bin, 'retubed-gui.exe')
    recomp_exe = os.path.join(rel_bin, 'retubed-recomp.exe')
    for p in (gui_exe, recomp_exe):
        if not os.path.isfile(p):
            raise SystemExit(f'Missing built binary: {p} (run without --skip-cargo)')

    built_ts = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())

    if release_src:
        shutil.copytree(release_src, stage, dirs_exist_ok=True)
        app_dir = os.path.join(stage, 'app')
        os.makedirs(app_dir, exist_ok=True)
        stage_converter(app_dir)
        if burst_tgz:
            stage_burst_package(app_dir, burst_tgz)
        elif strip_burst:
            burst_dir = os.path.join(app_dir, 'tools', 'unity-packages', 'com.unity.burst')
            if os.path.isdir(burst_dir):
                shutil.rmtree(burst_dir)
                print('Removed com.unity.burst (--no-burst)', flush=True)
        staged_gui = os.path.join(stage, 'RETUBED.exe')
        staged_recomp = os.path.join(app_dir, 'retubed-recomp.exe')
        shutil.copy2(gui_exe, staged_gui)
        shutil.copy2(recomp_exe, staged_recomp)
        if sign:
            sign_file(staged_gui, sign_cli=sign_cli)
            sign_file(staged_recomp, sign_cli=sign_cli)
        with open(os.path.join(app_dir, 'RETUBED-headset.cmd'), 'w', encoding='utf-8', newline='') as f:
            f.write(HEADSET_CMD_CONTENT)
        for fn in ('LICENSE', 'NOTICE.md'):
            src = os.path.join(ROOT, fn)
            if os.path.isfile(src):
                shutil.copy2(src, os.path.join(app_dir, fn))
        rc_src = os.path.join(RUNTIME, 'release', 'recomplauncher.json')
        if os.path.isfile(rc_src):
            shutil.copy2(rc_src, os.path.join(app_dir, 'recomplauncher.json'))
        game_build = read_supported_game_build()
        rel_json_path = os.path.join(app_dir, 'release.json')
        if os.path.isfile(rel_json_path):
            with open(rel_json_path, encoding='utf-8') as f:
                rel = json.load(f)
            rel['version'] = version
            rel['built'] = built_ts
            rel['game_build'] = game_build
            with open(rel_json_path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(rel, f, indent=2)
                f.write('\n')
        print('Refreshing release manifest in staged all-in-one bundle...', flush=True)
        subprocess.run([staged_recomp, 'refresh-release', '--install', app_dir], check=True)
        verify_staged_release(app_dir)
        print(f'Staged all-in-one release bundle from {release_src}', flush=True)
        return False

    app_dir = os.path.join(stage, 'app')
    os.makedirs(app_dir, exist_ok=True)
    staged_gui = os.path.join(stage, 'RETUBED.exe')
    staged_recomp = os.path.join(app_dir, 'retubed-recomp.exe')
    shutil.copy2(gui_exe, staged_gui)
    shutil.copy2(recomp_exe, staged_recomp)
    if sign:
        sign_file(staged_gui, sign_cli=sign_cli)
        sign_file(staged_recomp, sign_cli=sign_cli)
    for fn in ('LICENSE', 'NOTICE.md'):
        src = os.path.join(ROOT, fn)
        if os.path.isfile(src):
            shutil.copy2(src, os.path.join(app_dir, fn))
    stage_converter(app_dir)
    if burst_tgz:
        stage_burst_package(app_dir, burst_tgz)
    write_standalone_readme(stage, version)

    game_build = read_supported_game_build()
    rel_meta = {
        'name': 'RETUBED',
        'version': version,
        'built': built_ts,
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
    ap.add_argument('--version', default=None, help='release version (defaults to repo VERSION file)')
    ap.add_argument('--out', default=os.path.join(ROOT, 'target', 'installer'))
    ap.add_argument('--fetch-base', action='store_true', dest='fetch_base',
                    help='fetch and verify the pinned RETUBED base runtime zip defined in installer/base_runtime.json into --cache-dir')
    ap.add_argument('--fetch-release', action='store_true', dest='fetch_base',
                    help='deprecated alias for --fetch-base')
    ap.add_argument('--cache-dir', default=os.path.join(ROOT, 'target', 'installer', 'cache'),
                    help='cache directory for --fetch-base downloads')
    ap.add_argument('--release-dir', help='optional unpacked build_release.py directory or release .zip to bundle all-in-one')
    ap.add_argument('--no-burst', action='store_true',
                    help='omit bundling slim Windows-x64 com.unity.burst (Burst AOT compiler)')
    ap.add_argument('--burst-tgz', help='optional local path to com.unity.burst-1.8.27.tgz')
    ap.add_argument('--sign', action='store_true',
                    help='sign RETUBED.exe, retubed-recomp.exe, and Setup exe using Azure Artifact Signing')
    ap.add_argument('--sign-cli', default=None,
                    help='explicit path to dotnet sign.exe (defaults to SIGN_CLI_PATH or sign on PATH)')
    ap.add_argument('--build-zip', action='store_true',
                    help='also write portable release zip, RETUBED-update.json, and SHA256SUMS.txt (all-in-one mode)')
    ap.add_argument('--notes-file', default=None,
                    help='optional release notes file to embed in RETUBED-update.json')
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
    version = args.version or read_repo_version()
    zip_info = None
    rel_meta = {}
    try:
        release_src = None
        release_arg = args.release_dir
        if not release_arg and args.fetch_base:
            release_arg, fetched_ver = fetch_base_runtime(os.path.abspath(args.cache_dir))
            if args.version is None and fetched_ver and not os.path.isfile(VERSION_FILE):
                version = fetched_ver
        if release_arg:
            release_src, extracted = resolve_release_source(release_arg, extract_dir)
        burst_tgz = None
        if not args.no_burst:
            if args.burst_tgz or not (release_src and has_staged_burst(os.path.join(release_src, 'app'))):
                burst_tgz = fetch_burst_tgz(os.path.abspath(args.cache_dir), args.burst_tgz)
            else:
                print('Using pre-bundled slim com.unity.burst from base runtime', flush=True)
        is_overlay = stage_files(
            stage_dir,
            version,
            release_src,
            burst_tgz=burst_tgz,
            sign=args.sign,
            sign_cli=args.sign_cli,
            strip_burst=args.no_burst,
        )

        rel_json_path = os.path.join(stage_dir, 'app', 'release.json')
        if os.path.isfile(rel_json_path):
            with open(rel_json_path, encoding='utf-8') as f:
                rel_meta = json.load(f)

        cmd = [
            iscc,
            f'/DMyAppVersion={version}',
            f'/DStageDir={stage_dir}',
            f'/DOutDir={out_dir}',
            f'/DIconFile={ICON_FILE}',
            f'/DStandaloneOverlay={"1" if is_overlay else "0"}',
            ISS_FILE,
        ]
        if args.build_zip:
            if is_overlay:
                raise SystemExit('--build-zip requires an all-in-one release (--fetch-base or --release-dir)')
            zip_name = f'RETUBED-v{version}-Windows-x64.zip'
            zip_path = os.path.join(out_dir, zip_name)
            with ThreadPoolExecutor(max_workers=1) as pool:
                zip_future = pool.submit(write_release_zip, stage_dir, zip_path)
                print('Running:', ' '.join(cmd), flush=True)
                subprocess.run(cmd, check=True)
                zip_size, zip_sha = zip_future.result()
            zip_info = (zip_name, zip_path, zip_size, zip_sha)
        else:
            print('Running:', ' '.join(cmd), flush=True)
            subprocess.run(cmd, check=True)
    finally:
        if not args.keep_stage and os.path.isdir(stage_dir):
            shutil.rmtree(stage_dir, ignore_errors=True)
        if extracted and os.path.isdir(extract_dir):
            shutil.rmtree(extract_dir, ignore_errors=True)

    setup_name = f'RETUBED-Setup-v{version}-Windows-x64.exe'
    setup_exe = os.path.join(out_dir, setup_name)
    if not os.path.isfile(setup_exe):
        raise SystemExit(f'Expected installer not produced: {setup_exe}')
    if args.sign:
        sign_file(setup_exe, sign_cli=args.sign_cli)
    size_mb = os.path.getsize(setup_exe) / (1024 * 1024)
    digest = sha256_file(setup_exe)
    print(f'Built: {setup_exe} ({size_mb:.2f} MB, SHA-256 {digest})', flush=True)

    if zip_info:
        zip_name, _, zip_size, zip_sha = zip_info
        notes = read_notes_file(args.notes_file)
        update_doc = {
            'version': version,
            'build_id': rel_meta.get('build_id', ''),
            'game_build': rel_meta.get('game_build', read_supported_game_build()),
            'zip': zip_name,
            'size': zip_size,
            'sha256': zip_sha,
            'built': rel_meta.get('built', time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())),
            'notes': notes,
            'installer': setup_name,
            'installer_sha256': digest,
        }
        update_path = os.path.join(out_dir, 'RETUBED-update.json')
        with open(update_path, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(update_doc, f, indent=2)
            f.write('\n')
        sums_path = os.path.join(out_dir, 'SHA256SUMS.txt')
        with open(sums_path, 'w', encoding='utf-8', newline='\n') as f:
            f.write(f'{digest}  {setup_name}\n')
            f.write(f'{zip_sha}  {zip_name}\n')
        print(f'Wrote: {update_path}', flush=True)
        print(f'Wrote: {sums_path}', flush=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())
