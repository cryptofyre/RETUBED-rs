"""Editor-free stand-in for _analysis/compile_gate/ugate.py, for the compiler-guided patches (028, 029, 030, 032, 033,
035, 036, 054, 055, 056, 058). They `import ugate` and call ORDER, dag_dir() and compile_asm(asm, out, dag, ok); this
module offers the same three names, but compiles from recomp/assemblies.json against the player's Managed folder
instead of the response files the Unity editor wrote for unity/PortT3.

recomp/recomplib/patchrun.py installs it as sys.modules['ugate'] before a patch runs. Settings come from the environment:
  PORT_SRC              the tree being patched
  RECOMP_CSC            csc.dll
  RECOMP_PLAYER         the player's Managed folder (reference assemblies)
  RECOMP_FALLBACK       folder of Rewind's rebuilt DLLs (a recovered dependency that does not compile yet is referenced
                        from here, as ugate does with _analysis/<build>/rewind_out/assemblies)
  RECOMP_EXTRA_REFS     os.pathsep-separated folders searched before the player (stub assemblies from the APK)
  RECOMP_CORE_REFS      os.pathsep-separated folders of the .NET Standard 2.1 reference set (optional)
  RECOMP_GEN_UNITY, RECOMP_GEN_ENTITIES   source-generator folders (optional)
"""
import concurrent.futures
import hashlib
import json
import os
import shutil
import sys
import tempfile
import threading

sys.path.insert(0, os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')))
from recomplib import compile as C  # noqa: E402

SRC = os.environ.get('PORT_SRC', '')
_DESC = C.load_description()
# The assemblies the compiler-guided patches iterate (ugate.ORDER). Not today's ugate list: these patches were written
# and last replayed from scratch when ugate.ORDER held these 16 (baseline commit d719965). The third-party assemblies
# integrated later (Technie, Oculus.Haptics, LoopScrollRect, BrewedInk x3, atmoky) got their repairs from their own
# patches, and patch 181 refuses a Markdig tree that 028 has given a PortRaw.cs. RECOMP_GUIDED_ORDER (comma list)
# overrides it.
_SUPPORTED = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'supported.json'))
if os.environ.get('RECOMP_GUIDED_ORDER'):
    ORDER = os.environ['RECOMP_GUIDED_ORDER'].split(',')
else:
    with open(_SUPPORTED, encoding='utf-8') as _f:
        ORDER = json.load(_f)['patch']['guided_order']
THIRD_PARTY = ORDER[:ORDER.index('Footlong.Content.System')] if 'Footlong.Content.System' in ORDER else list(ORDER)
ERR = C.ERR
unity_generated = C.unity_generated


def dag_dir():
    return os.environ.get('RECOMP_PLAYER') or sys.exit('ugate shim: RECOMP_PLAYER is not set')


# ---- speed (2026-12-10): the guided patches compile the 16 assemblies one after another, about twenty times over.
# Two things make that quicker without changing one result:
#  - a cache of compile results for this patch stage, keyed by everything the compile reads (the response file, the
#    bytes of every source file, the bytes of every referenced DLL). A pass that meets an assembly whose inputs it has
#    seen gets the stored result (exit code, diagnostics, DLL, generated files) in place of a new compile.
#  - when a pass starts (its first assembly, nothing compiled yet), every assembly of the pass is compiled ahead on
#    worker threads, each as soon as the ones it references are done, into that cache. The patch's own loop then finds
#    its results there. A patch that edits the tree between two compiles of a pass simply misses the cache and compiles.
# RECOMP_GATE_CACHE=0 turns both off (every call compiles, as before); RECOMP_GATE_JOBS=1 keeps the cache only.
_CACHE_ON = os.environ.get('RECOMP_GATE_CACHE', '1') != '0'
_JOBS = int(os.environ.get('RECOMP_GATE_JOBS') or 0) or (os.cpu_count() or 2)
_file_hashes = {}
_ahead = {}          # (out, asm) -> Future of the compile-ahead
_pool = None
_lock = threading.Lock()
STATS = {'compiled': 0, 'cached': 0}


def _cache_dir():
    return os.path.join(tempfile.gettempdir(), 'gc')


def _sha_file(path, memo=True):
    try:
        st = os.stat(path)
    except OSError:
        return 'absent'
    k = (path, st.st_size, st.st_mtime_ns)
    if memo and k in _file_hashes:
        return _file_hashes[k]
    with open(path, 'rb') as f:
        h = hashlib.sha256(f.read()).hexdigest()
    if memo:
        _file_hashes[k] = h
    return h


def _key(out, rsp_text, srcs, refs):
    h = hashlib.sha256()
    h.update(rsp_text.replace(out, '<out>').encode('utf-8'))
    h.update(os.environ.get('RECOMP_CSC', '').encode('utf-8'))
    for s in srcs:   # the sources are re-read every time: a patch may have just rewritten one
        h.update(_sha_file(s, memo=False).encode('ascii'))
    for _, p, _o in refs:
        if p:
            h.update(_sha_file(p).encode('ascii'))
    return h.hexdigest()[:24]


def _plan(asm, out, dag, ok):
    entry = _DESC['by_name'][asm]
    srcs = C.sources(SRC, asm)
    fallback_dir = os.environ.get('RECOMP_FALLBACK', '')
    # the stubs, then Rewind's rebuilt DLLs: a recovered third-party assembly outside the guided list (Technie,
    # Oculus.Haptics, LoopScrollRect, BrewedInk, atmoky) is referenced as Rewind rebuilt it from the APK, as the
    # editor project does with its RewindStubs. Never from the player: a player built with the game (the developer
    # build) would hand its own compiled game DLLs to the patches (found 2026-12-08: an empty player lacks them)
    extra = [d for d in os.environ.get('RECOMP_EXTRA_REFS', '').split(os.pathsep) if d] + ([fallback_dir] if fallback_dir else [])
    compiled, fallback = {}, []
    for dep in entry['references']:
        if dep in ORDER and dep != asm:
            if dep in ok:
                compiled[dep] = os.path.join(out, dep + '.dll')
            else:
                compiled[dep] = os.path.join(fallback_dir, dep + '.dll'); fallback.append(dep)
    core = [d for d in os.environ.get('RECOMP_CORE_REFS', '').split(os.pathsep) if d]
    refs = C.resolve_refs(entry, compiled, extra, dag, core)
    gens = {'unity': os.environ.get('RECOMP_GEN_UNITY'), 'entities': os.environ.get('RECOMP_GEN_ENTITIES')}
    gen_dir = os.path.join(out, 'generated', asm)
    rsp_text = C.response_file(_DESC, entry, srcs, os.path.join(out, asm + '.dll'), refs, C.analyzers(entry, gens),
                               [f'-generatedfilesout:"{gen_dir}"'])
    return srcs, refs, gen_dir, rsp_text, fallback


def _restore(slot, asm, out, gen_dir):
    """Put a stored result where the compile would have left it; returns (rc, errs) or None when the slot is unusable."""
    try:
        with open(os.path.join(slot, 'result.json'), encoding='utf-8') as f:
            rec = json.load(f)
        dll, log = os.path.join(out, asm + '.dll'), os.path.join(out, asm + '.log')
        # the DLL is what the compiles of other assemblies read, perhaps at this moment (the compile-ahead): it is left
        # alone when it already holds these bytes, and replaced in one step otherwise
        if rec['dll']:
            with open(os.path.join(slot, 'dll'), 'rb') as f:
                want = f.read()
            have = None
            if os.path.isfile(dll):
                with open(dll, 'rb') as f:
                    have = f.read()
            if have != want:
                part = f'{dll}.{threading.get_ident()}.part'
                with open(part, 'wb') as f:
                    f.write(want)
                os.replace(part, dll)
        elif os.path.exists(dll):
            os.remove(dll)
        was = rec['out']
        with open(os.path.join(slot, 'log'), encoding='utf-8', errors='replace') as f:
            text = f.read()
        with open(log, 'w', encoding='utf-8') as f:
            f.write(text.replace(was, out))
        shutil.rmtree(gen_dir, ignore_errors=True)
        if os.path.isdir(os.path.join(slot, 'g')):
            shutil.copytree(os.path.join(slot, 'g'), gen_dir)
        else:
            os.makedirs(gen_dir, exist_ok=True)
        return rec['rc'], sorted(tuple(x.replace(was, out) for x in e) for e in rec['errs'])
    except (OSError, ValueError, KeyError):
        return None


def _store(slot, asm, out, gen_dir, rc, errs):
    tmp = f'{slot}.{os.getpid()}.{threading.get_ident()}'
    try:
        shutil.rmtree(tmp, ignore_errors=True)
        os.makedirs(tmp)
        dll = os.path.join(out, asm + '.dll')
        has = os.path.isfile(dll)
        if has:
            shutil.copyfile(dll, os.path.join(tmp, 'dll'))
        shutil.copyfile(os.path.join(out, asm + '.log'), os.path.join(tmp, 'log'))
        if os.path.isdir(gen_dir) and os.listdir(gen_dir):
            shutil.copytree(gen_dir, os.path.join(tmp, 'g'))
        with open(os.path.join(tmp, 'result.json'), 'w', encoding='utf-8') as f:
            json.dump({'rc': rc, 'errs': [list(e) for e in errs], 'out': out, 'dll': has}, f)
        os.rename(tmp, slot)
    except OSError:
        shutil.rmtree(tmp, ignore_errors=True)   # a result that cannot be stored is only compiled again later


def _compile(asm, out, dag, ok, ahead=False):
    os.makedirs(out, exist_ok=True)
    srcs, refs, gen_dir, rsp_text, fallback = _plan(asm, out, dag, ok)
    if len(srcs) < 2:   # as ugate: an empty assembly "compiles" - never report that as OK
        return 1, [('(sources)', '0', '0', 'FAIL', f'no source files under port/src/{asm}')], []
    key = _key(out, rsp_text, srcs, refs) if _CACHE_ON else None
    slot = os.path.join(_cache_dir(), key) if key else None
    rsp = os.path.join(out, asm + '.rsp')
    with open(rsp, 'w', encoding='utf-8') as f:
        f.write(rsp_text)
    if slot and os.path.isdir(slot):
        got = _restore(slot, asm, out, gen_dir)
        if got:
            with _lock:
                STATS['cached'] += 1
            return got[0], got[1], fallback
    if not ahead:
        # the patch's own call found nothing stored (it edited the tree, or the compile-ahead could not store): let
        # the rest of the compile-ahead finish first, so nothing reads this assembly's DLL while it is written again
        for (o, _a), f in list(_ahead.items()):
            if o == out:
                f.exception()
    shutil.rmtree(gen_dir, ignore_errors=True)
    os.makedirs(gen_dir, exist_ok=True)
    rc, errs = C.run_csc(os.environ['RECOMP_CSC'], rsp, os.path.join(out, asm + '.log'), cwd=out)
    with _lock:
        STATS['compiled'] += 1
    # stored only when nothing it read changed while it ran (a patch editing the tree beside a compile-ahead)
    if slot and not os.path.isdir(slot) and _key(out, rsp_text, srcs, refs) == key:
        _store(slot, asm, out, gen_dir, rc, errs)
    return rc, errs, fallback


def _compile_ahead(out, dag):
    """Start every assembly of a pass on the worker threads; each waits for the guided assemblies it references."""
    global _pool
    for f in list(_ahead.values()):   # a pass still running from before (its folder is about to be reused)
        f.exception()
    _ahead.clear()
    if _pool is None:
        _pool = concurrent.futures.ThreadPoolExecutor(len(ORDER))   # one thread each: a waiting task holds its thread
    gate = threading.Semaphore(_JOBS)

    def task(asm, deps):
        ok = {d for d, f in deps if f.result()}
        with gate:
            rc, errs, _ = _compile(asm, out, dag, ok, ahead=True)
        return rc == 0 and not errs

    for i, asm in enumerate(ORDER):
        refs = _DESC['by_name'][asm]['references']
        deps = [(d, _ahead[(out, d)]) for d in ORDER[:i] if d in refs and d != asm]
        _ahead[(out, asm)] = _pool.submit(task, asm, deps)


def compile_asm(asm, out, dag, ok):
    if _CACHE_ON and _JOBS > 1 and asm == ORDER[0] and not ok:
        _compile_ahead(out, dag)
    ahead = _ahead.get((out, asm))
    if ahead is not None:
        ahead.exception()   # wait for it; whatever it made is in the cache (or it is compiled here)
    return _compile(asm, out, dag, ok)
