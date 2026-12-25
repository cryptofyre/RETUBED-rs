"""RETUBED headset tool: copy your game files and your saves from your own Quest to this PC, over a USB cable, and
send your PC saves back to the Quest.

In a release: `RETUBED.exe --headset` (or double-click app\\RETUBED-headset.cmd) for a small menu; RETUBED.exe's own
first-run setup (recomp/release/first_run.py) uses this module for the same steps. In the source tree: run
`python recomp/headset.py` with no arguments. The same actions as commands, for scripts:

  python recomp/headset.py status
      Is the headset connected and allowed, is the game installed, is it the version RETUBED supports.
  python recomp/headset.py extract [--out DIR] [--yes]
      Copy the game's APK and its content file (footlong.base.hdog, about 2.9 GB together) into DIR.
      Default DIR: {data}\\game_files, where {data} is RECOMPLAUNCHER_DATA when set, else the recompdata folder next
      to the RETUBED.exe of the release this tool is in, else the game_files folder at the top of the source tree.
      A file that is already there with the right size and SHA-256 is not copied again.
  python recomp/headset.py import-saves [--from-slot N] [--to-slot M | --all] [--vault | --no-vault]
                                        [--global | --no-global] [--dest DIR | --userdata DIR] [--game-folder DIR]
                                        [--dry-run] [--yes]
      Copy save slots from the headset into the folder RETUBED reads its saves from. Slots are numbered 1-3 as in the
      game's main menu (slot 1 = SaveData\\Profile0). Default: slot 1 (or the only / most recent slot on the
      headset) into the same slot on the PC. The PC slot that is replaced is backed up first, into
      <dest>\\SaveBackups\\<date_time>; backups are never deleted.
  python recomp/headset.py import-saves --restore [NAME] [--dry-run] [--yes]
      Put back what the newest backup (or backup NAME) holds: undoes the last import. Needs no headset.
  python recomp/headset.py import-saves --list-backups
  python recomp/headset.py export-saves [--from-slot N] [--to-slot M | --all] [--vault | --no-vault]
                                        [--global | --no-global] [--dest DIR] [--dry-run] [--yes] [--replace-newer]
      The other way: send save slots from this PC's saves folder to the headset. The game must be installed and NOT
      running on the headset. What it replaces on the headset is first copied to this PC, into
      <dest>\\SaveBackups\\<date_time>\\headset-before.
  python recomp/headset.py export-saves --restore [NAME] [--dry-run] [--yes]
      Put back on the headset what the newest send (or backup NAME) replaced there.
  python recomp/headset.py export-saves --list-backups
  python recomp/headset.py saves-json [--dest DIR]
      Both sides' slots as one JSON document (what each slot card of the game would show: XP, level, certifications,
      work orders, playtime; when it was saved). For the Saves page of RETUBED.exe's window. Reads only.
  python recomp/headset.py import-venture [--all | --from-slot N [--to-slot M]] [--only-empty] [--vault] [--dest DIR]
                                         [--venture DIR] [--yes] [--replace-newer] [--dry-run]
      Copy save slots from the Venture emulator on this PC (the Quest game run by Venture keeps its saves in
      %LOCALAPPDATA%\\Venture\\data\\users\\<id>\\com.rustltd.h3vr2\\external-data\\files) into the PC's saves folder, with
      the same backup, the same check for newer saves and the same --restore as import-saves. --only-empty: only
      into slots that are empty here (nothing is replaced; what the setup does by itself). Venture's own files are
      only read.
  python recomp/headset.py export-venture [--all | --from-slot N [--to-slot M]] [--vault] [--dest DIR] [--yes]
                                         [--replace-newer] [--dry-run]
      The other way: PC slots into Venture's saves of the game. Venture must not be running the game
      (venture-runtime.exe). What it replaces there is first copied to <dest>\\SaveBackups\\<date_time>\\venture-before.
      Venture keeps no index of its saves: the game in it reads the same files the Quest has.
  python recomp/headset.py export-venture --restore [NAME] [--yes] / --list-backups
      Put back in Venture what the newest change there (or backup NAME) replaced.
  python recomp/headset.py swap-saves --side pc|headset|venture --a N --b M [--dest DIR] [--yes]
      Two slots of the same side change places (a slot and an empty one: the save moves). Both are backed up first
      like any other change, and the same --restore puts them back (import-saves --restore for this PC,
      export-saves --restore for the headset, export-venture --restore for Venture).
  python recomp/headset.py delete-slot --side pc|headset|venture --slot N [--yes]
      Empty one slot. It is backed up first like a replaced save, and the same --restore puts it back.
  python recomp/headset.py export-slot --side pc|headset|venture --slot N --zip FILE.zip [--vault]
      One slot (and with --vault the Vault of that side) as a .zip: SaveData/Profile<N-1>/... and Vault/..., the
      layout found-json reads back. Reads only.
  python recomp/headset.py found-json --path PATH [--work-dir DIR]
      The saves in a folder or a backup file (.zip, .tar, .tar.gz / .tgz) the player picked, as slot cards (JSON).
      Slots are found by what they hold, at any place in it (see "saves: from a folder or a file" below).
  python recomp/headset.py place-found --path PATH --from-slot N --to pc|headset|venture [--to-slot M] [--vault]
                                      [--yes] [--replace-newer] [--dry-run] [--work-dir DIR]
      One slot found there into a slot of this PC, the headset, or Venture, with the same checks and backups as the
      other commands. The picked file or folder is only read.

Newer saves: before either transfer the tool compares the dates. When the save that would be replaced is NEWER than
the one copied over it, it says so with both dates and asks a separate question whose default is No; when it cannot
ask (--yes, or no console), it stops unless --replace-newer is given. The same for Vault items of the same name.
Imported and sent files keep the date they had on the side they came from, so the comparison stays right afterwards.

Common options: --adb PATH (adb.exe to use), --serial SERIAL (which device, when several are connected),
--connect HOST[:PORT] (wireless adb: connect to the headset over the network first).

Where the saves go (import-saves, first match): --dest / --userdata DIR; RECOMPLAUNCHER_DATA\\userdata when set;
the RecompLauncher install named by --game-folder, or the release this tool is in, when its recompdata\\userdata
exists (the game was played through RecompLauncher); else Windows' usual per-user folder
%USERPROFILE%\\AppData\\LocalLow\\RETUBED\\RETUBED (the game started by hand). The tool says which one and why.

What it does on the headset: status, extract and import-saves only read. adb devices / connect, `shell` with getprop,
pm path, dumpsys package, ls, stat, find (listing only), sha256sum, pidof, and `pull`: nothing is written to or
deleted from the headset by them.
export-saves (and swap-saves, delete-slot, and place-found for the headset, by the same steps) write there, and only inside the game's own data folder
(/sdcard/Android/data/com.rustltd.h3vr2/files): `push` into a working folder (.retubed_tmp), then `mkdir -p`,
`mv -f` to move the checked files into SaveData / Vault and the replaced ones out, `chmod 660` and `touch` to give
a sent file the mode and the date a save has, and `rm -r` of that working folder only. No other command can be run by this tool (Adb.shell, Adb.shell_write).

Quest saves work on the PC as they are: the game writes the same gzip-compressed JSON files
(SaveData\\Profile<N>\\<namespace>\\<name>.json.gz, Vault\\Objects|Loadouts|Scenes\\*.json.gz) on both, under its
data folder, so a plain copy is a complete import.

Exit codes:
  0  done (status: connected, game installed, supported version)
  1  something unexpected went wrong (the message says what)
  2  wrong command line
  3  adb was not found or does not start
  4  no headset, not allowed yet (USB debugging prompt), offline, or several headsets and none chosen
  5  the game is not installed on the headset, or its content / saves are not there
  6  not enough free disk space
  7  a copy failed or arrived damaged (nothing was changed on the PC)
  8  the game on the headset (or a copied file) is a different version than this RETUBED release supports
  9  the game is running (RETUBED on this PC, or the game on the headset when sending saves to it): close it first
  10 stopped: you said no, pressed Ctrl-C, or an overwrite needs --yes (a newer save: --replace-newer) when the
     tool cannot ask
  11 nothing to do: no save to copy, or no backup to put back
"""
import argparse
import contextlib
import gzip
import hashlib
import io
import json
import math
import os
import re
import shutil
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
PACKAGE = 'com.rustltd.h3vr2'
DEVICE_FILES = '/sdcard/Android/data/' + PACKAGE + '/files'          # the game's Application.persistentDataPath
CONTENT_NAME = 'footlong.base.hdog'
CONTENT_PATHS = ['/sdcard/Android/obb/' + PACKAGE + '/' + CONTENT_NAME,  # where the game keeps it (REQUIREMENTS.md)
                 DEVICE_FILES + '/' + CONTENT_NAME]
CONTENT_SEARCH = ['/sdcard/Android/obb/' + PACKAGE, DEVICE_FILES]
APK_NAME = PACKAGE + '.apk'
# add-on modules: one more content file each, which the game downloads beside footlong.base.hdog when the account owns
# it. RETUBED takes one along when it is there (recomp/player/convert_content.py ADDONS pins the same hashes).
# 'sha256' is the pack a headset on the supported build holds (v200599: the pre-order sight is no melee weapon any
# more, one flag of one component; v200609 ships the same pack byte for byte). 'also' are packs of earlier builds, which a game set up before that update keeps
# beside its content file: the same items, converted the same way, and still taken along.
ADDONS = {'footlong.preorder_meta.hdog': {'label': 'the pre-order pack',
                                          'sha256': '6deafa3eba338aa1f01ff962930f48474c4aa3072bba7b1c61bc79dfda948918',
                                          'also': ('3a15ae902d5c9018d5875cfc71161c4d8bb64daf6a66c190d03c1168004f0874',)}}


def addon_known(name, sha):
    """true when the file of this name and SHA-256 is an add-on this release converts"""
    meta = ADDONS.get(name)
    return bool(meta) and sha in (meta['sha256'],) + tuple(meta.get('also', ()))


def apk_version(path):
    """(versionCode, versionName) of an APK file, read from its AndroidManifest.xml (Android's binary XML: the
    attributes of the first element, <manifest>), or (None, None). Says which build of the game a file is."""
    import struct, zipfile
    try:
        with zipfile.ZipFile(path) as z:
            b = z.read('AndroidManifest.xml')
        if struct.unpack_from('<H', b, 0)[0] != 0x0003:
            return None, None
        strings, p, code, name = [], 8, None, None
        while p + 8 <= len(b):
            kind, head, size = struct.unpack_from('<HHI', b, p)
            if size < 8:
                break
            if kind == 0x0001:                                   # the string pool
                count, _styles, flags, start = struct.unpack_from('<IIII', b, p + 8)[:4]
                offs = struct.unpack_from(f'<{count}I', b, p + head)
                base = p + start
                for o in offs:
                    q = base + o
                    if flags & 0x100:                            # UTF-8: two lengths (characters, bytes), each 1 or 2 bytes
                        q += 2 if b[q] & 0x80 else 1
                        n = b[q]; q += 1
                        if n & 0x80:
                            n = ((n & 0x7F) << 8) | b[q]; q += 1
                        strings.append(b[q:q + n].decode('utf-8', 'replace'))
                    else:
                        n = struct.unpack_from('<H', b, q)[0]; q += 2
                        if n & 0x8000:
                            n = ((n & 0x7FFF) << 16) | struct.unpack_from('<H', b, q)[0]; q += 2
                        strings.append(b[q:q + 2 * n].decode('utf-16-le', 'replace'))
            elif kind == 0x0102:                                 # the first element: <manifest ...>
                astart, asize, acount = struct.unpack_from('<HHH', b, p + 24)
                for i in range(acount):
                    q = p + 16 + astart + i * asize
                    _ns, an, raw, _sz, _r, typ, data = struct.unpack_from('<IIIHBBI', b, q)
                    attr = strings[an] if an < len(strings) else ''
                    if attr == 'versionCode':
                        code = data
                    elif attr == 'versionName':
                        name = strings[raw] if raw != 0xFFFFFFFF and raw < len(strings) else \
                            strings[data] if typ == 3 and data < len(strings) else str(data)
                return code, name
            p += size
    except (OSError, KeyError, ValueError, IndexError, struct.error, zipfile.BadZipFile):
        pass
    return None, None


def addons_off():
    """the player chose not to import add-ons (the window's "Import pre-order DLC" box; RECOMP_ADDONS_OFF=1)"""
    return os.environ.get('RECOMP_ADDONS_OFF') == '1'


def addons_beside(content, kept=None, found=False):
    """the add-on files a build from this content file (footlong.base.hdog) takes along, by name -> path: the ones
    in `kept` (RETUBED's own <data>/addons: found later, or chosen by hand) before the ones beside the content file.
    None when the player turned add-ons off (addons_off); found=True: what is there, whatever the player chose."""
    out = {}
    if addons_off() and not found:
        return out
    for d in ([kept] if kept else []) + ([os.path.dirname(os.path.abspath(content))] if content else []):
        for n in sorted(ADDONS):
            if n not in out and os.path.isfile(os.path.join(d, n)):
                out[n] = os.path.join(d, n)
    return out
DEVICE_TMP = DEVICE_FILES + '/.retubed_tmp'                             # export-saves: this tool's working folder there
SLOTS = 3                                                              # SaveManager.MaxProfiles
GAME_PROCESSES = ('RETUBED.exe',)
STAMP = '.headset_hashes.json'

EXIT_OK, EXIT_ERROR, EXIT_USAGE, EXIT_NO_ADB, EXIT_NO_DEVICE, EXIT_NOT_INSTALLED = 0, 1, 2, 3, 4, 5
EXIT_DISK, EXIT_COPY, EXIT_BUILD, EXIT_RUNNING, EXIT_CANCELED, EXIT_NOTHING = 6, 7, 8, 9, 10, 11

# read-only device commands (first word) this tool may run in `adb shell` (the few that write: Adb.shell_write)
SHELL_ALLOWED = {'getprop', 'pm', 'dumpsys', 'ls', 'stat', 'find', 'sha256sum', 'md5sum', 'pidof'}

INPUT = input   # tests replace these two
IS_TTY = None   # None: ask sys.stdin
GUIDED = False  # True when recomp/release/first_run.py drives this module: it builds the game itself afterwards


class Fail(Exception):
    def __init__(self, code, *lines):
        super().__init__(lines[0] if lines else '')
        self.code = code
        self.lines = list(lines)


# --------------------------------------------------------------------------------------------- small helpers
def say(*lines):
    for line in lines:
        print(line, flush=True)


def interactive():
    if IS_TTY is not None:
        return IS_TTY
    try:
        if sys.stdin is None or not sys.stdin.isatty():
            return False
        if os.name == 'nt':   # NUL also says isatty(): only a real console window counts
            import ctypes
            import msvcrt
            mode = ctypes.c_uint32()
            h = msvcrt.get_osfhandle(sys.stdin.fileno())
            return bool(ctypes.windll.kernel32.GetConsoleMode(ctypes.c_void_p(h), ctypes.byref(mode)))
        return True
    except (AttributeError, ValueError, OSError, ImportError):
        return False


def ask(prompt, default=''):
    try:
        s = INPUT(prompt + ' ').strip()
    except EOFError:            # the input was closed: stop instead of answering every question with its default
        raise KeyboardInterrupt
    return s or default


def ask_yes(prompt, default=True):
    while True:
        s = ask(prompt + (' [Y/n]' if default else ' [y/N]'), 'y' if default else 'n').lower()
        if s in ('y', 'yes'):
            return True
        if s in ('n', 'no'):
            return False
        say('  Please type y (yes) or n (no) and press Enter.')


def human(n):
    if n is None:
        return '?'
    if n >= 1e9:
        return f'{n / 1e9:.2f} GB'
    if n >= 1e6:
        return f'{n / 1e6:.1f} MB'
    if n >= 1e3:
        return f'{n / 1e3:.0f} KB'
    return f'{n} bytes'


def files(n):
    return f'{n} file' + ('' if n == 1 else 's')


def when(t):
    return time.strftime('%Y-%m-%d %H:%M', time.localtime(t)) if t else '?'


def q(s):
    """quote for the headset's shell"""
    return "'" + s.replace("'", "'\\''") + "'"


def sha256_file(path, label=None):
    h = hashlib.sha256()
    total = os.path.getsize(path)
    done, last = 0, time.time()
    with open(path, 'rb') as f:
        for b in iter(lambda: f.read(8 << 20), b''):
            h.update(b)
            done += len(b)
            if label and time.time() - last > 1.0:
                last = time.time()
                progress_line(f'  Checking {label}: {100 * done // max(total, 1)}%')
    if label and total > 64 << 20:
        progress_line(f'  Checking {label}: done', end=True)
    return h.hexdigest()


_last_plain = 0.0


def progress_line(text, end=False):
    """one progress line, rewritten in place in a console; in a log, at most one line every 15 s"""
    global _last_plain
    if interactive():
        sys.stdout.write('\r' + text.ljust(78) + ('\n' if end else ''))
        sys.stdout.flush()
    elif text.strip() and (end or time.time() - _last_plain >= 15):
        _last_plain = time.time()
        say(text)


# --------------------------------------------------------------------------------------------- what is supported
def load_supported():
    """the one supported build: recomp/supported.json (APK), recomp/player/convert_content.py (content file)"""
    s = {'build': None, 'version_name': None, 'version_code': None, 'apk_sha256': None, 'apk_size': None,
         'content_sha256': None, 'content_size': None}
    try:
        with open(os.path.join(HERE, 'supported.json'), encoding='utf-8') as f:
            g = json.load(f)['game']
        s['build'] = g.get('build')
        s['version_name'] = g.get('version_name')        # the store's name of that build: 20261221A
        m = re.search(r'\d+', s['build'] or '')
        s['version_code'] = int(m.group(0)) if m else None
        s['apk_sha256'] = (g.get('apk_sha256') or '').lower() or None
        s['apk_size'] = g.get('apk_size')
    except (OSError, ValueError, KeyError):
        pass
    try:
        with open(os.path.join(HERE, 'player', 'convert_content.py'), encoding='utf-8') as f:
            m = re.search(r"'footlong\.base\.hdog':\s*'([0-9a-fA-F]{64})'", f.read())
        s['content_sha256'] = m.group(1).lower() if m else None
    except OSError:
        pass
    try:
        with open(os.path.join(HERE, 'release', 'release_pins.json'), encoding='utf-8') as f:
            s['content_size'] = json.load(f)['game']['content_size']
    except (OSError, ValueError, KeyError):
        pass
    return s


SUPPORTED = load_supported()


# --------------------------------------------------------------------------------------------- where things are
def release_root():
    """the folder of the release's own files this tool is in (<release>\\converter\\recomp\\headset.py: the app
    folder of a release, <top>\\app), or None"""
    root = os.path.normpath(os.path.join(HERE, '..', '..'))
    if os.path.isfile(os.path.join(root, 'release.json')) and os.path.isdir(os.path.join(root, 'converter')):
        return root
    return None


def top_root():
    """the RETUBED folder a person sees, the one with RETUBED.exe (and recompdata) in it: the folder above app\\ in a
    release (<top>\\RETUBED.exe, <top>\\app\\converter\\...), the release folder itself in the earlier layout with
    everything at the top, or None (a source checkout)"""
    r = release_root()
    if not r:
        return None
    up = os.path.dirname(r)
    if os.path.basename(r).lower() == 'app' and os.path.isfile(os.path.join(up, 'RETUBED.exe')):
        return up
    return r


def data_dir():
    """{data}: RECOMPLAUNCHER_DATA, else the recompdata folder next to the release's RETUBED.exe, else None (a source
    checkout)"""
    d = os.environ.get('RECOMPLAUNCHER_DATA')
    if d:
        return os.path.abspath(d)
    r = top_root()
    return os.path.join(r, 'recompdata') if r else None


def default_out():
    d = data_dir()
    return os.path.join(d, 'game_files') if d else os.path.normpath(os.path.join(HERE, '..', 'game_files'))


def locallow_dir():
    if os.name == 'nt':
        base = os.environ.get('USERPROFILE') or os.path.expanduser('~')
        return os.path.join(base, 'AppData', 'LocalLow', 'RETUBED', 'RETUBED')
    return os.path.join(os.path.expanduser('~'), '.config', 'unity3d', 'RETUBED', 'RETUBED')


def launcher_userdata(folder):
    """a RecompLauncher install (or its recompdata folder) -> its userdata folder, or None"""
    folder = os.path.abspath(folder)
    for d in (os.path.join(folder, 'recompdata'), folder):
        if os.path.basename(d).lower() == 'recompdata' or os.path.isdir(os.path.join(d, 'userdata')):
            if os.path.isdir(d):
                return os.path.join(d, 'userdata')
    return None


def choose_dest(a):
    """(folder, reason, other places that hold RETUBED saves)"""
    others = []
    if getattr(a, 'dest', None):
        return os.path.abspath(a.dest), 'the folder you named', others
    env = os.environ.get('RECOMPLAUNCHER_DATA')
    if env:
        return os.path.join(os.path.abspath(env), 'userdata'), \
            'RECOMPLAUNCHER_DATA is set: RETUBED runs under RecompLauncher and keeps its saves there', others
    ll = locallow_dir()
    if getattr(a, 'game_folder', None):
        u = launcher_userdata(a.game_folder)
        if not u:
            raise Fail(EXIT_USAGE, f'{a.game_folder} does not look like a RETUBED RecompLauncher install (no recompdata '
                                   'folder in it). Name the folder RecompLauncher installed RETUBED into, or use --dest.')
        if os.path.isdir(os.path.join(ll, 'SaveData')):
            others.append(ll)
        return u, 'the RecompLauncher install you named (--game-folder): the game keeps its saves in its recompdata\\userdata', others
    r = top_root()
    if r and os.path.isdir(os.path.join(r, 'recompdata', 'userdata')):
        if os.path.isdir(os.path.join(ll, 'SaveData')):
            others.append(ll)
        return os.path.join(r, 'recompdata', 'userdata'), \
            'you have played RETUBED through RecompLauncher from this folder, so the game reads its saves here', others
    if r:
        others = []
    return ll, 'the usual place: RETUBED started by hand keeps its saves in your Windows user folder', others


def _process_paths(names):
    """full paths of running programs with one of these file names (Windows), or None when they cannot be read"""
    try:
        import ctypes
        from ctypes import wintypes
        k32, psapi = ctypes.windll.kernel32, ctypes.windll.psapi
        k32.OpenProcess.restype = wintypes.HANDLE
        k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        k32.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR,
                                                   ctypes.POINTER(wintypes.DWORD)]
        k32.CloseHandle.argtypes = [wintypes.HANDLE]
        pids = (wintypes.DWORD * 8192)()
        got = wintypes.DWORD()
        if not psapi.EnumProcesses(pids, ctypes.sizeof(pids), ctypes.byref(got)):
            return None
        want = {n.lower() for n in names}
        out = []
        for pid in pids[:got.value // ctypes.sizeof(wintypes.DWORD)]:
            h = k32.OpenProcess(0x1000, False, pid)    # PROCESS_QUERY_LIMITED_INFORMATION
            if not h:
                continue
            try:
                buf = ctypes.create_unicode_buffer(32768)
                size = wintypes.DWORD(32768)
                if k32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(size)) and \
                        os.path.basename(buf.value).lower() in want:
                    out.append(buf.value)
            finally:
                k32.CloseHandle(h)
        return out
    except (OSError, AttributeError, ImportError, ValueError):
        return None


def game_running():
    """the name of a running RETUBED game, or None. The game is the Unity player (RETUBED.exe with RETUBED_Data
    beside it); the release's own RETUBED.exe (setup step, start wrapper) does not count by itself."""
    if os.name != 'nt':
        return None
    paths = _process_paths(GAME_PROCESSES)
    if paths is not None:
        for p in paths:
            stem = os.path.splitext(os.path.basename(p))[0]
            if os.path.isdir(os.path.join(os.path.dirname(p), stem + '_Data')):
                return os.path.basename(p)
        return None
    for name in GAME_PROCESSES:
        try:
            r = subprocess.run(['tasklist', '/FI', f'IMAGENAME eq {name}', '/FO', 'CSV', '/NH'],
                               capture_output=True, encoding='utf-8', errors='replace', timeout=30)
        except (OSError, subprocess.SubprocessError):
            continue
        if f'"{name.lower()}"' in r.stdout.lower():
            return name
    return None


# --------------------------------------------------------------------------------------------- adb
def where_to_put_adb():
    r = top_root()
    return r if r else os.path.normpath(os.path.join(HERE, '..'))


NO_ADB = [
    'This tool needs Google\'s free program "adb" to talk to the headset, and it is not on this PC yet:',
    '  1. In your web browser, search for "SDK Platform-Tools for Windows" and open the page on',
    '     developer.android.com. Download the Windows version (a zip file).',
    '  2. Unzip it. You get a folder called platform-tools.',
    '  3. Move that platform-tools folder into this folder, then start this tool again:',
]

HOW_TO_CONNECT = [
    'To let this PC read your headset:',
    '  1. Turn on developer mode (once): in the Meta Horizon app on your phone, open Devices, pick your headset,',
    '     then Headset settings > Developer mode, and switch it on. (The first time, Meta asks you to create a free',
    '     developer account.)',
    '  2. Connect the headset to this PC with a USB cable that carries data (the one from the box works). Switch',
    '     the headset on.',
    '  3. Put the headset on. A window asks "Allow USB debugging?" (USB debugging lets this PC read files from the',
    '     headset over the cable). Check "Always allow from this computer" and choose Allow.',
]


def adb_candidates(explicit=None):
    if explicit:
        return [explicit]
    c = []
    r, top = release_root(), top_root()
    for base in [x for x in (r, top) if x] + [os.path.normpath(os.path.join(HERE, '..')), HERE, os.getcwd()]:
        c.append(os.path.join(base, 'platform-tools', 'adb.exe' if os.name == 'nt' else 'adb'))
    w = shutil.which('adb')
    if w:
        c.append(w)
    exe = 'adb.exe' if os.name == 'nt' else 'adb'
    for var in ('ANDROID_HOME', 'ANDROID_SDK_ROOT'):
        if os.environ.get(var):
            c.append(os.path.join(os.environ[var], 'platform-tools', exe))
    la = os.environ.get('LOCALAPPDATA')
    if la:
        c.append(os.path.join(la, 'Android', 'Sdk', 'platform-tools', exe))
        c.append(os.path.join(la, 'Programs', 'SideQuest', 'resources', 'app.asar.unpacked', 'build', 'platform-tools', exe))
    pf = os.environ.get('ProgramFiles')
    if pf:
        c.append(os.path.join(pf, 'Meta Quest Developer Hub', 'resources', 'bin', exe))
    home = os.path.expanduser('~')
    c += [os.path.join(home, 'Downloads', 'platform-tools', exe), os.path.join(home, 'platform-tools', exe)]
    if os.name == 'nt':
        drive = os.environ.get('SystemDrive', 'C:') + os.sep
        c += [os.path.join(drive, 'platform-tools', exe), os.path.join(drive, 'adb', exe)]
    seen, out = set(), []
    for p in c:
        k = os.path.normcase(os.path.abspath(p))
        if k not in seen:
            seen.add(k)
            out.append(p)
    return out


def find_adb(explicit=None):
    for p in adb_candidates(explicit):
        if os.path.isfile(p):
            return os.path.abspath(p)
    if explicit:
        raise Fail(EXIT_NO_ADB, f'adb was not found at {explicit}.')
    raise Fail(EXIT_NO_ADB, *(NO_ADB + ['     ' + where_to_put_adb()]))


def adb_server_running():
    """True when an adb.exe process exists already (anybody's); None when that cannot be told."""
    if os.name != 'nt':
        return None
    try:
        r = subprocess.run(['tasklist', '/FI', 'IMAGENAME eq adb.exe', '/FO', 'CSV', '/NH'],
                           capture_output=True, encoding='utf-8', errors='replace', timeout=30, stdin=subprocess.DEVNULL)
    except (OSError, subprocess.SubprocessError):
        return None
    return '"adb.exe"' in r.stdout.lower()


class Adb:
    # the adb program whose background server THIS run started (no adb.exe was running before its first call): it is
    # stopped again when the tool ends (stop_started_server), so no adb.exe is left running that keeps the RETUBED
    # folder's files locked. A server that was already running (another tool's, the user's) is never stopped.
    started_server = None
    _checked = False

    def __init__(self, path, serial=None):
        self.path = path
        self.serial = serial
        if not Adb._checked and not path.lower().endswith('.py'):
            Adb._checked = True
            if adb_server_running() is False:
                Adb.started_server = path

    @staticmethod
    def stop_started_server():
        path, Adb.started_server = Adb.started_server, None
        if not path:
            return False
        try:
            subprocess.run([path, 'kill-server'], capture_output=True, timeout=20, stdin=subprocess.DEVNULL)
        except (OSError, subprocess.SubprocessError):
            return False
        return True

    def _cmd(self, args, device=True):
        base = [sys.executable, self.path] if self.path.lower().endswith('.py') else [self.path]   # .py: the tests' fake
        if device and self.serial:
            base += ['-s', self.serial]
        return base + list(args)

    def run(self, args, device=True, timeout=120):
        try:
            r = subprocess.run(self._cmd(args, device), capture_output=True, encoding='utf-8', errors='replace',
                               timeout=timeout, stdin=subprocess.DEVNULL)
        except FileNotFoundError:
            raise Fail(EXIT_NO_ADB, f'adb could not be started ({self.path}).')
        except subprocess.TimeoutExpired:
            raise Fail(EXIT_NO_DEVICE, 'The headset stopped answering. Unplug the cable, plug it back in, and try again.')
        return r.returncode, r.stdout, r.stderr

    def devices(self):
        rc, out, err = self.run(['devices', '-l'], device=False, timeout=60)
        if rc != 0 and 'List of devices' not in out:
            raise Fail(EXIT_NO_ADB, 'adb did not start: ' + ((err or out).strip().splitlines() or ['no message'])[-1],
                       'If another program that talks to the headset is open (SideQuest, Meta Quest Developer Hub), '
                       'close it and try again.')
        devs, started = [], False
        for line in out.splitlines():
            if line.startswith('List of devices'):
                started = True
                continue
            if not started or not line.strip() or line.startswith('*'):
                continue
            parts = line.split()
            if len(parts) < 2:
                continue
            serial, state = parts[0], parts[1]
            if state == 'no' and len(parts) > 2 and parts[2] == 'permissions':
                state = 'no permissions'
            model = next((p.split(':', 1)[1] for p in parts[2:] if p.startswith('model:')), '')
            devs.append({'serial': serial, 'state': state, 'model': model.replace('_', ' ')})
        return devs

    def connect(self, target):
        if ':' not in target:
            target += ':5555'
        rc, out, err = self.run(['connect', target], device=False, timeout=60)
        text = (out + err).strip()
        if rc != 0 or 'connected' not in text.lower() or 'cannot' in text.lower() or 'failed' in text.lower():
            raise Fail(EXIT_NO_DEVICE, f'Could not connect to the headset at {target}: {text or "no answer"}',
                       'Check that the headset and this PC are on the same network and that wireless debugging is on.')
        return target

    def shell(self, command, timeout=120):
        word = command.split()[0]
        if word not in SHELL_ALLOWED or (word == 'pm' and command.split()[1:2] != ['path']) \
                or (word == 'find' and re.search(r'-delete|-exec(?! stat )', command)):
            raise AssertionError('not a read-only command: ' + command)
        rc, out, _ = self.run(['shell', command], timeout=timeout)
        return rc, out

    def exists(self, remote):
        rc, _ = self.shell('ls -d ' + q(remote))
        return rc == 0

    def shell_write(self, *words):
        """The only commands that change anything on the headset, for sending saves (export-saves): each one is a
        fixed form, and every path is inside the game's own data folder. rm only ever removes this tool's own
        working folder there."""
        forms = {('mkdir', '-p'): 1, ('mv', '-f'): 2, ('rm', '-r'): 1, ('touch', '-m', '-d'): 2, ('chmod', '660'): 1}
        head = next((h for h in forms if tuple(words[:len(h)]) == h), None)
        paths = list(words[len(head):]) if head else []
        if head and head[0] == 'touch':
            if not re.match(r'@\d+$', paths[0]):
                head = None
            paths = paths[1:]
        ok = head is not None and len(paths) == (1 if head[0] == 'touch' else forms[head])
        for x in paths:
            ok = ok and x.startswith(DEVICE_FILES + '/') and '/../' not in x + '/' and not re.search(r'[\x00-\x1f]', x)
        if ok and head[0] == 'rm':
            ok = (paths[0] + '/').startswith(DEVICE_TMP + '/')
        if not ok:
            raise AssertionError('not an allowed command on the headset: ' + ' '.join(words))
        fixed = list(head) + ([words[len(head)]] if head[0] == 'touch' else [])
        rc, out, err = self.run(['shell', ' '.join(fixed + [q(x) for x in paths])], timeout=300)
        if rc != 0:
            raise Fail(EXIT_COPY, f'The headset refused "{" ".join(words[:2])}": '
                       + ((err or out).strip().splitlines() or ['no message'])[-1])

    def push(self, local, remote):
        rc, out, err = self.run(['push', local, remote], timeout=None)
        if rc != 0:
            raise Fail(EXIT_COPY, f'Sending {os.path.basename(local)} to the headset failed: '
                       + ((err or out).strip().splitlines() or ['no message'])[-1],
                       'Check the cable and that the headset is awake, then try again.')

    def getprop(self, name):
        rc, out = self.shell('getprop ' + name)
        return out.strip() if rc == 0 else ''

    def size(self, remote):
        rc, out = self.shell(f"stat -c '%s' {q(remote)}")
        m = re.match(r'\s*(\d+)\s*$', out or '')
        return int(m.group(1)) if rc == 0 and m else None

    def sha256(self, remote):
        rc, out = self.shell(f'sha256sum {q(remote)}', timeout=1800)
        m = re.match(r'\s*([0-9a-fA-F]{64})\b', out or '')
        return m.group(1).lower() if rc == 0 and m else None

    def pull(self, remote, local, total=None, label=None):
        """adb pull remote -> local (a file path); shows progress by watching the file grow"""
        os.makedirs(os.path.dirname(local), exist_ok=True)
        stop = threading.Event()
        t0 = time.time()

        def watch():
            while not stop.wait(0.5):
                try:
                    n = os.path.getsize(local)
                except OSError:
                    continue
                if total:
                    secs = time.time() - t0
                    rate = n / secs if secs > 0 else 0
                    left = f', about {max(1, int((total - n) / rate / 60 + 0.5))} min left' if rate > 0 and n < total else ''
                    speed = f', {rate_text(n, secs)}' if rate > 0 else ''
                    progress_line(f'  Copying {label}: {100 * n // total}% of {human(total)}{speed}{left}')
        th = None
        if label and total and total > 8 << 20:
            th = threading.Thread(target=watch, daemon=True)
            th.start()
        try:
            rc, out, err = self.run(['pull', remote, local], timeout=None)
        finally:
            stop.set()
            if th:
                th.join()
                secs = time.time() - t0
                try:
                    n = os.path.getsize(local)
                except OSError:
                    n = 0
                speed = f' ({human(n)} in {took(secs)}, {rate_text(n, secs)})' if rate_text(n, secs) else ''
                progress_line(f'  Copying {label}: finished{speed}', end=True)
        if rc != 0:
            raise Fail(EXIT_COPY, f'Copying {remote} failed: ' + ((err or out).strip().splitlines() or ['no message'])[-1],
                       'Check the cable and that the headset is awake, then try again.')


# --------------------------------------------------------------------------------------------- the USB link
USB_SPEEDS = {
    'low': ('USB 1.x', '1.5 Mbit/s'), 'full': ('USB 1.1', '12 Mbit/s'), 'high': ('USB 2.0', '480 Mbit/s'),
    'super': ('USB 3 (3.2 Gen 1)', '5 Gbit/s'), 'super+': ('USB 3 (3.2 Gen 2 or faster)', '10 Gbit/s or more'),
}


def usb_link(serial):
    """How the device with this serial number is connected, as Windows' USB hub reports it:
    {'speed': 'low'|'full'|'high'|'super'|'super+', 'can': the fastest of those the device says it can do} or None
    (not Windows, not a USB device, or the hub did not answer). Reads only; nothing is sent to the headset."""
    if sys.platform != 'win32' or not serial or ':' in serial:
        return None
    try:
        import ctypes
        import uuid
        from ctypes import wintypes
        cfg = ctypes.WinDLL('cfgmgr32')
        k32 = ctypes.WinDLL('kernel32', use_last_error=True)
        flags = 0x1 | 0x100                    # CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT
        n = wintypes.ULONG(0)
        if cfg.CM_Get_Device_ID_List_SizeW(ctypes.byref(n), 'USB', flags) or n.value < 2:
            return None
        buf = ctypes.create_unicode_buffer(n.value)
        if cfg.CM_Get_Device_ID_ListW('USB', buf, n.value, flags):
            return None
        want = '\\' + serial.upper()
        dev_id = next((x for x in buf[:n.value].split('\0') if x.upper().endswith(want)), None)
        if not dev_id:
            return None
        dev, hub = wintypes.DWORD(0), wintypes.DWORD(0)
        if cfg.CM_Locate_DevNodeW(ctypes.byref(dev), dev_id, 0) or cfg.CM_Get_Parent(ctypes.byref(hub), dev, 0):
            return None

        class DEVPROPKEY(ctypes.Structure):
            _fields_ = [('fmtid', ctypes.c_byte * 16), ('pid', wintypes.ULONG)]
        key = DEVPROPKEY()                     # DEVPKEY_Device_Address: for a USB device, its port on the hub
        ctypes.memmove(key.fmtid, uuid.UUID('{a45c254e-df1c-4efd-8020-67d146a850e0}').bytes_le, 16)
        key.pid = 30
        port, typ, size = wintypes.ULONG(0), wintypes.ULONG(0), wintypes.ULONG(4)
        if cfg.CM_Get_DevNode_PropertyW(dev, ctypes.byref(key), ctypes.byref(typ), ctypes.byref(port),
                                        ctypes.byref(size), 0) or not port.value:
            return None
        hub_id = ctypes.create_unicode_buffer(400)
        if cfg.CM_Get_Device_IDW(hub, hub_id, 400, 0):
            return None
        guid = (ctypes.c_byte * 16)()          # GUID_DEVINTERFACE_USB_HUB
        ctypes.memmove(guid, uuid.UUID('{f18a0e88-c30c-11d0-8815-00a0c906bed8}').bytes_le, 16)
        n = wintypes.ULONG(0)
        if cfg.CM_Get_Device_Interface_List_SizeW(ctypes.byref(n), guid, hub_id.value, 0) or n.value < 2:
            return None
        ibuf = ctypes.create_unicode_buffer(n.value)
        if cfg.CM_Get_Device_Interface_ListW(guid, hub_id.value, ibuf, n.value, 0):
            return None
        k32.CreateFileW.restype = wintypes.HANDLE
        k32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD,
                                    wintypes.DWORD, wintypes.HANDLE]
        k32.DeviceIoControl.argtypes = [wintypes.HANDLE, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD,
                                        ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD), ctypes.c_void_p]
        k32.CloseHandle.argtypes = [wintypes.HANDLE]
        h = k32.CreateFileW(ibuf[:n.value].split('\0')[0], 0x40000000, 3, None, 3, 0, None)
        if not h or h == wintypes.HANDLE(-1).value:
            return None
        try:
            got = wintypes.DWORD(0)
            # USB_NODE_CONNECTION_INFORMATION_EX: ULONG ConnectionIndex; the 18-byte device descriptor;
            # UCHAR CurrentConfigurationValue; UCHAR Speed (0 low, 1 full, 2 high; USB 3 shows as 2 here); ...
            b = ctypes.create_string_buffer(64)
            ctypes.memmove(b, ctypes.byref(wintypes.ULONG(port.value)), 4)
            if not k32.DeviceIoControl(h, 0x220448, b, len(b), b, len(b), ctypes.byref(got), None):
                return None
            speed = {0: 'low', 1: 'full', 2: 'high', 3: 'super'}.get(b.raw[4 + 18 + 1])
            can = speed
            # ..._EX_V2 (Windows 8 and later): ULONG ConnectionIndex, Length, SupportedUsbProtocols, Flags
            # (1 running at USB 3 speed, 2 the device can, 4 running at 10 Gbit/s or more, 8 the device can)
            v2 = (wintypes.ULONG * 4)(port.value, 16, 0x7, 0)
            if k32.DeviceIoControl(h, 0x22045C, v2, 16, v2, 16, ctypes.byref(got), None):
                f = v2[3]
                speed = 'super+' if f & 4 else 'super' if f & 1 else speed
                can = 'super+' if f & 8 else 'super' if f & 2 else speed
        finally:
            k32.CloseHandle(h)
        return {'speed': speed, 'can': can} if speed else None
    except Exception:      # a detail for the person, never a reason to stop
        return None


def describe_usb(link):
    """the lines that tell the person what the cable and port are doing"""
    if not link or link['speed'] not in USB_SPEEDS:
        return []
    name, rate = USB_SPEEDS[link['speed']]
    lines = [f'USB connection: {name}, up to {rate}.']
    order = list(USB_SPEEDS)
    if link['speed'] in ('low', 'full', 'high') and order.index(link.get('can') or link['speed']) > order.index(link['speed']):
        lines.append('  The headset can do USB 3, which copies the game files several times faster: use a USB 3 cable '
                     '(many charging cables are USB 2 only) in a USB 3 port of the PC (often blue, or marked SS).')
    return lines


def rate_text(n, secs):
    return f'{n / secs / 1e6:.1f} MB/s' if secs > 0 and n > 0 else ''


def took(secs):
    secs = int(secs + 0.5)
    return f'{secs} s' if secs < 60 else f'{secs // 60} min {secs % 60:02d} s'


# --------------------------------------------------------------------------------------------- connecting
def connect(a, quiet=False):
    """-> (Adb, device dict). Waits for the player in interactive mode."""
    adb = Adb(find_adb(getattr(a, 'adb', None)))
    if getattr(a, 'connect', None):
        target = adb.connect(a.connect)
        if not a.serial:
            a.serial = target if ':' in target else target + ':5555'
    while True:
        try:
            dev = pick_device(adb, a)
            break
        except Fail as e:
            if e.code != EXIT_NO_DEVICE or not interactive():
                raise
            say('', *e.lines, '')
            if ask('Press Enter to check again, or type q and Enter to go back.').lower() in ('q', 'quit'):
                raise Fail(EXIT_NO_DEVICE)
    adb.serial = dev['serial']
    model = adb.getprop('ro.product.model') or dev['model'] or 'Android device'
    dev['model'] = model
    dev['wireless'] = ':' in dev['serial']
    if not quiet:
        say(f'Headset: {model} (connected {"over the network" if dev["wireless"] else "by USB"}).')
        if not dev['wireless']:
            dev['usb'] = usb_link(dev['serial'])
            say(*describe_usb(dev['usb']))
    return adb, dev


def pick_device(adb, a):
    devs = adb.devices()
    if a.serial:
        d = [x for x in devs if x['serial'] == a.serial]
        if not d:
            raise Fail(EXIT_NO_DEVICE, f'The device {a.serial} is not connected.')
        devs = d
    if not devs:
        raise Fail(EXIT_NO_DEVICE, 'No headset found.', *HOW_TO_CONNECT)
    ready = [d for d in devs if d['state'] == 'device']
    if not ready:
        st = devs[0]['state']
        if st in ('unauthorized', 'no permissions'):
            raise Fail(EXIT_NO_DEVICE, 'The headset is connected but has not allowed this PC yet.',
                       'Put the headset on: a window "Allow USB debugging?" is waiting there. Check "Always allow from '
                       'this computer" and choose Allow. (No window? Unplug the cable and plug it back in.)')
        if st == 'offline':
            raise Fail(EXIT_NO_DEVICE, 'The headset is connected but not answering (offline).',
                       'Wake it (press its power button once), or unplug the cable and plug it back in.')
        raise Fail(EXIT_NO_DEVICE, f'The headset is connected but not ready ({st}). Unplug the cable and plug it back in.')
    if len(ready) == 1:
        return ready[0]
    if not interactive():
        raise Fail(EXIT_NO_DEVICE, 'More than one device is connected: ' + ', '.join(
            f'{d["serial"]} ({d["model"] or "unknown"})' for d in ready) + '.',
            'Unplug the ones you do not mean, or name one with --serial SERIAL.')
    say('More than one device is connected:')
    for i, d in enumerate(ready, 1):
        say(f'  {i}  {d["model"] or "unknown model"} ({d["serial"]})')
    while True:
        s = ask(f'Which one is your headset? Type its number [1]:', '1')
        if s.isdigit() and 1 <= int(s) <= len(ready):
            return ready[int(s) - 1]
        say(f'  Please type a number from 1 to {len(ready)}.')


def game_info(adb):
    rc, out = adb.shell('pm path ' + PACKAGE)
    apks = [ln.split(':', 1)[1].strip() for ln in out.splitlines() if ln.startswith('package:')] if rc == 0 else []
    info = {'installed': bool(apks), 'apks': apks, 'version_name': None, 'version_code': None, 'running': False}
    if not apks:
        return info
    info['base'] = next((p for p in apks if p.endswith('/base.apk')), apks[0])
    rc, out = adb.shell('dumpsys package ' + PACKAGE)
    m = re.search(r'versionName=(\S+)', out)
    info['version_name'] = m.group(1) if m else None
    m = re.search(r'versionCode=(\d+)', out)
    info['version_code'] = int(m.group(1)) if m else None
    rc, out = adb.shell('pidof ' + PACKAGE)
    info['running'] = rc == 0 and bool(out.strip())
    return info


def version_supported(info):
    return SUPPORTED['version_code'] is not None and info.get('version_code') == SUPPORTED['version_code']


def describe_game(info):
    if not info['installed']:
        return ['Game: not installed on this headset. Install Hot Dogs, Horseshoes & Hand Grenades 2 from the Meta '
                'store on the headset, start it once so it downloads its content, then try again.']
    v = f'version {info["version_name"] or "?"} (build {info["version_code"] or "?"})'
    if version_supported(info):
        return [f'Game: installed, {v}: the version this RETUBED release supports.']
    code, want = info.get('version_code'), SUPPORTED['version_code']
    if code and want and code < want:
        hint = ('The game on the headset is OLDER than that: update the game on the headset (connect it to the internet; '
                'Library, the game, Update), then try again.')
    elif code and want and code > want:
        hint = ('The game on the headset is NEWER than that: look for a newer RETUBED (start RETUBED.exe --update, or '
                'drag the new RETUBED zip onto RETUBED.exe). Until one is out, the game already built on this PC keeps '
                'working; do not copy these newer game files over the ones you have.')
    else:
        hint = 'Check for a RETUBED release that supports yours (RETUBED.exe --update).'
    return [f'Game: installed, {v}.',
            f'  This RETUBED release supports only build {want} ({SUPPORTED["build"]}). ' + hint]


# --------------------------------------------------------------------------------------------- status
def cmd_status(a):
    adb, dev = connect(a)
    info = game_info(adb)
    say(*describe_game(info))
    if not info['installed']:
        return EXIT_NOT_INSTALLED
    content = find_content(adb)
    if content:
        say(f'Content file on the headset: {human(adb.size(content))}.')
    else:
        say('Content file: not on the headset yet. Start the game once on the headset so it downloads its content.')
    saves = device_saves(adb)
    slots = [k for k in sorted(saves) if k.startswith('SaveData/Profile')]
    say('Saves on the headset: ' + (', '.join(f'slot {slot_of(k)} ({when(saves[k]["mtime"])})' for k in slots)
                                    if slots else 'none'))
    dest, why, _ = choose_dest(a)
    say(f'Game files would go to: {os.path.abspath(a.out) if getattr(a, "out", None) else default_out()}',
        f'Saves would go to: {dest}', f'  ({why})')
    if not version_supported(info):
        return EXIT_BUILD
    return EXIT_OK if content else EXIT_NOT_INSTALLED


# --------------------------------------------------------------------------------------------- extract
def find_content(adb):
    for p in CONTENT_PATHS:
        if adb.size(p) is not None:
            return p
    rc, out = adb.shell('find ' + ' '.join(q(r) for r in CONTENT_SEARCH) + ' -name ' + CONTENT_NAME + ' -type f')
    found = [ln.strip() for ln in out.splitlines() if ln.strip().endswith('/' + CONTENT_NAME)]
    return found[0] if found else None


def load_stamp(out):
    try:
        with open(os.path.join(out, STAMP), encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def save_stamp(out, stamp):
    p = os.path.join(out, STAMP)
    with open(p + '.tmp', 'w', encoding='utf-8') as f:
        json.dump(stamp, f, indent=1)
    os.replace(p + '.tmp', p)


def local_hash(path, rel, stamp, label=None):
    """SHA-256 of a local file; remembered in the stamp by size and time so a second run does not re-read 2.8 GB"""
    st = os.stat(path)
    e = stamp.get(rel)
    if e and e.get('size') == st.st_size and e.get('mtime_ns') == st.st_mtime_ns and e.get('sha256'):
        return e['sha256']
    h = sha256_file(path, label)
    stamp[rel] = {'size': st.st_size, 'mtime_ns': st.st_mtime_ns, 'sha256': h}
    return h


def free_space(path):
    p = os.path.abspath(path)
    while not os.path.isdir(p):
        parent = os.path.dirname(p)
        if parent == p:
            break
        p = parent
    return shutil.disk_usage(p).free


def game_files_ready(out=None):
    """both files in the default folder, checked as the supported build (from the stamp: no hashing here)"""
    out = out or default_out()
    stamp = load_stamp(out)
    for rel, key in ((APK_NAME, 'apk_sha256'), (PACKAGE + '/' + CONTENT_NAME, 'content_sha256')):
        p = os.path.join(out, *rel.split('/'))
        e = stamp.get(rel)
        if not (os.path.isfile(p) and e and e.get('sha256') == SUPPORTED[key] and e.get('size') == os.path.getsize(p)):
            return False
    return True


def cmd_extract(a):
    adb, dev = connect(a)
    info = game_info(adb)
    say(*describe_game(info))
    if not info['installed']:
        return EXIT_NOT_INSTALLED
    if not version_supported(info):
        if interactive() and not a.yes and not ask_yes('Copy the files anyway?', default=False):
            return EXIT_CANCELED
    content = find_content(adb)
    if not content:
        raise Fail(EXIT_NOT_INSTALLED, 'The game\'s content file (footlong.base.hdog) is not on the headset yet.',
                   'Start the game once on the headset and wait until it has finished downloading, then try again.')
    out = os.path.abspath(a.out or default_out())
    items = [
        {'label': 'the game (APK)', 'remote': info['base'], 'rel': APK_NAME, 'sha': SUPPORTED['apk_sha256']},
        {'label': 'the content file', 'remote': content, 'rel': PACKAGE + '/' + CONTENT_NAME,
         'sha': SUPPORTED['content_sha256']},
    ]
    if len(info['apks']) > 1:
        say(f'(The game is installed in {len(info["apks"])} parts; RETUBED needs only the main one, base.apk.)')
    say(f'Copying into: {out}')
    os.makedirs(out, exist_ok=True)
    # add-ons the headset has (the account owns them) come along; one it does not have is not kept here either
    for name, meta in sorted(ADDONS.items()):
        remote = content.rsplit('/', 1)[0] + '/' + name
        local = os.path.join(out, PACKAGE, name)
        if adb.exists(remote):
            items.append({'label': meta['label'], 'remote': remote, 'rel': PACKAGE + '/' + name, 'sha': meta['sha256'],
                          'addon': True})
        elif os.path.isfile(local):
            os.remove(local)
    stamp = load_stamp(out)
    need = 0
    for it in items:
        it['size'] = adb.size(it['remote'])
        if it['size'] is None:
            raise Fail(EXIT_COPY, f'Could not read {it["remote"]} on the headset.', 'Unplug the cable, plug it back in, '
                       'and try again.')
        it['local'] = os.path.join(out, *it['rel'].split('/'))
        it['done'] = False
        if os.path.isfile(it['local']) and os.path.getsize(it['local']) == it['size']:
            h = local_hash(it['local'], it['rel'], stamp, it['label'])
            if h == it['sha'] or h == (adb.sha256(it['remote']) if h != it['sha'] else None):
                it['done'], it['hash'] = True, h
                say(f'  {it["label"]}: already here and complete, not copied again.')
        if not it['done']:
            need += it['size']
    save_stamp(out, stamp)
    if need:
        free = free_space(out)
        if free < need + (200 << 20):
            raise Fail(EXIT_DISK, f'Not enough free disk space in {out}: {human(need)} needed, {human(free)} free.',
                       'Free some space (or choose another folder with --out), then try again.')
    for it in items:
        if it['done']:
            continue
        part = it['local'] + '.part'
        if os.path.exists(part):
            os.remove(part)
        adb.pull(it['remote'], part, it['size'], it['label'])
        got = os.path.getsize(part) if os.path.isfile(part) else -1
        if got != it['size']:
            os.remove(part) if os.path.isfile(part) else None
            raise Fail(EXIT_COPY, f'The copy of {it["label"]} is incomplete ({human(got)} of {human(it["size"])}).',
                       'Check the cable and that the headset stays awake, then try again.')
        h = sha256_file(part, it['label'])
        if h != it['sha']:
            dh = adb.sha256(it['remote'])
            if dh is not None and dh != h:
                os.remove(part)
                raise Fail(EXIT_COPY, f'The copy of {it["label"]} arrived damaged (it differs from the file on the '
                                      'headset).', 'Try again; if it happens again, try another USB cable or port.')
        if os.path.exists(it['local']):
            os.remove(it['local'])
        os.replace(part, it['local'])
        st = os.stat(it['local'])
        stamp[it['rel']] = {'size': st.st_size, 'mtime_ns': st.st_mtime_ns, 'sha256': h}
        save_stamp(out, stamp)
        it['hash'] = h
    say('', 'Result:')
    wrong = False
    for it in items:
        ok = it['hash'] == it['sha'] or (it.get('addon') and addon_known(os.path.basename(it['rel']), it['hash']))
        if it.get('addon') and not ok:
            # An add-on is optional: one of another version does not stop the copy of the game. Its file is not kept
            # (the window and the build go by what is beside the content file), and it stays on the headset.
            if os.path.isfile(it['local']):
                os.remove(it['local'])
            if stamp.pop(it['rel'], None) is not None:
                save_stamp(out, stamp)
            say(f'  {it["label"]}: left out', '      different version (this RETUBED release cannot convert it)')
            continue
        wrong |= not ok
        say(f'  {it["label"]}: {it["local"]}', '      ' + ('supported build' if ok else
                                                           'different build (this RETUBED release cannot convert it)'))
    if wrong:
        say('', 'Keep these files: a later RETUBED release may support this version of the game.')
        return EXIT_BUILD
    next_steps(items[0]['local'], items[1]['local'])
    return EXIT_OK


def next_steps(apk, content):
    if GUIDED:      # recomp/release/first_run.py (RETUBED.exe's setup window) says what comes next itself
        say('', 'Your game files are ready. Keep them: the headset may update the game on its own later.')
        return EXIT_OK
    say('', 'Your game files are ready. Keep them: the headset may update the game on its own later.',
        '', 'In RecompLauncher, Set Up asks for two files. Pick:',
        f'  the game (APK):    {apk}', f'  the content file:  {content}')
    r = top_root()
    if r:
        say('', 'Without RecompLauncher, start RETUBED.exe (in ' + r + '): it finds these files, builds the game and',
            'then starts it.')
        if interactive():
            say('', 'Building takes about half an hour and needs about 14 GB of free disk space.',
                'If you use RecompLauncher, answer n and press Set Up there instead.')
            if ask_yes('Build the game now?', default=True):
                return build_now(r, apk, content)
    else:
        say('', 'Next, build the game (see README.md, "Install and play"):',
            f'  python recomp/convert.py "{apk}" --data "{content}" --work work --out RETUBED --tools tools/tools.json '
            '--empty-player <the RETUBED player>')
    return EXIT_OK


def build_now(root, apk, content):
    """the setup step, as RecompLauncher runs it: RETUBED.exe --prepare (its lines shown as they come)"""
    exe = os.path.join(root, 'RETUBED.exe')
    cmd = [exe, '--prepare', '--apk=' + apk, '--data=' + content]
    say('', 'Building RETUBED. You can leave this window open and do something else.')
    try:
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding='utf-8', errors='replace',
                             cwd=root, stdin=subprocess.DEVNULL)
    except OSError as e:
        raise Fail(EXIT_ERROR, f'Could not start {exe}: {e}')
    for line in p.stdout:
        line = line.rstrip()
        m = re.match(r'progress ([0-9.]+) (.*)', line)
        progress_line(f'  {float(m.group(1)) * 100:5.1f}%  {m.group(2)}'[:78]) if m else say(line)
    rc = p.wait()
    progress_line('', end=True)
    say('Done: start RETUBED.exe (with your VR runtime running) to play.' if rc == 0 else
        f'The build stopped (code {rc}); the lines above say why. The log is in the recompdata\\logs folder.')
    return EXIT_OK if rc == 0 else EXIT_ERROR


# --------------------------------------------------------------------------------------------- saves
def slot_of(area):
    m = re.match(r'SaveData/Profile(\d+)$', area)
    return int(m.group(1)) + 1 if m else None


def area_of_slot(n):
    return f'SaveData/Profile{n - 1}'


def area_name(area):
    n = slot_of(area)
    if n:
        return f'slot {n}'
    return {'Vault': 'the Vault (saved items, loadouts, and scenes)',
            'SaveData/Global': 'the game-wide save (SaveData\\Global)'}.get(area, area)


def device_tree(adb, *roots):
    """[(path relative to the game's data folder, size, mtime)] of every file under the given folders there"""
    cmd = 'find ' + ' '.join(q(r) for r in roots) + " -type f -exec stat -c '%s %Y %n' {} +"
    rc, out = adb.shell(cmd, timeout=300)
    prefix = DEVICE_FILES + '/'
    res = []
    for line in out.splitlines():
        m = re.match(r'(\d+) (\d+) (.+)$', line.strip())
        if m and m.group(3).startswith(prefix):
            res.append((m.group(3)[len(prefix):], int(m.group(1)), int(m.group(2))))
    return res


def group_areas(entries):
    """[(rel, size, mtime)] -> {area: {'files': [(inner, size, mtime)], 'size', 'mtime'}} for SaveData/Profile<N>,
    SaveData/Global and Vault; anything else is left out"""
    areas = {}
    for rel, size, mtime in entries:
        parts = rel.split('/')
        if parts[0] == 'SaveData' and len(parts) >= 3 and (re.match(r'Profile\d+$', parts[1]) or parts[1] == 'Global'):
            area, inner = 'SaveData/' + parts[1], '/'.join(parts[2:])
        elif parts[0] == 'Vault' and len(parts) >= 2:
            area, inner = 'Vault', '/'.join(parts[1:])
        else:
            continue
        a = areas.setdefault(area, {'files': [], 'size': 0, 'mtime': 0})
        a['files'].append((inner, size, mtime))
        a['size'] += size
        a['mtime'] = max(a['mtime'], mtime)
    return areas


def device_saves(adb):
    """the saves on the headset, by area (see group_areas)"""
    return group_areas(device_tree(adb, DEVICE_FILES + '/SaveData', DEVICE_FILES + '/Vault'))


def pc_saves(dest):
    """the saves in the PC's saves folder, in the same form as device_saves"""
    entries = []
    for top in ('SaveData', 'Vault'):
        root = os.path.join(dest, top)
        for dp, _, fns in os.walk(root):
            for fn in fns:
                p = os.path.join(dp, fn)
                st = os.stat(p)
                entries.append((os.path.relpath(p, dest).replace(os.sep, '/'), st.st_size, int(st.st_mtime)))
    return group_areas(entries)


NEWER_SLACK = 2   # seconds: file systems round time stamps differently


def newer_at_target(src, dst, mode):
    """What a copy of `src` (an area of device_saves / pc_saves) over `dst` (the same, or None) would replace that is
    NEWER than what replaces it. replace: the whole area by its newest file -> ('area', dst time, src time).
    merge: the files of the same name -> ('files', [names], newest of them). None when nothing is."""
    if not dst or not dst['files']:
        return None
    if mode == 'replace':
        if dst['mtime'] > src['mtime'] + NEWER_SLACK:
            return ('area', dst['mtime'], src['mtime'])
        return None
    have = {inner: mt for inner, _, mt in dst['files']}
    names = sorted(inner for inner, _, mt in src['files'] if have.get(inner, 0) > mt + NEWER_SLACK)
    return ('files', names, max(have[n] for n in names)) if names else None


def newer_warnings(plan, src_saves, dst_saves, src_name, dst_name):
    """the lines to show before a transfer that would replace newer saves with older ones ([] when none would be)"""
    lines = []
    for src, dst, mode in plan:
        n = newer_at_target(src_saves[src], dst_saves.get(dst), mode)
        if not n:
            continue
        if n[0] == 'area':
            lines += [f'  WARNING: {area_name(dst)} on {dst_name} is NEWER than the save you are copying over it.',
                      f'      on {dst_name}: saved {when(n[1])}',
                      f'      from {src_name}: saved {when(n[2])}',
                      '      Going ahead replaces the newer progress with the older one.']
        else:
            shown = ', '.join(os.path.basename(x) for x in n[1][:5]) + (' ...' if len(n[1]) > 5 else '')
            lines += [f'  WARNING: {files(len(n[1]))} in {area_name(dst)} on {dst_name} '
                      f'{"is" if len(n[1]) == 1 else "are"} NEWER than the same from {src_name} ({shown}).',
                      '      Going ahead replaces them with the older ones.']
    return lines


def confirm(a, warnings, overwrite, what, backup_note):
    """The question before a transfer. With newer saves at the target it is a separate, plainer question whose
    default is No, and without a person to ask it needs --replace-newer as well as --yes. Returns False when the
    person says no; raises when it cannot ask and may not go ahead."""
    if warnings:
        say('', *warnings, f'      ({backup_note})')
        if getattr(a, 'replace_newer', False):
            say('  --replace-newer was given: going ahead.')
            return True
        if interactive() and not a.yes:
            return ask_yes('Replace the NEWER saves with the older ones?', default=False)
        raise Fail(EXIT_CANCELED, f'Nothing was changed: this would replace newer saves on {what} with older ones. '
                                   'If that is what you want, add --replace-newer.')
    if not a.yes:
        if interactive():
            return ask_yes('Go ahead?', default=True)
        if overwrite:
            raise Fail(EXIT_CANCELED, f'This would replace saves on {what} (after backing them up). Add --yes to go '
                                       'ahead.')
    return True


def pc_area(dest, area):
    d = os.path.join(dest, *area.split('/'))
    if not os.path.isdir(d):
        return None
    n, size, mt = 0, 0, 0
    for dp, _, fns in os.walk(d):
        for fn in fns:
            st = os.stat(os.path.join(dp, fn))
            n, size, mt = n + 1, size + st.st_size, max(mt, st.st_mtime)
    return {'files': n, 'size': size, 'mtime': mt} if n else {'files': 0, 'size': 0, 'mtime': 0}


def describe_pc(dest, area):
    p = pc_area(dest, area)
    if not p or not p['files']:
        return 'empty'
    return f'a save from {when(p["mtime"])} ({files(p["files"])})'


def check_not_running(dry):
    name = game_running()
    if name:
        msg = f'RETUBED is running ({name}). Quit the game first, then try again: it writes its saves while it runs.'
        if dry:
            say('Note: ' + msg)
        else:
            raise Fail(EXIT_RUNNING, msg)


def new_backup_dir(dest):
    base = os.path.join(dest, 'SaveBackups', time.strftime('%Y-%m-%d_%H-%M-%S'))
    d, i = base, 2
    while os.path.exists(d):
        d, i = f'{base}_{i}', i + 1
    return d


def copy_area(src, dst):
    """copy a folder and check every file arrived with its size"""
    shutil.copytree(src, dst)
    for dp, _, fns in os.walk(src):
        for fn in fns:
            s = os.path.join(dp, fn)
            t = os.path.join(dst, os.path.relpath(s, src))
            if not os.path.isfile(t) or os.path.getsize(t) != os.path.getsize(s):
                raise Fail(EXIT_COPY, f'Copying {s} to {t} failed; nothing was replaced.')


def write_manifest(bdir, m):
    with open(os.path.join(bdir, 'backup.json'), 'w', encoding='utf-8') as f:
        json.dump(m, f, indent=1)


def back_up(dest, bdir, targets, sub='before'):
    """copy each target area that exists in the saves folder `dest` (this PC's, or Venture's with sub='venture-before')
    into <bdir>/<sub>/<area>; -> {area: existed}"""
    existed = {}
    for t in targets:
        src = os.path.join(dest, *t.split('/'))
        existed[t] = os.path.isdir(src)
        if existed[t]:
            copy_area(src, os.path.join(bdir, sub, *t.split('/')))
    return existed


def pull_area(adb, area, listing, local_dir):
    """copy one area from the headset into local_dir, each file checked by size and given the time it has there (so
    a later transfer can tell which side is newer)"""
    for inner, size, mtime in listing['files']:
        local = os.path.join(local_dir, *inner.split('/'))
        adb.pull(DEVICE_FILES + '/' + area + '/' + inner, local)
        if os.path.getsize(local) != size:
            raise Fail(EXIT_COPY, f'{area}/{inner} arrived incomplete.')
        try:
            os.utime(local, (mtime, mtime))
        except OSError:
            pass


def plan_import(a, saves, src='the headset', dst='this PC', empty=None):
    """-> [(source area, target area, mode)]; src / dst: how the two sides are called in the questions"""
    slots = sorted((slot_of(k), k) for k in saves if slot_of(k))
    if not slots:
        raise Fail(EXIT_NOTHING, empty or 'There are no saves on the headset yet. Play the game on the headset once, '
                                          'then try again.')
    have = {n for n, _ in slots}
    newest = max(slots, key=lambda s: saves[s[1]]['mtime'])[0]
    default_from = 1 if 1 in have else newest
    if a.all:
        if a.from_slot or a.to_slot:
            raise Fail(EXIT_USAGE, '--all brings every slot into the same slot; it cannot be used with --from-slot / '
                                   '--to-slot.')
        pairs = [(n, n) for n, _ in slots]
    else:
        f = a.from_slot
        if f is None and interactive() and not a.yes:
            if len(slots) == 1:
                f = slots[0][0]
                say(f'{src[0].upper() + src[1:]} has one save: slot {f}.')
            else:
                while True:
                    s = ask(f'Which slot from {src}? Type 1-{SLOTS}, or a for all [{default_from}]:',
                            str(default_from)).lower()
                    if s in ('a', 'all'):
                        f = 'all'
                        break
                    if s.isdigit() and int(s) in have:
                        f = int(s)
                        break
                    say(f'  That slot is empty on {src}. Choose one of: ' + ', '.join(str(n) for n in sorted(have)))
        if f is None:
            f = default_from
        if f == 'all':
            pairs = [(n, n) for n, _ in slots]
        else:
            if f not in have:
                raise Fail(EXIT_NOTHING, f'Slot {f} on {src} is empty. Slots with a save: '
                           + ', '.join(str(n) for n in sorted(have)) + '.')
            t = a.to_slot
            if t is None and interactive() and not a.yes and a.from_slot is None:
                while True:
                    s = ask(f'Into which slot on {dst}? Type 1-{SLOTS} [{f}]:', str(f))
                    if s.isdigit() and 1 <= int(s) <= SLOTS:
                        t = int(s)
                        break
                    say(f'  Please type a number from 1 to {SLOTS}.')
            pairs = [(f, t or f)]
    for f, t in pairs:
        if not (1 <= f <= SLOTS and 1 <= t <= SLOTS):
            raise Fail(EXIT_USAGE, f'Slots are numbered 1 to {SLOTS}.')
    plan = [(area_of_slot(f), area_of_slot(t), 'replace') for f, t in pairs]
    for area, flag, question in (('Vault', 'vault', 'Also copy your Vault (your saved items, loadouts, and scenes: '
                                  f'{{n}})? Items with the same name on {dst} are replaced; the others stay.'),
                                 ('SaveData/Global', 'glob', 'Also copy the game-wide save (SaveData\\Global, '
                                  '{n}; this version of the game does not read it)?')):
        if area not in saves:
            continue
        want = getattr(a, flag)
        if want is None:
            want = ask_yes(question.format(n=files(len(saves[area]['files']))), default=True) \
                if interactive() and not a.yes else False
        if want:
            plan.append((area, area, 'merge' if area == 'Vault' else 'replace'))
    return plan


def cmd_import(a):
    if a.restore is not None or a.list_backups:
        return cmd_restore(a)
    dest, why, others = choose_dest(a)
    check_not_running(a.dry_run)
    adb, dev = connect(a)
    info = game_info(adb)
    if not info['installed']:
        say(*describe_game(info))
    saves = device_saves(adb)
    if not saves:
        raise Fail(EXIT_NOTHING, 'There are no saves on the headset yet. Play the game on the headset once, then try '
                                 'again.')
    if info['running']:
        say('Note: the game is open on the headset. It saves when you take the headset off or quit, so the newest '
            'progress may be missing: quit the game in the headset first for a complete copy.')
    say(f'Your saves go to: {dest}', f'  ({why})')
    for o in others:
        say(f'  RETUBED also has saves in {o}; to import there instead, use --dest "{o}".')
    say('', 'On the headset:')
    for n in range(1, SLOTS + 1):
        s = saves.get(area_of_slot(n))
        say(f'  slot {n}: ' + (f'saved {when(s["mtime"])} ({files(len(s["files"]))}, {human(s["size"])})' if s else 'empty'))
    say('On this PC:')
    for n in range(1, SLOTS + 1):
        say(f'  slot {n}: {describe_pc(dest, area_of_slot(n))}')
    plan = plan_import(a, saves)
    warnings = newer_warnings(plan, saves, pc_saves(dest), 'the headset', 'this PC')
    say('', 'Plan:')
    overwrite = False
    for src, dst, mode in plan:
        cur = pc_area(dest, dst)
        has = bool(cur and cur['files'])
        overwrite |= has
        if slot_of(src):
            line = f'  headset slot {slot_of(src)} (saved {when(saves[src]["mtime"])}) -> slot {slot_of(dst)} on this PC'
        else:
            line = f'  {area_name(src)} -> this PC'
        say(line + (f' (now: {describe_pc(dest, dst)}; backed up first)' if has else ' (empty now)'))
    if a.dry_run:
        say('', 'Dry run: nothing was copied or changed.')
        return EXIT_OK
    if not confirm(a, warnings, overwrite, 'this PC', 'the saves replaced on this PC are kept in a backup folder first'):
        say('Nothing was changed.')
        return EXIT_CANCELED
    check_not_running(False)
    bdir = new_backup_dir(dest)
    staging = os.path.join(bdir, 'from-headset')
    try:
        for src, _, _ in plan:
            pull_area(adb, src, saves[src], os.path.join(staging, *src.split('/')))
    except Fail as e:
        shutil.rmtree(bdir, ignore_errors=True)   # only what this run just pulled; nothing on the PC was changed
        e.lines.append('Nothing was changed on this PC.')
        raise
    existed = back_up(dest, bdir, [dst for _, dst, _ in plan])
    manifest = {'tool': 'RETUBED headset tool', 'kind': 'import', 'created': time.strftime('%Y-%m-%d %H:%M:%S'),
                'dest': dest, 'headset': dev['model'], 'state': 'started',
                'areas': [{'area': dst, 'from': src, 'mode': mode, 'existed_before': existed[dst]}
                          for src, dst, mode in plan]}
    write_manifest(bdir, manifest)
    for src, dst, mode in plan:
        s = os.path.join(staging, *src.split('/'))
        t = os.path.join(dest, *dst.split('/'))
        if mode == 'replace' and os.path.isdir(t):
            shutil.rmtree(t)
        os.makedirs(t, exist_ok=True)
        for dp, _, fns in os.walk(s):
            for fn in fns:
                f = os.path.join(dp, fn)
                g = os.path.join(t, os.path.relpath(f, s))
                os.makedirs(os.path.dirname(g), exist_ok=True)
                shutil.copy2(f, g)
    manifest['state'] = 'done'
    write_manifest(bdir, manifest)
    say('', 'Done.')
    slots_to = [slot_of(dst) for _, dst, _ in plan if slot_of(dst)]
    say('Start RETUBED and choose ' + ' / '.join(f'Slot {n}' for n in slots_to) + ' in the main menu.')
    say(f'What was on this PC before is kept in: {bdir}',
        'To undo, run this tool again and choose "Put back the saves from before the last import" '
        '(or: import-saves --restore).',
        'Note: the game\'s own "Delete everything" button also deletes that SaveBackups folder.')
    return EXIT_OK


# --------------------------------------------------------------------------------------------- saves: what a slot holds
STAT_FILES = ('PlayStats', 'Experience', 'Lessons', 'WorkOrders', 'FacilityRunInProgress')   # footlong.base/<name>.json.gz


SAVE_MAX_UNPACKED = 16 << 20   # one save file, unpacked: the game's are a few KB; a file that unpacks larger is no save


def unpack_save(path, limit=None):
    """the unpacked bytes of one gzip file, read in pieces so that a small file which unpacks to gigabytes stops at
    `limit` (default SAVE_MAX_UNPACKED); None when it is damaged or larger than that"""
    limit = SAVE_MAX_UNPACKED if limit is None else limit
    out = bytearray()
    try:
        with gzip.open(path, 'rb') as f:
            while True:
                b = f.read(1 << 16)
                if not b:
                    return bytes(out)
                out += b
                if len(out) > limit:
                    return None
    except (OSError, EOFError, zlib.error):
        return None


def load_save(path):
    """the JSON of one save file (gzip-compressed JSON, as the game writes it), or None"""
    raw = unpack_save(path)
    if raw is None:
        return None
    try:
        return json.loads(raw.decode('utf-8-sig'))
    except (ValueError, RecursionError):
        return None


def read_save(path):
    """the Data of one save file, or None"""
    d = load_save(path)
    return d.get('Data') if isinstance(d, dict) else None


def slot_stats(folder):
    """What the game's own slot card shows for a profile folder (SaveSlotButtonNew.Redraw): XP, level, certifications,
    work orders, playtime, and whether a Facility run is in progress. None for a slot the game calls "New game" (no
    PlayStats file)."""
    def data(name):
        d = read_save(os.path.join(folder, 'footlong.base', name + '.json.gz'))
        return d if isinstance(d, dict) else None

    play = data('PlayStats')
    if play is None:
        return None
    xp = int((data('Experience') or {}).get('Experience') or 0)
    # ExperienceManager.GetLevelAndRemainder: level n starts at 125 * n * (n - 1) experience
    level = int((math.sqrt(4 * xp / 125.0 + 1) + 1) / 2) if xp >= 1 else 1
    seconds = float(play.get('PlaytimeSeconds') or 0)
    return {'xp': xp, 'level': level,
            'certifications': len((data('Lessons') or {}).get('CompletedLessons') or []),
            'work_orders': len((data('WorkOrders') or {}).get('CompletedWorkOrdersRefs') or []),
            'playtime': f'{int(seconds // 3600)}:{int(seconds % 3600 // 60):02d}',
            'run_in_progress': (data('FacilityRunInProgress') or {}).get('run') is not None}


def describe_slots(saves, stats_of):
    """[{slot, empty, saved, saved_time, files, size, stats}] for slots 1..SLOTS of a device_saves / pc_saves result"""
    out = []
    for n in range(1, SLOTS + 1):
        s = saves.get(area_of_slot(n))
        if not s or not s['files']:
            out.append({'slot': n, 'empty': True})
            continue
        out.append({'slot': n, 'empty': False, 'saved': when(s['mtime']), 'saved_time': s['mtime'],
                    'files': len(s['files']), 'size': s['size'], 'stats': stats_of(n)})
    return out


def cmd_saves_json(a):
    """Both sides as one JSON document on standard output, for the Saves page of RETUBED.exe's window. Reads only.
    The headset part says why when there is no headset to read."""
    dest, why, _ = choose_dest(a)
    pc = pc_saves(dest)
    backups = list_backups(dest)
    doc = {'pc': {'dest': dest, 'why': why, 'game_running': game_running(),
                  'slots': describe_slots(pc, lambda n: slot_stats(os.path.join(dest, *area_of_slot(n).split('/')))),
                  'vault_files': len(pc.get('Vault', {}).get('files', []))},
           'backups': {'pc': any(m.get('side', 'pc') == 'pc' for _, m in backups),
                       'headset': any(m.get('side') == 'headset' for _, m in backups),
                       'venture': any(m.get('side') == 'venture' for _, m in backups)},
           'headset': {'connected': False}}
    try:
        vf = venture_folders(getattr(a, 'venture', None))
        # target: where a save put into Venture goes (its saves, or the game's data folder there before the first save)
        target = vf[0] if vf else venture_target(getattr(a, 'venture', None))
        cards = describe_slots(pc_saves(target), lambda n: slot_stats(os.path.join(target, *area_of_slot(n).split('/')))) \
            if target else []
        doc['venture'] = {'found': bool(vf), 'folder': vf[0] if vf else None, 'target': target,
                          'running': bool(venture_running()), 'looked': venture_roots(),
                          'slots': [s['slot'] for s in cards if not s['empty']],
                          'cards': cards, 'build': venture_build(),        # the Saves page's Venture row
                          'vault_files': len(pc_saves(target).get('Vault', {}).get('files', [])) if target else 0}
    except OSError:
        doc['venture'] = {'found': False, 'folder': None, 'target': None, 'running': False, 'looked': venture_roots(),
                          'slots': []}
    out, sys.stdout = sys.stdout, io.StringIO()   # connect() and friends talk; only the document may be printed
    try:
        global IS_TTY
        was, IS_TTY = IS_TTY, False                # never wait for a person here
        try:
            adb, dev = connect(a, quiet=True)
            info = game_info(adb)
            saves = device_saves(adb) if info['installed'] else {}
            tmp = tempfile.mkdtemp(prefix='retubed_saves_')
            try:
                def stats_of(n):
                    area = area_of_slot(n)
                    have = {inner for inner, _, _ in saves[area]['files']}
                    for name in STAT_FILES:
                        inner = f'footlong.base/{name}.json.gz'
                        if inner in have:
                            adb.pull(f'{DEVICE_FILES}/{area}/{inner}', os.path.join(tmp, str(n), *inner.split('/')))
                    return slot_stats(os.path.join(tmp, str(n)))
                doc['headset'] = {'connected': True, 'model': dev['model'], 'installed': info['installed'],
                                  'version': info.get('version_name'), 'build': info.get('version_code'),
                                  'supported': version_supported(info), 'game_running': info['running'],
                                  'slots': describe_slots(saves, stats_of),
                                  'vault_files': len(saves.get('Vault', {}).get('files', []))}
            finally:
                shutil.rmtree(tmp, ignore_errors=True)
        except Fail as e:
            doc['headset'] = {'connected': False, 'code': e.code, 'message': ' '.join(e.lines[:2])}
        finally:
            IS_TTY = was
    finally:
        sys.stdout = out
    print(json.dumps(doc), flush=True)
    return EXIT_OK


# --------------------------------------------------------------------------------------------- saves: PC -> headset
def push_areas(adb, items):
    """Put save areas on the headset. items: [(local folder or None, area, mode)]; None removes the area; mode
    'replace' swaps the whole area, 'merge' adds and replaces files by name.
    Everything is first sent to this tool's working folder inside the game's data folder and checked there (size,
    and SHA-256 where the headset can compute it); only then is each area moved into place, the old one moved out
    of the way, and the working folder removed. A failed send therefore leaves the saves on the headset as they were."""
    tag = time.strftime('%Y%m%d_%H%M%S')
    new, old = f'{DEVICE_TMP}/{tag}/new', f'{DEVICE_TMP}/{tag}/old'
    sent, made = [], set()

    def mkdir(d):
        if d not in made and d != DEVICE_FILES:   # the game's data folder itself is always there
            adb.shell_write('mkdir', '-p', d)
            made.add(d)

    try:
        for local_dir, area, _ in items:
            if not local_dir:
                continue
            for dp, _, fns in os.walk(local_dir):
                for fn in sorted(fns):
                    local = os.path.join(dp, fn)
                    inner = os.path.relpath(local, local_dir).replace(os.sep, '/')
                    remote = f'{new}/{area}/{inner}'
                    mkdir(remote.rsplit('/', 1)[0])
                    adb.push(local, remote)
                    sent.append((local, area, inner, remote))
        there = {DEVICE_FILES + '/' + rel: (size, mtime) for rel, size, mtime in device_tree(adb, new)} if sent else {}
        can_hash = None
        for local, area, inner, remote in sent:
            st = os.stat(local)
            if remote not in there or there[remote][0] != st.st_size:
                raise Fail(EXIT_COPY, f'{area}/{inner} did not arrive complete on the headset.')
            if can_hash is not False:
                h = adb.sha256(remote)
                can_hash = h is not None
                if h and h != sha256_file(local):
                    raise Fail(EXIT_COPY, f'{area}/{inner} arrived damaged on the headset.')
            try:
                # as the game's own save files are there (rw for owner and group; a pushed file arrives 644)
                adb.shell_write('chmod', '660', remote)
                if abs(there[remote][1] - int(st.st_mtime)) > NEWER_SLACK:   # keep the save's own time there too
                    adb.shell_write('touch', '-m', '-d', f'@{int(st.st_mtime)}', remote)
            except Fail:
                pass
    except Fail as e:
        try:
            adb.shell_write('rm', '-r', DEVICE_TMP)
        except Fail:
            pass
        e.lines.append('Nothing was changed on the headset.')
        raise
    try:
        for local_dir, area, mode in items:
            dst = DEVICE_FILES + '/' + area
            if mode == 'replace' or not local_dir:
                if adb.exists(dst):
                    mkdir((old + '/' + area).rsplit('/', 1)[0])
                    adb.shell_write('mv', '-f', dst, old + '/' + area)
                if local_dir and any(a == area for _, a, _, _ in sent):
                    mkdir(dst.rsplit('/', 1)[0])
                    adb.shell_write('mv', '-f', f'{new}/{area}', dst)
            else:
                for _, a, inner, remote in sent:
                    if a == area:
                        mkdir((dst + '/' + inner).rsplit('/', 1)[0])
                        adb.shell_write('mv', '-f', remote, dst + '/' + inner)
        adb.shell_write('rm', '-r', DEVICE_TMP)
    except Fail as e:
        e.lines.append('The headset stopped part-way through. What was on it before is on this PC (see below); connect '
                       'it again and run "export-saves --restore" to put it back.')
        raise


def headset_must_be_ready(info, dry):
    if not info['installed']:
        raise Fail(EXIT_NOT_INSTALLED, *describe_game(info), 'Saves can only be sent to a headset that has the game.')
    if info['running']:
        msg = ('The game is open on the headset. Quit it there first (Meta button, then Quit), then try again: it '
               'writes its saves when it closes and would overwrite what is sent.')
        if dry:
            say('Note: ' + msg)
        else:
            raise Fail(EXIT_RUNNING, msg)
    if not version_supported(info):
        say(f'Note: the game on the headset is build {info["version_code"] or "?"}; these PC saves were made by build '
            f'{SUPPORTED["version_code"]}. Another version of the game may not read them.')


def show_both(dev, pc_dest):
    say('', 'On this PC:')
    for n in range(1, SLOTS + 1):
        say(f'  slot {n}: {describe_pc(pc_dest, area_of_slot(n))}')
    say('On the headset:')
    for n in range(1, SLOTS + 1):
        s = dev.get(area_of_slot(n))
        say(f'  slot {n}: ' + (f'saved {when(s["mtime"])} ({files(len(s["files"]))}, {human(s["size"])})' if s else 'empty'))


def back_up_headset(adb, dev, bdir, areas):
    """copy the given areas as they are on the headset now into <bdir>/headset-before; -> {area: existed}"""
    existed = {}
    for area in areas:
        existed[area] = area in dev
        if existed[area]:
            pull_area(adb, area, dev[area], os.path.join(bdir, 'headset-before', *area.split('/')))
    return existed


def cmd_export(a):
    """PC saves -> headset"""
    if a.restore is not None or a.list_backups:
        return cmd_export_restore(a)
    dest, why, others = choose_dest(a)
    check_not_running(a.dry_run)
    adb, devinfo = connect(a)
    info = game_info(adb)
    headset_must_be_ready(info, a.dry_run)
    pc = pc_saves(dest)
    dev = device_saves(adb)
    say(f'Your PC saves are read from: {dest}', f'  ({why})')
    for o in others:
        say(f'  RETUBED also has saves in {o}; to send those instead, use --dest "{o}".')
    show_both(dev, dest)
    plan = plan_import(a, pc, src='this PC', dst='the headset',
                       empty='There are no saves on this PC yet. Play RETUBED once, then try again.')
    return send_to_headset(a, dest, dest, pc, plan, adb, devinfo, dev, 'this PC', 'PC slot {n}', 'export')


def send_to_headset(a, dest, src_root, src_saves, plan, adb, devinfo, dev, src_name, src_label, kind, check_pc=True):
    """The plan's areas from src_root (a game data folder: this PC's, or one found in a backup) to the headset, as
    export-saves has always sent them: what they replace there is copied to <dest>\\SaveBackups first.
    src_label: how a slot of the source is called in the plan ({n}: its number)."""
    warnings = newer_warnings(plan, src_saves, dev, src_name, 'the headset')
    say('', 'Plan:')
    overwrite = False
    for src, dst, mode in plan:
        has = dst in dev
        overwrite |= has
        if slot_of(src):
            line = (f'  {src_label.format(n=slot_of(src))} (saved {when(src_saves[src]["mtime"])}) -> slot '
                    f'{slot_of(dst)} on the headset')
        else:
            line = f'  {area_name(src)} -> the headset'
        say(line + (f' (now: saved {when(dev[dst]["mtime"])}; copied to this PC first)' if has else ' (empty now)'))
    if a.dry_run:
        say('', 'Dry run: nothing was copied or changed.')
        return EXIT_OK
    if not confirm(a, warnings, overwrite, 'the headset',
                   'the saves replaced on the headset are copied to a backup folder on this PC first'):
        say('Nothing was changed.')
        return EXIT_CANCELED
    if check_pc:
        check_not_running(False)
    headset_must_be_ready(game_info(adb), False)
    bdir = new_backup_dir(dest)
    try:
        existed = back_up_headset(adb, dev, bdir, [dst for _, dst, _ in plan])
    except Fail as e:
        shutil.rmtree(bdir, ignore_errors=True)
        e.lines.append('Nothing was changed on the headset.')
        raise
    os.makedirs(bdir, exist_ok=True)
    manifest = {'tool': 'RETUBED headset tool', 'kind': kind, 'side': 'headset',
                'created': time.strftime('%Y-%m-%d %H:%M:%S'), 'dest': dest, 'headset': devinfo['model'],
                'state': 'started', 'areas': [{'area': dst, 'from': src, 'mode': mode, 'existed_before': existed[dst]}
                                              for src, dst, mode in plan]}
    write_manifest(bdir, manifest)
    try:
        push_areas(adb, [(os.path.join(src_root, *src.split('/')), dst, mode) for src, dst, mode in plan])
    except Fail as e:
        e.lines.append(f'Backup of the headset\'s saves: {bdir}')
        raise
    manifest['state'] = 'done'
    write_manifest(bdir, manifest)
    say('', 'Done.')
    slots_to = [slot_of(dst) for _, dst, _ in plan if slot_of(dst)]
    say('Put the headset on, start the game, and choose ' + ' / '.join(f'Slot {n}' for n in slots_to) + ' in the main menu.')
    say(f'What was on the headset before is kept on this PC in: {bdir}',
        'To undo, run this tool again and choose "Put back the headset\'s saves from before the last send" '
        '(or: export-saves --restore).')
    return EXIT_OK


def cmd_export_restore(a):
    """put back on the headset what an export replaced there"""
    dest, why, _ = choose_dest(a)
    say(f'Backups are in: {os.path.join(dest, "SaveBackups")}', f'  ({why})')
    backups = [b for b in list_backups(dest) if b[1].get('side') == 'headset']
    if a.list_backups:
        if not backups:
            say('No backups of headset saves yet.')
        for n, m in backups:
            say(f'  {n}  {m.get("kind", "?")}: ' + ', '.join(area_name(x['area']) for x in m.get('areas', [])))
        return EXIT_OK
    if not backups:
        raise Fail(EXIT_NOTHING, 'There is no backup of headset saves to put back (nothing has been sent to the headset '
                                 'from this saves folder).')
    if a.restore:
        pick = [b for b in backups if b[0] == a.restore]
        if not pick:
            raise Fail(EXIT_NOTHING, f'No headset backup called {a.restore}. Backups: ' + ', '.join(n for n, _ in backups))
        name, m = pick[0]
    else:
        name, m = backups[-1]
    src_dir = os.path.join(dest, 'SaveBackups', name, 'headset-before')
    adb, devinfo = connect(a)
    headset_must_be_ready(game_info(adb), a.dry_run)
    say(f'Putting back on the headset the backup from {name}:')
    for x in m.get('areas', []):
        say(f'  {area_name(x["area"])}: ' + ('as it was then' if x.get('existed_before') else
                                             'was empty then, so the current one is removed (after a copy to this PC)'))
    if a.dry_run:
        say('', 'Dry run: nothing was changed.')
        return EXIT_OK
    if not a.yes:
        if interactive():
            if not ask_yes('Go ahead? What is on the headset now is copied to this PC first.', default=True):
                say('Nothing was changed.')
                return EXIT_CANCELED
        else:
            raise Fail(EXIT_CANCELED, 'This replaces saves on the headset (after copying them to this PC). Add --yes to '
                                       'go ahead.')
    areas = [x['area'] for x in m.get('areas', [])]
    dev = device_saves(adb)
    bdir = new_backup_dir(dest)
    existed = back_up_headset(adb, dev, bdir, areas)
    os.makedirs(bdir, exist_ok=True)
    manifest = {'tool': 'RETUBED headset tool', 'kind': 'export-restore', 'side': 'headset', 'restored': name,
                'created': time.strftime('%Y-%m-%d %H:%M:%S'), 'dest': dest, 'headset': devinfo['model'],
                'state': 'started', 'areas': [{'area': x, 'mode': 'replace', 'existed_before': existed[x]} for x in areas]}
    write_manifest(bdir, manifest)
    push_areas(adb, [(os.path.join(src_dir, *x['area'].split('/')) if x.get('existed_before') else None, x['area'],
                      'replace') for x in m.get('areas', [])])
    manifest['state'] = 'done'
    write_manifest(bdir, manifest)
    say('', f'Done: the headset\'s saves are as they were before the send of {name}.',
        f'What was on the headset a moment ago is kept on this PC in: {bdir}')
    return EXIT_OK


# --------------------------------------------------------------------------------------------- saves: Venture -> PC
VENTURE_FILES = (PACKAGE, 'external-data', 'files')     # below a Venture user folder: the game's data folder


def venture_roots():
    """where Venture keeps its data on this PC (RETUBED_VENTURE_ROOT: tests, or an unusual install)"""
    env = os.environ
    named = env.get('RETUBED_VENTURE_ROOT')
    if named:
        return [named]
    local = env.get('LOCALAPPDATA') or os.path.join(os.path.expanduser('~'), 'AppData', 'Local')
    return [os.path.join(x, 'Venture') for x in (local, env.get('APPDATA'), env.get('ProgramData')) if x]


def venture_build():
    """the build of the game Venture has installed (it keeps a game in games/<package>/<build>, or
    <build>-<more digits> in later versions of Venture), or None"""
    builds = []
    for root in venture_roots():
        try:
            builds += [n.split('-')[0] for n in os.listdir(os.path.join(root, 'games', PACKAGE))
                       if n.split('-')[0].isdigit()]
        except OSError:
            pass
    return max(builds, key=int) if builds else None


VENTURE_RUNTIME = ('venture-runtime.exe',)   # Venture runs each game in this program; its window (venture.exe) does not
                                              # touch the game's saves


def venture_running():
    """True while Venture runs a game on this PC: the game in it writes its saves while it runs"""
    if os.name != 'nt':
        return False
    paths = _process_paths(VENTURE_RUNTIME)
    if paths is not None:
        return bool(paths)
    for name in VENTURE_RUNTIME:
        try:
            r = subprocess.run(['tasklist', '/FI', f'IMAGENAME eq {name}', '/FO', 'CSV', '/NH'],
                               capture_output=True, encoding='utf-8', errors='replace', timeout=30)
        except (OSError, subprocess.SubprocessError):
            continue
        if f'"{name.lower()}"' in r.stdout.lower():
            return True
    return False


def venture_target(named=None):
    """the game's data folder in Venture that saves put there go to: the one with the newest saves, else the one
    Venture made when the game first started (one Venture user), else None"""
    found = venture_folders(named)
    if found:
        return found[0]
    cands = []
    for root in ([named] if named else venture_roots()):
        root = os.path.abspath(root)
        for users in (os.path.join(root, 'data', 'users'), os.path.join(root, 'users')):
            try:
                names = sorted(os.listdir(users))
            except OSError:
                continue
            for u in names:
                c = os.path.join(users, u, *VENTURE_FILES)
                if os.path.isdir(c) and c not in cands:
                    cands.append(c)
    return cands[0] if len(cands) == 1 else None


def check_venture_not_running(dry):
    if venture_running():
        msg = 'Venture is running the game. Quit the game in Venture first, then try again.'
        if dry:
            say('Note: ' + msg)
        else:
            raise Fail(EXIT_RUNNING, msg)


SIDE_NAMES = {'pc': 'this PC', 'headset': 'the headset', 'venture': 'Venture'}
BEFORE = {'pc': 'before', 'headset': 'headset-before', 'venture': 'venture-before'}   # in a backup folder
UNDO = {'pc': 'import-saves --restore', 'headset': 'export-saves --restore', 'venture': 'export-venture --restore'}


def side_root(a, side, dest):
    """the saves folder of this PC (dest) or of Venture"""
    if side == 'pc':
        return dest
    root = venture_target(getattr(a, 'venture', None))
    if not root:
        raise Fail(EXIT_NOTHING, 'The game was not found in Venture on this PC.', 'Start the game in Venture once, '
                                 'then try again.')
    return root


def check_side_free(side, dry):
    """refuse while the game that writes these saves runs"""
    if side == 'venture':
        check_venture_not_running(dry)
    else:
        check_not_running(dry)


def copy_plan(src_root, dst_root, plan, bdir, undo):
    """copy the plan's areas from one game data folder to another; 'replace' swaps the whole area, 'merge' adds and
    replaces files by name. Every file keeps its time, so later comparisons stay right."""
    for s, d, mode in plan:
        sdir, tdir = os.path.join(src_root, *s.split('/')), os.path.join(dst_root, *d.split('/'))
        if mode == 'replace' and os.path.isdir(tdir):
            shutil.rmtree(tdir)
        for dp, _, fns in os.walk(sdir):
            for fn in fns:
                f = os.path.join(dp, fn)
                g = os.path.join(tdir, os.path.relpath(f, sdir))
                os.makedirs(os.path.dirname(g), exist_ok=True)
                shutil.copy2(f, g)
                if os.path.getsize(g) != os.path.getsize(f):
                    raise Fail(EXIT_COPY, f'Copying {f} failed. The backup of what was there: {bdir} ({undo}).')


def copy_into(a, dest, side, src_root, saves, plan, src_name, src_label, kind, extra=None):
    """The plan's areas from src_root (a game data folder: this PC's, Venture's, or one found in a backup) into the
    saves of this PC or of Venture (side), as import-venture has always copied them: the newer-save check, the
    question, and what they replace backed up in <dest>\\SaveBackups first. -> (exit code, backup folder or None)"""
    root = side_root(a, side, dest)
    where = SIDE_NAMES[side]
    check_side_free(side, a.dry_run)
    warnings = newer_warnings(plan, saves, pc_saves(root), src_name, where)
    say('', 'Plan:')
    overwrite = False
    for s, d, mode in plan:
        has = bool((pc_area(root, d) or {}).get('files'))
        overwrite |= has
        what = f'{src_label.format(n=slot_of(s))} (saved {when(saves[s]["mtime"])}) -> slot {slot_of(d)} on {where}' \
            if slot_of(s) else f'{area_name(s)} -> {where}'
        say(f'  {what}' + (f' (now: {describe_pc(root, d)}; backed up first)' if has else ' (empty now)'))
    if a.dry_run:
        say('', 'Dry run: nothing was copied or changed.')
        return EXIT_OK, None
    if not confirm(a, warnings, overwrite, where, f'the saves replaced on {where} are kept in a backup folder first'
                   if side == 'pc' else 'the saves replaced in Venture are kept in a backup folder on this PC first'):
        say('Nothing was changed.')
        return EXIT_CANCELED, None
    check_side_free(side, False)
    bdir = new_backup_dir(dest)
    existed = back_up(root, bdir, [d for _, d, _ in plan], BEFORE[side])
    os.makedirs(bdir, exist_ok=True)
    manifest = {'tool': 'RETUBED headset tool', 'kind': kind, 'created': time.strftime('%Y-%m-%d %H:%M:%S'),
                'dest': dest}
    manifest.update(extra or {})
    if side != 'pc':
        manifest.update(side=side, folder=root)
    manifest.update(state='started', areas=[{'area': d, 'from': s, 'mode': mode, 'existed_before': existed[d]}
                                            for s, d, mode in plan])
    write_manifest(bdir, manifest)
    copy_plan(src_root, root, plan, bdir, UNDO[side])
    manifest['state'] = 'done'
    write_manifest(bdir, manifest)
    return EXIT_OK, bdir


def venture_folders(named=None):
    """the game's data folders in Venture that hold saves (one per Venture user), the most recently saved first.
    named: a folder given by hand - Venture's own, a user's, the game's files folder, or its SaveData"""
    found = []
    for root in ([named] if named else venture_roots()):
        root = os.path.abspath(root)
        if os.path.basename(root).lower() == 'savedata':
            root = os.path.dirname(root)
        cands = [root, os.path.join(root, *VENTURE_FILES)]
        for users in (os.path.join(root, 'data', 'users'), os.path.join(root, 'users'), root):
            try:
                cands += [os.path.join(users, u, *VENTURE_FILES) for u in sorted(os.listdir(users))]
            except OSError:
                pass
        for c in cands:
            if c not in found and os.path.isdir(os.path.join(c, 'SaveData')) and any(slot_of(k) for k in pc_saves(c)):
                found.append(c)
    return sorted(found, key=lambda c: -max(v['mtime'] for v in pc_saves(c).values()))


def venture_game_files(named=None, depth=9):
    """(apk, content file) of the game as Venture keeps them on this PC, either may be None. Venture downloads the Quest
    game itself; the two files are looked for by name and size below its data folder (the build checks them fully)."""
    apks, contents = [], []
    for root in ([named] if named else venture_roots()):
        root = os.path.abspath(root)
        base = root.rstrip('\\/').count(os.sep)
        for dp, dns, fns in os.walk(root):
            if dp.count(os.sep) - base >= depth:
                dns[:] = []
            for fn in fns:
                p = os.path.join(dp, fn)
                low = fn.lower()
                if low == CONTENT_NAME:
                    contents.append(p)
                elif low.endswith('.apk'):
                    try:
                        same = os.path.getsize(p) == SUPPORTED.get('apk_size')
                    except OSError:
                        continue
                    if PACKAGE in p.replace('\\', '/').lower() or same:
                        apks.append((not same, p))
    return (sorted(apks)[0][1] if apks else None), (contents[0] if contents else None)


def cmd_import_venture(a):
    """Venture's saves of the game -> this PC's saves folder"""
    dest, why, _ = choose_dest(a)
    folders = venture_folders(getattr(a, 'venture', None))
    if not folders:
        raise Fail(EXIT_NOTHING, 'No saves of the game were found in Venture on this PC.',
                   'Looked in: ' + ', '.join([a.venture] if getattr(a, 'venture', None) else venture_roots()))
    src = folders[0]
    saves = pc_saves(src)
    say(f'Venture saves: {src}', f'Your saves go to: {dest}', f'  ({why})')
    if len(folders) > 1:
        say(f'  (Venture has saves of {len(folders)} users; these are the most recent. Another one: --venture DIR.)')
    here = pc_saves(dest)
    if getattr(a, 'only_empty', False):
        plan = [(k, k, 'replace') for k in sorted(saves) if slot_of(k) and not (here.get(k) or {}).get('files')]
        if a.vault and 'Vault' in saves and not (here.get('Vault') or {}).get('files'):
            plan.append(('Vault', 'Vault', 'merge'))
        if not plan:
            raise Fail(EXIT_NOTHING, 'Every slot that Venture has a save in holds a save on this PC already: nothing '
                                     'was copied. The Saves page (or import-venture --all) copies over them.')
    else:
        plan = plan_import(a, saves, src='Venture', dst='this PC', empty='There are no saves of the game in Venture yet.')
    code, bdir = copy_into(a, dest, 'pc', src, saves, plan, 'Venture', 'Venture slot {n}', 'import-venture', {'from': src})
    if bdir:
        say('', 'Done: ' + ', '.join(area_name(d) for _, d, _ in plan) + ' brought over from Venture.',
            f'What was on this PC before is kept in: {bdir}', 'To undo: import-saves --restore.')
    return code


def cmd_export_venture(a):
    """this PC's saves -> Venture's saves of the game"""
    if a.restore is not None or a.list_backups:
        return cmd_restore(a, 'venture')
    dest, why, _ = choose_dest(a)
    check_not_running(a.dry_run)                  # the PC's saves are read: not while the game writes them
    saves = pc_saves(dest)
    say(f'Your PC saves are read from: {dest}', f'  ({why})')
    plan = plan_import(a, saves, src='this PC', dst='Venture',
                       empty='There are no saves on this PC yet. Play RETUBED once, then try again.')
    code, bdir = copy_into(a, dest, 'venture', dest, saves, plan, 'this PC', 'PC slot {n}', 'export-venture')
    if bdir:
        say('', 'Done: ' + ', '.join(area_name(d) for _, d, _ in plan) + ' copied to Venture.',
            f'What was in Venture before is kept on this PC in: {bdir}', 'To undo: export-venture --restore.')
    return code


def cmd_swap(a):
    """two slots of the same side change places; a slot and an empty one: the save moves"""
    if not (1 <= a.a <= SLOTS and 1 <= a.b <= SLOTS) or a.a == a.b:
        raise Fail(EXIT_USAGE, f'Give two different slots, numbered 1 to {SLOTS}.')
    areas = [area_of_slot(a.a), area_of_slot(a.b)]
    dest, why, _ = choose_dest(a)
    where = SIDE_NAMES[a.side]

    def go_ahead():
        if a.yes:
            return True
        if interactive():
            return ask_yes(f'Swap slot {a.a} and slot {a.b} on {where}? Both are backed up on this PC first.', default=True)
        raise Fail(EXIT_CANCELED, f'This changes saves on {where} (after backing them up). Add --yes to go ahead.')

    def record(bdir, existed, **more):
        os.makedirs(bdir, exist_ok=True)
        m = dict({'tool': 'RETUBED headset tool', 'kind': 'swap', 'side': a.side,
                  'created': time.strftime('%Y-%m-%d %H:%M:%S'), 'dest': dest, 'state': 'started',
                  'areas': [{'area': x, 'mode': 'replace', 'existed_before': existed[x]} for x in areas]}, **more)
        write_manifest(bdir, m)
        return m

    if a.side in ('pc', 'venture'):
        root = dest if a.side == 'pc' else side_root(a, a.side, dest)
        check_side_free(a.side, False)
        say(f'Saves folder: {root}', f'  ({why})' if a.side == 'pc' else '  (Venture\'s saves of the game)')
        if not any((pc_area(root, x) or {}).get('files') for x in areas):
            raise Fail(EXIT_NOTHING, f'Slots {a.a} and {a.b} on {where} are both empty.')
        if not go_ahead():
            say('Nothing was changed.')
            return EXIT_CANCELED
        bdir = new_backup_dir(dest)
        m = record(bdir, back_up(root, bdir, areas, BEFORE[a.side]))
        pa, pb = (os.path.join(root, *x.split('/')) for x in areas)
        hold = pa + '.swap'
        if os.path.isdir(hold):
            shutil.rmtree(hold)
        if os.path.isdir(pa):
            os.rename(pa, hold)
        if os.path.isdir(pb):
            os.rename(pb, pa)
        if os.path.isdir(hold):
            os.rename(hold, pb)
        m['state'] = 'done'
        write_manifest(bdir, m)
        say('', f'Done: slot {a.a} and slot {a.b} on {where} have changed places.',
            f'How they were before is kept in: {bdir}', f'To undo: {UNDO[a.side]}.')
        return EXIT_OK
    adb, devinfo = connect(a)
    headset_must_be_ready(game_info(adb), False)
    dev = device_saves(adb)
    if not any(x in dev for x in areas):
        raise Fail(EXIT_NOTHING, f'Slots {a.a} and {a.b} on the headset are both empty.')
    if not go_ahead():
        say('Nothing was changed.')
        return EXIT_CANCELED
    bdir = new_backup_dir(dest)
    try:
        existed = back_up_headset(adb, dev, bdir, areas)
    except Fail as e:
        shutil.rmtree(bdir, ignore_errors=True)
        e.lines.append('Nothing was changed on the headset.')
        raise
    m = record(bdir, existed, headset=devinfo['model'])
    da, db = (DEVICE_FILES + '/' + x for x in areas)
    hold = f'{DEVICE_TMP}/{time.strftime("%Y%m%d_%H%M%S")}/swap'
    try:
        if areas[0] in dev:
            adb.shell_write('mkdir', '-p', hold)
            adb.shell_write('mv', '-f', da, hold + '/a')
        if areas[1] in dev:
            adb.shell_write('mv', '-f', db, da)
        if areas[0] in dev:
            adb.shell_write('mv', '-f', hold + '/a', db)
            adb.shell_write('rm', '-r', DEVICE_TMP)
    except Fail as e:
        e.lines.append('The headset stopped part-way through. How its saves were before is on this PC: connect it '
                       f'again and run "export-saves --restore" to put them back. Backup: {bdir}')
        raise
    m['state'] = 'done'
    write_manifest(bdir, m)
    say('', f'Done: slot {a.a} and slot {a.b} on the headset have changed places.',
        f'How they were before is kept on this PC in: {bdir}', 'To undo: export-saves --restore.')
    return EXIT_OK


def list_backups(dest):
    root = os.path.join(dest, 'SaveBackups')
    out = []
    if os.path.isdir(root):
        for n in sorted(os.listdir(root)):
            m = os.path.join(root, n, 'backup.json')
            try:
                with open(m, encoding='utf-8') as f:
                    out.append((n, json.load(f)))
            except (OSError, ValueError):
                continue
    return out


def cmd_restore(a, side='pc'):
    """put back what the newest change of this PC's saves (or, side='venture', of Venture's) replaced"""
    dest, why, _ = choose_dest(a)
    say(f'Saves folder: {dest}', f'  ({why})')
    backups = [b for b in list_backups(dest) if b[1].get('side', 'pc') == side]   # not the copies of other sides
    if a.list_backups:
        if not backups:
            say('No backups yet.')
        for n, m in backups:
            say(f'  {n}  {m.get("kind", "?")}: ' + ', '.join(area_name(x['area']) for x in m.get('areas', [])))
        return EXIT_OK
    if side == 'venture':
        check_venture_not_running(a.dry_run)
        if not backups:
            raise Fail(EXIT_NOTHING, 'There is no backup of Venture saves to put back.')
    else:
        check_not_running(a.dry_run)
    if not backups:
        raise Fail(EXIT_NOTHING, 'There is no backup to put back (no import has replaced saves in this folder).')
    if a.restore:
        pick = [b for b in backups if b[0] == a.restore]
        if not pick:
            raise Fail(EXIT_NOTHING, f'No backup called {a.restore}. Backups: ' + ', '.join(n for n, _ in backups))
        name, m = pick[0]
    else:
        name, m = backups[-1]
    src_dir = os.path.join(dest, 'SaveBackups', name)
    areas = [x['area'] for x in m.get('areas', [])]
    say(f'Putting back the backup from {name} ({m.get("kind", "?")}):')
    for x in m.get('areas', []):
        say(f'  {area_name(x["area"])}: ' + ('as it was then' if x.get('existed_before') else
                                             'was empty then, so the current one is removed (after a backup)'))
    if a.dry_run:
        say('', 'Dry run: nothing was changed.')
        return EXIT_OK
    if not a.yes:
        if interactive():
            if not ask_yes('Go ahead? What is there now is backed up first.', default=True):
                say('Nothing was changed.')
                return EXIT_CANCELED
        else:
            raise Fail(EXIT_CANCELED, f'This replaces saves on {SIDE_NAMES[side]} (after backing them up). Add --yes to '
                                       'go ahead.')
    root, sub = (dest, 'before') if side == 'pc' else (side_root(a, side, dest), BEFORE[side])
    if side == 'venture':
        check_venture_not_running(False)
    bdir = new_backup_dir(dest)
    existed = back_up(root, bdir, areas, sub)
    os.makedirs(bdir, exist_ok=True)                  # nothing to back up when the slot is empty now (after a delete)
    write_manifest(bdir, dict({'tool': 'RETUBED headset tool', 'kind': 'restore', 'restored': name,
                               'created': time.strftime('%Y-%m-%d %H:%M:%S'), 'dest': dest, 'state': 'started',
                               'areas': [{'area': x, 'mode': 'replace', 'existed_before': existed[x]} for x in areas]},
                              **({} if side == 'pc' else {'side': side, 'folder': root})))
    for x in m.get('areas', []):
        t = os.path.join(root, *x['area'].split('/'))
        if os.path.isdir(t):
            shutil.rmtree(t)
        if x.get('existed_before'):
            copy_area(os.path.join(src_dir, sub, *x['area'].split('/')), t)
    if side == 'venture':
        say('', f'Done: Venture\'s saves are as they were before that change of {name}.',
            f'What was there a moment ago is kept on this PC in: {bdir}')
        return EXIT_OK
    say('', 'Done: the saves are as they were before ' + ('the import' if m.get('kind') == 'import' else 'that change')
        + f' of {name}.', f'What was there a moment ago is kept in: {bdir}')
    return EXIT_OK


# --------------------------------------------------------------------------------------------- saves: from a folder or a file
# The player picks a folder or a file. Everything in it is untrusted: it is read, never run, and only save files are
# taken out of it, into a private working folder (<data>\saves_import\<random>, removed when the command ends).
# Slots are found by what they hold, wherever they sit:
#   a slot           any folder with a footlong.<scope> folder of <name>.json.gz files in it (the game's own:
#                    SaveData\Profile<N>\footlong.base\PlayStats.json.gz and the rest)
#   a set of slots   SaveData\Profile0..2 together, with the Vault beside SaveData (Vault\Objects|Loadouts|Scenes)
# so a picked Profile folder, a SaveData folder, the game's data folder (Quest: Android\data\com.rustltd.h3vr2\files,
# Venture: ...\external-data\files), any folder above those, the game's own SaveData.zip, an export of this tool, and a
# .tar / .tar.gz / .zip of any of these (a Quest backup with the data folder at any depth) all work. A small .json
# that a backup tool writes beside its archive, naming the game and that archive, stands for the archive. A picked
# folder with no slot of its own stands for the newest backup file in it or up to two folders down (its .json's time,
# else the file's), so a backup tool's folder of dated backups works; found-json says how many backups there are and
# how many newer ones were passed over. A .json of the same kind that names another game takes its archive out of
# the search. A backup file's own time on the page ("made"): its .json's time, else the newest save in it, else the
# file's time, each only when it is a believable time (from 2000 to a day ahead of this PC's clock); else none.
# SaveData\Global and Profile3 and above are left out: the game does not read them.
# Every save file is checked (gzip that unpacks to a JSON object); a slot with a damaged file is not offered.
FOUND_MAX_ENTRIES = 100_000      # entries of an archive, or files and folders of a picked folder, looked at
FOUND_MAX_FILE = 16 << 20        # one save file, as stored (and SAVE_MAX_UNPACKED unpacked): the game's are a few KB
FOUND_MAX_TOTAL = 128 << 20      # all the save files taken from one pick
FOUND_MAX_DEPTH = 16             # folders below the picked one that are searched (and parts of a name in an archive)
FOUND_MAX_HEADER = 1 << 20       # tar: one header read (long names, pax records)
FOUND_MAX_ZIP_DIR = 16 << 20     # zip: its central directory, read whole by zipfile
FOUND_MAX_NAME = 100             # one part of a save file's name
FOUND_STALE = 3600               # seconds: a working folder this old was left by a run that did not finish
FOUND_MAX_SIDECAR = 64 << 10     # a backup tool's .json beside its archive: a few hundred bytes
FOUND_BACKUP_DEPTH = 2           # folders below a picked folder with no slot of its own searched for backup files
FOUND_MAX_BACKUP_SEEN = 5_000    # files and folders looked at in that search
FOUND_MAX_SIDECARS = 500         # .json files read in that search
FOUND_BACKUP_TRIES = 4           # backups opened in turn, newest first, until one holds a slot
MADE_EARLIEST = 946684800        # 2000-01-01: a backup's time before this is not believed (nor one a day ahead of now)
BACKUP_ENDS = ('.tar', '.tar.gz', '.tgz', '.zip')
VAULT_KINDS = ('Objects', 'Loadouts', 'Scenes')
RESERVED_NAMES = {'CON', 'PRN', 'AUX', 'NUL', 'CONIN$', 'CONOUT$'} | {f'{p}{i}' for p in ('COM', 'LPT') for i in range(10)}
FOUND_WHY = {    # Refused.why -> what the tool says (the Saves page has its own words for each in SavesText)
    'none': 'No saves of the game were found there.',
    'missing': 'That folder or file is not there anymore.',
    'unreadable': 'That file could not be read. Pick a folder, a .zip file, or a .tar file.',
    'too_many': 'That holds too many files to search. Pick the backup itself or a folder closer to the saves.',
    'too_big': 'That holds files far larger than any save. Nothing was taken from it.',
    'damaged': 'The saves there are damaged and cannot be used. Pick another backup.',
    'other_game': 'The backups there are of another game. Pick a backup of this game.',
    'backups_none': 'The backup files there hold no saves of the game. Pick another folder or backup.',
    'backups_unreadable': 'The backup files there could not be read. Make a new backup, or pick another one.',
    'backups_untried': 'The newest backups there could not be used. To use an older one, pick its file.',
}


class Refused(Exception):
    """a picked folder or file that is not used: why is a key of FOUND_WHY"""

    def __init__(self, why):
        super().__init__(why)
        self.why = why


def safe_name(p):
    """one part of a path that may be written into the working folder: not empty, not "." or "..", no drive, no
    character Windows does not allow, no trailing dot or space, no device name (NUL, COM1...)"""
    if not p or p in ('.', '..') or p != p.rstrip(' .') or any(c in p for c in '<>:"|?*\\/') \
            or any(ord(c) < 32 for c in p):
        return False
    return p.split('.')[0].upper().rstrip(' ') not in RESERVED_NAMES


def safe_parts(name):
    """an archive entry's name -> its parts, or None when it must not be written anywhere: an absolute path, a drive
    letter, "..", or a part safe_name refuses"""
    n = name.replace('\\', '/')
    if n.startswith('/') or re.match(r'[A-Za-z]:', n):
        return None
    parts = [p for p in n.split('/') if p not in ('', '.')]
    if not parts or len(parts) > FOUND_MAX_DEPTH or not all(safe_name(p) for p in parts):
        return None
    return parts


def save_place(parts):
    """Where a file at these parts belongs: (place, area, inner) or None for anything that is no save.
    place: ('data', parts of the folder that holds SaveData and Vault) or ('loose', parts of a slot folder elsewhere);
    area: 'SaveData/Profile<N>', 'Vault', or 'slot' (a loose slot); inner: the path inside the area."""
    if len(parts) < 3 or not parts[-1].lower().endswith('.json.gz') or any(len(p) > FOUND_MAX_NAME for p in parts[-3:]):
        return None
    if parts[-3] == 'Vault' and parts[-2] in VAULT_KINDS:
        return ('data', tuple(parts[:-3])), 'Vault', parts[-2] + '/' + parts[-1]
    if not parts[-2].startswith('footlong.'):
        return None
    inner = parts[-2] + '/' + parts[-1]
    if len(parts) >= 4 and parts[-4] == 'SaveData':
        if parts[-3] == 'Global':
            return None
        m = re.match(r'Profile(\d+)$', parts[-3])
        if m:
            return (('data', tuple(parts[:-4])), 'SaveData/' + parts[-3], inner) if int(m.group(1)) < SLOTS else None
    m = re.match(r'Profile(\d+)$', parts[-3])
    if parts[-3] == 'Global' or (m and int(m.group(1)) >= SLOTS):    # as at the top of the game's own SaveData.zip
        return None
    return ('loose', tuple(parts[:-2])), 'slot', inner


def folder_entries(root):
    """(parts, size, mtime, opener) of every file below a picked folder, its own name and its parent's first (so a
    picked Profile or SaveData folder keeps the names that say what it is). Links and junctions are not followed."""
    head = [p for p in os.path.abspath(root).replace('\\', '/').split('/') if safe_name(p)][-2:]
    seen = 0
    stack = [(root, head, 0)]
    while stack:
        d, parts, depth = stack.pop()
        found = []
        try:
            with os.scandir(d) as it:
                for e in it:
                    seen += 1
                    if seen > FOUND_MAX_ENTRIES:
                        raise Refused('too_many')
                    found.append(e)
        except OSError:
            continue
        for e in sorted(found, key=lambda x: x.name, reverse=True):
            if not safe_name(e.name):
                continue
            try:
                if e.is_symlink() or (hasattr(e, 'is_junction') and e.is_junction()):
                    continue
                if e.is_dir(follow_symlinks=False):
                    if depth < FOUND_MAX_DEPTH:
                        stack.append((e.path, parts + [e.name], depth + 1))
                elif e.is_file(follow_symlinks=False):
                    st = e.stat(follow_symlinks=False)
                    yield parts + [e.name], st.st_size, st.st_mtime, (lambda p=e.path: open(p, 'rb'))
            except OSError:
                continue


class CappedReads:
    """a file for tarfile that refuses any single read larger than FOUND_MAX_HEADER: a header that claims gigabytes of
    long name or pax data would otherwise be read into memory whole. Member data is read in small pieces."""

    def __init__(self, f):
        self.f = f

    def read(self, n=-1):
        if n is None or n < 0 or n > FOUND_MAX_HEADER:
            raise Refused('too_big')
        return self.f.read(n)

    def seek(self, *args):
        return self.f.seek(*args)

    def tell(self):
        return self.f.tell()


def tar_entries(f):
    """(parts, size, mtime, opener) of the regular files of a tar stream, one at a time (the list of members is not
    kept). Links, devices, fifos, and sparse files are never made."""
    tf = tarfile.open(fileobj=CappedReads(f), mode='r:')
    seen = 0
    while True:
        ti = tf.next()
        if ti is None:
            return
        tf.members.clear()
        seen += 1
        if seen > FOUND_MAX_ENTRIES:
            raise Refused('too_many')
        if not ti.isreg() or ti.issparse():
            continue
        parts = safe_parts(ti.name)
        if parts:
            yield parts, ti.size, ti.mtime, (lambda ti=ti: tf.extractfile(ti))


def zip_check(f):
    """the zip's own count of entries and size of its central directory, read before zipfile reads that directory"""
    f.seek(0, 2)
    size = f.tell()
    n = min(size, (1 << 16) + 22)
    f.seek(size - n)
    tail = f.read(n)
    i = tail.rfind(b'PK\x05\x06')
    if i < 0 or len(tail) - i < 22:
        raise Refused('unreadable')
    count, cd_size = struct.unpack('<HI', tail[i + 10:i + 16])
    if count == 0xFFFF or cd_size == 0xFFFFFFFF:            # Zip64: the real numbers are in its own record
        loc = tail[i - 20:i] if i >= 20 else b''
        if loc[:4] != b'PK\x06\x07':
            raise Refused('unreadable')
        f.seek(struct.unpack('<Q', loc[8:16])[0])
        rec = f.read(56)
        if rec[:4] != b'PK\x06\x06':
            raise Refused('unreadable')
        count, cd_size = struct.unpack('<QQ', rec[32:48])
    if count > FOUND_MAX_ENTRIES:
        raise Refused('too_many')
    if cd_size > FOUND_MAX_ZIP_DIR:
        raise Refused('too_big')
    f.seek(0)


def zip_entries(f):
    """(parts, size, mtime, opener) of the regular files of a zip. Links, devices, and encrypted entries are skipped."""
    zip_check(f)
    zf = zipfile.ZipFile(f)
    infos = zf.infolist()
    if len(infos) > FOUND_MAX_ENTRIES:
        raise Refused('too_many')
    for zi in infos:
        if zi.is_dir() or zi.flag_bits & 1:
            continue
        kind = stat.S_IFMT(zi.external_attr >> 16)
        if zi.create_system == 3 and kind not in (0, stat.S_IFREG):
            continue
        parts = safe_parts(zi.filename)
        if not parts:
            continue
        try:
            mtime = time.mktime(zi.date_time + (0, 0, -1))
        except (OverflowError, ValueError):
            mtime = 0                                                # no time: take_saves gives it one
        yield parts, zi.file_size, mtime, (lambda zi=zi: zf.open(zi))


def take_saves(entries, stage):
    """Copy the save files among `entries` into stage, by place: <stage>\\d<i>\\SaveData\\Profile<N>\\..., ...\\Vault\\...
    for a data folder, <stage>\\l<i>\\<scope>\\<name> for a loose slot. Sizes are counted as the bytes arrive (a size an
    archive states is not trusted). A file with no believable time gets the present one, and its area is noted in
    'guessed'. -> {place: {'dir', 'areas': {area: set of inner}, 'bad': set of areas, 'guessed': set of areas}}"""
    places, total = {}, 0
    for parts, size, mtime, opener in entries:
        where = save_place(parts)
        if not where:
            continue
        place, area, inner = where
        if size > FOUND_MAX_FILE:
            raise Refused('too_big')
        rec = places.get(place)
        if rec is None:
            rec = places[place] = {'dir': ('d' if place[0] == 'data' else 'l') + str(len(places)), 'areas': {},
                                   'bad': set(), 'guessed': set()}
        base = os.path.join(stage, rec['dir'])
        target = os.path.join(base, *([] if area == 'slot' else area.split('/')), *inner.split('/'))
        if os.path.commonpath([os.path.abspath(target), os.path.abspath(stage)]) != os.path.abspath(stage):
            continue                                                 # cannot happen with safe parts; never written
        if not (isinstance(mtime, (int, float)) and 0 < mtime < 4102444800):   # before 1970 or after 2099: not a save's time
            mtime = time.time()
            rec['guessed'].add(area)
        try:
            os.makedirs(os.path.dirname(target), exist_ok=True)
            got = 0
            with opener() as src, open(target, 'wb') as dst:
                while True:
                    b = src.read(1 << 16)
                    if not b:
                        break
                    got += len(b)
                    total += len(b)
                    if got > FOUND_MAX_FILE or total > FOUND_MAX_TOTAL:
                        raise Refused('too_big')
                    dst.write(b)
            os.utime(target, (mtime, mtime))
            rec['areas'].setdefault(area, set()).add(inner)
        except Refused:
            raise
        except (OSError, EOFError, zlib.error, tarfile.TarError, zipfile.BadZipFile, NotImplementedError,
                RuntimeError, ValueError):
            rec['bad'].add(area)
            with contextlib.suppress(OSError):
                os.remove(target)
    return places


def save_ok(path, slot=True):
    """a save file as the game writes one: gzip that unpacks (within SAVE_MAX_UNPACKED) to JSON, an object for a slot"""
    d = load_save(path)
    return isinstance(d, dict) if slot else d is not None


def newest(folder):
    return max((os.path.getmtime(os.path.join(dp, f)) for dp, _, fns in os.walk(folder) for f in fns), default=0)


def arrange_found(stage, places, use):
    """Check what take_saves took and lay out the newest set of slots as a game data folder in `use`
    (SaveData\\Profile0..2, Vault). -> {'more': slots found that are not shown, 'damaged': slots not offered, 'saved':
    when the newest shown slot was saved, or None when a file of the shown slots had no believable time};
    Refused('damaged') when every slot found is damaged, Refused('none') when there is none"""
    groups, loose, damaged = [], [], 0
    for place, rec in sorted(places.items(), key=lambda kv: kv[1]['dir']):
        base = os.path.join(stage, rec['dir'])
        good = []
        damaged += len({x for x in rec['bad'] if x != 'Vault'} - set(rec['areas']))
        for area, inners in sorted(rec['areas'].items()):
            if area == 'Vault':
                continue
            folder = base if area == 'slot' else os.path.join(base, *area.split('/'))
            if area in rec['bad'] or not all(save_ok(os.path.join(folder, *i.split('/'))) for i in inners):
                damaged += 1
                continue
            good.append((area, folder, newest(folder)))
        sure = not (rec['guessed'] & {area for area, _, _ in good})
        if place[0] == 'loose':
            loose += [(place[1], folder, mt, sure) for _, folder, mt in good]
        elif good:
            groups.append({'slots': [(slot_of(area), folder) for area, folder, _ in good], 'mtime': max(g[2] for g in good),
                           'vault': (os.path.join(base, 'Vault'), rec['areas'].get('Vault', set())), 'sure': sure})
    if loose:
        nums = [int(m.group(1)) + 1 if m else None for m in (re.match(r'Profile(\d)$', x[0][-1]) for x in loose)]
        if None not in nums and len(set(nums)) == len(nums) and all(1 <= n <= SLOTS for n in nums):
            slots = sorted(zip(nums, (x[1] for x in loose)))
        else:
            ordered = sorted(loose, key=lambda x: (-x[2], x[0]))
            slots = [(i + 1, x[1]) for i, x in enumerate(ordered)]
        groups.append({'slots': slots, 'mtime': max(x[2] for x in loose), 'vault': None,
                       'sure': all(x[3] for x in loose)})
    if not groups:
        raise Refused('damaged' if damaged else 'none')
    groups.sort(key=lambda g: -g['mtime'])
    shown = groups[0]
    more = sum(len(g['slots']) for g in groups[1:]) + sum(1 for n, _ in shown['slots'] if n > SLOTS)
    os.makedirs(os.path.join(use, 'SaveData'))
    for n, folder in shown['slots']:
        if n <= SLOTS:
            os.replace(folder, os.path.join(use, *area_of_slot(n).split('/')))
    if shown['vault']:
        vdir, inners = shown['vault']
        for i in sorted(inners):
            p = os.path.join(vdir, *i.split('/'))
            if save_ok(p, slot=False):
                t = os.path.join(use, 'Vault', *i.split('/'))
                os.makedirs(os.path.dirname(t), exist_ok=True)
                os.replace(p, t)
    return {'more': more, 'damaged': damaged, 'saved': shown['mtime'] if shown['sure'] else None}


def backup_sidecar(p):
    """(the archive that a backup tool's small .json beside it names, the backup's time from the .json or None,
    whether it is a backup of this game), or None. One Quest backup tool keeps each backup as <date>-<time>.tar.gz
    with <date>-<time>.json beside it: {"package": the game, "created": a Unix time, "archive": "<that file's name>",
    ...}. Only a file in the same folder is followed, and not a link."""
    try:
        if not p.lower().endswith('.json') or os.path.getsize(p) > FOUND_MAX_SIDECAR:
            return None
        with open(p, 'rb') as f:
            doc = json.loads(f.read(FOUND_MAX_SIDECAR + 1).decode('utf-8-sig'))
    except (OSError, ValueError, RecursionError):
        return None
    package = doc.get('package') if isinstance(doc, dict) else None
    name = doc.get('archive') if isinstance(package, str) and package else None
    if not isinstance(name, str) or not safe_name(name):
        return None
    t = os.path.join(os.path.dirname(p), name)
    if not os.path.isfile(t) or os.path.islink(t) or os.path.normcase(t) == os.path.normcase(p):
        return None
    created = doc.get('created')
    ok = isinstance(created, (int, float)) and not isinstance(created, bool) and 0 < created < 4102444800
    return t, (float(created) if ok else None), package == PACKAGE


def sidecar_archive(p):
    """the archive a backup tool's .json of this game names (backup_sidecar), or None: a player who picks the .json
    means it. A .json of another game's backup is Refused('other_game')."""
    s = backup_sidecar(p)
    if s and not s[2]:
        raise Refused('other_game')
    return s[0] if s else None


def archive_sidecar(p):
    """backup_sidecar of the .json beside a backup file that names it (<name>.json for <name>.tar.gz), or None"""
    low = p.lower()
    for end in sorted(BACKUP_ENDS, key=len, reverse=True):
        if low.endswith(end):
            s = backup_sidecar(p[:-len(end)] + '.json')
            if s and os.path.normcase(os.path.abspath(s[0])) == os.path.normcase(os.path.abspath(p)):
                return s
            return None
    return None


def folder_backups(root):
    """The backups of the game in a picked folder and up to FOUND_BACKUP_DEPTH folders below it, newest first:
    ([(time, path, the .json's time or None)], how many backups of another game were left out). A backup tool's .json
    stands for the archive it names, at the time it gives (else the archive's file time); a .json of another game
    takes its archive out. Any other .tar, .tar.gz, .tgz, or .zip is a backup by itself, at its file time. Links and
    junctions are not followed; more than FOUND_MAX_BACKUP_SEEN files and folders, or FOUND_MAX_SIDECARS .json files,
    is Refused('too_many')."""
    seen = reads = 0
    ours, bare, others = {}, {}, set()   # normcased path -> (time, path, .json's time); archives of another game
    stack = [(root, 0)]
    while stack:
        d, depth = stack.pop()
        entries = []
        try:
            with os.scandir(d) as it:
                for e in it:
                    seen += 1
                    if seen > FOUND_MAX_BACKUP_SEEN:
                        raise Refused('too_many')
                    entries.append(e)
        except OSError:
            continue
        for e in sorted(entries, key=lambda x: x.name):
            try:
                if e.is_symlink() or (hasattr(e, 'is_junction') and e.is_junction()):
                    continue
                if e.is_dir(follow_symlinks=False):
                    if depth < FOUND_BACKUP_DEPTH:
                        stack.append((e.path, depth + 1))
                    continue
                if not e.is_file(follow_symlinks=False):
                    continue
                low = e.name.lower()
                if low.endswith('.json'):
                    reads += 1
                    if reads > FOUND_MAX_SIDECARS:
                        raise Refused('too_many')
                    s = backup_sidecar(e.path)
                    if s:
                        key = os.path.normcase(os.path.abspath(s[0]))
                        if s[2]:
                            ours[key] = (s[1] if s[1] is not None else os.path.getmtime(s[0]), s[0], s[1])
                        else:
                            others.add(key)
                elif low.endswith(BACKUP_ENDS):
                    bare[os.path.normcase(os.path.abspath(e.path))] = (e.stat(follow_symlinks=False).st_mtime, e.path, None)
            except OSError:
                continue
    found = dict(ours)
    for key, b in bare.items():
        if key not in ours and key not in others:
            found[key] = b
    return sorted(found.values(), key=lambda x: (-x[0], x[1])), len(others - set(ours))


def made_time(*times):
    """the first believable time among these (from MADE_EARLIEST to a day ahead of this PC's clock), or None"""
    for t in times:
        if isinstance(t, (int, float)) and not isinstance(t, bool) and MADE_EARLIEST <= t <= time.time() + 86400:
            return float(t)
    return None


def file_time(p):
    try:
        return os.path.getmtime(p)
    except (OSError, OverflowError, ValueError):
        return None


UNREADABLE = (OSError, EOFError, zlib.error, tarfile.TarError, zipfile.BadZipFile, NotImplementedError, RuntimeError,
              ValueError, struct.error)


def take_file(p, stage):
    """take_saves of one file: a tar, gzip-compressed or not, or a zip, told apart by how it starts"""
    with open(p, 'rb') as raw:
        head = raw.read(4)
        raw.seek(0)
        if head[:2] == b'\x1f\x8b':
            with gzip.GzipFile(fileobj=raw, mode='rb') as gz:
                return take_saves(tar_entries(gz), stage)
        if head in (b'PK\x03\x04', b'PK\x05\x06'):
            return take_saves(zip_entries(raw), stage)
        return take_saves(tar_entries(raw), stage)


def backup_in_folder(root, stage, use):
    """The newest backup in a picked folder (folder_backups) that holds a slot, laid out in `use`, trying at most
    FOUND_BACKUP_TRIES of them; one that cannot be read or holds no slot is passed over. -> (its path, arrange_found's
    result for it with 'backups': how many backups of the game are there, 'passed': how many newer ones were passed
    over, 'made': when it was made (its .json's time, else its newest save's, else the file's) or None).
    Refused: 'none' (no backup file there), 'other_game' (only another game's), 'backups_untried' (the newest
    FOUND_BACKUP_TRIES were passed over, older ones were not opened), 'backups_unreadable' (none could be read),
    'backups_none' (the rest)"""
    backups, others = folder_backups(root)
    if not backups:
        raise Refused('other_game' if others else 'none')
    unreadable = 0
    for i, (_, b, created) in enumerate(backups[:FOUND_BACKUP_TRIES]):
        s = os.path.join(stage, f'b{i}')
        shutil.rmtree(use, ignore_errors=True)
        try:
            os.makedirs(s)
            got = arrange_found(s, take_file(b, s), use)
        except Refused as r:
            unreadable += r.why != 'none'
            continue
        except UNREADABLE:
            unreadable += 1
            continue
        got.update(backups=len(backups), passed=i, made=made_time(created, got['saved'], file_time(b)))
        return b, got
    if len(backups) > FOUND_BACKUP_TRIES:
        raise Refused('backups_untried')
    raise Refused('backups_unreadable' if unreadable == len(backups) else 'backups_none')


def find_saves(path, work):
    """The saves in a picked folder or file, laid out in <work>\\use as a game data folder. A folder with no slot of
    its own stands for the newest backup file in it that holds one (backup_in_folder).
    -> {'folder', 'name', 'kind' ('folder' or 'file'), 'more', 'damaged', 'backups', 'passed', 'made'}: 'backups'
    and 'passed' as backup_in_folder gives them (0 for a picked file or a folder's own slots), 'made' for a backup
    file (its .json's time, else its newest save's, else the file's) or None; raises Refused"""
    p = os.path.abspath(path)
    stage = os.path.join(work, 'found')
    use = os.path.join(work, 'use')
    os.makedirs(stage)
    side = None
    try:
        if os.path.isdir(p):
            kind = 'folder'
            places = take_saves(folder_entries(p), stage)
        elif os.path.isfile(p):
            kind = 'file'
            picked, p = p, sidecar_archive(p) or p
            side = backup_sidecar(picked) if p != picked else archive_sidecar(p)
            places = take_file(p, stage)
        else:
            raise Refused('missing')
    except UNREADABLE:
        raise Refused('unreadable')
    try:
        got = arrange_found(stage, places, use)
        got.update(backups=0, passed=0, made=None)
        if kind == 'file':
            got['made'] = made_time(side[1] if side and side[2] else None, got['saved'], file_time(p))
    except Refused as own:
        if kind != 'folder':
            if own.why == 'none' and side and not side[2]:
                raise Refused('other_game')
            raise
        try:
            p, got = backup_in_folder(p, stage, use)
        except Refused as r:
            raise own if r.why == 'none' else r      # no backup file there: what the folder's own search found
        kind = 'file'
    shutil.rmtree(stage, ignore_errors=True)
    del got['saved']
    return dict(got, folder=use, kind=kind, name=os.path.basename(p.rstrip('\\/')) or p)


def work_base(a):
    """where the working folders of found-json / place-found / export-slot go: --work-dir (RETUBED.exe gives
    <data>\\saves_import), else <data>\\saves_import, else the system's temporary folder (a source checkout)"""
    if getattr(a, 'work_dir', None):
        return os.path.abspath(a.work_dir)
    d = data_dir()
    return os.path.join(d, 'saves_import') if d else os.path.join(tempfile.gettempdir(), 'retubed_saves_import')


@contextlib.contextmanager
def found_work(a):
    """a new private working folder, removed afterwards (and any left over by a run that did not finish)"""
    base = work_base(a)
    os.makedirs(base, exist_ok=True)
    for n in os.listdir(base):
        p = os.path.join(base, n)
        with contextlib.suppress(OSError):
            if os.path.isdir(p) and time.time() - os.path.getmtime(p) > FOUND_STALE:
                shutil.rmtree(p, ignore_errors=True)
    work = tempfile.mkdtemp(prefix='w', dir=base)
    try:
        yield work
    finally:
        shutil.rmtree(work, ignore_errors=True)


def cmd_found_json(a):
    """The saves in a picked folder or file as slot cards, for the Saves page: {'found': True, 'name', 'kind',
    'cards', 'vault_files', 'more', 'damaged', 'backups', 'passed', 'made', 'made_time'} or {'found': False, 'why',
    'name'}. 'made' is when the backup file was made, as a card's "saved" ('' when unknown). Reads only."""
    with found_work(a) as work:
        try:
            got = find_saves(a.path, work)
        except Refused as r:
            doc = {'found': False, 'why': r.why, 'name': os.path.basename(os.path.abspath(a.path).rstrip('\\/'))}
        else:
            src = got['folder']
            saves = pc_saves(src)
            made = got['made']
            try:
                made_text = when(made) if made else ''
            except (OSError, OverflowError, ValueError):
                made, made_text = None, ''
            doc = {'found': True, 'name': got['name'], 'kind': got['kind'], 'more': got['more'],
                   'damaged': got['damaged'], 'backups': got['backups'], 'passed': got['passed'],
                   'made': made_text, 'made_time': int(made) if made else 0,
                   'vault_files': len(saves.get('Vault', {}).get('files', [])),
                   'cards': describe_slots(saves, lambda n: slot_stats(os.path.join(src, *area_of_slot(n).split('/'))))}
    print(json.dumps(doc), flush=True)
    return EXIT_OK


def cmd_place_found(a):
    """one slot found in a picked folder or file -> a slot of this PC, the headset, or Venture"""
    dest, why, _ = choose_dest(a)
    f = a.from_slot or 1
    t = a.to_slot or f
    if not (1 <= f <= SLOTS and 1 <= t <= SLOTS):
        raise Fail(EXIT_USAGE, f'Slots are numbered 1 to {SLOTS}.')
    with found_work(a) as work:
        try:
            got = find_saves(a.path, work)
        except Refused as r:
            raise Fail(EXIT_NOTHING, FOUND_WHY[r.why])
        src, name = got['folder'], got['name']
        saves = pc_saves(src)
        if area_of_slot(f) not in saves:
            raise Fail(EXIT_NOTHING, f'Slot {f} of {name} is empty.')
        plan = [(area_of_slot(f), area_of_slot(t), 'replace')]
        if a.vault and 'Vault' in saves:
            plan.append(('Vault', 'Vault', 'merge'))
        say(f'Saves found in: {os.path.abspath(a.path)}')
        label = 'slot {n} from ' + name
        if a.to == 'headset':
            adb, devinfo = connect(a)
            headset_must_be_ready(game_info(adb), a.dry_run)
            return send_to_headset(a, dest, src, saves, plan, adb, devinfo, device_saves(adb), name, label,
                                   'place-found', check_pc=False)
        code, bdir = copy_into(a, dest, a.to, src, saves, plan, name, label, 'place-found',
                               {'from': os.path.abspath(a.path)})
        if bdir:
            say('', f'Done: slot {f} from {name} is now in slot {t} on {SIDE_NAMES[a.to]}.',
                f'What was there before is kept on this PC in: {bdir}', f'To undo: {UNDO[a.to]}.')
        return code


def cmd_delete(a):
    """empty one slot of this PC, the headset, or Venture, after backing it up as a replaced save is backed up"""
    if not 1 <= a.slot <= SLOTS:
        raise Fail(EXIT_USAGE, f'Slots are numbered 1 to {SLOTS}.')
    area = area_of_slot(a.slot)
    where = SIDE_NAMES[a.side]
    dest, why, _ = choose_dest(a)

    def go_ahead():
        if a.yes:
            return True
        if interactive():
            return ask_yes(f'Delete slot {a.slot} on {where}? It is backed up on this PC first.', default=False)
        raise Fail(EXIT_CANCELED, f'This deletes a save on {where} (after backing it up). Add --yes to go ahead.')

    if a.side in ('pc', 'venture'):
        root = side_root(a, a.side, dest)
        check_side_free(a.side, False)
        if not (pc_area(root, area) or {}).get('files'):
            raise Fail(EXIT_NOTHING, f'Slot {a.slot} on {where} is empty already.')
        if not go_ahead():
            say('Nothing was changed.')
            return EXIT_CANCELED
        bdir = new_backup_dir(dest)
        existed = back_up(root, bdir, [area], BEFORE[a.side])
        m = {'tool': 'RETUBED headset tool', 'kind': 'delete', 'created': time.strftime('%Y-%m-%d %H:%M:%S'),
             'dest': dest, 'state': 'started', 'areas': [{'area': area, 'mode': 'replace', 'existed_before': existed[area]}]}
        if a.side != 'pc':
            m.update(side=a.side, folder=root)
        write_manifest(bdir, m)
        shutil.rmtree(os.path.join(root, *area.split('/')))
    else:
        adb, devinfo = connect(a)
        headset_must_be_ready(game_info(adb), False)
        dev = device_saves(adb)
        if area not in dev:
            raise Fail(EXIT_NOTHING, f'Slot {a.slot} on the headset is empty already.')
        if not go_ahead():
            say('Nothing was changed.')
            return EXIT_CANCELED
        bdir = new_backup_dir(dest)
        try:
            existed = back_up_headset(adb, dev, bdir, [area])
        except Fail as e:
            shutil.rmtree(bdir, ignore_errors=True)
            e.lines.append('Nothing was changed on the headset.')
            raise
        m = {'tool': 'RETUBED headset tool', 'kind': 'delete', 'side': 'headset',
             'created': time.strftime('%Y-%m-%d %H:%M:%S'), 'dest': dest, 'headset': devinfo['model'], 'state': 'started',
             'areas': [{'area': area, 'mode': 'replace', 'existed_before': existed[area]}]}
        write_manifest(bdir, m)
        try:
            push_areas(adb, [(None, area, 'replace')])
        except Fail as e:
            e.lines.append(f'Backup of the headset\'s saves: {bdir}')
            raise
    m['state'] = 'done'
    write_manifest(bdir, m)
    say('', f'Done: slot {a.slot} on {where} is empty.', f'The save is kept on this PC in: {bdir}',
        f'To undo: {UNDO[a.side]}.')
    return EXIT_OK


def write_slot_zip(out, root, areas):
    """the areas of a game data folder as a .zip (written beside `out` first, then moved into place)"""
    part = out + '.part'
    try:
        with zipfile.ZipFile(part, 'w', zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:
            for area in areas:
                base = os.path.join(root, *area.split('/'))
                for dp, dns, fns in os.walk(base):
                    dns.sort()
                    for fn in sorted(fns):
                        p = os.path.join(dp, fn)
                        z.write(p, area + '/' + os.path.relpath(p, base).replace(os.sep, '/'))
        os.replace(part, out)
    except OSError as e:
        with contextlib.suppress(OSError):
            os.remove(part)
        raise Fail(EXIT_COPY, f'The file could not be written: {e.strerror or e}.')


def cmd_export_slot(a):
    """one slot of this PC, the headset, or Venture (and with --vault that side's Vault) as a .zip. Reads only."""
    if not 1 <= a.slot <= SLOTS:
        raise Fail(EXIT_USAGE, f'Slots are numbered 1 to {SLOTS}.')
    area = area_of_slot(a.slot)
    where = SIDE_NAMES[a.side]
    out = os.path.abspath(a.out_file)
    dest, why, _ = choose_dest(a)
    with found_work(a) as work:
        if a.side in ('pc', 'venture'):
            root = side_root(a, a.side, dest)
            have = pc_saves(root)
        else:
            adb, devinfo = connect(a)
            dev = device_saves(adb)
            root = os.path.join(work, 'headset')
            for x in [area] + (['Vault'] if a.vault else []):
                if x in dev:
                    pull_area(adb, x, dev[x], os.path.join(root, *x.split('/')))
            have = pc_saves(root) if os.path.isdir(root) else {}
        if area not in have:
            raise Fail(EXIT_NOTHING, f'Slot {a.slot} on {where} is empty.')
        areas = [area] + (['Vault'] if a.vault and 'Vault' in have else [])
        write_slot_zip(out, root, areas)
    say(f'Done: slot {a.slot} from {where} is saved in {out}.')
    return EXIT_OK


# --------------------------------------------------------------------------------------------- menu
def menu(a):
    say('RETUBED headset tool', '====================',
        'This copies your game and your saves from your Quest to this PC, and can send your PC saves back to the Quest.',
        'It only reads from the headset, except when you choose to send saves to it: then the saves it replaces there',
        'are copied to this PC first.', '')
    try:
        say('Looking for your headset...')
        adb, dev = connect(a)
        info = game_info(adb)
        say(*describe_game(info))
    except Fail as e:
        if e.code in (EXIT_NO_ADB,):
            raise
        say(*e.lines) if e.lines else None
    while True:
        dest = choose_dest(a)[0]
        backups = list_backups(dest)
        options = [('1', 'Copy the game files to this PC (needed once, to build RETUBED)', 'extract'),
                   ('2', 'Bring your saves over from the headset', 'import'),
                   ('3', 'Send your PC saves to the headset', 'export')]
        if any(m.get('side', 'pc') == 'pc' for _, m in backups):
            options.append((str(len(options) + 1), 'Put back the PC saves from before the last import', 'restore'))
        if any(m.get('side') == 'headset' for _, m in backups):
            options.append((str(len(options) + 1), 'Put back the headset\'s saves from before the last send',
                            'export-restore'))
        options.append((str(len(options) + 1), 'Quit', 'quit'))
        default = '2' if game_files_ready(a.out) else '1'
        say('', 'What would you like to do?')
        for k, text, _ in options:
            say(f'  {k}  {text}')
        choice = ask(f'Type a number and press Enter [{default}]:', default)
        act = next((x for k, _, x in options if k == choice), None)
        if act is None:
            say(f'  Please type a number from 1 to {len(options)}.')
            continue
        if act == 'quit':
            return EXIT_OK
        say('')
        sub = argparse.Namespace(**vars(a))
        try:
            if act == 'extract':
                cmd_extract(sub)
            elif act == 'import':
                cmd_import(sub)
            elif act == 'export':
                cmd_export(sub)
            elif act == 'export-restore':
                sub.restore = ''
                cmd_export_restore(sub)
            else:
                sub.restore = ''
                cmd_restore(sub)
        except Fail as e:
            say('', *e.lines) if e.lines else None
            if e.code == EXIT_NO_ADB:
                return e.code


# --------------------------------------------------------------------------------------------- main
def parser():
    # SUPPRESS: an option given before the command is not reset by the command's own parser (main() fills defaults)
    S = argparse.SUPPRESS
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument('--adb', default=S, help='the adb program to use (default: found automatically)')
    common.add_argument('--serial', default=S, help='which device, when more than one is connected (see "adb devices")')
    common.add_argument('--connect', default=S, metavar='HOST[:PORT]', help='connect to the headset over the network first')
    common.add_argument('--yes', '-y', default=S, action='store_true', help='do not ask; go ahead')
    common.add_argument('--out', default=S, help='extract: where the game files go (default: {data}\\game_files)')
    common.add_argument('--dest', '--userdata', dest='dest', default=S,
                        help='import-saves: the folder the game reads its saves from')
    common.add_argument('--venture', default=S, help='import-venture: Venture\'s data folder (default: found automatically)')
    common.add_argument('--game-folder', default=S, help='import-saves: a RecompLauncher install of RETUBED')
    common.add_argument('--work-dir', default=S, help='found-json, place-found, export-slot: where their private '
                        'working folders go (default: {data}\\saves_import)')
    ap = argparse.ArgumentParser(prog='headset.py', description='RETUBED headset tool: copy your game files and your '
                                 'saves from your Quest to this PC, and send PC saves back.', parents=[common],
                                 epilog='Without a command: a small menu. Exit codes: see the top of this file.')
    sp = ap.add_subparsers(dest='command')
    sp.add_parser('status', parents=[common], help='connection, game version, saves on the headset')
    sp.add_parser('extract', parents=[common], help='copy the APK and the content file to this PC')
    imp = sp.add_parser('import-saves', parents=[common], help='copy save slots from the headset to this PC')
    imp.add_argument('--from-slot', type=int, help=f'the headset slot (1-{SLOTS}, as in the game\'s menu)')
    imp.add_argument('--to-slot', type=int, help='the slot on this PC (default: the same number)')
    imp.add_argument('--all', action='store_true', help='every slot on the headset into the same slot')
    imp.add_argument('--vault', dest='vault', action='store_true', default=None, help='also the Vault (saved items)')
    imp.add_argument('--no-vault', dest='vault', action='store_false')
    imp.add_argument('--global', dest='glob', action='store_true', default=None, help='also SaveData\\Global')
    imp.add_argument('--no-global', dest='glob', action='store_false')
    imp.add_argument('--dry-run', action='store_true', help='show what would happen; change nothing')
    imp.add_argument('--restore', nargs='?', const='', default=None, metavar='NAME',
                     help='put back the newest backup (or backup NAME) instead of importing')
    imp.add_argument('--list-backups', action='store_true')
    imp.add_argument('--replace-newer', action='store_true',
                     help='go ahead even when a save on this PC is newer than the one from the headset')
    sp.add_parser('saves-json', parents=[common], help='both sides\' save slots as JSON (for the Saves page of the window)')
    ven = sp.add_parser('import-venture', parents=[common], help='copy save slots from the Venture emulator on this PC')
    ven.add_argument('--from-slot', type=int)
    ven.add_argument('--to-slot', type=int)
    ven.add_argument('--all', action='store_true', help='every slot Venture has, into the same slot')
    ven.add_argument('--only-empty', action='store_true', help='only into slots that are empty on this PC')
    ven.add_argument('--vault', dest='vault', action='store_true', default=None, help='also the Vault (saved items)')
    ven.add_argument('--no-vault', dest='vault', action='store_false')
    ven.add_argument('--dry-run', action='store_true')
    ven.add_argument('--replace-newer', action='store_true')
    xv = sp.add_parser('export-venture', parents=[common], help='copy save slots from this PC into Venture')
    xv.add_argument('--from-slot', type=int)
    xv.add_argument('--to-slot', type=int)
    xv.add_argument('--all', action='store_true', help='every slot on this PC into the same slot')
    xv.add_argument('--vault', dest='vault', action='store_true', default=None, help='also the Vault (saved items)')
    xv.add_argument('--no-vault', dest='vault', action='store_false')
    xv.add_argument('--dry-run', action='store_true')
    xv.add_argument('--replace-newer', action='store_true')
    xv.add_argument('--restore', nargs='?', const='', default=None, metavar='NAME',
                    help='put back in Venture what the newest change there (or backup NAME) replaced')
    xv.add_argument('--list-backups', action='store_true')
    fj = sp.add_parser('found-json', parents=[common], help='the saves in a folder or backup file, as JSON (reads only)')
    fj.add_argument('--path', required=True)
    pf = sp.add_parser('place-found', parents=[common], help='one slot found in a folder or backup file into a slot')
    pf.add_argument('--path', required=True)
    pf.add_argument('--from-slot', type=int)
    pf.add_argument('--to', choices=('pc', 'headset', 'venture'), required=True)
    pf.add_argument('--to-slot', type=int)
    pf.add_argument('--vault', dest='vault', action='store_true', default=None, help='also the Vault found beside it')
    pf.add_argument('--no-vault', dest='vault', action='store_false')
    pf.add_argument('--dry-run', action='store_true')
    pf.add_argument('--replace-newer', action='store_true')
    de = sp.add_parser('delete-slot', parents=[common], help='empty one slot (backed up first)')
    de.add_argument('--side', choices=('pc', 'headset', 'venture'), required=True)
    de.add_argument('--slot', type=int, required=True)
    ex = sp.add_parser('export-slot', parents=[common], help='one slot as a .zip file (reads only)')
    ex.add_argument('--side', choices=('pc', 'headset', 'venture'), required=True)
    ex.add_argument('--slot', type=int, required=True)
    ex.add_argument('--zip', dest='out_file', required=True, help='the .zip file to write')
    ex.add_argument('--vault', dest='vault', action='store_true', default=None, help='also that side\'s Vault')
    sw = sp.add_parser('swap-saves', parents=[common], help='two slots of the same side change places')
    sw.add_argument('--side', choices=('pc', 'headset', 'venture'), required=True)
    sw.add_argument('--a', type=int, required=True, help=f'one slot (1-{SLOTS})')
    sw.add_argument('--b', type=int, required=True, help='the other slot')
    exp = sp.add_parser('export-saves', parents=[common], help='send save slots from this PC to the headset')
    exp.add_argument('--from-slot', type=int, help=f'the slot on this PC (1-{SLOTS}, as in the game\'s menu)')
    exp.add_argument('--to-slot', type=int, help='the slot on the headset (default: the same number)')
    exp.add_argument('--all', action='store_true', help='every slot on this PC into the same slot')
    exp.add_argument('--vault', dest='vault', action='store_true', default=None, help='also the Vault (saved items)')
    exp.add_argument('--no-vault', dest='vault', action='store_false')
    exp.add_argument('--global', dest='glob', action='store_true', default=None, help='also SaveData\\Global')
    exp.add_argument('--no-global', dest='glob', action='store_false')
    exp.add_argument('--dry-run', action='store_true', help='show what would happen; change nothing')
    exp.add_argument('--restore', nargs='?', const='', default=None, metavar='NAME',
                     help='put back on the headset what the newest send (or backup NAME) replaced there')
    exp.add_argument('--list-backups', action='store_true')
    exp.add_argument('--replace-newer', action='store_true',
                     help='go ahead even when a save on the headset is newer than the one from this PC')
    return ap


def main(argv=None):
    try:
        sys.stdout.reconfigure(errors='replace')
    except (AttributeError, ValueError):
        pass
    argv = sys.argv[1:] if argv is None else list(argv)
    ap = parser()
    try:
        a = ap.parse_args(argv)
    except SystemExit as e:
        return EXIT_OK if e.code in (0, None) else EXIT_USAGE
    for k, v in (('adb', None), ('serial', None), ('connect', None), ('yes', False), ('out', None), ('dest', None),
                 ('game_folder', None), ('vault', None), ('glob', None), ('all', False), ('from_slot', None), ('to_slot', None),
                 ('dry_run', False), ('restore', None), ('list_backups', False), ('replace_newer', False), ('venture', None),
                 ('only_empty', False), ('work_dir', None), ('path', None), ('to', None), ('side', None), ('slot', None),
                 ('out_file', None)):
        if not hasattr(a, k):
            setattr(a, k, v)
    is_menu = a.command is None
    try:
        if a.command == 'status':
            code = cmd_status(a)
        elif a.command == 'extract':
            code = cmd_extract(a)
        elif a.command == 'import-saves':
            code = cmd_import(a)
        elif a.command == 'export-saves':
            code = cmd_export(a)
        elif a.command == 'saves-json':
            code = cmd_saves_json(a)
        elif a.command == 'import-venture':
            code = cmd_import_venture(a)
        elif a.command == 'swap-saves':
            code = cmd_swap(a)
        elif a.command == 'export-venture':
            code = cmd_export_venture(a)
        elif a.command == 'found-json':
            code = cmd_found_json(a)
        elif a.command == 'place-found':
            code = cmd_place_found(a)
        elif a.command == 'delete-slot':
            code = cmd_delete(a)
        elif a.command == 'export-slot':
            code = cmd_export_slot(a)
        else:
            code = menu(a)
    except Fail as e:
        if e.lines:
            say('', *e.lines)
        code = e.code
    except KeyboardInterrupt:
        say('', 'Stopped.')
        code = EXIT_CANCELED
    except Exception as e:  # noqa: BLE001
        say('', f'Something unexpected went wrong: {e.__class__.__name__}: {e}')
        code = EXIT_ERROR
    finally:
        Adb.stop_started_server()
    if is_menu and interactive():
        try:
            INPUT('\nPress Enter to close this window.')
        except (EOFError, KeyboardInterrupt):
            pass
    return code


if __name__ == '__main__':
    sys.exit(main())
