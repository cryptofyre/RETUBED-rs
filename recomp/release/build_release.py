"""Build the Windows release zip that RecompLauncher installs: RETUBED-v<version>-Windows-x64.zip.

usage:
  python recomp/release/build_release.py --version 0.1.0 --out <dir> --player <empty player folder>
         --vendor-dir <built vendor folder> --bootstrap-cache <recomp/bootstrap.py cache>
         [--cache <downloads dir>] [--fetch] [--local NAME=PATH ...] [--standin NAME=PATH ...]
         [--vendor bundled|supplied] [--repo owner/name] [--no-zip] [--no-scan] [--label TEXT] [--no-platform-tools]
         [--launcher-manifest-at-root]

The zip (everything the setup step needs; RecompLauncher allows no prerequisite the player installs). What a person
sees after unpacking it is only RETUBED.exe, README.txt and the app folder:
  RETUBED.exe                the one program, the only thing to double-click. Started by a person: its window (set
                             up, play, update; the work is gui.py). For RecompLauncher: --prepare = the setup step
                             (rl_build.py), else play (rl_play.py), no window. Its Saves page (SavesView.cs) shows
                             the save slots of this PC and of the Quest and copies or swaps them by running
                             app/converter/recomp/headset.py.
                             Compiled here from recomp/release/launcher/Retubed.cs for .NET Framework 4 (Windows)
  README.txt                 a short text for a person who has never used a command line
  recomplauncher.json        only with --launcher-manifest-at-root: RecompLauncher's manifest where the launcher
                             reads it (the same file as app/recomplauncher.json; its paths are relative to here)
  app/                       everything else, laid out as the top level of the earlier releases (rl_build.py's
                             --install is <top>\\app; release.json's paths are relative to app/):
    recomplauncher.json      RecompLauncher's manifest (recomp/release/recomplauncher.json; --repo adds "repo")
    RETUBED-headset.cmd      double-click: the headset tool (recomp/headset.py) in a console window: copies the
                             game files and the saves off the player's Quest (RETUBED.exe --headset does the same)
    platform-tools/          Google's adb (unless --no-platform-tools) (adb.exe and its two DLLs, NOTICE.txt) for the
                             headset tool; pinned in release_pins.json
    release.json, RELEASE_FILES.tsv   what this release is and the size and SHA-256 of every file in app/
                             (rl_build.py checks them)
    LICENSE, NOTICE.md, THIRD_PARTY/   license texts, FILES.tsv (the license of every file of the zip)
    converter/               RETUBED's source as the export allow-list selects it (recomp/export/allowlist.txt):
                             the converter, the repairs, the kit, sanitize; the leak scanner runs over it
    python/                  Python 3.12 + the content conversion's packages (recomp/player/requirements-content.txt)
    dotnet/                  the .NET runtime (Roslyn's csc.dll and the helper tools run on it)
    tools/                   Rewind, Roslyn, NETStandard.Library.Ref, the Unity packages the code generation uses
    player/RETUBED/          the empty PC player (no game code)
    vendor/                  FMOD for Unity 2.03.12 and atmoky trueSpatial (--vendor bundled, the default)
The zip has no folder of its own around these: Windows' Extract All puts them into the folder the person names.

Where each third-party piece comes from: recomp/release/release_pins.json (+ recomp/pins.json for the converter's
tools). Nothing is downloaded unless --fetch is given; then only pinned URLs, and an archive with a pinned SHA-256 must
match it (an unpinned one is fetched once and its hash printed for pinning). Without --fetch every piece must already
be in --cache, in --bootstrap-cache, or given with --local NAME=PATH (an archive or an unpacked folder).
--standin NAME=PATH takes a piece from a local installation instead (a developer check of the layout; e.g. python from
an installed Python, dotnet from an installed runtime, roslyn from any folder with csc.dll): the release is then marked
NOT FOR RELEASE in release.json, README.txt and THIRD_PARTY.
--vendor supplied: no vendor/ folder; recomplauncher.json asks the player for FMOD for Unity and atmoky instead (the
one switch between the two variants).
"""
import argparse
import fnmatch
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
RECOMP = os.path.normpath(os.path.join(HERE, '..'))
ROOT = os.path.normpath(os.path.join(RECOMP, '..'))
sys.path.insert(0, os.path.join(RECOMP, 'export'))
sys.path.insert(0, RECOMP)
import export_public as EXP  # noqa: E402

PINS = json.load(open(os.path.join(HERE, 'release_pins.json'), encoding='utf-8'))
TOOL_PINS = json.load(open(os.path.join(RECOMP, 'pins.json'), encoding='utf-8'))['tools']
ZIP_TIME = (2026, 1, 1, 0, 0, 0)
# the player-supplied vendor variant (--vendor supplied): the inputs and the setup step's arguments it adds
SUPPLIED_INPUTS = [
    {"id": "fmod", "role": "other",
     "label": "FMOD for Unity 2.03.12: fmodstudio20312.unitypackage (the game's sound engine; required).",
     "help": "Download it from fmod.com/download with a free FMOD account: FMOD Engine, Unity integration, version 2.03.12.",
     "formats": [{"type": "file", "extensions": ["unitypackage"]}]},
    {"id": "atmoky", "role": "other", "optional": True,
     "label": "atmoky trueSpatial for FMOD 2.2.1: atmokyTrueSpatial_FMOD_v2.2.1.zip (3D sound of 14 sound banks).",
     "help": "From developer.atmoky.com (download form). Without it those 14 banks have no sound.",
     "formats": [{"type": "file", "extensions": ["zip"]}]},
]
SUPPLIED_ARGS = ['--fmod={input:fmod}', '--atmoky={input:atmoky}']


def log(msg):
    print(msg, flush=True)


def sha256_file(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(8 << 20), b''):
            h.update(b)
    return h.hexdigest()


def copy_tree(src, dst, exclude=(), only=None):
    """copy a folder; exclude: fnmatch patterns on any path part; only: top-level names to take"""
    n = 0
    for dp, dns, fns in os.walk(src):
        rel = os.path.relpath(dp, src)
        parts = [] if rel == '.' else rel.split(os.sep)
        if only and parts and parts[0] not in only:
            dns[:] = []
            continue
        dns[:] = [d for d in dns if not any(fnmatch.fnmatch(d, x) for x in exclude) and d != '__pycache__']
        for fn in fns:
            if only and not parts and fn not in only:
                continue
            if any(fnmatch.fnmatch(fn, x) for x in exclude) or fn.endswith('.pyc'):
                continue
            q = os.path.join(dst, rel, fn) if parts else os.path.join(dst, fn)
            os.makedirs(os.path.dirname(q), exist_ok=True)
            shutil.copy2(os.path.join(dp, fn), q)
            n += 1
    return n


# ------------------------------------------------------------------------------------------------- sources
class Sources:
    def __init__(self, a):
        self.a = a
        self.cache = os.path.abspath(a.cache) if a.cache else None
        self.local = dict(x.split('=', 1) for x in a.local)
        self.standin = dict(x.split('=', 1) for x in a.standin)
        self.used_standins = {}
        self.pinned_instead_of_editor = set()
        self.provenance = {}

    def archive(self, name, url, sha):
        """a pinned archive from --local, --cache or (with --fetch) its URL"""
        if name in self.local and os.path.isfile(self.local[name]):
            p = self.local[name]
        else:
            p = os.path.join(self.cache, os.path.basename(url)) if self.cache else None
            if not (p and os.path.isfile(p)):
                if not self.a.fetch:
                    return None
                os.makedirs(self.cache, exist_ok=True)
                log(f'{name}: downloading {url}')
                req = urllib.request.Request(url, headers={'User-Agent': 'RETUBED-release-build'})
                with urllib.request.urlopen(req, timeout=300) as r, open(p + '.part', 'wb') as out:
                    shutil.copyfileobj(r, out, 1 << 20)
                os.replace(p + '.part', p)
        h = sha256_file(p)
        if sha and h.lower() != sha.lower():
            raise SystemExit(f'{name}: {p} has SHA-256 {h}, the pin is {sha}')
        if not sha:
            log(f'{name}: NOT PINNED YET: {os.path.basename(p)} SHA-256 {h} (put it in the pins before a release)')
        self.provenance[name] = f'{url} (SHA-256 {h})'
        return p


def place_python(src, stage):
    dest = os.path.join(stage, 'python')
    pin = PINS['components']['python']
    if 'python' in src.standin:
        s = src.standin['python']
        src.used_standins['python'] = 'an installed Python ' + pin['version'] + ' (not the embeddable package)'
        for fn in os.listdir(s):
            p = os.path.join(s, fn)
            if os.path.isfile(p) and (fn.lower().endswith(('.exe', '.dll')) or fn in ('LICENSE.txt',)):
                if fn.lower() in ('python.exe', 'pythonw.exe') or fn.lower().endswith('.dll') or fn == 'LICENSE.txt':
                    os.makedirs(dest, exist_ok=True)
                    shutil.copy2(p, dest)
        copy_tree(os.path.join(s, 'DLLs'), os.path.join(dest, 'DLLs'))
        copy_tree(os.path.join(s, 'Lib'), os.path.join(dest, 'Lib'),
                  exclude=['site-packages', 'test', 'tests', 'idlelib', 'tkinter', 'turtledemo', 'ensurepip', 'venv',
                           'lib2to3', 'pydoc_data'])
        site_packages_from_install(os.path.join(s, 'python.exe'), os.path.join(dest, 'Lib', 'site-packages'))
        return dest
    z = src.archive('python', pin['url'], pin['sha256'])
    if not z:
        raise SystemExit('python: no embeddable package in --cache (python-3.12.10-embed-amd64.zip); --fetch or '
                         '--standin python=<installed Python 3.12 folder>')
    with zipfile.ZipFile(z) as zf:
        zf.extractall(dest)
    inner = os.path.join(dest, 'python312.zip')
    with zipfile.ZipFile(inner) as zf:
        zf.extractall(os.path.join(dest, 'Lib'))
    os.remove(inner)
    for fn in os.listdir(dest):
        if fn.endswith('._pth'):
            os.remove(os.path.join(dest, fn))
    site_packages_from_wheels(src, os.path.join(dest, 'Lib', 'site-packages'))
    return dest


CLOSURE = r'''
import importlib.metadata as md, json, os, re, sys
from pip._vendor.packaging.markers import Marker
reqs = [l.split('#')[0].strip() for l in open(sys.argv[1], encoding='utf-8')]
reqs = [re.split(r'[=<>!~ ;]', l)[0] for l in reqs if l]
seen, out = set(), []
def add(name):
    d = md.distribution(name)
    key = d.metadata['Name'].lower().replace('_', '-')
    if key in seen: return
    seen.add(key)
    files = []
    for f in d.files or []:
        p = os.path.normpath(str(f))
        if p.startswith('..') or '__pycache__' in p or p.endswith('.pyc'): continue
        files.append(p)
    out.append({'name': d.metadata['Name'], 'version': d.version, 'license': d.metadata.get('License') or '',
                'classifiers': [c for c in d.metadata.get_all('Classifier') or [] if c.startswith('License')],
                'files': files, 'base': str(d.locate_file(''))})
    for r in d.requires or []:
        name_, _, marker = r.partition(';')
        if marker.strip() and not Marker(marker.strip()).evaluate({'extra': ''}): continue
        add(re.match(r'[A-Za-z0-9_.\-]+', name_.strip()).group(0))
for r in reqs: add(r)
print(json.dumps(out))
'''


def site_packages_from_install(python_exe, dest):
    req = os.path.join(RECOMP, 'player', 'requirements-content.txt')
    r = subprocess.run([python_exe, '-I', '-c', CLOSURE, req], capture_output=True, encoding='utf-8')
    if r.returncode:
        raise SystemExit('python packages: ' + r.stderr)
    dists = json.loads(r.stdout)
    n = 0
    for d in dists:
        for f in d['files']:
            s = os.path.join(d['base'], f)
            if os.path.isfile(s):
                q = os.path.join(dest, f)
                os.makedirs(os.path.dirname(q), exist_ok=True)
                shutil.copy2(s, q)
                n += 1
    log(f'python packages: {len(dists)} distributions, {n} files: ' + ', '.join(f'{d["name"]} {d["version"]}' for d in dists))
    json.dump([{k: v for k, v in d.items() if k not in ('files', 'base')} for d in dists],
              open(os.path.join(dest, '..', '..', '..', 'python_packages.json'), 'w'), indent=1)


def site_packages_from_wheels(src, dest):
    pin = PINS['components']['python-packages']
    wheels = os.path.join(src.cache or '', 'wheels')
    req = os.path.join(ROOT, *pin['requirements'].split('/'))
    if not os.path.isdir(wheels) or not os.listdir(wheels):
        if not src.a.fetch:
            raise SystemExit(f'python packages: no wheels in {wheels} (--fetch downloads them)')
        os.makedirs(wheels, exist_ok=True)
        # one requirement at a time: a package published without a wheel (source only) is built into one
        for line in open(req, encoding='utf-8'):
            spec = line.split('#')[0].strip()
            if not spec:
                continue
            got = subprocess.run([sys.executable, '-m', 'pip', 'download', '--only-binary=:all:', '--no-deps',
                                  '--platform', 'win_amd64', '--python-version', '3.12', '--implementation', 'cp',
                                  spec, '-d', wheels])
            if got.returncode:
                log(f'python packages: no wheel published for {spec}; building one from its source package')
                subprocess.run([sys.executable, '-m', 'pip', 'wheel', '--no-deps', '--no-binary', ':all:', spec,
                                '-w', wheels], check=True)
    for fn in sorted(os.listdir(wheels)):
        if not fn.endswith('.whl'):
            continue
        p = os.path.join(wheels, fn)
        h = sha256_file(p)
        want = pin['wheels_sha256'].get(fn)
        if want and want != h:
            raise SystemExit(f'{fn}: SHA-256 {h}, the pin is {want}')
        if not want:
            log(f'python packages: NOT PINNED YET: {fn} {h}')
        with zipfile.ZipFile(p) as z:
            for m in z.infolist():
                name = m.filename
                if '.data/' in name.split('/', 1)[0] + '/':
                    parts = name.split('/')
                    if len(parts) > 2 and parts[1] in ('purelib', 'platlib'):
                        name = '/'.join(parts[2:])
                    else:
                        continue
                q = os.path.join(dest, *name.split('/'))
                if m.is_dir():
                    continue
                os.makedirs(os.path.dirname(q), exist_ok=True)
                with z.open(m) as s, open(q, 'wb') as d:
                    shutil.copyfileobj(s, d)


def place_dotnet(src, stage):
    dest = os.path.join(stage, 'dotnet')
    pin = PINS['components']['dotnet']
    if 'dotnet' in src.standin:
        s = src.standin['dotnet']
        ver = pin['version']
        src.used_standins['dotnet'] = f'an installed .NET runtime {ver} (not the runtime zip)'
        os.makedirs(dest)
        for fn in ('dotnet.exe', 'LICENSE.txt', 'ThirdPartyNotices.txt'):
            shutil.copy2(os.path.join(s, fn), dest)
        copy_tree(os.path.join(s, 'host', 'fxr', ver), os.path.join(dest, 'host', 'fxr', ver))
        copy_tree(os.path.join(s, 'shared', 'Microsoft.NETCore.App', ver),
                  os.path.join(dest, 'shared', 'Microsoft.NETCore.App', ver))
        return dest
    z = src.archive('dotnet', pin['url'], pin['sha256'])
    if not z:
        raise SystemExit('dotnet: no runtime zip in --cache; --fetch or --standin dotnet=<installed dotnet folder>')
    with zipfile.ZipFile(z) as zf:
        zf.extractall(dest)
    return dest


PLATFORM_TOOLS_KEEP = ('adb.exe', 'AdbWinApi.dll', 'AdbWinUsbApi.dll', 'NOTICE.txt', 'source.properties')


def place_platform_tools(src, stage):
    """--platform-tools: Google's SDK Platform-Tools for Windows, only adb and what it needs, into platform-tools/
    (where recomp/headset.py looks first)"""
    pin = PINS['components']['platform-tools']
    z = src.archive('platform-tools', pin['url'], pin['sha256'])
    if not z:
        raise SystemExit('platform-tools: ' + os.path.basename(pin['url']) + ' not in --cache; --fetch or --local '
                         'platform-tools=<the zip>')
    dest = os.path.join(stage, pin['dest'])
    os.makedirs(dest)
    with zipfile.ZipFile(z) as zf:
        for n in zf.namelist():
            base = n.split('/')[-1]
            if n.count('/') == 1 and base in PLATFORM_TOOLS_KEEP:
                with zf.open(n) as s, open(os.path.join(dest, base), 'wb') as d:
                    shutil.copyfileobj(s, d)
    missing = [n for n in PLATFORM_TOOLS_KEEP[:3] if not os.path.isfile(os.path.join(dest, n))]
    if missing:
        raise SystemExit('platform-tools: the zip has no ' + ', '.join(missing))
    return dest


HEADSET_CMD = '''@echo off
rem RETUBED headset tool: copies your game files and your saves from your Quest to this PC, and can send your PC
rem saves back to the Quest.
rem Double-click this file (or start RETUBED.exe --headset in the folder above). It runs converter\\recomp\\headset.py
rem with the Python in this folder.
rem From a console, the same commands work with arguments: RETUBED-headset.cmd status | extract | import-saves --help | export-saves --help
setlocal
cd /d "%~dp0"
title RETUBED headset tool
if not exist "%~dp0python\\python.exe" (
  echo This RETUBED folder is incomplete: app\\python\\python.exe is missing. Unpack the release zip again.
  pause
  exit /b 13
)
"%~dp0python\\python.exe" -E -s "%~dp0converter\\recomp\\headset.py" %*
exit /b %errorlevel%
'''


def write_headset_cmd(stage):
    with open(os.path.join(stage, 'RETUBED-headset.cmd'), 'w', encoding='ascii', newline='\r\n') as f:
        f.write(HEADSET_CMD)


def place_tools(src, stage):
    """rewind, roslyn, netstandard-ref, the Unity packages; returns release.json's 'tools' (paths in the zip)"""
    sys.path.insert(0, RECOMP)
    import bootstrap as BS
    bc = os.path.abspath(src.a.bootstrap_cache) if src.a.bootstrap_cache else None
    tools = {}
    comps = PINS['components']

    def from_cache(name):
        if not bc:
            return None
        pin = TOOL_PINS[name]
        rec = BS.check_installed(bc, name, pin)
        return (BS.dest_of(bc, name), rec) if rec else None

    def install(name):
        """a pinned tool: --local, the bootstrap cache, or the pinned archive (--cache / --fetch)"""
        dest = os.path.join(stage, *comps[name]['dest'].split('/'))
        got = from_cache(name)
        if got and got[1].get('layout') == 'folder_editor':
            # a release takes the pinned package (from --cache, or --fetch), not the Unity editor's copy
            pin = TOOL_PINS[name]
            z = src.archive(name, pin['url'], pin.get('sha256'))
            if z:
                BS.extract(z, pin['kind'], dest, pin.get('strip', ''))
                src.pinned_instead_of_editor.add(name)
                return dest
        if name in src.local and os.path.isdir(src.local[name]):
            got = (src.local[name], {'source': 'local folder'})
        if got:
            copy_tree(got[0], dest, only=comps[name].get('parts'))
            src.provenance[name] = f'{TOOL_PINS[name].get("url", "")} ({got[1].get("source")}, checked by recomp/pins.json)'
            return dest
        pin = TOOL_PINS[name]
        z = src.archive(name, pin['url'], pin.get('sha256'))
        if not z:
            return None
        BS.extract(z, pin['kind'], dest, pin.get('strip', ''))
        return dest

    if not install('rewind'):
        raise SystemExit('rewind: not in --bootstrap-cache / --cache')
    tools['rewind'] = 'tools/rewind'
    # Roslyn: 4.3.1 (Unity's compiler version) from its NuGet package; a stand-in folder with csc.dll for layout checks
    if 'roslyn' in src.standin:
        d = os.path.join(stage, 'tools', 'roslyn')
        copy_tree(src.standin['roslyn'], d)
        src.used_standins['roslyn'] = 'a local Roslyn folder (csc.dll) in place of the Microsoft.Net.Compilers.Toolset 4.3.1 package'
        tools['roslyn'] = 'tools/roslyn'
    elif install('roslyn'):
        tools['roslyn'] = 'tools/roslyn/' + TOOL_PINS['roslyn']['provides']['roslyn']
    else:
        raise SystemExit('roslyn: Microsoft.Net.Compilers.Toolset 4.3.1 not in --cache (--fetch), and no --standin roslyn')
    # .NET Standard 2.1 reference set
    d = install('netstandard-ref')
    if not d:
        raise SystemExit('netstandard-ref: not in --bootstrap-cache / --cache')
    rec = BS.check_installed(bc, 'netstandard-ref', TOOL_PINS['netstandard-ref']) if bc else None
    if 'netstandard-ref' in src.pinned_instead_of_editor:
        rec = None          # install() took the pinned package
    prov = TOOL_PINS['netstandard-ref']['provides_editor' if rec and rec.get('layout') == 'folder_editor' else 'provides']
    if rec and rec.get('layout') == 'folder_editor':
        src.used_standins['netstandard-ref'] = ("the Unity editor's copy of the .NET Standard 2.1 reference set "
                                                '(dotnet/standard, MIT) in place of NETStandard.Library.Ref 2.1.0')
    tools['netstandard'] = ['tools/netstandard-ref/' + p for p in prov['netstandard']]
    for name in ('com.unity.entities', 'com.unity.collections', 'com.unity.nuget.mono-cecil'):
        if not install(name):
            raise SystemExit(f'{name}: not in --bootstrap-cache / --cache')
    tools['unity_packages'] = 'tools/unity-packages'
    return tools


def place_player(src, stage):
    c = PINS['components']['empty-player']
    dest = os.path.join(stage, *c['dest'].split('/'))
    p = os.path.abspath(src.a.player)
    info = json.load(open(os.path.join(p, 'recomp_empty_player.json'), encoding='utf-8'))
    if info.get('vendor') != 'strip':
        raise SystemExit(f'{p}: an empty player with vendor files inside ({info.get("vendor")}); the release takes the '
                         'vendor-stripped player')
    n = copy_tree(p, dest, exclude=c['exclude'])
    log(f'empty player: {n} files (Unity {info.get("unity")}, vendor {info.get("vendor")}, settings {info.get("settings")})')
    return dest


def place_vendor(src, stage):
    c = PINS['components']['vendor']
    dest = os.path.join(stage, *c['dest'].split('/'))
    os.makedirs(dest)
    sys.path.insert(0, os.path.join(RECOMP, 'player'))
    from build_vendor import NATIVE   # the tested versions of the native vendor DLLs
    for fn in c['files']:
        s = os.path.join(src.a.vendor_dir, fn)
        if not os.path.isfile(s):
            raise SystemExit(f'vendor: {fn} missing in {src.a.vendor_dir}')
        h = sha256_file(s)
        want = NATIVE.get(fn)
        if want and h.lower() != want.lower():
            raise SystemExit(f'vendor: {fn} SHA-256 {h} is not the tested version {want}')
        shutil.copy2(s, dest)
    log(f'vendor (bundled): {", ".join(c["files"])}')
    return dest


XR_LAYER = 'xr_layer'     # app/xr_layer: RETUBED's OpenXR layer for the Vulkan start (rl_build.py puts it in the game)


def place_xr_layer(stage, build=None):
    """RETUBED's own OpenXR layer (recomp/player/xr_layer, built here with MSVC by build_xr_layer.py) -> app/xr_layer:
    exactly its DLL and its manifest. Returns the layout entry, or None when it could not be built: the release goes
    without it, and the game starts as before. build: stands in for build_xr_layer.build in the tests."""
    sys.path.insert(0, os.path.join(RECOMP, 'player'))
    sys.path.insert(0, os.path.join(RECOMP, 'player', 'xr_layer'))
    import assemble
    import build_xr_layer
    tmp = tempfile.mkdtemp(prefix='xr_layer_')
    try:
        ok, why = build_xr_layer.build_quietly(tmp, build)
        if not ok:
            log(f'OpenXR layer: NOT BUILT ({why}). The release goes without it, and the game starts as before '
                '(Visual Studio\'s C++ compiler and the Windows SDK build it).')
            return None
        dest = os.path.join(stage, XR_LAYER)
        os.makedirs(dest)
        for f in assemble.XR_LAYER_FILES:          # the two files only: the stand-in runtime of the checks stays out
            shutil.copy2(os.path.join(tmp, f), dest)
        log(f'OpenXR layer: {", ".join(assemble.XR_LAYER_FILES)} in app/{XR_LAYER}')
        return XR_LAYER
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def place_converter(stage):
    rules = EXP.parse_allowlist(open(os.path.join(RECOMP, 'export', 'allowlist.txt'), encoding='utf-8').read())
    plan = EXP.select(rules, EXP.candidates(ROOT))
    dest = os.path.join(stage, 'converter')
    for s, d in plan:
        q = os.path.join(dest, *d.split('/'))
        if d.startswith(('torrents/', 'docs/media/', '.github/')):
            continue           # a release cannot carry its own torrent, and an older one's is of no use in it;
                               # the web page's pictures and the repository page's own files are not needed in it either
        os.makedirs(os.path.dirname(q), exist_ok=True)
        shutil.copyfile(os.path.join(ROOT, *s.split('/')), q)
        if d == 'README.md' or (d.startswith('docs/') and d.endswith('.md')):
            # the block with the current release's download links is written after the zip exists (it names the
            # zip's torrent): the copy in the zip goes without it, and without the web page's pictures
            with open(q, encoding='utf-8', newline='') as f:
                text = f.read()
            cut = re.sub(r'<!-- (release-links|gameplay).*?<!-- /\1 -->\r?\n(\r?\n)?', '', text, flags=re.S)
            if cut != text:
                with open(q, 'w', encoding='utf-8', newline='') as f:
                    f.write(cut)
    log(f'converter: {len(plan)} files (export allow-list)')
    return dest, plan


def changelog_notes(path, version, most=8):
    """the bullet points of one version in a CHANGELOG.md ('## 0.2.2, date' ... '- text'), as plain lines: what the
    window shows with the update (update.py offer_view). [] when the file or the version is not there."""
    try:
        with open(path, encoding='utf-8') as f:
            lines = f.read().splitlines()
    except OSError:
        return []
    notes, inside = [], False
    for ln in lines:
        if ln.startswith('## '):
            head = ln[3:].strip()
            inside = re.match(r'v?' + re.escape(version) + r'(?![\w.])', head) is not None
            continue
        if not inside:
            continue
        if ln.startswith('- '):
            notes.append(ln[2:].strip())
        elif notes and ln.startswith('  ') and ln.strip():
            notes[-1] += ' ' + ln.strip()           # a wrapped bullet
    return [re.sub(r'[`*]', '', n) for n in notes[:most]]


UPDATE_FEED = 'RETUBED-update.json'


def compile_launcher(stage, tools, top):
    """<top>/RETUBED.exe for .NET Framework 4 (in Windows), compiled with the release's own Roslyn and runtime (in
    stage = <top>/app)"""
    windir = os.environ.get('WINDIR') or os.path.join(os.environ.get('SystemDrive', 'C:') + os.sep, 'Windows')
    fw = os.path.join(windir, 'Microsoft.NET', 'Framework64', 'v4.0.30319')
    roslyn = os.path.join(stage, *tools['roslyn'].split('/'))
    csc = next(p for p in (os.path.join(roslyn, 'csc.dll'), os.path.join(roslyn, 'bincore', 'csc.dll')) if os.path.isfile(p))
    env = dict(os.environ, DOTNET_ROOT=os.path.join(stage, 'dotnet'), DOTNET_MULTILEVEL_LOOKUP='0',
               DOTNET_ROLL_FORWARD='Major', DOTNET_CLI_TELEMETRY_OPTOUT='1')
    for name, sources, libs in (
            ('RETUBED.exe', ('Retubed.cs', 'SavesView.cs', 'ModsView.cs'), ('mscorlib.dll', 'System.dll', 'System.Core.dll', 'System.Drawing.dll',
                                                             'System.Windows.Forms.dll', 'System.Web.Extensions.dll')),):
        refs = [os.path.join(fw, n) for n in libs]
        if not all(os.path.isfile(r) for r in refs):
            raise SystemExit(f'.NET Framework 4 reference assemblies not found in {fw}')
        out = os.path.join(top, name)
        cmd = [os.path.join(stage, 'dotnet', 'dotnet.exe'), csc, '-noconfig', '-nologo', '-nostdlib+', '-target:winexe',
               '-deterministic', '-optimize+', '-platform:anycpu', '-langversion:7.3', f'-out:{out}',
               '-win32icon:' + os.path.join(HERE, 'launcher', 'retubed.ico')] + \
              [f'-r:{r}' for r in refs] + [os.path.join(HERE, 'launcher', s) for s in sources]
        r = subprocess.run(cmd, capture_output=True, encoding='utf-8', errors='replace', env=env)
        if r.returncode:
            raise SystemExit(f'{name}: compile failed\n' + r.stdout + r.stderr)
        log(f'{name}: {os.path.getsize(out):,} bytes (.NET Framework 4, built with the bundled Roslyn)')


def manifest(a):
    m = json.load(open(os.path.join(HERE, 'recomplauncher.json'), encoding='utf-8'))
    if a.repo:
        if not re.match(r'^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$', a.repo):
            raise SystemExit('--repo must be owner/name')
        items = list(m.items())
        i = [k for k, _ in items].index('name') + 1
        m = dict(items[:i] + [('repo', a.repo)] + items[i:])
    if a.vendor == 'supplied':
        m['inputs'] = m['inputs'] + SUPPLIED_INPUTS
        m['prepare']['args'] = m['prepare']['args'] + SUPPLIED_ARGS
    return m


# ------------------------------------------------------------------------------------------------- notices
APP = 'app'        # the folder of the zip that holds everything but RETUBED.exe and README.txt

COMPONENT_OF = [   # path prefix in app/ -> component (first match)
    ('converter/', 'RETUBED (own files; see the app/converter/LICENSES folder for the code its repairs carry)'),
    ('python/Lib/site-packages/', 'python-packages'), ('python/', 'python'), ('dotnet/', 'dotnet'),
    ('tools/rewind/', 'rewind'), ('tools/roslyn/', 'roslyn'), ('tools/netstandard-ref/', 'netstandard-ref'),
    ('tools/unity-packages/com.unity.entities/', 'com.unity.entities'),
    ('tools/unity-packages/com.unity.collections/', 'com.unity.collections'),
    ('tools/unity-packages/com.unity.nuget.mono-cecil/', 'com.unity.nuget.mono-cecil'),
    ('player/', 'empty-player'), ('vendor/', 'vendor'), ('platform-tools/', 'platform-tools'),
    ('', 'RETUBED (own files)'),
]


def component_of(rel):
    """rel: a path in the zip (app/python/..., RETUBED.exe)"""
    if not rel.startswith(APP + '/'):
        return 'RETUBED (own files)'
    rel = rel[len(APP) + 1:]
    for pre, comp in COMPONENT_OF:
        if rel.startswith(pre):
            return comp
    return '?'


def license_of(comp):
    c = PINS['components'].get(comp)
    if c:
        return c['license']
    return 'MIT' if comp.startswith('RETUBED') else '?'


def write_notices(src, stage, a):
    tp = os.path.join(stage, 'THIRD_PARTY')
    os.makedirs(tp, exist_ok=True)

    def keep(srcpath, name):
        if srcpath and os.path.isfile(srcpath):
            shutil.copy2(srcpath, os.path.join(tp, name))
            return name
        return None
    texts = {
        'python': keep(os.path.join(stage, 'python', 'LICENSE.txt'), 'Python-LICENSE.txt'),
        'dotnet': keep(os.path.join(stage, 'dotnet', 'LICENSE.txt'), 'dotnet-LICENSE.txt'),
        'dotnet-notices': keep(os.path.join(stage, 'dotnet', 'ThirdPartyNotices.txt'), 'dotnet-ThirdPartyNotices.txt'),
        'rewind': keep(os.path.join(stage, 'tools', 'rewind', 'current', 'licenses', 'LICENSE.txt'), 'Rewind-LICENSE.txt'),
        'rewind-notice': keep(os.path.join(stage, 'tools', 'rewind', 'current', 'licenses', 'NOTICE.txt'), 'Rewind-NOTICE.txt'),
        'roslyn': keep(os.path.join(stage, *json.load(open(os.path.join(stage, 'release.json.tmp')))['tools']['roslyn'].split('/'), 'LICENSE.txt'), 'Roslyn-LICENSE.txt'),
        'ucl': keep(os.path.join(HERE, 'licenses', 'Unity-Companion-License-v1.4.txt'), 'Unity-Companion-License.txt'),
        'mit': keep(os.path.join(RECOMP, 'docs', 'LICENSE'), 'RETUBED-LICENSE.txt'),
        'platform-tools': keep(os.path.join(stage, 'platform-tools', 'NOTICE.txt'), 'platform-tools-NOTICE.txt'),
    }
    pk = os.path.join(stage, 'python_packages.json')
    pkgs = json.load(open(pk)) if os.path.isfile(pk) else []
    if os.path.isfile(pk):
        os.remove(pk)
    sp = os.path.join(stage, 'python', 'Lib', 'site-packages')
    lic_files = []
    if os.path.isdir(sp):
        for dn in sorted(os.listdir(sp)):
            if dn.endswith('.dist-info'):
                for dp, _, fns in os.walk(os.path.join(sp, dn)):
                    for fn in fns:
                        if re.match(r'(?i)(licen[cs]e|copying|notice|authors)', fn):
                            lic_files.append(APP + '/' + os.path.relpath(os.path.join(dp, fn), stage).replace(os.sep, '/'))
    standin = src.used_standins
    L = ['# Third-party software in this release', '']
    if standin:
        L += ['**NOT FOR RELEASE.** This folder was built with local stand-ins to check the layout:', '']
        L += [f'- {k}: {v}' for k, v in standin.items()] + ['']
    L += ['RETUBED\'s own files are under the MIT license (`LICENSE`). Everything else in this folder keeps its',
          'own license; `THIRD_PARTY/FILES.tsv` names the component and license of every file in the release (paths from',
          'the top of the release folder, where RETUBED.exe is; everything else is in its `app` folder).', '',
          '## Credits', '',
          '- Sound: a third-party audio engine and a spatial-audio plug-in, under their makers\' licenses'
          + (' (the files in app/vendor/).' if a.vendor == 'bundled' else ' (supplied by the player).'),
          '- Code recovery: Rewind IL2CPP decompiler (Apache-2.0).', '',
          '## Components', '', '| Component | Version | Where | License | License text | Source |', '|---|---|---|---|---|---|']
    rows = [
        ('Python', PINS['components']['python']['version'], 'python/', PINS['components']['python']['license'], texts['python'], src.provenance.get('python', 'local stand-in' if 'python' in standin else '')),
        ('.NET runtime', PINS['components']['dotnet']['version'], 'dotnet/', PINS['components']['dotnet']['license'], ', '.join(x for x in (texts['dotnet'], texts['dotnet-notices']) if x), src.provenance.get('dotnet', 'local stand-in' if 'dotnet' in standin else '')),
        ('Rewind', TOOL_PINS['rewind']['version'], 'tools/rewind/', 'Apache-2.0', ', '.join(x for x in (texts['rewind'], texts['rewind-notice']) if x) + ' (and app/tools/rewind/current/licenses)', src.provenance.get('rewind', '')),
        ('Roslyn (C# compiler)', '4.3.1', 'tools/roslyn/', 'MIT', texts['roslyn'] or '-', src.provenance.get('roslyn', 'local stand-in' if 'roslyn' in standin else '')),
        ('.NET Standard 2.1 reference set', '2.1.0', 'tools/netstandard-ref/', 'MIT', '-', src.provenance.get('netstandard-ref', '')),
        ('com.unity.entities (source generators, IL post-processor source)', TOOL_PINS['com.unity.entities']['version'], 'tools/unity-packages/com.unity.entities/', 'Unity Companion License', texts['ucl'], src.provenance.get('com.unity.entities', '')),
        ('com.unity.collections (IL post-processor source)', TOOL_PINS['com.unity.collections']['version'], 'tools/unity-packages/com.unity.collections/', 'Unity Companion License', texts['ucl'], src.provenance.get('com.unity.collections', '')),
        ('com.unity.nuget.mono-cecil (Mono.Cecil)', TOOL_PINS['com.unity.nuget.mono-cecil']['version'], 'tools/unity-packages/com.unity.nuget.mono-cecil/', 'Unity Companion License; Mono.Cecil MIT', texts['ucl'], src.provenance.get('com.unity.nuget.mono-cecil', '')),
        ('Unity runtime and packages (the empty player)', 'Unity 6000.3.3f1', 'player/', PINS['components']['empty-player']['license'], texts['ucl'], 'built by the project'),
    ]
    if a.vendor == 'bundled':
        rows += [('Audio engine runtime and its Unity integration (five of the files in app/vendor/)', '2.03.12', 'vendor/', 'its maker\'s end-user license', '-', 'from its maker; built by recomp/player/build_vendor.py'),
                 ('Spatial-audio plug-in (one of the files in app/vendor/)', '2.2.1', 'vendor/', 'its maker\'s license', '-', 'from its maker')]
    if os.path.isdir(os.path.join(stage, 'platform-tools')):
        pt = PINS['components']['platform-tools']
        rows.append(('Android SDK Platform-Tools (adb.exe, AdbWinApi.dll, AdbWinUsbApi.dll)', pt['version'],
                     'platform-tools/', pt['license'], texts['platform-tools'] or '-', src.provenance.get('platform-tools', '')))
    for r in rows:
        r = r[:2] + (APP + '/' + r[2],) + r[3:]
        L.append('| ' + ' | '.join(str(x or '-') for x in r) + ' |')
    L += ['', '## Python packages (app/python/Lib/site-packages)', '', '| Package | Version | License |', '|---|---|---|']
    for p in pkgs:
        lic = p['license'] if p['license'] and len(p['license']) < 60 else '; '.join(c.split('::')[-1].strip() for c in p['classifiers']) or 'see its dist-info'
        if p['name'].lower().replace('-', '_') == 'fmod_toolkit':
            lic += ' (the package carries the audio engine\'s own library, under its maker\'s end-user license)'
        L.append(f'| {p["name"]} | {p["version"]} | {lic} |')
    L += ['', 'License files of the packages: ' + ', '.join(f'`{x}`' for x in lic_files[:400]), '',
          '## Not included', '', '- The headset maker\'s haptics library (`haptics_sdk.dll`): optional; downloaded from its maker during the',
          '  build only when the player selects the option and so accepts its license agreement.',
          '- com.unity.burst: its post-processor is not run by default; not shipped.', '- No game files, keys, or saves.']
    if not os.path.isdir(os.path.join(stage, 'platform-tools')):
        L += ['- adb (Android SDK Platform-Tools): not shipped; the headset tool (RETUBED.exe --headset) tells the player',
              '  how to get it from Google and finds it in a platform-tools folder next to RETUBED.exe.']
    L += ['']
    open(os.path.join(tp, 'THIRD_PARTY.md'), 'w', encoding='utf-8', newline='\n').write('\n'.join(L))
    return tp


LISTS = ('RELEASE_FILES.tsv', 'release.json', 'release.json.tmp')    # in app/: not in the tables they make


def file_table(base, skip=LISTS):
    """(path relative to base, size, SHA-256) of every file under base, but the release's own lists (skip: paths
    relative to base)"""
    rows = []
    for dp, _, fns in os.walk(base):
        for fn in fns:
            p = os.path.join(dp, fn)
            rel = os.path.relpath(p, base).replace(os.sep, '/')
            if rel in skip:
                continue
            rows.append((rel, os.path.getsize(p), sha256_file(p)))
    return sorted(rows)


PROJECT_PAGE = 'https://github.com/cryptofyre/RETUBED-rs'
# the example folder of README.txt, in two parts: the export's leak scanner takes a drive path in the source for a leak
EXAMPLE_FOLDER = 'C:' + '\\RETUBED'


def readme_lines(version, standin=None):
    """README.txt: for a person who has never used a command line (no RecompLauncher here: its own page says that)"""
    t = [f'RETUBED {version}', '',
         'RETUBED turns your own copy of Hot Dogs, Horseshoes & Hand Grenades 2 from your Meta Quest into a PC VR game.',
         '', 'What you need:',
         '- A Meta Quest with the game installed (version v200599), started once so it has downloaded everything.',
         '- Developer mode switched on for that Quest (the RETUBED window explains how).',
         '- A USB cable that connects the Quest to this PC.',
         '- A way to play PC VR: Quest Link, Air Link, Virtual Desktop, or SteamVR.',
         '- About 15 GB of free disk space.',
         '', 'How to set it up:',
         f'1. Extract this zip into a folder with a short path, for example {EXAMPLE_FOLDER}',
         '2. Connect your Quest to this PC with the USB cable and switch the Quest on.',
         '3. Double-click RETUBED.exe and press "From my Quest". Building takes 10 to 30 minutes.',
         '', 'Next time: start Quest Link, Air Link, Virtual Desktop, or SteamVR, double-click RETUBED.exe, press Play.',
         '', 'Your saves are in your Windows user folder, under AppData\\LocalLow\\RETUBED\\RETUBED',
         'To copy the game files from the Quest again: Options in the RETUBED window, "Set up the game again".',
         '', 'A newer RETUBED: the window asks once whether it may check for updates. With a yes, an Update button',
         'appears when there is one. Or drag a new zip onto RETUBED.exe. Your saves and settings stay.',
         '', 'Your saves, PC and Quest: press Saves in the RETUBED window. It shows the save slots of both. Drag a save',
         'onto a slot of the other device to copy it there, or onto a slot of the same device to swap the two.',
         'Whatever is replaced or moved is backed up first.',
         '', 'PlayStation VR2 testers: every run with a headset writes psvr2_log.txt beside your saves (the folder named',
         'above). The Troubleshooting page (see below) says how to play the test sequence and what to send.',
         '', f'Help and news: {PROJECT_PAGE}',
         'The licenses of RETUBED and of the software it comes with are in the app folder.']
    if standin:
        t = ['NOT FOR RELEASE: built with local stand-ins (' + ', '.join(standin) + ').', ''] + t
    return t


def write_readme(top, a, standin):
    open(os.path.join(top, 'README.txt'), 'w', encoding='utf-8', newline='\r\n').write(
        '\n'.join(readme_lines(a.version, standin)) + '\n')


def write_manifests(top, a):
    """app/recomplauncher.json; with --launcher-manifest-at-root also the same file at the top of the zip, where
    RecompLauncher reads it (its program RETUBED.exe and its {install}/{data} paths are relative to the top: the same
    text works in both places)"""
    m = manifest(a)
    places = [os.path.join(top, APP)] + ([top] if a.launcher_manifest_at_root else [])
    for d in places:
        with open(os.path.join(d, 'recomplauncher.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(m, f, indent=2, ensure_ascii=False)
    return m


def layout_check(top):
    """what a person sees after Extract All: RETUBED.exe, README.txt and app/ (recomplauncher.json
    too with --launcher-manifest-at-root); app/ has release.json and the converter. Returns a list of problems."""
    problems = []
    names = set(os.listdir(top))
    want = {'RETUBED.exe', 'README.txt', APP}
    extra = names - want - {'recomplauncher.json'}
    if want - names:
        problems.append('missing at the top: ' + ', '.join(sorted(want - names)))
    if extra:
        problems.append('more than RETUBED.exe, README.txt and app at the top: ' + ', '.join(sorted(extra)))
    app = os.path.join(top, APP)
    for need in ('release.json', 'RELEASE_FILES.tsv', 'recomplauncher.json', 'RETUBED-headset.cmd', 'LICENSE',
                 'NOTICE.md', os.path.join('converter', 'recomp', 'release', 'rl_build.py'),
                 os.path.join('converter', 'recomp', 'release', 'first_run.py'),
                 os.path.join('converter', 'recomp', 'release', 'gui.py'),
                 os.path.join('converter', 'recomp', 'release', 'update.py'),
                 os.path.join('converter', 'recomp', 'headset.py'), os.path.join('python', 'python.exe')):
        if not os.path.isfile(os.path.join(app, need)):
            problems.append(f'app/{need.replace(os.sep, "/")} is missing')
    return problems


def scan(stage, out):
    """the export leak scanner over the converter part (the only part that is RETUBED source)"""
    js = os.path.join(out, 'scan_converter.json')
    r = subprocess.run([sys.executable, os.path.join(RECOMP, 'export', 'scan_public.py'), os.path.join(stage, 'converter'),
                        '--json', js], capture_output=True, encoding='utf-8', errors='replace')
    open(os.path.join(out, 'scan_converter.txt'), 'w', encoding='utf-8').write(r.stdout + r.stderr)
    try:
        findings = json.load(open(js, encoding='utf-8'))
    except (OSError, ValueError):
        findings = None
    n = len(findings) if isinstance(findings, list) else (len(findings.get('findings', [])) if isinstance(findings, dict) else '?')
    log(f'leak scanner on app/converter/: exit {r.returncode}, {n} findings (report {js})')
    return r.returncode, findings


def zip_names(top):
    """every file of the release folder as it goes into the zip (no folder around them), the lists last"""
    lists = [f'{APP}/{n}' for n in LISTS[:2]]
    names = [r for r, _, _ in file_table(top, skip=lists + [f'{APP}/{LISTS[2]}'])]
    return sorted(names) + [n for n in lists if os.path.isfile(os.path.join(top, *n.split('/')))]


def make_zip(top, path):
    tmp = path + '.part'
    with zipfile.ZipFile(tmp, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for rel in zip_names(top):
            info = zipfile.ZipInfo(rel, ZIP_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            with open(os.path.join(top, *rel.split('/')), 'rb') as f:
                z.writestr(info, f.read(), compresslevel=6)
    os.replace(tmp, path)


def categories(top):
    sizes = {}
    for dp, _, fns in os.walk(top):
        for fn in fns:
            rel = os.path.relpath(os.path.join(dp, fn), top).replace(os.sep, '/')
            if rel.startswith(APP + '/'):
                rel = rel[len(APP) + 1:]
            parts = rel.split('/')
            cat = '/'.join(parts[:2]) if parts[0] in ('tools', 'python') and len(parts) > 2 else (parts[0] if len(parts) > 1 else '(top level)')
            if rel.startswith('python/Lib/site-packages/'):
                cat = 'python/site-packages'
            elif rel.startswith('python/'):
                cat = 'python (runtime + standard library)'
            s = sizes.setdefault(cat, [0, 0])
            s[0] += 1
            s[1] += os.path.getsize(os.path.join(dp, fn))
    return sizes


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], usage=__doc__)
    ap.add_argument('--version', required=True)
    ap.add_argument('--out', required=True)
    ap.add_argument('--player', required=True, help='the empty player folder (vendor strip)')
    ap.add_argument('--vendor-dir', help='the built vendor folder (recomp/player/build_vendor.py output) for --vendor bundled')
    ap.add_argument('--vendor', choices=['bundled', 'supplied'], default='bundled')
    ap.add_argument('--bootstrap-cache', help='recomp/bootstrap.py cache: rewind, netstandard-ref, unity-packages, roslyn')
    ap.add_argument('--cache', help='downloaded archives (python embed zip, dotnet runtime zip, nupkgs, wheels/)')
    ap.add_argument('--fetch', action='store_true', help='download what is missing from the pinned URLs')
    ap.add_argument('--local', action='append', default=[], help='NAME=PATH: an archive or unpacked folder')
    ap.add_argument('--standin', action='append', default=[], help='NAME=PATH: a local installation (NOT FOR RELEASE)')
    ap.add_argument('--repo', help='owner/name of the project repository (recomplauncher.json "repo")')
    ap.add_argument('--hook', help='a command run with the unpacked release folder as its last argument before the '
                    'file tables are written and the zip is made')
    ap.add_argument('--no-zip', action='store_true')
    ap.add_argument('--no-scan', action='store_true')
    ap.add_argument('--platform-tools', action=argparse.BooleanOptionalAction, default=True,
                    help="carry Google's adb in app/platform-tools/ for the headset tool (pinned; on by default, "
                         "--no-platform-tools leaves it out)")
    ap.add_argument('--launcher-manifest-at-root', action='store_true',
                    help='also put recomplauncher.json at the top of the zip, next to RETUBED.exe (for when the '
                         'project is listed in RecompLauncher); by default it is only in app/')
    ap.add_argument('--rust-gui', help='copy a pre-built native Rust retubed-gui.exe as RETUBED.exe instead of '
                                       'compiling Retubed.cs with Roslyn')
    ap.add_argument('--rust-recomp', help='copy a pre-built native Rust retubed-recomp.exe into app/')
    ap.add_argument('--make-setup', action='store_true',
                    help='also build RETUBED-Setup-v<version>-Windows-x64.exe via recomp-rs/installer/build_setup.py')
    a = ap.parse_args(argv)
    if not re.match(r'^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$', a.version):
        raise SystemExit('--version: like 0.1.0')
    if a.vendor == 'bundled' and not a.vendor_dir:
        raise SystemExit('--vendor bundled needs --vendor-dir')
    t0 = time.time()
    out = os.path.abspath(a.out)
    name = f'RETUBED-v{a.version}-Windows-x64'
    top = os.path.join(out, name)          # the unpacked zip: RETUBED.exe, README.txt, app/
    if os.path.exists(top):
        shutil.rmtree(top)
    stage = os.path.join(top, APP)         # everything else
    os.makedirs(stage)
    src = Sources(a)
    place_converter(stage)
    place_python(src, stage)
    place_dotnet(src, stage)
    tools = place_tools(src, stage)
    place_player(src, stage)
    if a.vendor == 'bundled':
        place_vendor(src, stage)
    if a.platform_tools:
        place_platform_tools(src, stage)
    write_headset_cmd(stage)
    layout ={'python': 'python', 'dotnet': 'dotnet', 'converter': 'converter',
              'player': PINS['components']['empty-player']['dest'], 'vendor': 'vendor'}
    xr_layer = place_xr_layer(stage)
    if xr_layer:
        layout['xr_layer'] = xr_layer
    with open(os.path.join(RECOMP, 'supported.json'), encoding='utf-8') as f:
        game_build = json.load(f)['game']['build']     # the one game build this release converts
    rel = {'name': 'RETUBED', 'version': a.version, 'game_build': game_build, 'vendor': a.vendor, 'layout': layout,
           'tools': tools, 'files': 'RELEASE_FILES.tsv', 'built': time.strftime('%Y-%m-%d')}
    json.dump(rel, open(os.path.join(stage, 'release.json.tmp'), 'w'), indent=1)
    if a.rust_recomp:
        src_recomp = os.path.abspath(a.rust_recomp)
        if not os.path.isfile(src_recomp):
            raise SystemExit(f'--rust-recomp: {src_recomp} not found')
        dst_recomp = os.path.join(stage, 'retubed-recomp.exe')
        shutil.copy2(src_recomp, dst_recomp)
        rel['native_recomp'] = 'retubed-recomp.exe'
        log(f'retubed-recomp.exe: {os.path.getsize(dst_recomp):,} bytes (native Rust)')
    if a.rust_gui:
        src_gui = os.path.abspath(a.rust_gui)
        if not os.path.isfile(src_gui):
            raise SystemExit(f'--rust-gui: {src_gui} not found')
        dst_gui = os.path.join(top, 'RETUBED.exe')
        shutil.copy2(src_gui, dst_gui)
        log(f'RETUBED.exe: {os.path.getsize(dst_gui):,} bytes (native Rust GUI)')
    else:
        compile_launcher(stage, tools, top)
    write_manifests(top, a)
    shutil.copy2(os.path.join(RECOMP, 'docs', 'LICENSE'), os.path.join(stage, 'LICENSE'))
    shutil.copy2(os.path.join(RECOMP, 'docs', 'NOTICE.md'), os.path.join(stage, 'NOTICE.md'))
    write_readme(top, a, src.used_standins)
    write_notices(src, stage, a)
    os.remove(os.path.join(stage, 'release.json.tmp'))
    # the license of every file of the zip (paths from its top: RETUBED.exe, README.txt, app/...)
    rows = file_table(top, skip=[f'{APP}/{n}' for n in LISTS])
    with open(os.path.join(stage, 'THIRD_PARTY', 'FILES.tsv'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('path\tcomponent\tlicense\n')
        for r_, _, _ in rows:
            c = component_of(r_)
            f.write(f'{r_}\t{c}\t{license_of(c)}\n')
    if a.hook:
        # a local step on the finished folder (signing, ...): the tables below describe its result
        import shlex
        r = subprocess.run(shlex.split(a.hook, posix=(os.name != 'nt')) + [top])
        if r.returncode:
            raise SystemExit(f'--hook failed (exit {r.returncode})')
    # size and SHA-256 of every file in app/ (paths relative to app/, rl_build.py's --install); RETUBED.exe and
    # README.txt are outside: the program checking them is RETUBED.exe's own child, and README.txt is the person's
    rows = file_table(stage)
    table = 'path\tsize\tsha256\n' + ''.join(f'{r_}\t{s}\t{h}\n' for r_, s, h in rows)
    open(os.path.join(stage, 'RELEASE_FILES.tsv'), 'w', encoding='utf-8', newline='\n').write(table)
    rel['build_id'] = hashlib.sha256(table.encode('utf-8')).hexdigest()
    rel['launcher'] = {'program': '../RETUBED.exe', 'sha256': sha256_file(os.path.join(top, 'RETUBED.exe'))}
    if src.used_standins:
        rel['not_for_release'] = src.used_standins
    json.dump(rel, open(os.path.join(stage, 'release.json'), 'w', encoding='utf-8', newline='\n'), indent=1)
    problems = layout_check(top)
    if problems:
        raise SystemExit('release layout: ' + '; '.join(problems))
    if not a.no_scan:
        scan(stage, out)
    cats = categories(top)
    total = sum(v[1] for v in cats.values())
    log(f'\nrelease folder {top}: {sum(v[0] for v in cats.values())} files, {total / 2**20:,.1f} MB '
        f'(top level: {", ".join(sorted(os.listdir(top)))})')
    for k, (n, s) in sorted(cats.items(), key=lambda kv: -kv[1][1]):
        log(f'  {k:42s} {n:6d} files {s / 2**20:10,.1f} MB')
    if not a.no_zip:
        zp = os.path.join(out, name + '.zip')
        make_zip(top, zp)
        log(f'zip {zp}: {os.path.getsize(zp) / 2**20:,.1f} MB, SHA-256 {sha256_file(zp)}')
        # what RETUBED.exe --update reads from the release page (update.py): upload it beside the zip
        feed = {'name': 'RETUBED', 'version': a.version, 'game_build': game_build, 'build_id': rel['build_id'],
                'built': rel['built'], 'zip': os.path.basename(zp), 'size': os.path.getsize(zp), 'sha256': sha256_file(zp),
                # what is new, from the changelog as it is in the release (after --hook): shown with the update question
                'notes': changelog_notes(os.path.join(stage, 'converter', 'docs', 'CHANGELOG.md'), a.version)}
        with open(os.path.join(out, UPDATE_FEED), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(feed, f, indent=1)
        log(f'{UPDATE_FEED}: version {a.version} for game build {game_build} (upload it to the release with the zip)')
    if a.make_setup:
        setup_script = os.path.join(ROOT, 'recomp-rs', 'installer', 'build_setup.py')
        cmd = [sys.executable, setup_script, '--release-dir', top, '--version', a.version, '--out', out, '--skip-cargo']
        r = subprocess.run(cmd)
        if r.returncode:
            raise SystemExit(f'setup installer build failed (exit {r.returncode})')
    if src.used_standins:
        log('NOT FOR RELEASE (stand-ins): ' + '; '.join(f'{k}: {v}' for k, v in src.used_standins.items()))
    log(f'done in {time.time() - t0:.0f} s')
    return 0


if __name__ == '__main__':
    sys.exit(main())
