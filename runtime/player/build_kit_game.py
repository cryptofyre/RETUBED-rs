"""Compile the kit's game-facing assembly PortTest.Game.dll (port/unity_test_kit/Assets/PortTest/Game/*.cs: the boot,
the Recomp settings pages, spectator camera, probes) against the converter's game DLLs - no Unity editor.

    python build_kit_game.py --player <empty player *_Data/Managed> --dlls <converter's game DLLs> --out <dir>
                             --roslyn <folder with csc.dll> [--kit port/unity_test_kit] [--vendor <dir with FMODUnity*.dll>]
                             [--compare <a Unity-built PortTest.Game.dll>]

PortTest.Game is our code, but it references the game's assemblies, so it cannot be in the public empty player; the
converter builds it next to the game DLLs and assemble.py adds it like them. Compiler settings: the same defines and
options as recomp/assemblies.json (wp-pipeline's description of Unity 6000.3.3f1's player compile); references: every
DLL in the player's Managed folder, the game DLLs, the vendor managed DLLs (FMODUnity), as PortTest.Game.asmdef names
them (checked). No source generator or IL post-processing is needed: the kit's Game code has no ISystem, job or
[BurstCompile] (checked by this tool).
--compare: type and method lists against a Unity-built PortTest.Game.dll (pe_meta.py), as proof.
"""
import os, re, sys, json, glob, argparse, subprocess
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
sys.path.insert(0, HERE); sys.path.insert(0, os.path.join(HERE, '..'))
from pe_meta import Assembly
from recomplib import compile as C, dotnet

NAME = 'PortTest.Game'
FORBIDDEN = re.compile(r'\[BurstCompile|:\s*ISystem\b|IJobEntity|IJobChunk|SystemAPI\.')


def surface(path):
    a = Assembly.load(path)
    owner = a._method_owner()
    types = set('.'.join(x for x in t if x) for t in a.types())
    methods = set()
    for m in range(1, a.count(0x06) + 1):
        t = owner.get(m)
        methods.add(('.'.join(x for x in a.typedef_name(t) if x) if t else '<module>', a.string(a.row(0x06, m)[3])))
    return types, methods


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--player', required=True); ap.add_argument('--dlls', required=True); ap.add_argument('--out', required=True)
    ap.add_argument('--roslyn', required=True); ap.add_argument('--kit', default=os.path.join(ROOT, 'port', 'unity_test_kit'))
    ap.add_argument('--vendor'); ap.add_argument('--compare')
    a = ap.parse_args()
    src_dir = os.path.join(a.kit, 'Assets', 'PortTest', 'Game')
    asmdef = json.load(open(os.path.join(src_dir, NAME + '.asmdef'), encoding='utf-8-sig'))
    srcs = sorted(glob.glob(os.path.join(src_dir, '**', '*.cs'), recursive=True),
                  key=lambda p: os.path.relpath(p, src_dir).replace(os.sep, '/').upper())
    bad = [os.path.basename(s) for s in srcs if FORBIDDEN.search(open(s, encoding='utf-8-sig').read())]
    if bad: sys.exit(f'{NAME}: needs source generators / IL post-processing now ({", ".join(bad)}): extend this tool')
    dirs = [os.path.abspath(d) for d in (a.dlls, a.vendor) if d] + [os.path.abspath(a.player)]
    refs, seen = [], set()
    for d in dirs:
        for f in sorted(glob.glob(os.path.join(d, '*.dll'))):
            n = os.path.splitext(os.path.basename(f))[0]
            if n == NAME or n in seen: continue
            try:
                Assembly.load(f)
            except Exception:
                continue   # native
            seen.add(n); refs.append((n, f, 'ref'))
    missing = [r for r in asmdef['references'] if r not in seen]
    if missing: sys.exit(f'{NAME}.asmdef references not found in --dlls / --vendor / --player: {missing}')
    desc = C.load_description()
    entry = {'name': NAME, 'references': [], 'generators': []}
    os.makedirs(a.out, exist_ok=True)
    out_dll = os.path.join(os.path.abspath(a.out), NAME + '.dll')
    rsp = os.path.join(a.out, NAME + '.rsp')
    open(rsp, 'w', encoding='utf-8').write(C.response_file(desc, entry, srcs, out_dll, refs, []))
    csc = dotnet.find_csc(a.roslyn); dotnet.check_csc(csc)
    r = subprocess.run(['dotnet', csc, '-noconfig', '@' + rsp], capture_output=True, text=True)
    errs = [l for l in (r.stdout + r.stderr).splitlines() if ': error ' in l]
    if r.returncode or errs:
        print('\n'.join(errs[:40]) or r.stdout + r.stderr); sys.exit(f'{NAME}: compile failed ({len(errs)} errors)')
    print(f'{NAME}: {len(srcs)} files -> {out_dll} ({os.path.getsize(out_dll):,} bytes); {len(refs)} references')
    if a.compare:
        t1, m1 = surface(out_dll); t2, m2 = surface(a.compare)
        # Unity's MonoScript table generator and ILPP add their own types (UnitySourceGenerated..., AssemblyTypeRegistry ...);
        # compiler-generated names (<...>, display classes, state machines) are numbered by source position
        gen = lambda s: {x for x in s if any(k in str(x) for k in ('UnitySourceGenerated', '__', 'CodeGeneratedRegistry', '<'))}
        dt = sorted((t1 ^ t2) - gen(t1 ^ t2)); dm = sorted((m1 ^ m2) - gen(m1 ^ m2))
        print(f'compare with {a.compare}: types {len(t1)} vs {len(t2)}, methods {len(m1)} vs {len(m2)}; '
              f'differences outside Unity-generated code: {len(dt)} types, {len(dm)} methods')
        for x in dt[:10]: print('   type', x, 'only in', 'ours' if x in t1 else 'Unity\'s')
        for x in dm[:10]: print('   method', x, 'only in', 'ours' if x in m1 else 'Unity\'s')


if __name__ == '__main__':
    main()
