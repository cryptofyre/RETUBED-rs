"""Find the .NET runtime and a Roslyn csc, and build our small helper tools (recomp/tools/*.cs) with them.

No .NET SDK is needed: csc.dll (from the Microsoft.Net.Compilers.Toolset NuGet package, or any Roslyn csc.dll) runs on the
shared runtime, and the helper tools are compiled against the runtime's own assemblies.
"""
import json
import os
import re
import shutil
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS_SRC = os.path.normpath(os.path.join(HERE, '..', 'tools'))


def runtimes():
    """{major: (version, dir)} of installed Microsoft.NETCore.App runtimes (highest patch per major)."""
    try:
        out = subprocess.run(['dotnet', '--list-runtimes'], capture_output=True, encoding='utf-8', errors='replace', check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return {}
    res = {}
    for line in out.splitlines():
        m = re.match(r'Microsoft\.NETCore\.App (\d+)\.(\d+)\.(\d+)\S* \[(.+)\]', line.strip())
        if not m:
            continue
        ver = tuple(int(x) for x in m.groups()[:3])
        d = os.path.join(m.group(4), '.'.join(str(x) for x in ver))
        if ver[0] not in res or res[ver[0]][0] < ver:
            res[ver[0]] = (ver, d)
    return res


def csc_runtime_major(csc):
    """The .NET major version a csc.dll asks for (its csc.runtimeconfig.json), or None."""
    rc = os.path.join(os.path.dirname(csc), 'csc.runtimeconfig.json')
    try:
        v = json.load(open(rc, encoding='utf-8'))['runtimeOptions']['framework']['version']
        return int(v.split('.')[0])
    except (OSError, KeyError, ValueError):
        return None


def find_csc(roslyn):
    """csc.dll inside a Roslyn folder: an unpacked Microsoft.Net.Compilers.Toolset package, its tasks/netcore/bincore,
    or a folder that holds csc.dll itself."""
    for rel in ('csc.dll', os.path.join('bincore', 'csc.dll'), os.path.join('tasks', 'netcore', 'bincore', 'csc.dll')):
        p = os.path.join(roslyn, rel)
        if os.path.isfile(p):
            return os.path.abspath(p)
    raise SystemExit(f'no csc.dll under {roslyn} (expected an unpacked Microsoft.Net.Compilers.Toolset package)')


def check_csc(csc):
    need = csc_runtime_major(csc)
    have = runtimes()
    if need and not any(m >= need for m in have):
        raise SystemExit(f'{csc} needs the .NET {need} runtime (or newer); installed: {sorted(have) or "none"}')
    return need, have


def build_tool(name, csc, out_dir, extra_refs=(), src=None, target='exe', netstandard=None):
    """Compile recomp/tools/<name>.cs (or src, relative to recomp/tools) into out_dir/<name>.dll (+ runtimeconfig for an
    exe); return the dll path. Rebuilt only when the source or the command line changed."""
    src = os.path.join(TOOLS_SRC, src or name + '.cs')
    os.makedirs(out_dir, exist_ok=True)
    dll = os.path.join(out_dir, name + '.dll')
    have = runtimes()
    if not have:
        raise SystemExit('no .NET runtime found (dotnet --list-runtimes)')
    major = max(have)
    ver, rdir = have[major]
    refs = [os.path.join(rdir, n + '.dll') for n in (
        'System.Private.CoreLib', 'System.Runtime', 'System.Console', 'System.Collections', 'System.Collections.Immutable',
        'System.Linq', 'System.Reflection.Metadata', 'System.IO.MemoryMappedFiles', 'netstandard',
        'System.Runtime.Loader')]
    refs += list(extra_refs)
    if netstandard:
        # a library other .NET Standard code references (our stand-ins for Unity's editor assemblies): compiled
        # against netstandard.dll only, so it works in the editor-free post-processor host and as a compile reference
        refs = [netstandard] + list(extra_refs)
    rsp = os.path.join(out_dir, name + '.rsp')
    lines = ['-nologo', '-nostdlib+', '-optimize+', '-deterministic', '-langversion:latest', f'-target:{target}',
             f'-out:"{dll}"'] + [f'-r:"{r}"' for r in refs if os.path.exists(r)] + [f'"{src}"']
    text = '\n'.join(lines) + '\n'
    if (os.path.exists(dll) and os.path.getmtime(dll) >= os.path.getmtime(src) and os.path.exists(rsp)
            and open(rsp, encoding='utf-8').read() == text):
        return dll
    open(rsp, 'w', encoding='utf-8').write(text)
    r = subprocess.run(['dotnet', csc, '-noconfig', '@' + rsp], capture_output=True, encoding='utf-8', errors='replace')
    if r.returncode:
        raise SystemExit(f'building {name} failed:\n{r.stdout}{r.stderr}')
    if target != 'exe':
        return dll
    json.dump({'runtimeOptions': {'tfm': f'net{major}.0', 'rollForward': 'Major',
                                  'framework': {'name': 'Microsoft.NETCore.App', 'version': f'{major}.0.0'}}},
              open(os.path.join(out_dir, name + '.runtimeconfig.json'), 'w', encoding='utf-8'), indent=1)
    return dll
