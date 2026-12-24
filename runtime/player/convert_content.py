"""RETUBED content conversion: the player's own Quest files -> the content folder the PC player reads.

    python convert_content.py <apk or unpacked apk dir> --out <content dir> [--container <footlong.base.hdog>]
                              [--addon <footlong.preorder_meta.hdog>] ...
                              [--jobs N] [--only STAGE[,STAGE]] [--force] [--verify] [--allow-unknown]

Input: the APK (or the folder it was unpacked into, which must hold assets/bin/Data/data.unity3d) AND the game's content
container footlong.base.hdog. The container is NOT inside the APK: the game downloads it to the headset's storage
(com.rustltd.h3vr2/footlong.base.hdog). Default: <apk folder>/com.rustltd.h3vr2/footlong.base.hdog.
Both are checked against the supported build (v200609) by SHA-256; anything else stops (--allow-unknown continues).

Stages (each resumable: skipped when its tool, its inputs and its outputs are unchanged; recorded with hashes in
<out>/recomp_content.json):
  inputs        identify the input files (SHA-256)
  bundles       every bundle of the footlong.base module re-targeted to Windows (ASTC -> BC7, HDR -> RGBAHalf), the 45
                FMOD banks unchanged, written in the game's own container format: footlong.base.hdog (+ .1, .2 past
                3.75 GiB) and porttest_index.json   [kit tool build_test_content.py --all]
  resources     the game's built-in Resources (APK data.unity3d resources.assets) as builtin_resources.unity3d + .json,
                and its I2 Localization table (Resources "I2Languages") as i2languages.json   [kit tools
                build_resources_bundle.py, build_i2_languages.py]
  loadingscene  the APK's LoadingScene (level0) as builtin_loadingscene*.unity3d + .json   [kit tool
                build_loadingscene_bundle.py]
  addons        the game's add-on modules the player has (--addon, each one more content container that the game
                downloads beside footlong.base.hdog when the account owns it: footlong.preorder_meta.hdog, the
                pre-order pack), re-targeted to Windows the same way and written under their own name. Without --addon
                nothing is made, and a converted add-on of an earlier run is removed. The PC player loads a module
                when its file is in the content folder (recomp/player/launcher.py names it to the game).
  fmodkey       checks that the FMOD bank key can be derived from these inputs (in memory; nothing written - the
                launcher derives it again at every start and passes it to the player in its environment)

No step needs the Unity editor. Shaders are not converted: the PC player runs the shipped Vulkan (SPIR-V) programs.
Requires Python 3.12 with UnityPy 1.25.4 and astc-encoder-py 0.1.12 (plus their dependencies: etcpak, texture2ddecoder,
lz4, brotli, Pillow, fmod_toolkit, archspec, attrs) - see requirements-content.txt. Kit tools are imported from
port/unity_test_kit/tools; recomp/player/hdog.py replaces the developer-machine container reader they import.
"""
import os, sys, json, time, hashlib, argparse, subprocess, types, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
KIT_TOOLS = os.path.join(ROOT, 'port', 'unity_test_kit', 'tools')
MANIFEST = 'recomp_content.json'
VERSION = 1

# the one supported game build: v200609 (versionCode 200609, versionName 20261221A; the game's menu shows 20261218C)
SUPPORTED = {
    'apk': '60abef5ca4fc23fcc421c5cd15a6e3171ef7dc7094289318f65976dcda6c9d02',
    'data.unity3d': '6ad7c446c4d8cc201e2d71d4a02e3ab20ce5593e9369e0038acda8ab1b2e3cca',
    'footlong.base.hdog': '310b37b91c828c7b3342a33bd1e7e7769c39d290f49aedf8b1de0d5800232ac7',
}
# add-on modules of that build, by file name (the pre-order pack: IAP "PreposterousPreorderPackage")
# The first is the pack of this build, the others are packs of earlier builds that a game set up before the update
# still has beside its content file (headset.py ADDONS pins the same).
ADDONS = {
    'footlong.preorder_meta.hdog': ('6deafa3eba338aa1f01ff962930f48474c4aa3072bba7b1c61bc79dfda948918',
                                    '3a15ae902d5c9018d5875cfc71161c4d8bb64daf6a66c190d03c1168004f0874'),
}
DATA_UNITY3D = 'assets/bin/Data/data.unity3d'

STAGES = ['inputs', 'bundles', 'resources', 'loadingscene', 'addons', 'fmodkey']
# the tool files each stage runs (their hashes decide whether a finished stage is still valid)
STAGE_TOOLS = {
    'bundles': ['build_test_content.py', 'pc_transcode.py', 'tiles_clamp.py', 'smolv.py'],
    'resources': ['build_resources_bundle.py', 'pc_transcode.py', 'tiles_clamp.py', 'smolv.py', 'build_i2_languages.py'],
    'loadingscene': ['build_loadingscene_bundle.py', 'build_resources_bundle.py', 'pc_transcode.py', 'tiles_clamp.py',
                     'smolv.py'],
    'addons': ['build_test_content.py', 'pc_transcode.py', 'tiles_clamp.py', 'smolv.py'],
    'fmodkey': ['fmod_key.py'],
}
STAGE_OUTPUTS = {
    'bundles': lambda out: sorted(f for f in os.listdir(out) if f.startswith('footlong.base') and f.endswith('.hdog')) + ['porttest_index.json'],
    'resources': lambda out: ['builtin_resources.unity3d', 'builtin_resources.json', 'i2languages.json'],
    'loadingscene': lambda out: ['builtin_loadingscene_assets.unity3d', 'builtin_loadingscene.unity3d',
                                 'builtin_loadingscene.json', 'builtin_loadingscene_reference.json'],
    'fmodkey': lambda out: [],
}


def sha256(path, bufsize=8 << 20):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while True:
            b = f.read(bufsize)
            if not b: break
            h.update(b)
    return h.hexdigest()


def file_hash(path):
    return hashlib.sha256(open(path, 'rb').read()).hexdigest()


# ---------- running the kit tools against this player's files ----------
class _DirZip:
    """zipfile.ZipFile stand-in for an unpacked APK folder (the kit tools only call .read(name))"""
    def __init__(self, path): self.path = path
    def read(self, name): return open(os.path.join(self.path, *name.split('/')), 'rb').read()


def _zipfile_shim():
    return types.SimpleNamespace(ZipFile=lambda p, *a, **k: _DirZip(p) if os.path.isdir(p) else zipfile.ZipFile(p, *a, **k))


def _prepare_kit():
    """put the kit tools on the path with recomp's hdog reader installed as their `hdog` (RECOMP_CONTAINER)"""
    sys.path.insert(0, HERE)
    import hdog
    hdog.install(os.environ['RECOMP_CONTAINER'])
    if KIT_TOOLS not in sys.path: sys.path.insert(1, KIT_TOOLS)


if os.environ.get('RECOMP_CONTAINER') and __name__ != '__main__':
    # a worker process of build_test_content's pool imports this file as __mp_main__: same reader there
    _prepare_kit()


def run_stage_inprocess(stage, apk, out, jobs):
    """executed in a child process (python convert_content.py --_stage ...): one kit tool, then exit"""
    _prepare_kit()
    shim = _zipfile_shim()
    if stage == 'bundles':
        import build_test_content, gzip
        # the INFO entries of footlong.base.1/.2.hdog are gzip members: without mtime=0 their header carries the time of
        # the run, the only difference between two conversions of the same input
        build_test_content.gzip = types.SimpleNamespace(compress=lambda d: gzip.compress(d, mtime=0))
        sys.argv = ['build_test_content.py', '--all', '--out', out] + (['--jobs', str(jobs)] if jobs else [])
        build_test_content.main()
    elif stage == 'resources':
        import build_resources_bundle
        build_resources_bundle.zipfile = shim
        sys.argv = ['build_resources_bundle.py', '--out', out, '--apk', apk]
        build_resources_bundle.main()
        import build_i2_languages   # REPAIRS #421: the game's I2 table, which the bundle above leaves out
        build_i2_languages.zipfile = shim
        sys.argv = ['build_i2_languages.py', '--out', out, '--apk', apk]
        build_i2_languages.main()
    elif stage == 'loadingscene':
        import build_resources_bundle, build_loadingscene_bundle
        build_resources_bundle.zipfile = shim; build_loadingscene_bundle.zipfile = shim
        sys.argv = ['build_loadingscene_bundle.py', '--out', out, '--apk', apk]
        build_loadingscene_bundle.main()
    elif stage == 'addons':
        # RECOMP_CONTAINER is the add-on here: every bundle of it through the same worker as the base module's
        import build_test_content as B, struct, io, UnityPy
        entries = B.manifest()
        module = B.catalog()[0]['ModuleNamespace']
        path = os.path.join(out, module + '.hdog')
        done, stats = [], {}
        with open(path + '.part', 'wb') as f:
            f.write(b'HDOG\0')
            for e in entries:
                name, fourcc, data, st = B._transcode((e['name'], e['fourcc'], e['off'], e['size']))   # INFO: as it is
                for k, v in st.items(): stats[k] = stats.get(k, 0) + v
                done.append(dict(name=name, off=f.tell(), size=len(data), fourcc=fourcc))
                f.write(data)
            moff = f.tell()
            for e in done:
                f.write(struct.pack('<II', e['off'], e['size']) + B.write_str(e['name']) + e['fourcc'].encode('latin1'))
            f.write(struct.pack('<II', len(done), moff))
        os.replace(path + '.part', path)
        back = B.manifest(path)
        assert [(x['name'], x['size'], x['fourcc']) for x in back] == [(x['name'], x['size'], x['fourcc']) for x in done], path
        with open(path, 'rb') as f:
            for e in back:
                if e['fourcc'] in ('UABP', 'UABR'):
                    f.seek(e['off']); env = UnityPy.load(io.BytesIO(f.read(e['size'])))
                    assert all(int(sf._m_target_platform) == 19 for sf in env.assets), e['name']
        print(f'  {module}: {len(done)} entries, {os.path.getsize(path) / 1e6:.1f} MB, {stats}')
    elif stage == 'fmodkey':
        import fmod_key
        fmod_key.zipfile = shim
        k = fmod_key.read_key(apk, os.environ['RECOMP_CONTAINER'])
        print(f'FMOD bank key derived and verified against a bank header ({len(k)} characters; not printed, not written)')
    else:
        raise SystemExit(f'unknown stage {stage}')


# ---------- the driver ----------
def identify_inputs(source, container, allow_unknown):
    info = {}
    if os.path.isdir(source):
        d = os.path.join(source, *DATA_UNITY3D.split('/'))
        if not os.path.exists(d): sys.exit(f'{source}: no {DATA_UNITY3D} (not an unpacked APK?)')
        info['data.unity3d'] = sha256(d)
    else:
        info['apk'] = sha256(source)
        info['data.unity3d'] = hashlib.sha256(zipfile.ZipFile(source).read(DATA_UNITY3D)).hexdigest()
    info['footlong.base.hdog'] = sha256(container)
    bad = [k for k, v in info.items() if SUPPORTED.get(k) != v]
    for k in bad:
        print(f'  {k}: {info[k]} is not the supported build (v200609 expects {SUPPORTED[k]})')
    if bad and not allow_unknown:
        sys.exit('input is not the supported game build v200609; stop (--allow-unknown to try anyway)')
    return info


def tool_hash(stage):
    h = hashlib.sha256()
    for f in STAGE_TOOLS.get(stage, []):
        h.update(f.encode() + b'\0' + open(os.path.join(KIT_TOOLS, f), 'rb').read())
    for f in ('hdog.py', 'convert_content.py'):
        h.update(f.encode() + b'\0' + open(os.path.join(HERE, f), 'rb').read())
    return h.hexdigest()


def outputs_ok(out, rec, verify):
    for name, meta in rec.get('outputs', {}).items():
        p = os.path.join(out, name)
        if not os.path.exists(p) or os.path.getsize(p) != meta['size']: return False
        if verify and sha256(p) != meta['sha256']: return False
    return bool(rec.get('outputs')) or rec.get('stage') in ('fmodkey', 'addons')


def convert_addons(a, out, man, mpath, env, container):
    """the 'addons' stage: each --addon that is a known add-on of the supported build becomes <module>.hdog in the
    content folder; converted add-ons that are not asked for (any more) are removed. Never the reason a run fails
    for a missing or unknown file: the game is complete without them."""
    t0 = time.time()
    th = tool_hash('addons')
    rec = man['stages'].get('addons', {})
    wanted = {}
    # default: the ones in RECOMP_ADDONS_DIR (the release keeps add-ons found later or chosen by hand there), then the
    # ones beside footlong.base.hdog
    beside, seen = [], set()
    for d in (os.environ.get('RECOMP_ADDONS_DIR'), os.path.dirname(container)):
        if os.environ.get('RECOMP_ADDONS_OFF') == '1':       # the player chose not to import add-ons
            break
        for n in sorted(ADDONS):
            if d and n not in seen and os.path.isfile(os.path.join(d, n)):
                seen.add(n); beside.append(os.path.join(d, n))
    for p in a.addon or beside:
        p = os.path.abspath(p); name = os.path.basename(p).lower()
        if not os.path.isfile(p):
            print(f'[addons] {p}: not found, left out'); continue
        h = sha256(p)
        if name not in ADDONS or (h not in ADDONS[name] and not a.allow_unknown):
            print(f'[addons] {name}: {h} is not an add-on of the supported build, left out'); continue
        wanted[name] = (p, h)
    for name in sorted(set(ADDONS) - set(wanted)):
        if os.path.exists(os.path.join(out, name)):
            os.remove(os.path.join(out, name)); print(f'[addons] {name}: removed (not among the inputs)')
    inputs = {n: h for n, (p, h) in wanted.items()}
    if not wanted:
        man['stages']['addons'] = {'stage': 'addons', 'tool': th, 'inputs': {}, 'outputs': {}, 'seconds': 0}
        print('[addons] none'); return
    if not a.force and rec.get('tool') == th and rec.get('inputs') == inputs and outputs_ok(out, rec, a.verify):
        print(f'[addons] up to date ({", ".join(sorted(wanted))})'); return
    outs = {}
    for name, (p, h) in sorted(wanted.items()):
        print(f'[addons] {name}: running ...', flush=True)
        rc = subprocess.run([sys.executable, os.path.abspath(__file__), '--_stage', 'addons', a.source, out, str(a.jobs)],
                            env=dict(env, RECOMP_CONTAINER=p), cwd=out).returncode
        if rc != 0:
            man['stages'].pop('addons', None); json.dump(man, open(mpath, 'w', encoding='utf-8'), indent=1)
            sys.exit(f'[addons] {name} failed (exit {rc}); rerun to resume from this stage')
        outs[name] = {'size': os.path.getsize(os.path.join(out, name)), 'sha256': sha256(os.path.join(out, name))}
    man['stages']['addons'] = {'stage': 'addons', 'tool': th, 'inputs': inputs, 'outputs': outs, 'seconds': round(time.time() - t0, 1)}
    json.dump(man, open(mpath, 'w', encoding='utf-8'), indent=1)
    print(f'[addons] done in {time.time() - t0:.0f} s: ' + ', '.join(f'{n} {v["size"] / 1e6:.1f} MB' for n, v in outs.items()))


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--_stage':
        _, _, stage, apk, out, jobs = sys.argv[:6]
        run_stage_inprocess(stage, apk, out, int(jobs)); return
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('source', help='the APK, or the folder it was unpacked into')
    ap.add_argument('--out', required=True)
    ap.add_argument('--container', help='footlong.base.hdog (default: <apk folder>/com.rustltd.h3vr2/footlong.base.hdog)')
    ap.add_argument('--addon', action='append', default=[], help='an add-on module\'s container (default: footlong.preorder_meta.hdog beside the content container, when it is there)')
    ap.add_argument('--jobs', type=int, default=0, help='transcoding processes (default: CPU count)')
    ap.add_argument('--only', default='', help='comma-separated stages to run (default: all)')
    ap.add_argument('--force', action='store_true', help='re-run stages even when they are up to date')
    ap.add_argument('--verify', action='store_true', help='re-hash finished outputs before trusting them')
    ap.add_argument('--allow-unknown', action='store_true')
    a = ap.parse_args()
    source = os.path.abspath(a.source)
    container = a.container or os.path.join(source if os.path.isdir(source) else os.path.dirname(source),
                                            'com.rustltd.h3vr2', 'footlong.base.hdog')
    container = os.path.abspath(container)
    if not os.path.exists(container): sys.exit(f'content container not found: {container} (--container)')
    out = os.path.abspath(a.out); os.makedirs(out, exist_ok=True)
    mpath = os.path.join(out, MANIFEST)
    man = json.load(open(mpath, encoding='utf-8')) if os.path.exists(mpath) else {}
    if man.get('version') != VERSION: man = {'version': VERSION, 'stages': {}}
    only = [s for s in a.only.split(',') if s] or STAGES
    t_all = time.time()

    print('[inputs] hashing the APK and the content container ...', flush=True)
    t0 = time.time()
    inputs = identify_inputs(source, container, a.allow_unknown)
    man['inputs'] = inputs
    man['stages']['inputs'] = {'stage': 'inputs', 'seconds': round(time.time() - t0, 1)}
    print(f'[inputs] {inputs}  ({time.time() - t0:.0f} s)')
    env = dict(os.environ, RECOMP_CONTAINER=container, PYTHONIOENCODING='utf-8')
    for stage in STAGES[1:]:
        if stage not in only: continue
        if stage == 'addons':
            convert_addons(a, out, man, mpath, env, container)
            continue
        rec = man['stages'].get(stage, {})
        th = tool_hash(stage)
        if not a.force and rec.get('tool') == th and rec.get('inputs') == inputs and outputs_ok(out, rec, a.verify):
            print(f'[{stage}] up to date ({rec.get("seconds")} s when made)'); continue
        print(f'[{stage}] running ...', flush=True)
        t0 = time.time()
        rc = subprocess.run([sys.executable, os.path.abspath(__file__), '--_stage', stage, source, out, str(a.jobs)],
                            env=env, cwd=out).returncode
        if rc != 0:
            man['stages'].pop(stage, None); json.dump(man, open(mpath, 'w', encoding='utf-8'), indent=1)
            sys.exit(f'[{stage}] failed (exit {rc}); rerun to resume from this stage')
        outs = {}
        for name in STAGE_OUTPUTS[stage](out):
            p = os.path.join(out, name)
            outs[name] = {'size': os.path.getsize(p), 'sha256': sha256(p)}
        man['stages'][stage] = {'stage': stage, 'tool': th, 'inputs': inputs, 'outputs': outs,
                                'seconds': round(time.time() - t0, 1)}
        json.dump(man, open(mpath, 'w', encoding='utf-8'), indent=1)
        print(f'[{stage}] done in {time.time() - t0:.0f} s: ' + ', '.join(f'{n} {v["size"] / 1e6:.1f} MB' for n, v in outs.items()))
    json.dump(man, open(mpath, 'w', encoding='utf-8'), indent=1)
    total = sum(v['size'] for s in man['stages'].values() for v in s.get('outputs', {}).values())
    print(f'content ready in {out}: {total / 1e9:.2f} GB, {time.time() - t_all:.0f} s this run; manifest {MANIFEST}')


if __name__ == '__main__':
    main()
