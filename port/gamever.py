"""Which game build the port works on, and where that build's inputs live.

The build is named by its Android versionCode (e.g. 'v200609'). Selected by the PORT_GAME_VERSION
environment variable, else by port/GAME_VERSION, else runtime/supported.json (or recomp/supported.json),
else 'v200609'.

    import sys, os; sys.path.insert(0, os.path.join(<repo root>, 'port')); import gamever
    gamever.REWIND_OUT   _analysis/<ver>/rewind_out   (Rewind's decompile of the game assemblies: src/, assemblies/)
    gamever.GAME_BIN     _analysis/game_<ver>         (libil2cpp.so + global-metadata.dat)
    gamever.APK, gamever.CONTAINER                    (the APK and footlong.base.hdog content container)
"""
import json
import os

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
LEGACY = 'v200551'
DEFAULT_VERSION = 'v200609'


def _version():
    v = os.environ.get('PORT_GAME_VERSION')
    if v:
        return v.strip()
    try:
        v = open(os.path.join(ROOT, 'port', 'GAME_VERSION'), encoding='utf-8').read().strip()
        if v:
            return v
    except FileNotFoundError:
        pass
    for rel in (os.path.join('runtime', 'supported.json'), os.path.join('recomp', 'supported.json')):
        try:
            data = json.load(open(os.path.join(ROOT, rel), encoding='utf-8'))
            build = (data.get('game') or {}).get('build')
            if build:
                return str(build).strip()
        except (FileNotFoundError, json.JSONDecodeError, OSError):
            pass
    return DEFAULT_VERSION


VERSION = _version()
if VERSION == LEGACY:
    REWIND_OUT = os.path.join(ROOT, '_analysis', 'rewind_out')
    GAME_BIN = os.path.join(ROOT, '_analysis', 'game')
    GAME_FILES = os.path.join(ROOT, 'game files')
else:
    REWIND_OUT = os.path.join(ROOT, '_analysis', VERSION, 'rewind_out')
    GAME_BIN = os.path.join(ROOT, '_analysis', 'game_' + VERSION)
    GAME_FILES = os.path.join(ROOT, VERSION)
APK = os.path.join(GAME_FILES, 'com.rustltd.h3vr2.apk')
CONTAINER = os.path.join(GAME_FILES, 'com.rustltd.h3vr2', 'footlong.base.hdog')
LIBIL2CPP = os.path.join(GAME_BIN, 'libil2cpp.so')
METADATA = os.path.join(GAME_BIN, 'global-metadata.dat')

if __name__ == '__main__':
    for k in ('VERSION', 'REWIND_OUT', 'GAME_BIN', 'APK', 'CONTAINER'):
        v = globals()[k]
        print(f'{k:10} {v}' + ('' if k == 'VERSION' or os.path.exists(v) else '   (missing)'))
