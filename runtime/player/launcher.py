"""RETUBED launcher (assemble.py copies it into the game folder as launch.py; RETUBED.cmd starts it).

  RETUBED.cmd                      play (headset): the game's own opening - logos, main menu, save slots
  RETUBED.cmd --hub | --range      straight into the Hub / the indoor range
  RETUBED.cmd --desktop            no headset: start as on a PC without a VR runtime (looking around only)
  RETUBED.cmd --no-sound           do not derive the FMOD bank key (the game runs silent)
  RETUBED.cmd --stop-on-gap        stop at the first unrecovered piece of game code instead of skipping it
  RETUBED.cmd --content "<content folder>"   use this content folder (the one convert_content.py made)
  RETUBED.cmd --set-content "<content folder>"   remember that folder for every later start
  RETUBED.cmd --check              check the folder (player, content, FMOD files, key) and exit - starts nothing
  RETUBED.cmd --help               this text - starts nothing
  RETUBED.cmd -no-muzzle-flash     debug: the game's muzzle flash light stays off for this start (passed to the player)
  RETUBED.cmd -pc-light-limits     debug: the game keeps URP's desktop light limits for this start (passed to the player)
  RETUBED.cmd -muzzle-light-tiny   debug: the muzzle flash light comes on with a range of 0.01 m (passed to the player)
  RETUBED.cmd -muzzle-light-dark   debug: the muzzle flash light comes on with intensity 0.0001 (passed to the player)
  RETUBED.cmd -no-obs-capture      debug: OBS's Vulkan capture layer is kept out of the game for this start
  RETUBED.cmd -pcvr-safe-graphics  safe recovery: Quest graphics defaults and Borderless Windowed for this start
  RETUBED.cmd -- <player flags>    developer pass-through: everything after -- goes to the player as is

Before you start: the VR runtime must be running (Quest Link / Air Link, Virtual Desktop, or SteamVR), with the headset
on. The game window opens on the desktop as well; close it (Alt+F4) to quit.
Logs: the logs folder next to this file (one per start). Saves: %USERPROFILE%\\AppData\\LocalLow\\RETUBED\\RETUBED.
Unknown options are refused and nothing is started.
"""
import os, sys, json, time, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
SCENES = {'--hub': 'extref://footlong.base/SceneDef_Hub', '--range': 'extref://footlong.base/Scene/Sandbox_IndoorRange'}
FLAGS = {'--desktop', '--stop-on-gap', '--no-sound', '--check', '--help', '-h', '/?'} | set(SCENES)
WITH_VALUE = {'--content', '--set-content'}
GAME_FLAGS = {'-no-muzzle-flash', '-pc-light-limits', '-muzzle-light-tiny', '-muzzle-light-dark',
              '-no-obs-capture', '-pcvr-safe-graphics'}   # debug switches: passed to the player as if given after -- (but see ENV_FLAGS)
# debug switches that are the game's environment, not its command line: taken off it here (also after --), the
# variable set in the game's environment only. -no-obs-capture: the OBS capture layer's own disable_environment
# (its manifest obs-vulkan64.json); the Vulkan loader then leaves that one layer out, every other layer stays.
ENV_FLAGS = {'-no-obs-capture': ('DISABLE_VULKAN_OBS_CAPTURE', '1')}
FIRST_RUN = """First start of RETUBED - good to know:
  * The first minutes stutter now and then while the GPU driver compiles the game's shaders; it is remembered for later
    starts (shader cache), so the second start is smoother.
  * Wireless streaming (Air Link / Virtual Desktop) over Wi-Fi: if the picture hitches every few seconds, connect the PC by
    Ethernet to the router; Windows' background Wi-Fi scans are the suspected cause.
  * Logs for a bug report: the logs folder next to RETUBED.cmd (newest file).
"""


def module_name(path):
    """the content module a .hdog file belongs to: its catalog's ModuleNamespace (the INFO entry, a gzip member at
    byte 5), or None when that cannot be read"""
    import re, zlib
    try:
        with open(path, 'rb') as f:
            head = f.read(4 << 20)
        if head[:5] != b'HDOG\0':
            return None
        text = zlib.decompressobj(31).decompress(head[5:], 64 << 20)
        m = re.search(rb'"ModuleNamespace"\s*:\s*"([^"\\]{1,200})"', text)
        return m.group(1).decode('utf-8', 'replace') if m else None
    except (OSError, zlib.error, ValueError):
        return None


def content_modules(content):
    """the add-on modules of the content folder, as the game is told them (-footlong-modules, its owned modules): the
    module of every .hdog but footlong.base itself (the pre-order pack, a converted prebuilt Quest module). The Quest
    mods' own files (footlong.aaa_mods / footlong.zzz_mods) are files OF footlong.base, so they are not named; a file
    whose catalog cannot be read is named by its file name, as before. selftest.py uses this too."""
    import re
    out = set()
    for f in os.listdir(content):
        if not f.lower().endswith('.hdog'):
            continue
        ns = module_name(os.path.join(content, f))
        if ns is None:
            m = re.match(r'^(footlong\.[a-z_]+)\.hdog$', f.lower())
            ns = m.group(1) if m else None
        if ns and ns.lower() != 'footlong.base' and re.match(r'^[A-Za-z0-9_.\-]{1,200}$', ns):
            out.add(ns)
    return sorted(out)


def parse(argv):
    extra = []
    if '--' in argv:
        i = argv.index('--'); extra = argv[i + 1:]; argv = argv[:i]
    opts, values, unknown = set(), {}, []
    i = 0
    while i < len(argv):
        x = argv[i]
        if x in WITH_VALUE:
            if i + 1 >= len(argv): unknown.append(x + ' (needs a folder)'); break
            values[x] = argv[i + 1]; i += 2; continue
        if x in FLAGS: opts.add(x)
        elif x.lower() in GAME_FLAGS:
            if x.lower() not in (e.lower() for e in extra): extra.append(x.lower())
        else: unknown.append(x)
        i += 1
    return opts, values, extra, unknown


XR_LAYER = 'XR_APILAYER_RETUBED_vulkan_start'   # recomp/player/xr_layer: its manifest's name and the layer's
XR_LAYER_DIR = 'xr_layer'                       # beside this file: the layer's DLL and its manifest, nothing else
LINK_RUNTIME = r'^oculus_openxr(_64)?\.json$'   # the Quest Link / Air Link runtime's manifest (rl_play.LINK_RUNTIME)


def openxr_runtime(env):
    """the active OpenXR runtime's manifest path as the OpenXR loader finds it (XR_RUNTIME_JSON, then the registry's
    ActiveRuntime), or '' (as rl_play.openxr_runtime: a manifest that is not there counts as none)"""
    if env.get('XR_RUNTIME_JSON'):
        return env['XR_RUNTIME_JSON'] if os.path.isfile(env['XR_RUNTIME_JSON']) else ''
    if sys.platform != 'win32':
        return ''
    import winreg
    for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
        try:
            with winreg.OpenKey(hive, r'SOFTWARE\Khronos\OpenXR\1') as k:
                v = winreg.QueryValueEx(k, 'ActiveRuntime')[0]
                if v and os.path.isfile(os.path.expandvars(v)):
                    return v
        except OSError:
            continue
    return ''


def xr_layer_wanted(env, desktop=False):
    """the release launcher's rule (rl_play.xr_layer_choice), which sets RETUBED_XR_LAYER for this script: on or off
    given wins; otherwise (a start by hand) on with the Quest Link / Air Link runtime only. Never without a headset."""
    import re
    if desktop:
        return False
    given = env.get('RETUBED_XR_LAYER', '').strip().lower()
    if given in ('on', 'off'):
        return given == 'on'
    return bool(re.match(LINK_RUNTIME, os.path.basename(os.path.expandvars(openxr_runtime(env))), re.I))


def xr_layer_env(env, logs, stamp, desktop=False, folder=None):
    """RETUBED's OpenXR API layer for the Vulkan start (recomp/player/xr_layer), named to the game in env (the game's
    own environment only: nothing in the registry) when xr_layer_wanted says so and the folder (xr_layer beside this
    file, or folder) has the layer. Its folder goes first in XR_API_LAYER_PATH and its name first in
    XR_ENABLE_API_LAYERS, keeping what was there; its log goes beside the engine log. True when named."""
    if not xr_layer_wanted(env, desktop):
        return False
    folder = folder or os.path.join(HERE, XR_LAYER_DIR)
    if not os.path.isfile(os.path.join(folder, XR_LAYER + '.json')):
        return False
    paths = [p for p in env.get('XR_API_LAYER_PATH', '').split(os.pathsep)
             if p and os.path.normcase(os.path.normpath(p)) != os.path.normcase(folder)]
    env['XR_API_LAYER_PATH'] = os.pathsep.join([folder] + paths)
    names = [n for n in env.get('XR_ENABLE_API_LAYERS', '').split(os.pathsep) if n and n != XR_LAYER]
    env['XR_ENABLE_API_LAYERS'] = os.pathsep.join([XR_LAYER] + names)
    env['RETUBED_XR_LAYER_LOG'] = os.path.join(logs, 'xr_layer_' + stamp + '.txt')
    return True


def problems(cfg, exe, content):
    out = []
    if not os.path.exists(exe): out.append(f'the game program is missing: {exe}')
    if not os.path.isfile(os.path.join(content, 'footlong.base.hdog')):
        out.append(f'no converted content in {content} (footlong.base.hdog): run convert_content.py, or point at the '
                   f'folder with --content / --set-content')
    data = os.path.splitext(exe)[0] + '_Data'
    for f in ('Managed/FMODUnity.dll', 'Plugins/x86_64/fmodstudio.dll'):
        if not os.path.exists(os.path.join(data, *f.split('/'))):
            out.append(f'FMOD file missing: {f} (assemble the folder again with --vendor, see build_vendor.py)')
    return out


def main():
    opts, values, extra, unknown = parse(sys.argv[1:])
    if unknown or opts & {'--help', '-h', '/?'}:
        if unknown: print('unknown option(s): ' + ', '.join(unknown) + ' - nothing started\n')
        print(__doc__); sys.exit(2 if unknown else 0)
    cfg_path = os.path.join(HERE, 'recomp_player.json')
    cfg = json.load(open(cfg_path, encoding='utf-8'))
    if '--set-content' in values:
        cfg['content'] = os.path.abspath(values['--set-content'])
        json.dump(cfg, open(cfg_path, 'w', encoding='utf-8'), indent=1)
        print('content folder remembered:', cfg['content'])
    exe = os.path.join(HERE, cfg['exe'])
    content = os.path.normpath(os.path.join(HERE, values.get('--content') or os.environ.get('RETUBED_CONTENT') or cfg['content']))
    issues = problems(cfg, exe, content)
    if '--check' in opts:
        print('\n'.join('PROBLEM ' + p for p in issues) or 'game folder OK')
        if '--no-sound' not in opts:
            print('FMOD bank key: ' + ('derivable' if key(cfg, quiet=True) else 'NOT available (the game would be silent)'))
        sys.exit(1 if issues else 0)
    if issues:
        print('cannot start:\n  ' + '\n  '.join(issues)); sys.exit(1)
    logs = os.environ.get('RETUBED_LOGS') or os.path.join(HERE, 'logs')
    first = not os.path.isdir(logs)
    os.makedirs(logs, exist_ok=True)
    if first: print(FIRST_RUN)
    # rl_play.py names its session; the engine log takes the same stamp (RETUBED_LOG_STAMP, every start since 0.2.14,
    # Play (Debug) only before); without one (run by hand, an earlier rl_play.py) the time now
    stamp = os.environ.get('RETUBED_LOG_STAMP', '')
    if not (len(stamp) == 15 and stamp[8] == '_' and (stamp[:8] + stamp[9:]).isdigit()):
        stamp = time.strftime('%Y%m%d_%H%M%S')
    log = os.path.join(logs, 'player_' + stamp + '.log')
    env = dict(os.environ)
    env.update(cfg.get('env', {}))   # e.g. UNITY_BURST_DISABLE_COMPILATION=1 (assemble.py decides)
    if '--no-sound' not in opts:
        k = key(cfg)
        if k: env['PORTTEST_FMOD_KEY'] = k
    if '--desktop' in opts:
        env['XR_RUNTIME_JSON'] = os.path.join(logs, 'no_openxr_runtime.json')   # a missing file = no OpenXR runtime
    xr_layer_env(env, logs, stamp, desktop='--desktop' in opts)
    extra = env_flags(extra, env)
    cmd = [exe, '-force-vulkan', '-porttest-boot', '-footlong-content', content, '-porttest-content', content, '-logFile', log]
    # add-on modules (the pre-order pack, converted Quest modules): the game loads the ones named here whose file is in
    # the content folder
    addons = content_modules(content)
    if addons: cmd += ['-footlong-modules', ','.join(addons)]
    for k_, v in SCENES.items():
        if k_ in opts: cmd += ['-porttest-scene-ref', v]
    if '--stop-on-gap' not in opts: cmd.append('-porttest-gap-continue')
    cmd += extra
    print('RETUBED: starting; close the game window to finish. Log:', log)
    rc = subprocess.run(cmd, env=env).returncode
    print('game exited, code', rc)
    summarize = os.path.join(cfg.get('kit_tools', ''), 'summarize_player_log.py')
    if os.path.exists(summarize): subprocess.run([sys.executable, summarize, log])
    sys.exit(rc)


def env_flags(extra, env):
    """ENV_FLAGS given (any letter case, anywhere in extra): each sets its variable in env (the game's environment) and
    is taken off the game's command line; the rest of extra comes back in its order"""
    out = []
    for x in extra:
        flag = ENV_FLAGS.get(x.lower())
        if flag:
            env[flag[0]] = flag[1]
            print(f'RETUBED: {x.lower()}: {flag[0]}={flag[1]} in the game\'s environment for this start')
        else:
            out.append(x)
    return out


def key(cfg, quiet=False):
    """the FMOD bank key from the player's own APK + content container, in memory only (never printed or written)"""
    try:
        tools = os.path.join(HERE, cfg['kit_tools']) if cfg.get('kit_tools') else ''
        apk, container = os.path.join(HERE, cfg['apk']), os.path.join(HERE, cfg['container'])
        # the kit's fmod_key imports `hdog`: give it runtime/player/hdog.py (or legacy recomp/player/hdog.py)
        conv_root = os.path.normpath(os.path.join(tools, '..', '..', '..'))
        player_dir = os.path.join(conv_root, 'runtime', 'player')
        if not os.path.isfile(os.path.join(player_dir, 'hdog.py')):
            player_dir = os.path.join(conv_root, 'recomp', 'player')
        if os.path.isfile(os.path.join(player_dir, 'hdog.py')) and 'hdog' not in sys.modules:
            sys.path.insert(0, player_dir)
            import hdog
            hdog.install(container)
        if tools and tools not in sys.path: sys.path.insert(0, tools)
        import fmod_key
        return fmod_key.read_key(apk, container).encode('latin1').decode('utf-8')   # as the kit's run_boot.py
    except Exception as e:
        if not quiet: print('FMOD key not available (the game will be silent):', e.__class__.__name__)
        return None


if __name__ == '__main__':
    main()
