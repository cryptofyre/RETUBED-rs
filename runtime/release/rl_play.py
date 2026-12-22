"""RETUBED start for RecompLauncher: start the game built by rl_build.py, without a console window.

RecompLauncher runs this as recomplauncher.json's `start` (through RETUBED.exe, which starts the release's own
pythonw.exe with it):

  <install>\\app\\python\\pythonw.exe -E -s <install>\\app\\converter\\recomp\\release\\rl_play.py --game <data>\\game
        [--desktop] [--hub | --range] [--no-sound] [--check] [--debug] [-- <player flags>]
  ... rl_play.py --game <data>\\game --key-check     (rl_build.py: can the FMOD key be read? prints yes/no only)

What it does before handing over to the game folder's own launcher (launch.py, written by recomp/player/assemble.py):
  * no build or update of this data folder is running (rl_build.py's <data>\\setup.lock is free), else exit 18 and
    nothing is written, not even the play log;
  * the game is built: <game>\\rl_build_stamp.json and the player program exist, else exit 20;
  * an OpenXR runtime is registered (Quest Link / Air Link, Virtual Desktop, SteamVR), else exit 21; --desktop skips
    this and starts the game as on a PC without a headset (looking around only);
  * RETUBED_XR_LAYER=on|off for launch.py: RETUBED's OpenXR layer for the Vulkan start (<game>\\xr_layer) with the
    Quest Link / Air Link runtime only, or as given from outside (xr_layer_choice); the play log says which and why;
  * recomp_player.json points at this folder's own files (the launcher moves game folders): the APK copy in
    <game>\\source, the converted content's footlong.base.1.hdog, the kit tools of this release;
  * recomp/player/hdog.py is installed as the `hdog` module the FMOD key reader imports;
  * mods (modman.py and mods.py, off by default): when the player turned them on, the enabled Quest mods are compiled
    (when they changed) and placed in the game's Content, winhttp.dll is put beside the game program, and two
    --doorstop-* arguments go after `--`; when they are off, nothing is added (RETUBED's winhttp.dll and the Quest
    mods' modules are removed).
Then launch.py runs in this process: it derives the FMOD bank key in memory and passes it to the player in the
player's environment only (never on a command line, never printed or written), and returns the game's exit code.
A start the PC VR app refused as it began (VR_REFUSED in the engine log, see START_TRIES) is made again by itself, up to
START_TRIES starts in all, once the old game's programs are gone; the window is told each try on stdout (RETRY_LINE).
--debug (Play (Debug): the window's Play with Shift held): the game writes its detailed log and this script records
the PC around it, in <data>\\logs\\debug (rl_debug.py; a normal start never loads it).
-no-muzzle-flash (a debug switch of the game, GAME_FLAGS; `RETUBED.exe -no-muzzle-flash` starts the game with it, no
window): passed to the game after `--`, on every try; the play log says so. The game keeps its muzzle flash light off.
-pc-light-limits (the same way): the game keeps URP's desktop light limits, as before the light limits fix.
-muzzle-light-tiny, -muzzle-light-dark (the same way): the muzzle flash light comes on as in the game with a range of
0.01 m, or with intensity 0.0001, for this start (tests for the AMD reports, port/REPAIRS.md #573).
-no-obs-capture (the same way; launch.py takes it off the game's command line): the game starts with OBS's Vulkan
capture layer kept out of it (DISABLE_VULKAN_OBS_CAPTURE=1 in the game's environment, the layer's own switch; every
other layer stays).
Under RecompLauncher (RECOMPLAUNCHER=1) nothing is ever downloaded or updated; there is no self-update at all.
A newer RETUBED is the window's business (RETUBED.exe, gui.py): nothing here looks for one.
Exit codes: the game's own (0 = quit normally; 22610 = it ended itself because the VR session was lost and Unity's
OpenXR shutdown did not come back, see vr_lost), 1 the game folder is incomplete, 2 unknown option, 18 a build or an
update of this folder is running, 20 not built yet, 21 no OpenXR runtime. A log of this wrapper:
<data>\\logs\\play_<time>.log (the game's own: <game>\\logs).
"""
import json
import os
import re
import runpy
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
CONVERTER = os.path.normpath(os.path.join(HERE, '..', '..'))
STAMP = 'rl_build_stamp.json'
STAMP_ENV = 'RETUBED_LOG_STAMP'   # launch.py names the engine log player_<stamp>.log with it (rl_debug.STAMP_ENV)
APK_COPY = os.path.join('source', 'com.rustltd.h3vr2.apk')
CONTAINER = os.path.join('Content', 'footlong.base.1.hdog')   # the usual part with the FMOD banks; see bank_container()
EXIT_NOT_BUILT, EXIT_NO_RUNTIME = 20, 21
EXIT_BUSY = 18                    # rl_build.EXIT['busy']: a build or an update holds <data>\setup.lock
BUSY = 'RETUBED is setting up the game in another window. Press Play when it is done.'

_log = None


def log(msg, also_stderr=True):
    line = time.strftime('%H:%M:%S ') + msg
    if _log:
        _log.write(line + '\n')
        _log.flush()
    if also_stderr and sys.stderr is not None:
        try:
            sys.stderr.write(msg + '\n')
        except (OSError, ValueError):
            pass


def top_folder(converter=CONVERTER):
    """the release folder with RETUBED.exe in it: <top>\\app\\converter -> <top>; the earlier layout (everything at the
    top, <top>\\converter) -> <top>"""
    app = os.path.dirname(os.path.abspath(converter))
    up = os.path.dirname(app)
    if os.path.basename(app).lower() == 'app' and os.path.isfile(os.path.join(up, 'RETUBED.exe')):
        return up
    return app


BASE_PART = re.compile(r'^footlong\.base(\.\d+)?\.hdog$', re.I)


def base_part(hdog, path):
    """is this content file a part of the game's own footlong.base module: named so, and (when its catalog can be read)
    of that namespace. Mod modules, the pre-order pack, and converted Quest modules never are."""
    if not BASE_PART.match(os.path.basename(path)):
        return False
    try:
        return hdog.catalog(path)[0].get('ModuleNamespace') == 'footlong.base'
    except Exception:  # noqa: BLE001  (a part whose catalog is not at its start, or is larger: its name says it)
        return True


def bank_container(game):
    """The converted content part that holds the FMOD banks unchanged (the key reader needs four bytes of one). Which
    of the parts that is depends on where the converter's 4 GiB split falls: it was footlong.base.1.hdog for v200584
    and footlong.base.2.hdog for v200596, so it is looked up, not named. Only the game's own base parts are looked at:
    a mod's module (Quest mods are placed in the same folder) can never be taken for it."""
    folder = os.path.join(os.path.abspath(game), 'Content')
    player_dir = os.path.join(os.path.dirname(HERE), 'player')
    if not os.path.isfile(os.path.join(player_dir, 'hdog.py')):
        player_dir = os.path.join(CONVERTER, 'recomp', 'player')
    sys.path.insert(0, player_dir)
    try:
        import hdog
        for fn in sorted(os.listdir(folder)):
            if not fn.endswith('.hdog'):
                continue
            path = os.path.join(folder, fn)
            if not base_part(hdog, path):
                continue
            try:
                if any(e['fourcc'] == 'FMBK' and e['size'] >= 4096 for e in hdog.manifest(path)):
                    return path
            except Exception:  # noqa: BLE001  (not a container this reader knows: try the next)
                continue
    except OSError:
        pass
    return os.path.join(os.path.abspath(game), CONTAINER)

def fix_player_json(game, converter=CONVERTER):
    """recomp_player.json with this game folder's and this release's paths (absolute, as launch.py expects them).
    Returns True when the file changed."""
    path = os.path.join(game, 'recomp_player.json')
    with open(path, encoding='utf-8') as f:
        cfg = json.load(f)
    want = dict(cfg)
    want['apk'] = os.path.join(os.path.abspath(game), APK_COPY)
    want['container'] = bank_container(game)
    want['kit_tools'] = os.path.join(os.path.abspath(converter), 'port', 'unity_test_kit', 'tools')
    if want == cfg:
        return False
    tmp = path + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(want, f, indent=1)
    os.replace(tmp, path)
    return True


def install_hdog(container):
    """the FMOD key reader (port/unity_test_kit/tools/fmod_key.py) imports `hdog`; give it recomp/player/hdog.py"""
    player_dir = os.path.join(os.path.dirname(HERE), 'player')
    if not os.path.isfile(os.path.join(player_dir, 'hdog.py')):
        player_dir = os.path.join(CONVERTER, 'recomp', 'player')
    sys.path.insert(0, player_dir)
    # another reader may be loaded under this name already (the developer's own, which the kit tools import when
    # they run in the same process, as in the unit tests): the release's is the one with install()
    if not hasattr(sys.modules.get('hdog'), 'install'):
        sys.modules.pop('hdog', None)
    import hdog
    hdog.install(container)


XR_KEY = r'SOFTWARE\Khronos\OpenXR\1'
WINE_BRIDGE = 'wineopenxr64.json'       # Proton's OpenXR bridge to the Linux runtime, in the prefix's system32


def wine():
    """Wine's version when this runs under Wine or Proton (Linux, Steam Deck, Steam Frame), else None. Wine's ntdll
    has wine_get_version; Windows' has not."""
    if sys.platform != 'win32':
        return None
    try:
        import ctypes
        f = ctypes.WinDLL('ntdll').wine_get_version
        f.restype = ctypes.c_char_p
        return (f() or b'?').decode('ascii', 'replace')
    except (AttributeError, OSError, ValueError):
        return None


def wine_bridge():
    """the manifest of Proton's OpenXR bridge when this prefix has it, else None"""
    p = os.path.join(os.environ.get('SystemRoot') or r'C:\windows', 'system32', WINE_BRIDGE)
    return p if os.path.isfile(p) else None


def openxr_runtime():
    """the active OpenXR runtime's manifest path, or None (XR_RUNTIME_JSON wins, as in the OpenXR loader). Under Wine
    or Proton, where the registry value is only written for a game started through Steam, Proton's own bridge in the
    prefix counts too (main() then names it to the game with XR_RUNTIME_JSON)."""
    env = os.environ.get('XR_RUNTIME_JSON')
    if env:
        return env if os.path.isfile(env) else None
    if sys.platform != 'win32':
        return None
    import winreg
    for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
        try:
            with winreg.OpenKey(hive, XR_KEY) as k:
                v = winreg.QueryValueEx(k, 'ActiveRuntime')[0]
                if v and os.path.isfile(os.path.expandvars(v)):
                    return v
        except OSError:
            continue
    return wine_bridge() if wine() else None


def runtime_or_wine():
    """True when a runtime is found, and also under Wine or Proton whatever was found: the check cannot be trusted
    there, so the window does not say "no headset" and Play lets the game try"""
    return bool(openxr_runtime()) or bool(wine())


def runtime_record():
    """What the runtime check saw, for a report (the play log only): written when no runtime was found, and at every
    start under Wine or Proton. Returns the lines. Names of variables and system paths only, no user folder."""
    lines = []
    try:
        w = wine()
        if w:
            host = ''
            try:
                import ctypes
                f = ctypes.WinDLL('ntdll').wine_get_host_version
                a, b = ctypes.c_char_p(), ctypes.c_char_p()
                f(ctypes.byref(a), ctypes.byref(b))
                host = f', host {(a.value or b"?").decode("ascii", "replace")} {(b.value or b"?").decode("ascii", "replace")}'
            except (AttributeError, OSError, ValueError):
                pass
            import platform
            lines.append(f'runtime check: Wine {w}{host}; processor as the program sees it: '
                         f'{os.environ.get("PROCESSOR_ARCHITECTURE", "?")} / {platform.machine() or "?"}, '
                         f'{os.environ.get("PROCESSOR_IDENTIFIER", "?")}')
            names = ('STEAM_COMPAT_DATA_PATH', 'STEAM_COMPAT_CLIENT_INSTALL_PATH', 'WINEPREFIX', 'SteamGameId', 'SteamAppId',
                     'PROTON_VERSION', 'PRESSURE_VESSEL_RUNTIME', 'VR_OVERRIDE', 'PROTON_ENABLE_WAYLAND', 'WINEDLLOVERRIDES')
            lines.append('runtime check: started through Steam: ' + ('yes' if os.environ.get('SteamGameId') or os.environ.get('SteamAppId') else 'no sign of it')
                         + '; set: ' + (', '.join(n for n in names if os.environ.get(n)) or 'none of ' + ', '.join(names)))
            b = os.path.join(os.environ.get('SystemRoot') or r'C:\windows', 'system32', WINE_BRIDGE)
            lines.append(f'runtime check: Proton\'s OpenXR bridge {b}: ' + ('there' if os.path.isfile(b) else 'not there'))
        env = os.environ.get('XR_RUNTIME_JSON')
        lines.append('runtime check: XR_RUNTIME_JSON ' + (f'= {env} ({"a file" if os.path.isfile(env) else "no such file"})' if env else 'not set'))
        if sys.platform == 'win32':
            import winreg
            for hive, hn in ((winreg.HKEY_LOCAL_MACHINE, 'machine'), (winreg.HKEY_CURRENT_USER, 'user')):
                try:
                    with winreg.OpenKey(hive, XR_KEY) as k:
                        v = winreg.QueryValueEx(k, 'ActiveRuntime')[0]
                    lines.append(f'runtime check: registry ({hn}) ActiveRuntime = {v} '
                                 f'({"a file" if v and os.path.isfile(os.path.expandvars(v)) else "no such file"})')
                except OSError:
                    lines.append(f'runtime check: registry ({hn}) has no ActiveRuntime')
    except Exception as e:  # noqa: BLE001
        lines.append(f'runtime check: not readable ({e.__class__.__name__})')
    return lines


XR_LAYER_ENV = 'RETUBED_XR_LAYER'         # on / off: launch.py names the OpenXR layer to the game when on
XR_LAYER_DIR = 'xr_layer'                 # <game>\xr_layer: the layer's DLL and manifest (assemble.place_xr_layer)
XR_LAYER_MANIFEST = 'XR_APILAYER_RETUBED_vulkan_start.json'
LINK_RUNTIME = re.compile(r'^oculus_openxr(_64)?\.json$', re.I)    # the Quest Link / Air Link runtime's manifest


def xr_layer_choice(rt, desktop=False, env=None):
    """Whether the game gets RETUBED's OpenXR layer for the Vulkan start (recomp/player/xr_layer): (on, why). The runtime
    of Quest Link / Air Link refuses the game's second request for the graphics device at most starts (VR_REFUSED), so
    the layer is asked for with that runtime only. RETUBED_XR_LAYER=on or off given from outside wins, on any runtime
    (a test start). Never on a start without a headset."""
    env = os.environ if env is None else env
    given = (env.get(XR_LAYER_ENV) or '').strip().lower()
    if desktop:
        return False, 'a start without a headset'
    if given in ('on', 'off'):
        return given == 'on', f'{XR_LAYER_ENV}={given} given from outside'
    name = os.path.basename(os.path.expandvars(rt or ''))
    if LINK_RUNTIME.match(name):
        return True, f'the OpenXR runtime is Quest Link / Air Link ({name})'
    return False, f'the OpenXR runtime is another ({name or "none found"})'


def xr_layer_start(game, rt, desktop):
    """sets RETUBED_XR_LAYER=on for launch.py (it runs in this process), or takes it away: without it the game's
    environment is as before the layer. An off given from outside stays, because launch.py applies the same rule
    itself when the value is unset (a start by hand) and would find the runtime again. Says in the play log what was
    chosen."""
    on, why = xr_layer_choice(rt, desktop)
    if on:
        os.environ[XR_LAYER_ENV] = 'on'
    elif (os.environ.get(XR_LAYER_ENV) or '').strip().lower() != 'off':
        os.environ.pop(XR_LAYER_ENV, None)
    there = os.path.isfile(os.path.join(game, XR_LAYER_DIR, XR_LAYER_MANIFEST))
    if on and not there:
        log(f'OpenXR layer for the Vulkan start: asked for ({why}), but this game folder has none, so the game starts '
            'without it', also_stderr=False)
    else:
        log(f'OpenXR layer for the Vulkan start: {"asked for" if on else "not asked for"} ({why})', also_stderr=False)
    return on and there


def key_check(game):
    """rl_build.py's check: prints only whether the key can be derived"""
    cfg = json.load(open(os.path.join(game, 'recomp_player.json'), encoding='utf-8'))
    install_hdog(cfg['container'])
    sys.path.insert(0, cfg['kit_tools'])
    try:
        import fmod_key
        ok = bool(fmod_key.read_key(cfg['apk'], cfg['container']))
    except Exception as e:  # noqa: BLE001
        print('FMOD bank key: NOT derivable (' + e.__class__.__name__ + ')')
        return 1
    print('FMOD bank key: derivable (not shown)' if ok else 'FMOD bank key: NOT derivable')
    return 0 if ok else 1


def mods_start(data, game, argv):
    """Optional mods (off by default; the window's Mods page turns them on). modman.start: the enabled Quest mods are
    compiled when their set changed and placed in the game's Content (or taken out), then mods.start: winhttp.dll
    (UnityDoorstop) is put beside the game program and BepInEx is named to it with two arguments after `--` (launch.py
    passes what follows `--` to the game as is). Off: a winhttp.dll RETUBED put there and the Quest modules are taken
    away and argv is returned as it came, so the game's command line is the same as without mods. Never the reason the
    game does not start (without modman.py, mods.py alone does the BepInEx part as before)."""
    if any(x in argv for x in ('--check', '--help', '-h', '/?')):
        return argv
    say = lambda msg: log(msg, also_stderr=False)  # noqa: E731
    try:
        if HERE not in sys.path:
            sys.path.insert(0, HERE)
        try:
            import modman
            extra = modman.start(data, game, say)
        except ImportError as e:
            say(f'mods: the mod manager is not here ({e}); BepInEx only')
            import mods
            extra = mods.start(data, game, say)
    except Exception as e:  # noqa: BLE001
        log(f'mods: not used ({e.__class__.__name__}: {e})', also_stderr=False)
        return argv
    if not extra:
        return argv
    return argv + extra if '--' in argv else argv + ['--'] + extra


GAME_FLAGS = {'-no-muzzle-flash': 'the muzzle flash light stays off for this start (port/REPAIRS.md #573)',
              '-pc-light-limits': "URP's desktop light limits for this start, as before the light limits fix (port/REPAIRS.md #574)",
              '-muzzle-light-tiny': 'the muzzle flash light comes on with a range of 0.01 m for this start (port/REPAIRS.md #573)',
              '-muzzle-light-dark': 'the muzzle flash light comes on with intensity 0.0001 for this start (port/REPAIRS.md #573)',
              '-no-obs-capture': "OBS's Vulkan capture layer is kept out of the game for this start (DISABLE_VULKAN_OBS_CAPTURE=1)",
              '-pcvr-safe-graphics': 'starts with safe Quest graphics defaults and Borderless Windowed for this start (saved settings and saves untouched)'}


def game_flags(argv):
    """The game's own debug switches (GAME_FLAGS, any letter case) given before `--` are moved after it, where launch.py
    passes them to the game as they are (a launch.py of any release does that; before `--` an earlier one refuses them).
    Returns (argv, the switches the game gets, in the order given). Without one argv comes back as it came."""
    argv = list(argv)
    i = argv.index('--') if '--' in argv else len(argv)
    head, tail = argv[:i], argv[i + 1:]
    moved = [x for x in head if x.lower() in GAME_FLAGS]
    given = []
    for x in tail + moved:
        if x.lower() in GAME_FLAGS and x.lower() not in given:
            given.append(x.lower())
    if not moved:
        return argv, given
    head = [x for x in head if x.lower() not in GAME_FLAGS]
    return head + ['--'] + tail + [x for x in given if x not in (t.lower() for t in tail)], given


def mods_hint(data, code, explained=False):
    """the game ended with an error while mods were on: the window shows this line (it shows what is said on stderr).
    Not when the end is already explained as the VR runtime's refusal at the start (start_failure): that happens before
    any plugin runs, and the line would point the player at their mods"""
    try:
        import mods
        if code and not explained and mods.is_on(data):
            import modman
            log(modman.T('play_hint'))
    except Exception:  # noqa: BLE001
        pass


START_ENV = ('SteamAppId', 'SteamGameId', 'SteamOverlayGameId', 'SteamClientLaunch', 'SteamEnv', 'ENABLE_VK_LAYER_',
             'DISABLE_VK_LAYER_', 'VK_INSTANCE_LAYERS', 'VK_LOADER_', 'VK_ADD_', 'VK_LAYER_PATH', 'VK_ICD_FILENAMES',
             'VK_DRIVER_FILES', 'XR_RUNTIME_JSON', 'XR_ENABLE_API_LAYERS', 'XR_API_LAYER_PATH', 'OBS_', 'RTSS_')


def start_record(env=None):
    """How this start came about, for a report (the play log only): the variables of the environment the game
    inherits that say it was started through Steam or name graphics layers, and the Vulkan layers registered to load
    into every program (overlays, recorders). Returns the lines; never the reason the game does not start."""
    env = os.environ if env is None else env
    lines = []
    try:
        hits = sorted(k for k in env if any(k.lower().startswith(p.lower()) for p in START_ENV))
        lines.append('start environment: ' + ('; '.join(f'{k}={env[k]}' for k in hits) if hits
                                              else 'no Steam or graphics-layer variables'))
        if sys.platform == 'win32':
            import winreg
            found = []
            for hive, hn in ((winreg.HKEY_LOCAL_MACHINE, 'machine'), (winreg.HKEY_CURRENT_USER, 'user')):
                try:
                    with winreg.OpenKey(hive, r'SOFTWARE\Khronos\Vulkan\ImplicitLayers') as k:
                        i = 0
                        while True:
                            try:
                                n, v, _ = winreg.EnumValue(k, i)
                            except OSError:
                                break
                            found.append(f'{n} ({hn}, {"on" if v == 0 else "off"})')
                            i += 1
                except OSError:
                    continue
            lines.append(f'Vulkan implicit layers registered: {len(found)}' + (': ' + '; '.join(found) if found else ''))
    except Exception as e:  # noqa: BLE001
        lines.append(f'start environment: not read ({e.__class__.__name__})')
    return lines


VR_REFUSED = 'xrGetVulkanGraphicsDevice2KHR: XR_ERROR_RUNTIME_FAILURE'


def engine_log_since(data, since):
    """the engine log (<data>\\logs\\game\\player_*.log) written by the start that began at `since`, or None"""
    folder = os.path.join(data, 'logs', 'game')
    try:
        logs = [os.path.join(folder, n) for n in os.listdir(folder) if n.startswith('player_') and n.endswith('.log')]
        logs = [p for p in logs if os.path.getmtime(p) >= since - 2]
    except OSError:
        return None
    return max(logs, key=os.path.getmtime) if logs else None


def vr_refused(data, since, code):
    """the game ended with an error, and the engine log of the start that began at `since` has the PC VR app's refusal
    of the graphics device (VR_REFUSED)"""
    if not code:
        return False
    path = engine_log_since(data, since)
    if not path:
        return False
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            text = f.read(2_000_000)
    except OSError:
        return False
    return VR_REFUSED in text


def start_failure(data, since, code, tries=1):
    """What the engine log says about a game that ended with an error as it started: one line for the window (it
    shows what is said on stderr), or None. Says what happened only. tries: the starts in a row that ended so (the
    automatic starts again, START_TRIES)."""
    if not vr_refused(data, since, code):
        return None
    if tries > 1:
        return (f'The game closed as it started, {tries} times in a row: the PC VR app answered the game with an error ('
                + VR_REFUSED + ').')
    return 'The game closed as it started: the PC VR app answered the game with an error (' + VR_REFUSED + ').'


# The PC VR app's refusal at the start (VR_REFUSED) comes by chance: Meta's runtime refuses the game's second request
# for the graphics device unless it sees the same Vulkan instance, and about one start in five passes. The game is
# started again by itself then, START_TRIES starts in all. A try that ended so ends within seconds (about 2.4 s in,
# then up to about 8 s while the crash handler writes its report): a refusal counts only within REFUSED_WITHIN seconds
# of its start. Before the next try the old game's processes must be gone (GONE_WAIT at most, else no further try),
# then PAUSE seconds for the PC VR app to let go of the old session.
START_TRIES = 5
REFUSED_WITHIN = 60.0
GONE_WAIT = 20.0
PAUSE = 3.0
RETRY_LINE = 'retry {0} {1}'      # stdout, for the window (Retubed.cs PlayStatus): try {0} of {1} starts now
CRASH_HANDLER = 'UnityCrashHandler64.exe'


def game_processes(game, exe):
    """full paths of running programs of this game folder: the game (exe) and the engine's crash handler, or None when
    they cannot be listed (not Windows, no access)"""
    if sys.platform != 'win32':
        return None
    try:
        import ctypes
        from ctypes import wintypes
        k32, psapi = ctypes.WinDLL('kernel32'), ctypes.WinDLL('psapi')
        k32.OpenProcess.restype = wintypes.HANDLE
        k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        k32.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR,
                                                   ctypes.POINTER(wintypes.DWORD)]
        k32.CloseHandle.argtypes = [wintypes.HANDLE]
        ids = (wintypes.DWORD * 8192)()
        got = wintypes.DWORD()
        if not psapi.EnumProcesses(ids, ctypes.sizeof(ids), ctypes.byref(got)):
            return None
        want = {os.path.normcase(os.path.join(os.path.abspath(game), n)) for n in (exe, CRASH_HANDLER)}
        out = []
        for pid in ids[:got.value // ctypes.sizeof(wintypes.DWORD)]:
            h = k32.OpenProcess(0x1000, False, pid)    # PROCESS_QUERY_LIMITED_INFORMATION
            if not h:
                continue
            try:
                buf = ctypes.create_unicode_buffer(32768)
                n = wintypes.DWORD(32768)
                if k32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(n)) and os.path.normcase(buf.value) in want:
                    out.append(buf.value)
            finally:
                k32.CloseHandle(h)
        return out
    except (OSError, AttributeError, ValueError):
        return None


def wait_game_gone(game, exe, most=None):
    """Waits until no program of this game folder runs (the game, its crash handler). Returns the time they were seen
    gone, or None when one still ran after `most` seconds (GONE_WAIT). launch.py already waited for the game's own
    process: this covers the crash handler and anything else of the old start. When the programs cannot be listed,
    now."""
    end = time.time() + (GONE_WAIT if most is None else most)
    while True:
        left = game_processes(game, exe)
        if not left:
            return time.time()
        if time.time() >= end:
            return None
        time.sleep(0.25)


def keep_try_log(data, since, n):
    """the engine log of try n (it ended with the refusal) is kept beside the next try's, which takes its name:
    player_<stamp>.log -> player_<stamp>.log.try<n>.txt (the logs zip takes it with the session)"""
    path = engine_log_since(data, since)
    if path:
        try:
            os.replace(path, f'{path}.try{n}.txt')
        except OSError:
            pass


def last_game_end(data, stamp):
    """when the game started before this session ended, as near as the logs say: the last write of the newest engine
    log but this session's own, or None"""
    folder = os.path.join(data, 'logs', 'game')
    try:
        times = [os.path.getmtime(os.path.join(folder, n)) for n in os.listdir(folder)
                 if n.startswith('player_') and n.endswith('.log') and n != f'player_{stamp}.log']
    except OSError:
        return None
    return max(times) if times else None


def ago(t):
    return 'not known' if t is None else f'{max(0.0, time.time() - t):.1f} s ago'


def say_retry(n):
    """the window's line for a try that starts now (stdout: the window ignores the rest of it)"""
    try:
        if sys.stdout is not None:
            sys.stdout.write(RETRY_LINE.format(n, START_TRIES) + '\n')
            sys.stdout.flush()
    except (OSError, ValueError):
        pass


EXIT_VR_LOST = 22610             # the game's own: RecompXrLossGuard.ExitCode (0x5852)
VR_LOST_SUFFIX = '.vrlost.txt'    # its marker beside the engine log: RecompXrLossGuard.MarkerSuffix


def read_vr_lost(path):
    """RecompXrLossGuard's marker ('key: value' lines) as a dict, or None"""
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            text = f.read(65536)
    except OSError:
        return None
    out = {}
    for line in text.splitlines():
        k, sep, v = line.partition(': ')
        if sep and k and all(c.islower() or c == '_' for c in k):
            out[k] = v.strip()
    return out


def vr_lost(data, since, code):
    """The game ended itself because the VR session was lost and Unity's OpenXR shutdown never came back
    (RecompXrLossGuard: exit code EXIT_VR_LOST, a marker beside the engine log). Returns (one line for the window: it
    shows what is said on stderr; the marker's lines for the play log) or None. Says what happened only."""
    marker = None
    path = engine_log_since(data, since)
    if path and os.path.isfile(path + VR_LOST_SUFFIX):
        marker = read_vr_lost(path + VR_LOST_SUFFIX)
    if code != EXIT_VR_LOST and marker is None:
        return None
    marker = marker or {}
    error = marker.get('last_xr_error') or ''
    if marker.get('kind') == 'error' or error:
        line = ('The VR session was lost: the VR runtime reported an error and stopped' + (f' ({error})' if error else '')
                + ', and the game was closed.')
    else:
        line = 'The VR session was lost: the VR runtime stopped, and the game was closed.'
    details = [f'VR session lost (exit code {code}): ' + ('; '.join(f'{k} {v}' for k, v in marker.items() if k != 'line')
                                                         if marker else 'no marker beside the engine log')]
    return line, details


def setup_running(data):
    """a build or an update of this data folder is running (rl_build.setup_busy: <data>\\setup.lock is held). The game
    is not started then: its files are being replaced. Never the reason the game does not start otherwise."""
    try:
        if HERE not in sys.path:
            sys.path.insert(0, HERE)
        import rl_build
        return rl_build.setup_busy(data, wait=1.0)
    except Exception:  # noqa: BLE001
        return False


def main(argv=None):
    global _log
    argv = list(sys.argv[1:] if argv is None else argv)
    game = None
    if '--game' in argv:
        i = argv.index('--game')
        if i + 1 >= len(argv):
            log('--game needs the game folder')
            return 2
        game = argv[i + 1]
        del argv[i:i + 2]
    debug = '--debug' in argv                     # Play (Debug): rl_debug.py
    argv = [x for x in argv if x != '--debug'] if debug else argv
    data = os.environ.get('RECOMPLAUNCHER_DATA')
    if not game:
        game = os.path.join(data, 'game') if data else os.path.join(top_folder(), 'recompdata', 'game')
    game = os.path.abspath(game)
    data = os.path.dirname(game)
    if '--key-check' in argv:
        return key_check(game)          # rl_build.py asks this while it holds the lock below
    if setup_running(data):
        log(BUSY)                       # before the play log: a start refused here leaves nothing behind
        return EXIT_BUSY
    stamp = time.strftime('%Y%m%d_%H%M%S')
    try:
        os.makedirs(os.path.join(data, 'logs'), exist_ok=True)
        _log = open(os.path.join(data, 'logs', 'play_' + stamp + '.log'), 'w', encoding='utf-8')
    except OSError:
        _log = None
    log(f'RETUBED start; RECOMPLAUNCHER={os.environ.get("RECOMPLAUNCHER", "")} '
        f'mode={os.environ.get("RECOMPLAUNCHER_MODE", "")}; game folder {game}', also_stderr=False)
    if not (os.path.isfile(os.path.join(game, STAMP)) and os.path.isfile(os.path.join(game, 'recomp_player.json'))):
        log('RETUBED is not built yet: press Set Up in RecompLauncher (it builds the game from your APK and '
            'content file, about half an hour).')
        return EXIT_NOT_BUILT
    argv, switches = game_flags(argv)
    for x in switches:
        log(f'debug switch for the game: {x} ({GAME_FLAGS[x]})', also_stderr=False)
    flags = [x for x in argv if x != '--']
    rt = None
    if '--desktop' not in flags and '--check' not in flags and '--help' not in flags:
        rt = openxr_runtime()
        under_wine = wine()
        if under_wine or not rt:
            for line in runtime_record():
                log(line, also_stderr=False)
        if rt and under_wine and not os.environ.get('XR_RUNTIME_JSON') and rt == wine_bridge():
            # the registry does not name a runtime in this prefix, Proton's bridge is there: name it to the game
            os.environ['XR_RUNTIME_JSON'] = rt
            log('OpenXR runtime: Proton\'s bridge, named to the game with XR_RUNTIME_JSON', also_stderr=False)
        if not rt and under_wine:
            # the check cannot be trusted under Wine or Proton: the game tries, and says so itself when it finds none
            log('No OpenXR runtime was found under Wine or Proton. The game starts anyway. If no picture comes in the '
                'headset, start RETUBED from Steam with Proton while SteamVR runs.')
            rt = '(none found, Wine)'
        if not rt:
            log('No OpenXR runtime is set up on this PC. Start Quest Link / Air Link, Virtual Desktop, or SteamVR '
                '(and make it the active OpenXR runtime), put the headset on, then press Play again. To look around '
                'without a headset, choose "Without a headset" in the game\'s settings.')
            return EXIT_NO_RUNTIME
        log(f'OpenXR runtime: {rt}', also_stderr=False)
    if '--check' not in flags and '--help' not in flags:
        xr_layer_start(game, rt, '--desktop' in flags)
    if fix_player_json(game):
        log('recomp_player.json updated with this folder\'s paths', also_stderr=False)
    cfg = json.load(open(os.path.join(game, 'recomp_player.json'), encoding='utf-8'))
    install_hdog(cfg['container'])
    launch = os.path.join(game, 'launch.py')
    argv = mods_start(data, game, argv)
    dbg, argv = debug_start(data, stamp, game, argv, cfg) if debug else (None, argv)
    log('handing over to ' + launch + ' ' + ' '.join(argv), also_stderr=False)
    for line in start_record():
        log(line, also_stderr=False)
    os.environ.setdefault('RETUBED_LOGS', os.path.join(data, 'logs', 'game'))
    # every start: the engine log takes this play log's stamp (player_<stamp>.log), however long the hand-over took
    os.environ[STAMP_ENV] = stamp
    tries, ended = 1, last_game_end(data, stamp)
    log(f'try 1 of up to {START_TRIES}: the last game ended {ago(ended)} (its engine log\'s last write)', also_stderr=False)
    while True:
        began = time.time()
        sys.argv = [launch] + argv
        try:
            runpy.run_path(launch, run_name='__main__')
        except SystemExit as e:
            code = e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
        else:
            debug_end(dbg, 0)
            return 0
        log(f'game finished with exit code {code}', also_stderr=False)
        lost = vr_lost(data, began, code)
        refused = not lost and time.time() - began <= REFUSED_WITHIN and vr_refused(data, began, code)
        if refused and tries < START_TRIES:
            exe = os.path.basename(cfg.get('exe') or 'RETUBED.exe')
            try:
                ended = wait_game_gone(game, exe)
                if ended is not None:
                    time.sleep(PAUSE)
            except KeyboardInterrupt:
                log(f'try {tries + 1} not started: stopped by the player', also_stderr=False)
                ended = None
            else:
                if ended is None:
                    log(f'try {tries + 1} not started: a program of the last game still ran after {GONE_WAIT:.0f} s',
                        also_stderr=False)
            if ended is not None:
                keep_try_log(data, began, tries)
                tries += 1
                log(f'try {tries} of up to {START_TRIES}: the PC VR app refused the graphics device on try {tries - 1} '
                    f'({VR_REFUSED}), the last game ended {ago(ended)}', also_stderr=False)
                say_retry(tries)
                continue
        if lost:
            for d in lost[1]:
                log(d, also_stderr=False)
            log(lost[0])
        why = None if lost else start_failure(data, began, code, tries)
        if why:
            log(why)
        mods_hint(data, code, explained=bool(why))
        debug_end(dbg, code)
        return code


def debug_start(data, stamp, game, argv, cfg):
    """Play (Debug) -> (the record of this PC or None, launch.py's arguments with the game's switches): rl_debug.py.
    A part that fails is logged; the game still starts, with its debug log if the switches got that far."""
    args = argv
    try:
        import rl_debug
        args = rl_debug.launch_argv(argv, rl_debug.paths(data, stamp)['log'])
        os.environ.update(rl_debug.env_additions(stamp))
        s = rl_debug.begin(data, stamp, game, args, openxr_runtime(), exe=cfg.get('exe') or 'RETUBED.exe',
                           app=os.path.dirname(CONVERTER), secrets=lambda: sound_key(cfg))
        log(f'debug session: {s.log} and {s.system}', also_stderr=False)
        return s, args
    except Exception as e:  # noqa: BLE001  (the record is extra: never the reason the game does not start)
        log(f'debug session: the PC record could not start ({e.__class__.__name__}: {e})', also_stderr=False)
        return None, args


def sound_key(cfg):
    """the FMOD bank key as launch.py derives it, in memory only: what a stall snapshot is searched for (rl_debug.py)"""
    try:
        sys.path.insert(0, cfg['kit_tools'])
        import fmod_key
        k = fmod_key.read_key(cfg['apk'], cfg['container'])
        return [k, k.encode('latin1', 'ignore').decode('utf-8', 'ignore')] if k else []
    except Exception:  # noqa: BLE001
        return []


def debug_end(dbg, code):
    if dbg:
        try:
            dbg.finish(code)
        except Exception as e:  # noqa: BLE001
            log(f'debug session: the PC record could not finish ({e.__class__.__name__}: {e})', also_stderr=False)


if __name__ == '__main__':
    sys.exit(main())
