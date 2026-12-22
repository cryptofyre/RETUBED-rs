"""Compile one recovered assembly with Roslyn csc from a checked-in description (recomp/assemblies.json), no Unity editor.

The description gives defines, options, generator groups and the simple names of referenced assemblies. A reference
name is resolved, in order, against: the assemblies compiled earlier in the same run, a list of extra folders (the
stub assemblies recovered from the APK), the player's Managed folder. Names a Mono player does not have are the .NET
Standard facade shims Unity's editor passes (System.Runtime, System.Collections, ...); their types live in the player's
mscorlib / netstandard, so they are skipped.
"""
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
DESCRIPTION = os.path.normpath(os.path.join(HERE, '..', 'assemblies.json'))
ERR = re.compile(r'^(.+?)\((\d+),(\d+)\): error ([A-Z]+\d+): (.*)$')   # same pattern as _analysis/compile_gate/ugate.py
# always referenced from the player (Unity passes the netstandard 2.1 reference set instead)
CORE = ['mscorlib', 'netstandard', 'System', 'System.Core']
GEN_FILES = {
    'unity': ['Unity.Properties.SourceGenerator.dll', 'Unity.SourceGenerators.dll', 'Unity.UIToolkit.SourceGenerator.dll'],
    'entities': ['AspectGenerator.dll', 'Common.dll', 'JobEntityGenerator.dll', 'SystemGenerator.Common.dll',
                 'SystemGenerator.dll', 'SystemGenerator.EntityQueryBulkOperations.dll', 'SystemGenerator.LambdaJobs.dll',
                 'SystemGenerator.SystemAPI.dll', 'SystemGenerator.SystemAPI.Query.dll',
                 'SystemGenerator.SystemAPI.QueryBuilder.dll', 'Unity.Entities.Analyzer.CodeFixes.dll',
                 'Unity.Entities.Analyzer.dll'],
}


def load_description(path=None):
    with open(path or DESCRIPTION, encoding='utf-8') as f:
        d = json.load(f)
    d['by_name'] = {a['name']: a for a in d['assemblies']}
    d['order'] = [a['name'] for a in d['assemblies']]
    return d


def unity_generated(path):
    """Files Unity's generators / IL post-processors re-create; never compiled from the recovered tree (same rule as
    ugate.py and the Unity staging)."""
    n = os.path.basename(path)
    return (n == 'UnitySourceGeneratedAssemblyMonoScriptTypes_v1.cs' or n.startswith('__UnmanagedPostProcessorOutput__')
            or n.startswith('__JobReflectionRegistrationOutput__')
            or (n == 'AssemblyTypeRegistry.cs' and path.replace(os.sep, '/').endswith('Unity/Entities/CodeGeneratedRegistry/AssemblyTypeRegistry.cs')))


def sources(tree, asm):
    root = os.path.join(tree, asm)
    res = []
    for dp, dns, fns in os.walk(root):
        dns.sort()
        for fn in sorted(fns):
            if fn.endswith('.cs'):
                p = os.path.join(dp, fn)
                if not unity_generated(p):
                    res.append(p)
    # Unity's order (ordinal, ignoring case as .NET's OrdinalIgnoreCase does: by upper case). The order of the sources
    # decides the order of types in the DLL and of Unity's MonoScript table
    return sorted(res, key=lambda p: os.path.relpath(p, root).replace(os.sep, '/').upper())


def is_facade(name):
    return name.startswith(('System.', 'Microsoft.Win32.')) or name in ('System', 'mscorlib', 'netstandard')


def resolve_refs(entry, compiled, extra_dirs, player, core_dirs=()):
    """[(name, path or None, origin)] for the assembly's references.
    core_dirs: the .NET Standard 2.1 reference set Unity compiles against (netstandard.dll + the netfx / netstandard
    facade shims); without it the player's own Mono class libraries (mscorlib, netstandard, System, System.Core) stand in."""
    out, seen = [], set()
    first = ['netstandard'] if core_dirs else CORE
    for n in first + entry['references']:
        if n in seen or n == entry['name']:
            continue
        seen.add(n)
        if n in compiled:
            out.append((n, compiled[n], 'compiled')); continue
        p = next((os.path.join(d, n + '.dll') for d in extra_dirs if os.path.isfile(os.path.join(d, n + '.dll'))), None)
        if p:
            out.append((n, p, 'extra')); continue
        p = next((os.path.join(d, n + '.dll') for d in core_dirs if os.path.isfile(os.path.join(d, n + '.dll'))), None)
        if p:
            out.append((n, p, 'core')); continue
        p = os.path.join(player, n + '.dll')
        if os.path.isfile(p):
            out.append((n, p, 'player')); continue
        out.append((n, None, 'facade' if is_facade(n) else 'missing'))
    return out


def analyzers(entry, generators):
    res = []
    for g in entry.get('generators', []):
        d = generators.get(g)
        if not d:
            continue
        for f in GEN_FILES[g]:
            p = os.path.join(d, f)
            if os.path.isfile(p):
                res.append(p)
    return res


def response_file(desc, entry, srcs, out_dll, refs, analyzer_paths, extra_options=()):
    defines = [d for d in desc['defines'] if d not in entry.get('defines_remove', [])] + entry.get('defines_add', [])
    options = [o for o in desc['options'] if o not in entry.get('options_remove', [])] + entry.get('options_add', [])
    lines = ['-target:library', f'-out:"{out_dll}"', '-nostdlib+']   # -noconfig goes on the command line
    lines += [f'-define:{d}' for d in defines]
    lines += [f'-r:"{p}"' for _, p, _ in refs if p]
    lines += [f'-analyzer:"{a}"' for a in analyzer_paths]
    lines += options + list(extra_options)
    lines += [f'"{s}"' for s in srcs]
    return '\n'.join(lines) + '\n'


def compile_tree(tree, outd, csc, player, extra_dirs, generators, log=print, only=None, desc=None, stop_on_error=True,
                 core_dirs=(), project=None, jobs=None):
    """Compile every assembly of the description that has sources in tree into outd. Each assembly starts as soon as
    the ones it references are done (up to `jobs` compilers at once, default one per processor; 1 = one after another);
    what each compile is given does not depend on that, so neither do the DLLs. Results are reported in the
    description's order.
    project: the folder source paths are written relative to (default: tree). With the tree at
    <project>/Assets/Recovered, as in the Unity project, the MonoScript table Unity's generator writes is the same.
    Returns ({asm: dll}, {asm: result})."""
    import concurrent.futures
    import threading
    import time
    desc = desc or load_description()
    project = project or tree
    compiled, results = {}, {}
    gate = threading.Semaphore(max(1, jobs or os.cpu_count() or 1))
    stop = threading.Event()

    def build(entry, srcs, deps):
        asm = entry['name']
        # the assemblies compiled before this one that it references: the ones that failed are left out, as they
        # were when the assemblies were compiled one after another
        mine = {d: f.result()[0] for d, f in deps}
        mine = {d: p for d, p in mine.items() if p}
        if stop.is_set():
            return None, None
        with gate:
            refs = resolve_refs(entry, mine, extra_dirs, player, core_dirs)
            missing = [n for n, p, o in refs if o == 'missing']
            rel = [os.path.relpath(s, project).replace(os.sep, '/') for s in srcs]
            dll = os.path.join(outd, asm + '.dll')
            # relative source paths and path maps: no local folder names end up in the DLL or its PDB
            extra = [f'"-pathmap:{project}=/recomp/project,{outd}=/recomp/out"']
            if generators.get('unity') and 'unity' in entry.get('generators', []):
                # Unity's MonoScript generator only runs with this file (it holds the project folder; paths in its
                # table are relative to it)
                af = os.path.join(outd, asm + '.UnityAdditionalFile.txt')
                open(af, 'w', encoding='utf-8').write(project)
                extra.append(f'/additionalfile:"{af}"')
            rsp = os.path.join(outd, asm + '.rsp')
            open(rsp, 'w', encoding='utf-8').write(response_file(desc, entry, rel, dll, refs, analyzers(entry, generators), extra))
            t0 = time.time()
            rc, errs = run_csc(csc, rsp, os.path.join(outd, asm + '.log'), cwd=project)
        res = {'rc': rc, 'errors': len(errs), 'seconds': round(time.time() - t0, 1), 'sources': len(srcs),
               'missing_refs': missing}
        return (None if rc or errs else dll), res

    done = concurrent.futures.Future
    futures, order = {}, []
    with concurrent.futures.ThreadPoolExecutor(max(1, len(desc['assemblies']))) as pool:   # a waiting task holds a thread
        for entry in desc['assemblies']:
            asm = entry['name']
            # an assembly from outside the recovered tree (PortTest.Game: the kit) sits at its own folder of the project
            srcs = sources(os.path.join(project, *entry['dir'].split('/')), '') if entry.get('dir') else sources(tree, asm)
            if not srcs or (only and asm not in only):
                if not srcs:
                    log(f'compile: {asm}: not in the tree, skipped')
                elif os.path.exists(os.path.join(outd, asm + '.dll')):
                    f = done(); f.set_result((os.path.join(outd, asm + '.dll'), None))
                    futures[asm] = f; order.append(asm)
                continue
            deps = [(d, futures[d]) for d in entry['references'] if d in futures and d != asm]
            futures[asm] = pool.submit(build, entry, srcs, deps)
            order.append(asm)
        try:
            for asm in order:
                dll, res = futures[asm].result()
                if res is None:        # an assembly that was already there (only=...)
                    if dll:
                        compiled[asm] = dll
                    continue
                results[asm] = res
                log(f'compile: {asm:36s} errors {res["errors"]:4d}  {res["seconds"]:5.1f}s'
                    + (f'  missing refs: {", ".join(res["missing_refs"])}' if res['missing_refs'] else ''))
                if dll is None:
                    if stop_on_error:
                        raise SystemExit(f'compile of {asm} failed, see {os.path.join(outd, asm + ".log")}')
                    continue
                compiled[asm] = dll
        finally:
            stop.set()
    return compiled, results


def run_csc(csc, rsp_path, log_path, cwd):
    with open(log_path, 'w', encoding='utf-8') as lf:
        rc = subprocess.run(['dotnet', csc, '-noconfig', '@' + rsp_path], cwd=cwd, stdout=lf, stderr=subprocess.STDOUT).returncode
    errs = set()
    for line in open(log_path, encoding='utf-8', errors='replace'):
        m = ERR.match(line.strip())
        if m:
            errs.add(m.groups())
    if rc != 0 and not errs:
        errs.add(('(compiler)', '0', '0', 'FAIL', f'csc exit {rc} without CS errors - see {log_path}'))
    return rc, sorted(errs)
