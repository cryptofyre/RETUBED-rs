"""RETUBED mods: optional BepInEx 5 support, off by default.

The window's Mods page has the switch ("Mods on"); gui.py `mods on|off` does the work, and rl_play.py asks start()
(through modman.start, which prepares the Quest mods first) what the game start needs. The mods themselves (installing,
turning one on or off, the list) are modman.py's. With mods off (the default, and whenever this folder has no mods state) nothing
changes anywhere: no file beside the game program, the same command line as without this module.

Turning mods on the first time downloads the official BepInEx release named in PIN from its own release page on
github.com (nothing of BepInEx is in a RETUBED release), checks its size and SHA-256, and unpacks it into the data
folder, outside the game folder (a rebuild deletes and makes <data>\\game again; this folder stays):

  <data>\\mods\\mods.json                    the state: {"on": true|false, "bepinex": "<version unpacked>"}
  <data>\\mods\\BepInEx\\core\\...            BepInEx, HarmonyX, MonoMod, Mono.Cecil (from the zip)
  <data>\\mods\\BepInEx\\plugins\\            the player's plugins (.dll files)
  <data>\\mods\\BepInEx\\patchers\\           preloader patchers
  <data>\\mods\\BepInEx\\config\\BepInEx.cfg  written once, when it is not there (console window on, log file on); the
                                          player's own is never written over. One line in it is RETUBED's to change
                                          in place: [Logging.Console] Enabled, the Mods page's "Console window" box
                                          (set_console). Installs from before 0.2.14 had the console off: it is turned
                                          on once (migrate_console, "console_once" in mods.json), and never again
  <data>\\mods\\BepInEx\\LogOutput.log       BepInEx's log of the last start (BepInEx writes it)
  <data>\\mods\\doorstop\\winhttp.dll        UnityDoorstop from the zip, kept here
The download itself waits in <data>\\cache\\downloads (a part continues where it stopped; a whole one that is already
there is not downloaded again; once unpacked, turning mods off and on again downloads nothing).

At the start of the game (rl_play.py, start()): with mods on, winhttp.dll is copied beside the game program when it is
not there or is another file, and the game gets `--doorstop-enabled true --doorstop-target-assembly
<data>\\mods\\BepInEx\\core\\BepInEx.Preloader.dll` (UnityDoorstop reads them from the command line, so no
doorstop_config.ini is needed; BepInEx takes the folder above `core` as its own). With mods off, a winhttp.dll beside
the game program that RETUBED put there (the same bytes as the kept one, or as the pinned one) is removed, and nothing
is added.
For tests: the environment variable RETUBED_MODS_SOURCE (or gui.py mods on --source) is another address or a local
file to take the zip from; it is checked against PIN all the same. RETUBED_NO_CONSOLE=1 adds `--enable-console false`
(BepInEx's own override of the console setting, read from the command line) so an automated start opens no console.

The console window: BepInEx creates it itself when the setting is on (ConsoleManager -> ConsoleWindow.Attach: the
game has no console of its own, so AllocConsole, then CONOUT$ as its output). The game is a windowed program started
by pythonw (rl_play.py -> launch.py, subprocess without flags or redirected handles), so nothing in the way. It
closes with the game. Closing it ends the game, as in every BepInEx game (PreventClose stays BepInEx's default).
"""
import hashlib
import json
import os
import shutil
import time
import urllib.error
import urllib.request
import zipfile

import bepcfg

# the one BepInEx release RETUBED uses: BepInEx 5.4.23.6 for Windows x64 (Unity Mono games), with UnityDoorstop 4.
# winhttp_sha256: the zip's winhttp.dll, so a copy beside the game program is known as RETUBED's even without the kept one
PIN = {
    'version': '5.4.23.6',
    'url': 'https://github.com/BepInEx/BepInEx/releases/download/v5.4.23.6/BepInEx_win_x64_5.4.23.6.zip',
    'zip': 'BepInEx_win_x64_5.4.23.6.zip',
    'size': 642076,
    'sha256': '6c57a714a892efb4e9e1fef63d608a3391f30ec984031c465404e4ee381a0755',
    'winhttp_sha256': '0f39399eba05dea9419781187ae2a6b0555afcdf1859f1319b6213be7729013b',
}
PAGE = 'https://github.com/BepInEx/BepInEx/releases/tag/v5.4.23.6'
AGENT = 'RETUBED-setup'
STATE = 'mods.json'
PROXY = 'winhttp.dll'
SOURCE_ENV = 'RETUBED_MODS_SOURCE'
NO_CONSOLE_ENV = 'RETUBED_NO_CONSOLE'
CONSOLE = ('Logging.Console', 'Enabled')
CONSOLE_ADD = ['## Enables showing a console for log output.', '# Setting type: Boolean', '# Default value: false']
MAX_CONFIG = 1 << 20                  # BepInEx.cfg: bytes read

# BepInEx.cfg as written at the first enable: the console window on, as BepInEx games ship it, with BepInEx 5's
# defaults for the rest of [Logging.Console] (it closes with the game, closing it ends the game, and it shows every
# level but Debug), and the log file on. BepInEx writes every other key with its default when it starts.
CONFIG = """## BepInEx settings, written by RETUBED when mods were turned on.
## The Mods page's Console window box changes Enabled under [Logging.Console]. RETUBED changes nothing else here.

[Logging.Console]

## Enables showing a console for log output.
# Setting type: Boolean
# Default value: false
Enabled = true

## If enabled, will prevent closing the console (either by deleting the close button or in other platform-specific way).
# Setting type: Boolean
# Default value: false
PreventClose = false

## If true, console is set to the Shift-JIS encoding, otherwise UTF-8 encoding.
# Setting type: Boolean
# Default value: false
ShiftJisEncoding = false

## Hints console manager on what handle to assign as StandardOut. Possible values:
## Auto - lets BepInEx decide how to redirect console output
## ConsoleOut - prefer redirecting to console output; if possible, closes original standard output
## StandardOut - prefer redirecting to standard output; if possible, closes console out
# Setting type: ConsoleOutRedirectType
# Default value: Auto
# Acceptable values: Auto, ConsoleOut, StandardOut
StandardOutType = Auto

## Which log levels to show in the console output.
# Setting type: LogLevel
# Default value: Fatal, Error, Warning, Message, Info
# Acceptable values: None, Fatal, Error, Warning, Message, Info, Debug, All
# Multiple values can be set at the same time by separating them with , (e.g. Debug, Warning)
LogLevels = Fatal, Error, Warning, Message, Info

[Logging.Disk]

## Enables writing log messages to disk.
# Setting type: Boolean
# Default value: true
Enabled = true
"""


class Stop(Exception):
    """mods could not be turned on: the message says why, in a sentence for the window"""


def T(key, **values):
    """the player's text: modman.TEXT, the one table of the mod manager's sentences (imported when needed: modman
    imports this module)"""
    import modman
    return modman.T(key, **values)


# ------------------------------------------------------------------------------------------------- where things are
def folder(data):
    return os.path.join(data, 'mods')


def bepinex_dir(data):
    return os.path.join(folder(data), 'BepInEx')


def preloader(data):
    return os.path.join(bepinex_dir(data), 'core', 'BepInEx.Preloader.dll')


def kept_proxy(data):
    """RETUBED's own copy of UnityDoorstop's winhttp.dll, outside the game folder"""
    return os.path.join(folder(data), 'doorstop', PROXY)


def download_dir(data):
    return os.path.join(data, 'cache', 'downloads')


def state(data):
    try:
        with open(os.path.join(folder(data), STATE), encoding='utf-8') as f:
            doc = json.load(f)
        return doc if isinstance(doc, dict) else {}
    except (OSError, ValueError):
        return {}


def save_state(data, **kw):
    doc = dict(state(data), **kw)
    path = os.path.join(folder(data), STATE)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + '.tmp', 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1)
    os.replace(path + '.tmp', path)
    return doc


def installed(data):
    """BepInEx of the pinned version is unpacked here, with the kept winhttp.dll"""
    return (state(data).get('bepinex') == PIN['version'] and os.path.isfile(preloader(data))
            and os.path.isfile(kept_proxy(data)))


def is_on(data):
    """the player turned mods on, and BepInEx is here to start with"""
    return state(data).get('on') is True and installed(data)


def view(data):
    """what the window shows (gui.py status). console: the Console window box (None: BepInEx is not here)"""
    if installed(data):
        migrate_console(data)
    return {'on': is_on(data), 'folder': bepinex_dir(data), 'version': PIN['version'], 'console': console(data)}


# ------------------------------------------------------------------------------------------------- the console window
def config_path(data):
    return os.path.join(bepinex_dir(data), 'config', 'BepInEx.cfg')


def _read_config(data):
    """BepInEx.cfg as (bom, text), or None when it is not there or cannot be read"""
    try:
        with open(config_path(data), 'rb') as f:
            blob = f.read(MAX_CONFIG + 1)
    except OSError:
        return None
    return None if len(blob) > MAX_CONFIG else bepcfg.decode(blob)


def console(data):
    """whether BepInEx opens its console window: [Logging.Console] Enabled in BepInEx.cfg (BepInEx's default, off,
    when the line or the file is not there). None when BepInEx is not here."""
    if not installed(data):
        return None
    got = _read_config(data)
    if got is None:
        return False
    e = bepcfg.find(bepcfg.parse(got[1])[1], *CONSOLE)
    return e is not None and e['raw'].strip().lower() == 'true'


def set_console(data, on):
    """the console window on or off: that one line of BepInEx.cfg changed in place (added when it is not there; the
    whole file written when there is none), nothing else in the file. It counts as the one-time change too."""
    path = config_path(data)
    if not os.path.exists(path):
        write_config(data)
    got = _read_config(data)
    if got is None:
        raise OSError(f'{path} could not be read')
    bom, text = got
    new = bepcfg.set_value(text, *CONSOLE, 'true' if on else 'false', add=CONSOLE_ADD)
    if new != text:
        with open(path + '.tmp', 'wb') as f:
            f.write(bepcfg.encode(bom, new))
        os.replace(path + '.tmp', path)
    save_state(data, console_once=True)
    return on


def migrate_console(data):
    """once per install: the console window turned on in a BepInEx.cfg written before 0.2.14 (console off then), and
    remembered in mods.json, so a player who turns it off later keeps it off. True when the file was changed."""
    if state(data).get('console_once') or not os.path.isfile(config_path(data)):
        return False
    try:
        was = console(data)
        set_console(data, True)
        return not was
    except OSError:
        return False                                  # in use or read-only: the next look tries again


# ------------------------------------------------------------------------------------------------- turning it on
def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while True:
            b = f.read(1 << 20)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def source_of(source=None):
    return source or os.environ.get(SOURCE_ENV) or PIN['url']


def _open(source, offset):
    """(stream, resumed): an http(s) address with a Range request when a part is there, or a local file (tests)"""
    if source.lower().startswith(('http://', 'https://')):
        req = urllib.request.Request(source, headers={'User-Agent': AGENT, **({'Range': f'bytes={offset}-'} if offset else {})})
        r = urllib.request.urlopen(req, timeout=60)
        return r, bool(offset) and r.status == 206
    path = source[len('file:///'):] if source.lower().startswith('file:///') else source
    f = open(path, 'rb')
    f.seek(offset)
    return f, bool(offset)


def fetch(data, source=None, progress=None):
    """the pinned zip in <data>\\cache\\downloads: there already (checked), else downloaded, continuing a part ->
    (path, downloaded)"""
    os.makedirs(download_dir(data), exist_ok=True)
    dst = os.path.join(download_dir(data), PIN['zip'])
    if os.path.isfile(dst):
        if os.path.getsize(dst) == PIN['size'] and sha256_file(dst) == PIN['sha256']:
            return dst, False
        os.remove(dst)
    part = dst + '.part'
    have = os.path.getsize(part) if os.path.isfile(part) else 0
    if have >= PIN['size']:
        os.remove(part)                 # as long as the whole file or longer, and not it: start over
        have = 0
    try:
        stream, resumed = _open(source_of(source), have)
        with stream:
            if not resumed:
                have = 0
            with open(part, 'ab' if have else 'wb') as f:
                done = have
                while True:
                    b = stream.read(1 << 16)
                    if not b:
                        break
                    f.write(b)
                    done += len(b)
                    if progress:
                        progress(done, PIN['size'])
                    if done > PIN['size']:
                        break
    except (OSError, ValueError) as e:
        raise Stop(T('bepinex_no_download')) from e
    size = os.path.getsize(part)
    if size < PIN['size']:
        raise Stop(T('bepinex_incomplete'))
    if size != PIN['size'] or sha256_file(part) != PIN['sha256']:
        os.remove(part)
        raise Stop(T('bepinex_wrong_file', version=PIN['version']))
    os.replace(part, dst)
    return dst, True


def unsafe_name(name):
    name = name.replace('\\', '/')
    return name.startswith('/') or '..' in name.split('/') or ':' in name


def unpack(zpath, data):
    """BepInEx\\core and UnityDoorstop's files from the zip into <data>\\mods. Only `core` and `doorstop` are
    replaced: plugins, patchers, config and the log stay as they are. The zip's doorstop_config.ini is left out (the
    game start names everything on the command line)."""
    top = folder(data)
    new = os.path.join(top, '.new')
    shutil.rmtree(new, ignore_errors=True)
    with zipfile.ZipFile(zpath) as z:
        for info in z.infolist():
            name = info.filename.replace('\\', '/')
            if info.is_dir() or unsafe_name(name):
                continue
            if name.startswith('BepInEx/core/'):
                out = os.path.join(new, 'core', *name[len('BepInEx/core/'):].split('/'))
            elif name in (PROXY, '.doorstop_version', 'changelog.txt'):
                out = os.path.join(new, 'doorstop', name)
            else:
                continue
            os.makedirs(os.path.dirname(out), exist_ok=True)
            with z.open(info) as src, open(out, 'wb') as dst:
                shutil.copyfileobj(src, dst)
    if not os.path.isfile(os.path.join(new, 'core', 'BepInEx.Preloader.dll')) or \
            not os.path.isfile(os.path.join(new, 'doorstop', PROXY)):
        shutil.rmtree(new, ignore_errors=True)
        raise Stop(T('bepinex_zip_lacks'))
    for part, dest in ((os.path.join(new, 'core'), os.path.join(bepinex_dir(data), 'core')),
                       (os.path.join(new, 'doorstop'), os.path.dirname(kept_proxy(data)))):
        if os.path.isdir(dest):
            shutil.rmtree(dest)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        os.replace(part, dest)
    shutil.rmtree(new, ignore_errors=True)


def write_config(data):
    """BepInEx.cfg, only when there is none: True when it was written"""
    path = os.path.join(bepinex_dir(data), 'config', 'BepInEx.cfg')
    if os.path.exists(path):
        return False
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\r\n') as f:
        f.write(CONFIG)
    return True


def enable(data, source=None, progress=None):
    """mods on: BepInEx downloaded and unpacked when it is not here yet, its folders made, the state saved last (so a
    stop on the way leaves mods off) -> {'downloaded': bool, 'config': bool}. Raises Stop with the reason."""
    downloaded = False
    if not installed(data):
        zpath, downloaded = fetch(data, source, progress)
        try:
            unpack(zpath, data)
        except (OSError, zipfile.BadZipFile) as e:
            raise Stop(T('bepinex_unpack_failed', folder=folder(data))) from e
        save_state(data, bepinex=PIN['version'])
    try:
        for sub in ('plugins', 'patchers', 'config'):
            os.makedirs(os.path.join(bepinex_dir(data), sub), exist_ok=True)
        config = write_config(data)
        if config:
            save_state(data, console_once=True)       # written with the console on: nothing to change later
        else:
            migrate_console(data)
        save_state(data, on=True, bepinex=PIN['version'], changed=time.time())
    except OSError as e:
        raise Stop(T('bepinex_not_writable', folder=folder(data))) from e
    return {'downloaded': downloaded, 'config': config}


def disable(data, game=None):
    """mods off: the state says so, and RETUBED's winhttp.dll is taken from beside the game program now (it would be
    at the next start otherwise). BepInEx, the plugins and their settings stay in <data>\\mods for later."""
    if os.path.isfile(os.path.join(folder(data), STATE)) or os.path.isdir(folder(data)):
        save_state(data, on=False, changed=time.time())
    where = exe_dir(game or os.path.join(data, 'game'))
    try:
        return remove_proxy(where, kept_proxy(data)) if where else False
    except OSError:
        return False                 # in use (the game runs): the next start removes it


# ------------------------------------------------------------------------------------------------- the game start
def exe_dir(game):
    """the folder of the game program (recomp_player.json's exe), or None when the game folder is not there"""
    try:
        with open(os.path.join(game, 'recomp_player.json'), encoding='utf-8') as f:
            exe = json.load(f).get('exe') or 'RETUBED.exe'
    except (OSError, ValueError, AttributeError):
        return None
    return os.path.dirname(os.path.join(os.path.abspath(game), exe))


def same_file(a, b):
    try:
        if os.path.getsize(a) != os.path.getsize(b):
            return False
        with open(a, 'rb') as fa, open(b, 'rb') as fb:
            return fa.read() == fb.read()
    except OSError:
        return False


def ours(path, kept):
    """is the winhttp.dll at path one RETUBED put there: the same bytes as the kept copy, or as the pinned one"""
    if not os.path.isfile(path):
        return False
    if os.path.isfile(kept) and same_file(path, kept):
        return True
    try:
        return sha256_file(path) == PIN['winhttp_sha256']
    except OSError:
        return False


def place_proxy(where, kept):
    """kept winhttp.dll beside the game program, when it is not there or is another file -> 'placed' or 'there'"""
    dst = os.path.join(where, PROXY)
    if os.path.isfile(dst) and same_file(dst, kept):
        return 'there'
    shutil.copyfile(kept, dst + '.tmp')
    os.replace(dst + '.tmp', dst)
    return 'placed'


def remove_proxy(where, kept):
    """a winhttp.dll beside the game program that RETUBED put there is removed (another one is left alone) -> True
    when one was removed"""
    dst = os.path.join(where, PROXY)
    if not ours(dst, kept):
        return False
    os.remove(dst)
    return True


def doorstop_args(target):
    """what UnityDoorstop reads from the game's command line: on, and the assembly it loads (an absolute path)"""
    return ['--doorstop-enabled', 'true', '--doorstop-target-assembly', os.path.abspath(target)]


def start(data, game, log=None):
    """for rl_play.py, right before the game starts: the arguments to add for mods ([] with mods off), with
    winhttp.dll put beside the game program or taken away to match"""
    say = log or (lambda msg: None)
    where = exe_dir(game)
    if not where:
        return []
    kept = kept_proxy(data)
    if not is_on(data):
        try:
            if remove_proxy(where, kept):
                say(f'mods are off: removed RETUBED\'s {PROXY} beside the game program')
        except OSError as e:
            say(f'mods are off; {PROXY} beside the game program could not be removed: {e}')
        if state(data).get('on') is True:
            say(f'mods are on, but BepInEx {PIN["version"]} is not complete in {folder(data)}: started without mods. '
                'Turn mods off and on again in Options to get it again.')
        return []
    how = place_proxy(where, kept)
    if migrate_console(data):
        say('mods: the BepInEx console window is on now (once, for installs from before 0.2.14)')
    say(f'mods are on: BepInEx {PIN["version"]} from {bepinex_dir(data)}; {PROXY} {how} beside the game program; '
        f'console window {"on" if console(data) else "off"}')
    args = doorstop_args(preloader(data))
    if os.environ.get(NO_CONSOLE_ENV):
        args += ['--enable-console', 'false']           # tests: BepInEx's own override, the file stays as it is
        say(f'mods: {NO_CONSOLE_ENV} is set, so no console window')
    return args


# ------------------------------------------------------------------------------------------------- the logs zip
def plugins(data):
    """[(name relative to plugins, size)] of every file in BepInEx\\plugins"""
    root = os.path.join(bepinex_dir(data), 'plugins')
    out = []
    for dp, dns, fns in os.walk(root):
        dns.sort()
        for fn in sorted(fns):
            p = os.path.join(dp, fn)
            try:
                out.append((os.path.relpath(p, root).replace(os.sep, '/'), os.path.getsize(p)))
            except OSError:
                pass
    return out


def log_files(data):
    """BepInEx's log of the last start, for the logs zip: [(path, name in the zip)]"""
    p = os.path.join(bepinex_dir(data), 'LogOutput.log')
    return [(p, 'mods/LogOutput.log')] if os.path.isfile(p) else []


def about_lines(data):
    """what about.txt in the logs zip says of mods: on or off, and the plugin files (names and sizes only)"""
    if not os.path.isdir(folder(data)):
        return ['Mods: off (never turned on)']
    lines = [f'Mods: {"on" if is_on(data) else "off"} (BepInEx {state(data).get("bepinex") or "not unpacked"})']
    files = plugins(data)
    lines.append(f'Plugin files in {os.path.join("mods", "BepInEx", "plugins")}: {len(files)}')
    lines += [f'    {n} ({s:,} bytes)' for n, s in files]
    return lines
