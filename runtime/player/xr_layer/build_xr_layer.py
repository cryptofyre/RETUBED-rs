"""Build the RETUBED OpenXR API layer (retubed_xr_layer.dll, with its manifest) using MSVC's compiler and linker.

  python recomp/player/xr_layer/build_xr_layer.py --out <folder> [--check] [--loader <openxr_loader.dll>]

--out      where retubed_xr_layer.dll and XR_APILAYER_RETUBED_vulkan_start.json go (the two files the game folder
           needs), with the stand-in runtime used by the checks; build output never goes into the source tree
--check    then check the built layer without the game, a headset, or a VR runtime:
             standin_check.py plays the OpenXR loader and a stand-in runtime itself;
             loader_check.py (only with --loader) runs the real OpenXR loader, the game's openxr_loader.dll, against
             the stand-in runtime (standin\\standin_runtime.dll), in a child process whose environment names only the stand-in
--loader   the game's openxr_loader.dll (RETUBED_Data\\Plugins\\x86_64 in a game folder) for loader_check.py
--game     a game folder: the two files then go to <game>\\xr_layer (assemble.place_xr_layer), the folder made anew

The layer uses neither the C runtime nor the Windows headers, so only cl.exe, link.exe, and the Windows SDK's
kernel32.lib are needed (found under Program Files; vcvars is not used; nothing is installed).
Exit code 0 on success, 1 on a build or check failure, 3 when the tools are not found.
"""
import argparse
import contextlib
import glob
import io
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
MANIFEST = 'XR_APILAYER_RETUBED_vulkan_start.json'
DLL = 'retubed_xr_layer.dll'
LAYER = 'XR_APILAYER_RETUBED_vulkan_start'
STANDIN_RUNTIME_JSON = '{"file_format_version": "1.0.0", "runtime": {"name": "RETUBED stand-in runtime", ' \
                       '"library_path": "./standin_runtime.dll"}}\n'


def _version_key(name):
    return [int(p) if p.isdigit() else 0 for p in name.split('.')]


def find_msvc_bin():
    """the newest MSVC Hostx64\\x64 folder that has cl.exe and link.exe, or None"""
    roots = [r for r in (os.environ.get('ProgramFiles'), os.environ.get('ProgramFiles(x86)')) if r]
    hits = []
    for r in roots:
        for d in glob.glob(os.path.join(r, 'Microsoft Visual Studio', '*', '*', 'VC', 'Tools', 'MSVC', '*')):
            b = os.path.join(d, 'bin', 'Hostx64', 'x64')
            if os.path.isfile(os.path.join(b, 'cl.exe')) and os.path.isfile(os.path.join(b, 'link.exe')):
                hits.append((_version_key(os.path.basename(d)), b))
    return max(hits)[1] if hits else None


def find_kernel32_lib_dir():
    """the newest Windows 10/11 SDK um\\x64 folder with kernel32.lib, or None"""
    pf86 = os.environ.get('ProgramFiles(x86)')
    if not pf86:
        return None
    hits = [os.path.dirname(p) for p in glob.glob(os.path.join(pf86, 'Windows Kits', '10', 'Lib', '*', 'um', 'x64', 'kernel32.lib'))]
    hits.sort(key=lambda p: _version_key(p.split(os.sep)[-3]))
    return hits[-1] if hits else None


def compile_dll(msvc, sdk, src, out, name):
    obj = os.path.join(out, name + '.obj')
    env = dict(os.environ)
    env['PATH'] = msvc + os.pathsep + env.get('PATH', '')
    for k in ('CL', '_CL_', 'LINK', '_LINK_'):
        env.pop(k, None)
    # /Zl: no default C runtime library; /GS-: no security cookie (it needs the C runtime); /Gs: no stack probes
    cc = [os.path.join(msvc, 'cl.exe'), '/nologo', '/c', '/O1', '/W4', '/WX', '/GS-', '/Gs1000000', '/Zl', '/TC',
          '/Fo' + obj, src]
    ln = [os.path.join(msvc, 'link.exe'), '/nologo', '/DLL', '/NODEFAULTLIB', '/ENTRY:DllEntry', '/MACHINE:X64',
          '/DYNAMICBASE', '/NXCOMPAT', '/OPT:REF', '/LIBPATH:' + sdk, '/OUT:' + os.path.join(out, name + '.dll'),
          '/IMPLIB:' + os.path.join(out, name + '.lib'), obj, 'kernel32.lib']
    for cmd in (cc, ln):
        r = subprocess.run(cmd, env=env, cwd=out, capture_output=True, text=True)
        if r.returncode:
            sys.stdout.write(r.stdout + r.stderr)
            print('build failed:', os.path.basename(cmd[0]), name, 'exit', r.returncode)
            return False
    for ext in ('.obj', '.lib', '.exp'):
        try:
            os.remove(os.path.join(out, name + ext))
        except OSError:
            pass
    return True


def build(out):
    msvc, sdk = find_msvc_bin(), find_kernel32_lib_dir()
    if not msvc or not sdk:
        print('tools not found: ' + ', '.join(n for n, v in (('MSVC cl.exe/link.exe', msvc), ('Windows SDK kernel32.lib', sdk)) if not v))
        return 3
    os.makedirs(out, exist_ok=True)
    if not compile_dll(msvc, sdk, os.path.join(HERE, 'retubed_xr_layer.c'), out, 'retubed_xr_layer'):
        return 1
    # the stand-in runtime goes in a subfolder: the loader reads every .json in XR_API_LAYER_PATH as a layer manifest
    standin = os.path.join(out, 'standin')
    os.makedirs(standin, exist_ok=True)
    if not compile_dll(msvc, sdk, os.path.join(HERE, 'standin_runtime.c'), standin, 'standin_runtime'):
        return 1
    shutil.copyfile(os.path.join(HERE, MANIFEST), os.path.join(out, MANIFEST))
    with open(os.path.join(standin, 'standin_runtime.json'), 'w', encoding='utf-8') as f:
        f.write(STANDIN_RUNTIME_JSON)
    print('built:', os.path.join(out, DLL))
    return 0


def build_quietly(out, build_fn=None):
    """build(out) with its output kept back, for the callers that go on without the layer (build_release.py,
    convert.py): (True, '') when the layer's two files are in out, else (False, why), why being the last line the
    build printed. build_fn: stands in for build in the tests."""
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        rc = (build_fn or build)(out)
    if rc != 0:
        lines = buf.getvalue().strip().splitlines()
        return False, lines[-1] if lines else f'exit {rc}'
    if not all(os.path.isfile(os.path.join(out, f)) for f in (DLL, MANIFEST)):
        return False, 'its files are missing after the build'
    return True, ''


def _clean_env(out, log_name):
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(('RETUBED_XR_LAYER_', 'XR_', 'DISABLE_XR_APILAYER'))}
    env['RETUBED_XR_LAYER_LOG'] = os.path.join(out, log_name)
    try:
        os.remove(env['RETUBED_XR_LAYER_LOG'])
    except OSError:
        pass
    return env


def check(out, loader=None):
    bad = 0
    for mode in ('fixed', 'unfixed', 'nonvulkan'):
        env = _clean_env(out, f'standin_{mode}.txt')
        if mode == 'unfixed':
            env['RETUBED_XR_LAYER_REFUSE_FIRST'] = '0'
        r = subprocess.run([sys.executable, '-I', os.path.join(HERE, 'standin_check.py'), os.path.join(out, DLL), mode],
                           env=env, capture_output=True, text=True, timeout=120)
        sys.stdout.write(r.stdout + r.stderr)
        bad += r.returncode != 0
    if loader:
        for mode in ('refuse', 'passthrough'):
            env = _clean_env(out, f'loader_{mode}.txt')
            env['XR_RUNTIME_JSON'] = os.path.join(out, 'standin', 'standin_runtime.json')   # this child process only
            env['XR_API_LAYER_PATH'] = out
            env['XR_ENABLE_API_LAYERS'] = LAYER
            # this PC's implicit layers stay out of the check (each layer's own documented switch)
            env['DISABLE_XR_APILAYER_VIRTUALDESKTOP_OCULUS_COMPATIBILITY'] = '1'
            if mode == 'passthrough':
                env['RETUBED_XR_LAYER_REFUSE_FIRST'] = '0'
            r = subprocess.run([sys.executable, '-I', os.path.join(HERE, 'loader_check.py'), out, os.path.abspath(loader), mode],
                               env=env, capture_output=True, text=True, timeout=120)
            sys.stdout.write(r.stdout + r.stderr)
            bad += r.returncode != 0
    else:
        print('loader check skipped (no --loader)')
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--out', required=True)
    ap.add_argument('--check', action='store_true')
    ap.add_argument('--loader')
    ap.add_argument('--game', help='a game folder: after the build (and the checks), its two files go to <game>\\xr_layer')
    a = ap.parse_args()
    out = os.path.abspath(a.out)
    rc = build(out)
    if rc == 0 and a.check:
        rc = check(out, a.loader)
    if rc == 0 and a.game:
        sys.path.insert(0, os.path.dirname(HERE))
        import assemble
        placed = assemble.place_xr_layer(out, os.path.abspath(a.game))
        print('placed:', ', '.join(os.path.join(a.game, assemble.XR_LAYER_DIR, f) for f in placed))
    return rc


if __name__ == '__main__':
    sys.exit(main())
