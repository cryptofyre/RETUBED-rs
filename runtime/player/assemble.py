"""RETUBED assembly: empty player + the converter's game DLLs + the converted content -> a playable folder.

    python assemble.py --player <empty player dir> --dlls <dir of game DLLs> --content <converted content dir>
                       --out <dir> [--vendor <dir>] [--apk <apk>] [--container <footlong.base.hdog>]
                       [--content-mode link|copy|reference] [--replace A,B] [--force] [--verify]

  --player   the prebuilt empty player (RETUBED.exe, UnityPlayer.dll, RETUBED_Data/ ...); never modified
  --dlls     managed DLLs to add to <Data>/Managed: the game's assemblies, the recovered third-party ones, the stubs and
             PortTest.Game.dll (all built by the converter; for the swap test, the ones Unity built)
  --vendor   optional: native vendor DLLs for <Data>/Plugins/x86_64 (fmodstudio.dll, resonanceaudio.dll,
             atmokyTrueSpatial.dll, haptics_sdk.dll) and their managed integration (FMODUnity*.dll -> Managed)
  --content  a convert_content.py output (checked against its recomp_content.json; --verify re-hashes every file)
  --content-mode  link (default): hard links on the same volume (else copies); copy; reference: the launcher points
             at --content where it is
  --apk / --container  recorded for the launcher, which derives the FMOD bank key from them at every start
  --replace  player DLLs the --dlls set may replace (default: none - an added DLL that already exists is an error)
  --xr-layer a built OpenXR layer folder (xr_layer/build_xr_layer.py --out): its DLL and manifest go to <out>/xr_layer
             (a release build puts them there in rl_build.py's finish step instead)

What it does: copies the player (without *_DoNotShip), adds the DLLs and checks that every one is a managed assembly
whose name is its file name; appends them to ScriptingAssemblies.json (type 16, user assembly); regenerates
RuntimeInitializeOnLoads.json: the player's own entries plus every [RuntimeInitializeOnLoadMethod] of the added
assemblies, read from their metadata (pe_meta.py; on a Unity-built player this reproduces Unity's file exactly), in
Unity's order (assembly file name, case-insensitive, then metadata order); reports references no assembly in Managed
satisfies; links the content; writes the launcher (RETUBED.cmd + launch.py + recomp_player.json) and
recomp_assembly.json (SHA-256 of every file it placed, verified after copying).
Standard library only.
"""
import os, sys, json, shutil, hashlib, argparse
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
sys.path.insert(0, HERE)
from pe_meta import Assembly, NotManaged

KIT_TOOLS = os.path.join(ROOT, 'port', 'unity_test_kit', 'tools')
TYPE_USER = 16
VENDOR_MANAGED = ('FMODUnity', 'FMODUnityResonance', 'FMODUnityHaptics')
CMD = ('@echo off\r\n'
       'rem RETUBED: start the game. RETUBED.cmd --help lists the options (and starts nothing).\r\n'
       'setlocal\r\n'
       'where python >nul 2>nul\r\n'
       'if not errorlevel 1 (\r\n'
       '  python "%~dp0launch.py" %*\r\n'
       '  exit /b %errorlevel%\r\n'
       ')\r\n'
       'where py >nul 2>nul\r\n'
       'if not errorlevel 1 (\r\n'
       '  py -3 "%~dp0launch.py" %*\r\n'
       '  exit /b %errorlevel%\r\n'
       ')\r\n'
       'echo RETUBED needs Python 3.12 (the same one the converter used). Install it from python.org and try again.\r\n'
       'pause\r\n'
       'exit /b 1\r\n')


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for b in iter(lambda: f.read(8 << 20), b''): h.update(b)
    return h.hexdigest()


def place(src, dst, mode, record, root):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    if os.path.exists(dst): os.remove(dst)
    if mode == 'link':
        try:
            os.link(src, dst)
        except OSError:
            shutil.copy2(src, dst)
    else:
        shutil.copy2(src, dst)
    record[os.path.relpath(dst, root).replace(os.sep, '/')] = {'size': os.path.getsize(dst), 'source': src}


XR_LAYER_DIR = 'xr_layer'     # launch.py names this folder to the game's OpenXR loader (launcher.py xr_layer_env)
XR_LAYER_FILES = ('retubed_xr_layer.dll', 'XR_APILAYER_RETUBED_vulkan_start.json')   # xr_layer/build_xr_layer.py's


def place_xr_layer(src, game, record=None):
    """RETUBED's OpenXR layer for the Vulkan start into <game>\\xr_layer: exactly its DLL and its manifest (the OpenXR
    loader reads every .json in that folder as a layer). The folder is made anew. Without a src that has both files
    it is removed, and the game starts as without the layer. Returns the files placed ([] when none). record: assemble's
    record of placed files."""
    dst = os.path.join(game, XR_LAYER_DIR)
    if os.path.isdir(dst):
        shutil.rmtree(dst)
    if not src or not all(os.path.isfile(os.path.join(src, f)) for f in XR_LAYER_FILES):
        return []
    os.makedirs(dst)
    for f in XR_LAYER_FILES:
        s, d = os.path.join(src, f), os.path.join(dst, f)
        shutil.copy2(s, d)
        if record is not None:
            record[os.path.relpath(d, game).replace(os.sep, '/')] = {'size': os.path.getsize(d), 'source': s}
    return list(XR_LAYER_FILES)


def riol_entries(path, unity_class=False):
    a = Assembly.load(path)
    return [dict(assemblyName=a.name, nameSpace=m['nameSpace'], className=m['className'], methodName=m['methodName'],
                 loadTypes=m['loadTypes'], isUnityClass=unity_class) for m in a.runtime_initialize_methods()]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--player', required=True)
    ap.add_argument('--dlls', required=True, action='append', help='repeatable: game DLLs, quieted stubs, PortTest.Game')
    ap.add_argument('--game-settings-from-apk', metavar='APK',
                    help='write the APK\'s layers / physics / time / version into the player (settings path b; '
                         'required when the empty player was built with RECOMP_GAME_SETTINGS=apk)')
    ap.add_argument('--allow-no-fmod', action='store_true', help='developer only: assemble without FMOD (the game will not run)')
    ap.add_argument('--content', required=True); ap.add_argument('--out', required=True)
    ap.add_argument('--vendor'); ap.add_argument('--apk', default=''); ap.add_argument('--container', default='')
    ap.add_argument('--content-mode', choices=['link', 'copy', 'reference'], default='link')
    ap.add_argument('--replace', default=''); ap.add_argument('--force', action='store_true')
    ap.add_argument('--verify', action='store_true')
    ap.add_argument('--xr-layer', help='a built OpenXR layer folder (xr_layer/build_xr_layer.py --out): its two files go '
                                       'to <out>/xr_layer')
    ap.add_argument('--burst-lib', help='a lib_burst_generated.dll built for exactly these assemblies (replaces the player\'s)')
    a = ap.parse_args()
    player, out = os.path.abspath(a.player), os.path.abspath(a.out)
    # this tool deletes --out when --force is given: never anywhere under the user profile's AppData (saves live there)
    appdata = [os.path.normcase(os.path.abspath(p)) for p in (os.environ.get('APPDATA'), os.environ.get('LOCALAPPDATA'),
               os.path.join(os.environ.get('USERPROFILE', ''), 'AppData') if os.environ.get('USERPROFILE') else None) if p]
    if any(os.path.normcase(out) == d or os.path.normcase(out).startswith(d + os.sep) for d in appdata):
        sys.exit('--out must not be under AppData')
    content = os.path.abspath(a.content)
    if os.path.normcase(out).startswith(os.path.normcase(player + os.sep)) or os.path.normcase(out) == os.path.normcase(player):
        sys.exit('--out must not be inside --player')
    datas = [d for d in os.listdir(player) if d.endswith('_Data') and os.path.isdir(os.path.join(player, d))]
    if len(datas) != 1: sys.exit(f'{player}: expected one *_Data folder, found {datas}')
    data = datas[0]; product = data[:-5]
    if not os.path.exists(os.path.join(player, product + '.exe')): sys.exit(f'{player}: no {product}.exe')
    for f in ('ScriptingAssemblies.json', 'RuntimeInitializeOnLoads.json'):
        if not os.path.exists(os.path.join(player, data, f)): sys.exit(f'{player}: no {data}/{f}')
    if os.path.exists(out):
        if not a.force: sys.exit(f'{out} exists (--force replaces it)')
        shutil.rmtree(out)
    placed = {}

    # 1. the player, as built (never modified in place)
    for dp, dns, fns in os.walk(player):
        dns[:] = [d for d in dns if 'DoNotShip' not in d]
        for f in fns:
            src = os.path.join(dp, f); dst = os.path.join(out, os.path.relpath(src, player))
            place(src, dst, 'copy', placed, out)
    managed = os.path.join(out, data, 'Managed')
    base_names = {f for f in os.listdir(managed) if f.lower().endswith('.dll')}

    # 2. the added assemblies
    replace = {x if x.lower().endswith('.dll') else x + '.dll' for x in a.replace.split(',') if x}
    added, problems = [], []
    sources = [(os.path.join(d, f), 'Managed') for d in a.dlls for f in sorted(os.listdir(d)) if f.lower().endswith('.dll')]
    dup = sorted({os.path.basename(s) for s, _ in sources if [os.path.basename(x) for x, _ in sources].count(os.path.basename(s)) > 1})
    if dup: sys.exit(f'the same DLL in more than one --dlls folder: {dup}')
    natives = []
    if a.vendor:
        for f in sorted(os.listdir(a.vendor)):
            if not f.lower().endswith('.dll'): continue
            if os.path.splitext(f)[0] in VENDOR_MANAGED: sources.append((os.path.join(a.vendor, f), 'Managed'))
            else: natives.append(os.path.join(a.vendor, f))
    for src, _ in sources:
        f = os.path.basename(src)
        try:
            asm = Assembly.load(src)
        except NotManaged as e:
            problems.append(f'{f}: not a managed assembly ({e})'); continue
        if asm.name + '.dll' != f: problems.append(f'{f}: assembly name is {asm.name} (Unity resolves by file name)')
        if f in base_names and f not in replace:
            problems.append(f'{f}: the empty player already has it (use --replace {f[:-4]} if intended)')
        added.append(f)
    if problems: sys.exit('refusing to assemble:\n  ' + '\n  '.join(problems))
    for src, sub in sources:
        place(src, os.path.join(out, data, 'Managed', os.path.basename(src)), 'copy', placed, out)
    for src in natives:
        place(src, os.path.join(out, data, 'Plugins', 'x86_64', os.path.basename(src)), 'copy', placed, out)

    # 2b. vendor files: FMOD is required (the game's audio code is FMOD's: without the native library every
    # RuntimeManager call throws), atmoky and Meta haptics are optional
    info_path = os.path.join(player, 'recomp_empty_player.json')
    info = json.load(open(info_path, encoding='utf-8')) if os.path.exists(info_path) else {}
    have_m = {f.lower() for f in os.listdir(managed)}
    plug = os.path.join(out, data, 'Plugins', 'x86_64')
    have_n = {f.lower() for f in os.listdir(plug)} if os.path.isdir(plug) else set()
    need = [f for f in ('FMODUnity.dll', 'FMODUnityResonance.dll', 'FMODUnityHaptics.dll') if f.lower() not in have_m] + \
           [f for f in ('fmodstudio.dll', 'resonanceaudio.dll') if f not in have_n]
    vendor_notes = []
    if need:
        msg = ('FMOD for Unity 2.03.12 is missing (' + ', '.join(need) + '). The game cannot run without it. Download '
               '"FMOD for Unity" 2.03.12 (fmodstudio20312.unitypackage) from https://www.fmod.com/download with a free '
               'account, then: python recomp/player/build_vendor.py --fmod <that file> --out <vendor dir> ... and pass '
               '--vendor <vendor dir> here.')
        if not a.allow_no_fmod: sys.exit(msg)
        vendor_notes.append('NO FMOD (developer override): the game will fail at its first sound')
    if 'atmokytruespatial.dll' not in have_n:
        vendor_notes.append('no atmokyTrueSpatial.dll: the 14 banks that use the atmoky spatializer will not load (their '
                            'sounds are missing); get atmoky trueSpatial for FMOD 2.2.1 and rerun build_vendor.py --atmoky')
    if 'haptics_sdk.dll' not in have_n:
        vendor_notes.append('no haptics_sdk.dll: Meta haptics clips do not play; build_vendor.py --fetch-haptics gets it')
    for n in vendor_notes: print('NOTE ' + n)

    # 3. ScriptingAssemblies.json: the added assemblies as user assemblies
    sa_path = os.path.join(out, data, 'ScriptingAssemblies.json')
    sa = json.load(open(sa_path, encoding='utf-8'))
    for f in added:
        if f not in sa['names']: sa['names'].append(f); sa['types'].append(TYPE_USER)
    json.dump(sa, open(sa_path, 'w', encoding='utf-8'), separators=(',', ':'))

    # 4. RuntimeInitializeOnLoads.json: the player's entries for assemblies not replaced + the added assemblies'
    ri_path = os.path.join(out, data, 'RuntimeInitializeOnLoads.json')
    ri = json.load(open(ri_path, encoding='utf-8'))
    added_names = {f[:-4] for f in added}
    entries = [e for e in ri['root'] if e['assemblyName'] not in added_names]
    for f in added:
        entries += riol_entries(os.path.join(managed, f), unity_class=False)
    order = {n[:-4] if n.lower().endswith('.dll') else n: i for i, n in enumerate(sa['names'])}
    keyed = [((e['assemblyName'] + '.dll').lower(), i, e) for i, e in enumerate(entries)]
    entries = [e for _, _, e in sorted(keyed, key=lambda x: (x[0], x[1]))]
    missing_asm = sorted({e['assemblyName'] for e in entries if e['assemblyName'] not in order})
    if missing_asm: sys.exit(f'RuntimeInitializeOnLoads entries for assemblies not in ScriptingAssemblies: {missing_asm}')
    json.dump({'root': entries}, open(ri_path, 'w', encoding='utf-8'), indent=4)
    n_new = sum(1 for e in entries if e['assemblyName'] in added_names)

    # 4b. Burst direct-call stubs (Burst's IL post-processor, player mode): in a player whose lib_burst_generated.dll lacks
    # the function, BurstCompiler hands back a pointer to the stubbed method itself and Invoke recurses until the stack
    # overflows (SPIKES.md P2.5.4). Either a Burst library built for these assemblies, or Burst off at run time.
    stubs = {f[:-4]: sum(1 for _, n in Assembly.load(os.path.join(managed, f)).types() if n.endswith('$BurstDirectCall'))
             for f in added}
    stubs = {k: v for k, v in stubs.items() if v}
    run_env = {}
    if a.burst_lib:
        place(os.path.abspath(a.burst_lib), os.path.join(out, data, 'Plugins', 'x86_64', 'lib_burst_generated.dll'), 'copy', placed, out)
    elif stubs:
        run_env['UNITY_BURST_DISABLE_COMPILATION'] = '1'
        print('WARNING Burst direct-call stubs in ' + ', '.join(f'{k} ({v})' for k, v in sorted(stubs.items())) +
              ': the launcher starts the player with UNITY_BURST_DISABLE_COMPILATION=1 (all Burst code managed); '
              'pass --burst-lib with a matching library, or build these DLLs without Burst\'s IL post-processor')

    # 4c. the game's project settings (settings path b)
    settings_changed = []
    if info.get('settings') == 'apk' and not a.game_settings_from_apk:
        sys.exit('this empty player was built without the game\'s settings (layers, physics, timestep, version): pass '
                 '--game-settings-from-apk <the APK>')
    if a.game_settings_from_apk:
        import game_settings
        settings_changed = game_settings.apply(os.path.join(out, data), game_settings.read_apk(a.game_settings_from_apk),
                                               keep_orig=False)
        print('game settings from the APK: ' + (', '.join(settings_changed) or 'already the same'))

    # 5. references every added assembly needs
    have = {os.path.splitext(f)[0] for f in os.listdir(managed) if f.lower().endswith('.dll')}
    unresolved = {}
    for f in added:
        for r, _ in Assembly.load(os.path.join(managed, f)).references:
            if r not in have: unresolved.setdefault(r, []).append(f[:-4])

    # 6. content
    content_rel = 'Content'
    cman = os.path.join(content, 'recomp_content.json')
    if os.path.exists(cman):
        man = json.load(open(cman, encoding='utf-8'))
        for st in man.get('stages', {}).values():
            for n, meta in st.get('outputs', {}).items():
                p = os.path.join(content, n)
                if not os.path.exists(p) or os.path.getsize(p) != meta['size']:
                    sys.exit(f'content: {n} missing or changed since convert_content.py wrote it (rerun the conversion)')
                if a.verify and sha256(p) != meta['sha256']: sys.exit(f'content: {n} hash differs from recomp_content.json')
    else:
        print(f'note: {content} has no recomp_content.json (not a convert_content.py output); used as is')
    if a.content_mode == 'reference':
        content_rel = os.path.relpath(content, out)
    else:
        for f in sorted(os.listdir(content)):
            p = os.path.join(content, f)
            if os.path.isfile(p) and not f.endswith(('.log', '.png', '.summary.txt', '.out')):
                place(p, os.path.join(out, 'Content', f), a.content_mode, placed, out)

    # 7. launcher
    shutil.copy2(os.path.join(HERE, 'launcher.py'), os.path.join(out, 'launch.py'))
    open(os.path.join(out, 'RETUBED.cmd'), 'w', newline='').write(CMD)
    json.dump({'exe': product + '.exe', 'content': content_rel, 'apk': os.path.abspath(a.apk) if a.apk else '',
               'container': os.path.abspath(a.container) if a.container else '', 'kit_tools': KIT_TOOLS, 'env': run_env},
              open(os.path.join(out, 'recomp_player.json'), 'w', encoding='utf-8'), indent=1)
    if a.xr_layer:
        if not place_xr_layer(os.path.abspath(a.xr_layer), out, placed):
            print(f'NOTE no OpenXR layer in {a.xr_layer} ({", ".join(XR_LAYER_FILES)}): the game starts without it')

    # 8. verify what was placed and record it
    bad = []
    for rel, meta in placed.items():
        p = os.path.join(out, rel)
        meta['sha256'] = sha256(p)
        src = meta.pop('source')
        if rel.endswith(('/ScriptingAssemblies.json', '/RuntimeInitializeOnLoads.json')) or \
                (settings_changed and rel.endswith('/globalgamemanagers')):
            meta['patched'] = True; continue
        if (a.verify or rel.endswith('.dll') or rel.endswith('.json')) and sha256(src) != meta['sha256']: bad.append(rel)
    if bad: sys.exit('copy verification failed: ' + ', '.join(bad))
    json.dump({'player': player, 'dlls': [os.path.abspath(d) for d in a.dlls], 'content': content, 'added_assemblies': added,
               'empty_player': info, 'vendor_notes': vendor_notes, 'game_settings_from_apk': settings_changed,
               'runtime_initialize_added': n_new, 'unresolved_references': unresolved, 'burst_direct_call_stubs': stubs,
               'player_env': run_env, 'files': placed},
              open(os.path.join(out, 'recomp_assembly.json'), 'w', encoding='utf-8'), indent=1)
    print(f'assembled {out}: {len(added)} assemblies added ({n_new} RuntimeInitializeOnLoad entries), '
          f'{len(natives)} native vendor DLLs, content {a.content_mode}')
    if unresolved:
        print('WARNING references no assembly in Managed satisfies (the player fails when it first needs them):')
        for r, users in sorted(unresolved.items()): print(f'  {r:40s} <- {", ".join(users)}')
    print(f'start: {os.path.join(out, "RETUBED.cmd")}')


if __name__ == '__main__':
    main()
