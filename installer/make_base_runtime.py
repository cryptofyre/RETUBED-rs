"""Package a pinned RETUBED base-runtime archive from an existing release zip or folder.

Copies only the non-git third-party/runtime subtrees under app/ and writes a clean
template app/release.json so installer/build_setup.py can build all-in-one releases
without querying any upstream release feed.

usage:
  python installer/make_base_runtime.py --source <zip-or-dir>
         [--tag base-runtime-v1] [--out target/installer]
         [--repo cryptofyre/RETUBED-rs]
"""
import argparse
import hashlib
import json
import os
import shutil
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..'))

BASE_SUBDIRS = (
    'dotnet',
    'platform-tools',
    'player',
    'python',
    'THIRD_PARTY',
    'tools',
    'vendor',
    'xr_layer',
)

BURST_REQUIRED = (
    os.path.join('tools', 'unity-packages', 'com.unity.burst', '.Runtime', 'bcl.exe'),
    os.path.join('tools', 'unity-packages', 'com.unity.burst', '.Runtime', 'burst-llvm-19.dll'),
    os.path.join('tools', 'unity-packages', 'com.unity.burst', 'Unity.Burst.CodeGen', 'BurstILPostProcessor.cs'),
)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(8 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def resolve_source(source_arg, extract_dir):
    src = os.path.abspath(source_arg)
    if os.path.isdir(src):
        if os.path.isdir(os.path.join(src, 'app')):
            return src, False
        raise SystemExit(f'--source directory does not contain an app/ folder: {src}')
    if os.path.isfile(src) and zipfile.is_zipfile(src):
        if os.path.exists(extract_dir):
            shutil.rmtree(extract_dir)
        os.makedirs(extract_dir, exist_ok=True)
        print(f'Extracting {src}...', flush=True)
        with zipfile.ZipFile(src, 'r') as zf:
            zf.extractall(extract_dir)
        if os.path.isdir(os.path.join(extract_dir, 'app')):
            return extract_dir, True
        entries = [os.path.join(extract_dir, e) for e in os.listdir(extract_dir)]
        dirs = [p for p in entries if os.path.isdir(p)]
        if len(dirs) == 1 and os.path.isdir(os.path.join(dirs[0], 'app')):
            return dirs[0], True
        raise SystemExit(f'Extracted zip {src} does not contain an app/ folder')
    raise SystemExit(f'--source not found or not a directory/zip: {src}')


def build_template_release_json(src_app, tag, has_burst):
    src_json = os.path.join(src_app, 'release.json')
    if not os.path.isfile(src_json):
        raise SystemExit(f'Missing source release.json: {src_json}')
    with open(src_json, encoding='utf-8') as f:
        src_rel = json.load(f)

    out_rel = {}
    for key in ('name', 'vendor', 'layout', 'tools'):
        if key in src_rel:
            out_rel[key] = src_rel[key]
    out_rel.setdefault('name', 'RETUBED')
    out_rel['version'] = tag
    out_rel['game_build'] = ''
    out_rel['built'] = ''
    out_rel['build_id'] = ''
    out_rel['files'] = 'RELEASE_FILES.tsv'
    out_rel['launcher'] = {
        'program': '../RETUBED.exe',
        'sha256': '',
    }
    if has_burst:
        out_rel['burst_bundled'] = True
    return out_rel


def write_zip(stage_dir, zip_path):
    stage_abs = os.path.abspath(stage_dir)
    if os.path.isfile(zip_path):
        os.remove(zip_path)
    file_count = 0
    with zipfile.ZipFile(zip_path, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for dp, dns, fns in os.walk(stage_abs):
            dns.sort()
            fns.sort()
            rel_dir = os.path.relpath(dp, stage_abs)
            for fn in fns:
                full = os.path.join(dp, fn)
                arc = fn if rel_dir == '.' else os.path.join(rel_dir, fn).replace(os.sep, '/')
                zf.write(full, arc)
                file_count += 1
    return file_count, os.path.getsize(zip_path), sha256_file(zip_path)


def main(argv=None):
    ap = argparse.ArgumentParser(description='Create a pinned RETUBED base-runtime archive')
    ap.add_argument('--source', required=True, help='source RETUBED release zip or unpacked directory')
    ap.add_argument('--tag', default='base-runtime-v1', help='base runtime tag/version (default: base-runtime-v1)')
    ap.add_argument('--out', default=os.path.join(ROOT, 'target', 'installer'), help='output directory')
    ap.add_argument('--repo', default='cryptofyre/RETUBED-rs', help='GitHub repo hosting the release')
    args = ap.parse_args(argv)

    out_dir = os.path.abspath(args.out)
    os.makedirs(out_dir, exist_ok=True)
    extract_dir = os.path.join(out_dir, '_base_extract')
    stage_dir = os.path.join(out_dir, '_base_stage')
    extracted = False

    try:
        src_root, extracted = resolve_source(args.source, extract_dir)
        src_app = os.path.join(src_root, 'app')

        if os.path.exists(stage_dir):
            shutil.rmtree(stage_dir)
        dst_app = os.path.join(stage_dir, 'app')
        os.makedirs(dst_app, exist_ok=True)

        copied_dirs = []
        for name in BASE_SUBDIRS:
            s = os.path.join(src_app, name)
            if os.path.isdir(s):
                shutil.copytree(s, os.path.join(dst_app, name))
                copied_dirs.append(name)
                print(f'  copied app/{name}', flush=True)
            else:
                print(f'  skipped missing app/{name}', flush=True)

        has_burst = all(os.path.isfile(os.path.join(dst_app, rel)) for rel in BURST_REQUIRED)
        tpl = build_template_release_json(src_app, args.tag, has_burst)
        with open(os.path.join(dst_app, 'release.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(tpl, f, indent=2)
            f.write('\n')

        required_dirs = ('player', 'tools', 'vendor')
        required_files = (
            os.path.join('dotnet', 'dotnet.exe'),
            os.path.join('python', 'python.exe'),
            'release.json',
            *BURST_REQUIRED,
        )
        missing = [f'app/{d}' for d in required_dirs if not os.path.isdir(os.path.join(dst_app, d))]
        missing += [f'app/{p.replace(os.sep, "/")}' for p in required_files if not os.path.isfile(os.path.join(dst_app, p))]
        if missing:
            raise SystemExit('Base runtime stage is incomplete; missing: ' + ', '.join(missing))

        filename = f'RETUBED-{args.tag}-Windows-x64.zip'
        zip_path = os.path.join(out_dir, filename)
        print(f'Packing {zip_path}...', flush=True)
        file_count, size, digest = write_zip(stage_dir, zip_path)
        print(
            f'Packed {filename}: {file_count} files, {size / (1024 * 1024):.2f} MB, SHA-256 {digest}',
            flush=True,
        )

        pin = {
            'about': (
                'Pinned Windows x64 base runtime bundle used by installer/build_setup.py '
                '(player, tools including slim Burst AOT, dotnet, python, vendor, platform-tools, '
                'THIRD_PARTY, xr_layer, and template release.json). Refresh intentionally when '
                'Unity, FMOD, Rewind, Roslyn, .NET, or Python pins change.'
            ),
            'version': args.tag,
            'filename': filename,
            'url': f'https://github.com/{args.repo}/releases/download/{args.tag}/{filename}',
            'size': size,
            'sha256': digest,
        }
        print('\ninstaller/base_runtime.json:', flush=True)
        print(json.dumps(pin, indent=2), flush=True)
    finally:
        if os.path.isdir(stage_dir):
            shutil.rmtree(stage_dir, ignore_errors=True)
        if extracted and os.path.isdir(extract_dir):
            shutil.rmtree(extract_dir, ignore_errors=True)

    return 0


if __name__ == '__main__':
    sys.exit(main())
