"""Make the vendor folder for assemble.py --vendor from the player's OWN downloads of the vendor packages (we ship none).

    python build_vendor.py --out <vendor dir> --player <empty player *_Data/Managed> --roslyn <folder with csc.dll>
                           --fmod <fmodstudio20312.unitypackage>
                           [--atmoky <atmokyTrueSpatial_FMOD_v2.2.1.zip | ..._Runtimes.zip>]
                           [--haptics <com.meta.xr.sdk.haptics-83.0.4.tgz> | --fetch-haptics]

What the game needs and where each piece comes from:
  FMOD for Unity 2.03.12 (required: the game's audio code is FMOD's; without fmodstudio.dll every RuntimeManager call
      throws SystemNotInitializedException) - https://www.fmod.com/download, free account, "FMOD for Unity" 2.03.12,
      file fmodstudio20312.unitypackage. From it: platforms/win/lib/x86_64/fmodstudio.dll and resonanceaudio.dll, and the
      C# of FMODUnity / FMODUnityResonance / FMODUnityHaptics, compiled here (Roslyn, the player's Managed folder as
      references, the same defines as Unity's player compile) after port/vendor_patches/patch_fmod_for_unity.py adds the
      game's RuntimeManager.LoadBank overload.
  atmoky trueSpatial for FMOD 2.2.1 (optional: 14 banks use its spatializer DSP; without it they fail to load) -
      https://developer.atmoky.com/true-spatial-fmod/downloads (form, personal download link); the zip
      atmokyTrueSpatial_FMOD_v2.2.1.zip (or its _Runtimes.zip): windows/x86_64/atmokyTrueSpatial.dll.
  Meta XR Haptics SDK 83.0.4 (optional: controller haptics clips) - Meta's public Unity package registry, no account:
      https://npm.developer.oculus.com/com.meta.xr.sdk.haptics/-/com.meta.xr.sdk.haptics-83.0.4.tgz (Oculus SDK License
      Agreement); Plugins/libs/Windows/x86-64/haptics_sdk.dll. --fetch-haptics downloads exactly that file.
Every input and output is checked against the SHA-256 of the files the developer build used (below); a different
version stops with a message. Writes <out>/vendor.json (what is there, hashes).
"""
import os, io, re, sys, json, glob, shutil, tarfile, zipfile, hashlib, argparse, subprocess, tempfile, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
sys.path.insert(0, HERE); sys.path.insert(0, os.path.join(HERE, '..'))
from pe_meta import Assembly, NotManaged
from recomplib import compile as C, dotnet

FMOD_PACKAGE = '1c6168cb43fcea271d91a0ddc2ae1413b0747be8f0f8d91cc2b38037ea978506'   # fmodstudio20312.unitypackage
HAPTICS_URL = 'https://npm.developer.oculus.com/com.meta.xr.sdk.haptics/-/com.meta.xr.sdk.haptics-83.0.4.tgz'
HAPTICS_PACKAGE = '5d1f458a6634073fd0584f0d758d5c4e39659a25c5728dc1b12886b686b0e72b'
NATIVE = {   # file -> SHA-256 of the copy in the developer build (the versions the port is tested with)
    'fmodstudio.dll': '635b1f4836e8709a939245881020b31ef9aa91f93321bc0ef7917d63ee09eddb',
    'resonanceaudio.dll': 'e1667e5336ae067ab1d9aa04e7bcca9789ff5573ed4c7f6fa9305404d0485f99',
    'atmokyTrueSpatial.dll': 'cf1881215e7cf4b23902b7d667803bbc4c2df072aaad65b46449ddaf135696a7',
    'haptics_sdk.dll': 'a60b8e54381501123b3d47c8c1b730e14ad43220709656af9610486493951791',
}
FMOD_ROOT = 'Assets/Plugins/FMOD/'
# assembly -> (source globs under Assets/Plugins/FMOD, extra defines (asmdef versionDefines that hold in the player),
#              unsafe, references among these assemblies)
FMOD_ASSEMBLIES = [
    ('FMODUnity', ['src/*.cs', 'platforms/*/src/*.cs'],
     ['UNITY_TIMELINE_EXIST', 'UNITY_PHYSICS_EXIST', 'UNITY_PHYSICS2D_EXIST', 'UNITY_UI_EXIST'], True, []),
    ('FMODUnityResonance', ['addons/ResonanceAudio/Scripts/*.cs'], [], False, ['FMODUnity']),
    ('FMODUnityHaptics', ['addons/Haptics/Scripts/*.cs'], ['UNITY_OPENXR_EXIST'], False, ['FMODUnity']),
]


def sha(b):
    return hashlib.sha256(b).hexdigest()


def file_sha(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for x in iter(lambda: f.read(8 << 20), b''): h.update(x)
    return h.hexdigest()


def put_native(out, name, data, record):
    if sha(data) != NATIVE[name]:
        sys.exit(f'{name}: SHA-256 {sha(data)} is not the tested version ({NATIVE[name]})')
    open(os.path.join(out, name), 'wb').write(data)
    record[name] = {'sha256': sha(data), 'kind': 'native'}


def unpack_unitypackage(path, dest):
    """a .unitypackage is a tar.gz of <guid>/pathname + <guid>/asset; writes the FMOD files under dest/Assets/..."""
    n = 0
    with tarfile.open(path, 'r:gz') as t:
        members = {m.name: m for m in t.getmembers() if m.isfile()}
        for name, m in members.items():
            if not name.endswith('/pathname'): continue
            rel = t.extractfile(m).read().decode('utf-8').splitlines()[0].strip()
            asset = members.get(name[:-len('pathname')] + 'asset')
            if asset is None or not rel.startswith(FMOD_ROOT): continue
            if '/Editor/' in rel or rel.endswith('.meta'): continue
            if not (rel.endswith('.cs') or rel.endswith('.asmdef') or rel.endswith('/x86_64/fmodstudio.dll')
                    or rel.endswith('/x86_64/resonanceaudio.dll')):
                continue
            p = os.path.join(dest, *rel.split('/'))
            if os.path.commonpath([os.path.abspath(p), os.path.abspath(dest)]) != os.path.abspath(dest): continue
            os.makedirs(os.path.dirname(p), exist_ok=True)
            open(p, 'wb').write(t.extractfile(asset).read()); n += 1
    return n


def compile_fmod(proj, out, player, csc, record):
    desc = C.load_description()
    compiled = {}
    managed = {}
    for f in glob.glob(os.path.join(player, '*.dll')):
        nm = os.path.splitext(os.path.basename(f))[0]
        if nm.startswith('FMODUnity'): continue
        try: Assembly.load(f)
        except Exception: continue
        managed[nm] = f
    for name, globs, defines, unsafe, deps in FMOD_ASSEMBLIES:
        root = os.path.join(proj, *FMOD_ROOT.split('/'))
        srcs = sorted({p for g in globs for p in glob.glob(os.path.join(root, *g.split('/')))},
                      key=lambda p: os.path.relpath(p, root).replace(os.sep, '/').upper())
        if not srcs: sys.exit(f'{name}: no sources in the package')
        refs = [(d, compiled[d], 'compiled') for d in deps] + [(n, p, 'player') for n, p in sorted(managed.items())]
        entry = {'name': name, 'references': [], 'generators': [], 'defines_add': defines,
                 'options_remove': [] if unsafe else ['/unsafe+']}
        dll = os.path.join(out, name + '.dll')
        rsp = os.path.join(proj, name + '.rsp')
        open(rsp, 'w', encoding='utf-8').write(C.response_file(desc, entry, srcs, dll, refs, []))
        r = subprocess.run(['dotnet', csc, '-noconfig', '@' + rsp], capture_output=True, text=True)
        errs = [l for l in (r.stdout + r.stderr).splitlines() if ': error ' in l]
        if r.returncode or errs:
            print('\n'.join(errs[:30]) or r.stdout + r.stderr); sys.exit(f'{name}: compile failed')
        compiled[name] = dll
        record[name + '.dll'] = {'sha256': file_sha(dll), 'kind': 'managed', 'sources': len(srcs)}
        print(f'  {name}: {len(srcs)} files -> {os.path.getsize(dll):,} bytes')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--out', required=True); ap.add_argument('--player', required=True); ap.add_argument('--roslyn', required=True)
    ap.add_argument('--fmod', required=True); ap.add_argument('--atmoky'); ap.add_argument('--haptics')
    ap.add_argument('--fetch-haptics', action='store_true')
    ap.add_argument('--compare', help='a Unity-built Managed folder: compare the FMOD assemblies\' type / method lists')
    a = ap.parse_args()
    out = os.path.abspath(a.out); os.makedirs(out, exist_ok=True)
    record = {}
    # FMOD
    if file_sha(a.fmod) != FMOD_PACKAGE:
        sys.exit(f'{a.fmod} is not FMOD for Unity 2.03.12 (fmodstudio20312.unitypackage, SHA-256 {FMOD_PACKAGE})')
    proj = os.path.join(out, '_fmod_unpack')   # scratch inside --out (never the user's AppData temp folder)
    if os.path.exists(proj): shutil.rmtree(proj)
    os.makedirs(proj)
    try:
        print(f'FMOD for Unity: {unpack_unitypackage(a.fmod, proj)} files unpacked')
        r = subprocess.run([sys.executable, os.path.join(ROOT, 'port', 'vendor_patches', 'patch_fmod_for_unity.py'), proj],
                           capture_output=True, text=True)
        if r.returncode: sys.exit('patch_fmod_for_unity.py failed:\n' + r.stdout + r.stderr)
        print('  ' + (r.stdout.strip().splitlines() or ['patched'])[-1])
        for n in ('fmodstudio.dll', 'resonanceaudio.dll'):
            put_native(out, n, open(os.path.join(proj, *FMOD_ROOT.split('/'), 'platforms', 'win', 'lib', 'x86_64', n), 'rb').read(), record)
        csc = dotnet.find_csc(a.roslyn); dotnet.check_csc(csc)
        compile_fmod(proj, out, os.path.abspath(a.player), csc, record)
    finally:
        shutil.rmtree(proj, ignore_errors=True)
    # atmoky
    if a.atmoky:
        def find(z):
            for i in z.infolist():
                if i.filename.lower().endswith('windows/x86_64/atmokytruespatial.dll'): return z.read(i)
                if i.filename.lower().endswith('_runtimes.zip'):
                    got = find(zipfile.ZipFile(io.BytesIO(z.read(i))))
                    if got: return got
            return None
        data = find(zipfile.ZipFile(a.atmoky))
        if data is None: sys.exit(f'{a.atmoky}: no windows/x86_64/atmokyTrueSpatial.dll inside')
        put_native(out, 'atmokyTrueSpatial.dll', data, record)
    # Meta haptics
    if a.haptics or a.fetch_haptics:
        if a.fetch_haptics:
            print('downloading', HAPTICS_URL)
            tgz = urllib.request.urlopen(HAPTICS_URL, timeout=120).read()
        else:
            tgz = open(a.haptics, 'rb').read()
        if sha(tgz) != HAPTICS_PACKAGE: sys.exit(f'Meta XR Haptics SDK package: SHA-256 {sha(tgz)} is not 83.0.4 ({HAPTICS_PACKAGE})')
        with tarfile.open(fileobj=io.BytesIO(tgz), mode='r:gz') as t:
            put_native(out, 'haptics_sdk.dll', t.extractfile('package/Plugins/libs/Windows/x86-64/haptics_sdk.dll').read(), record)
    json.dump({'files': record}, open(os.path.join(out, 'vendor.json'), 'w'), indent=1)
    print(f'vendor folder {out}: ' + ', '.join(sorted(record)))
    missing = [n for n in ('atmokyTrueSpatial.dll', 'haptics_sdk.dll') if n not in record]
    if missing: print('without', ', '.join(missing), '(optional: see the docstring for what is lost)')
    if a.compare:
        from build_kit_game import surface
        for name, *_ in FMOD_ASSEMBLIES:
            t1, m1 = surface(os.path.join(out, name + '.dll')); t2, m2 = surface(os.path.join(a.compare, name + '.dll'))
            gen = lambda s: {x for x in s if any(k in str(x) for k in ('UnitySourceGenerated', '<'))}
            print(f'compare {name}: types {len(t1)}/{len(t2)}, methods {len(m1)}/{len(m2)}, differences outside generated code: '
                  f'{len((t1 ^ t2) - gen(t1 ^ t2))} types, {len((m1 ^ m2) - gen(m1 ^ m2))} methods')


if __name__ == '__main__':
    main()
