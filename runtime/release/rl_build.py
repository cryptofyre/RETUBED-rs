"""RETUBED setup step for RecompLauncher: build the PC game from the player's own files, without a window.

RecompLauncher runs this as recomplauncher.json's `prepare` (through RETUBED.exe --prepare, which starts the
release's own Python with it); a person can run it by hand the same way:

  <app>\\python\\python.exe -E -s <app>\\converter\\recomp\\release\\rl_build.py
        --apk=<com.rustltd.h3vr2.apk> --data=<footlong.base.hdog> --install <app> --datadir <top>\\recompdata
  (<top> is the folder with RETUBED.exe, <app> = <top>\\app holds release.json and everything else; RETUBED.exe passes
  --install <top>\\app and --datadir RECOMPLAUNCHER_DATA, else <top>\\recompdata)
        [--fetch-haptics --accept-oculus-license]        Meta XR Haptics SDK from Meta's package server (optional)
        [--haptics=<com.meta.xr.sdk.haptics-83.0.4.tgz>]  the same from a local file
        [--fmod=<fmodstudio20312.unitypackage>] [--atmoky=<atmokyTrueSpatial_FMOD_v2.2.1.zip>]
                                                         only for a release built with --vendor supplied
        [--jobs N] [--verify-release] [--rebuild]

What it does: checks the two files (SHA-256 of the one supported build), the disk space, the path length and the
release's own files; puts the bundled tools in place for recomp/convert.py; runs convert.py (verify ... assemble) into
<datadir>\\game with its work folder in <datadir>\\cache\\work; keeps a copy of the APK in the game folder (the launcher
derives the FMOD bank key from it at every start: the key itself is never printed or written); checks that the key
can be derived; and writes a stamp. A second run with the same files, options and release prints
"progress 1 Already built" and exits at once.

RecompLauncher protocol (its docs/DEVELOPERS.md, "prepare"): progress lines `progress <0..1> <text>` (UTF-8), at least
one every HEARTBEAT seconds; `wrong-input <id> <reason>` before a non-zero exit when a picked file is wrong; exit 0 when
the game is built. Writes only under --install and --datadir (temp: the launcher's TEMP, else <datadir>\\cache\\tmp),
and only while it holds <datadir>\\setup.lock (one build at a time per data folder: SetupLock).
Never asks anything, never updates itself. Log: <datadir>\\logs\\build_<time>.log.

Exit codes (also in recomplauncher.json exit_codes):
  0  built, or already built             10 a picked file is wrong (wrong-input printed)
  11 not enough free disk space          12 the folder path is too long for the build
  13 the release folder is incomplete    14 the conversion failed (reason and log printed)
  15 stopped (Ctrl-C); run it again to continue where it stopped
  16 not enough free memory               17 an optional download failed (Meta haptics)
  18 another build (or an update) is running in this --datadir: nothing was touched, not even a log (see SetupLock)
  2  wrong command line
Standard library only.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
RECOMP = os.path.normpath(os.path.join(HERE, '..'))           # <converter>/recomp
CONVERTER = os.path.normpath(os.path.join(RECOMP, '..'))      # <converter> (the repository layout the tools expect)

HEARTBEAT = 25            # seconds: RecompLauncher stops a step that prints nothing for an hour; we never go near that
STAMP = 'rl_build_stamp.json'
BYPASS = 'unsupported_build.json'   # <datadir>: the files the player chose to build from although the check refused them
# the input ids of recomplauncher.json (wrong-input <id> reopens that row of Easy Setup)
INPUT_APK, INPUT_DATA = 'game', 'content'
EXIT = {'ok': 0, 'args': 2, 'wrong_input': 10, 'disk': 11, 'path': 12, 'release': 13, 'convert': 14, 'stopped': 15,
        'memory': 16, 'download': 17, 'busy': 18}

# convert.py's stages and their measured wall time on the development PC (16 processors, 96 GB; 2026-12-10, from
# scratch). Only the proportions matter. With 24 GB of memory or more the content conversion runs beside the code
# stages from the end of `recover` (convert.py --content-beside): its own share is then only the wait for it.
STAGE_SECONDS = [('verify', 0.2), ('unpack', 1.1), ('recover', 79.0), ('sanitize', 15.5), ('derive', 2.1),
                 ('patch', 289.3), ('compile', 13.6), ('ilpp', 10.9), ('stubs', 2.6), ('content', 3.2),
                 ('textures', 76.2), ('assemble', 20.1)]
# a PC with less memory: the content conversion in its own turn
STAGE_SECONDS_SERIAL = [('verify', 0.2), ('unpack', 1.1), ('recover', 79.0), ('sanitize', 14.7), ('derive', 1.4),
                        ('patch', 209.0), ('compile', 14.1), ('ilpp', 10.8), ('stubs', 2.6), ('content', 253.2),
                        ('textures', 76.2), ('assemble', 19.9)]
BESIDE_GB = 24            # convert.py CONTENT_BESIDE_GB
# A PC with less than 16 GB (recomplib/procmon.py low_memory): convert.py lets Windows use the page file there, so the
# build gets through but takes longer. Said once before the build (check_memory); the window shows the same sentence in
# red on its build page (launcher/Retubed.cs LauncherText.LowMemory, from gui.py status "low_memory").
LOW_MEMORY_LINE = 'Warning: system memory is less than 16 GB. Build times may be extended.'


def low_memory():
    """this PC has less than 16 GB of memory (procmon.low_memory); False where that cannot be found out"""
    try:
        if RECOMP not in sys.path:
            sys.path.insert(0, RECOMP)
        from recomplib import procmon
        return procmon.low_memory()
    except Exception:  # noqa: BLE001
        return False
# rl_build's own work around convert.py (hashing the inputs, the vendor folder, the APK copy and the key check)
PRE_SECONDS, POST_SECONDS = 12.0, 15.0
STAGE_TEXT = {
    'verify': 'Checking your APK', 'unpack': 'Unpacking the game code', 'recover': 'Recovering the game code',
    'sanitize': 'Cleaning up the recovered code', 'derive': 'Reading the game tables', 'patch': 'Repairing the code',
    'compile': 'Compiling the game', 'ilpp': 'Post-processing the game code', 'stubs': 'Finishing the game code',
    'content': "Converting the game's content", 'textures': 'Building the texture quality options',
    'assemble': 'Putting the game folder together',
}
REWIND_GROUPS = 1         # supported.json rewind.groups (read at run time when available)
CONTENT_ENTRIES = 2815    # bundles in footlong.base (convert_content.py prints "N/2815 entries")

# disk: what a build from nothing writes (measured, conv_decisive): content 8.19 GB, the rest of the work folder
# 0.38 GB, the game folder 0.25 GB without its content (the content is hard-linked from the work folder) + the APK copy
NEED_BYTES = int(9.0 * 2**30)
MARGIN_BYTES = int(1.0 * 2**30)
# and, while convert.py's texture stage rewrites a content file, room for the largest one beside it (3.75 GiB and a
# margin: recomp/player/mipgroups.py need_bytes, which says 0 once the content is tagged)
TEXTURE_ROOM_BYTES = int(4.0 * 2**30)
# the longest path the build writes, relative to the work folder (patch/tmp/port0NN_gate/generated/...: 180 characters)
WORK_PATH_TAIL = 185
MAX_PATH = 259


# ------------------------------------------------------------------------------------------------- protocol output
class Protocol:
    """RecompLauncher's step protocol on stdout, and a full log file. Progress never goes backwards; a heartbeat
    thread repeats the current line (with the elapsed time) so the step is never silent for long."""

    def __init__(self, out=None, log_path=None, heartbeat=HEARTBEAT, clock=time.time):
        self.out = out or sys.stdout
        self.log = open(log_path, 'a', encoding='utf-8') if log_path else None
        self.frac, self.text = 0.0, 'Starting'
        self.heartbeat = heartbeat
        self.clock = clock
        self.last_emit = clock()
        self.stage_t0 = clock()
        self.lock = threading.Lock()
        self.stop_event = threading.Event()
        self.thread = None

    def _write(self, line, to_stdout=True):
        with self.lock:
            if to_stdout:
                try:
                    self.out.write(line + '\n')
                    self.out.flush()
                except (OSError, ValueError):
                    pass
                self.last_emit = self.clock()
            if self.log:
                self.log.write(time.strftime('%H:%M:%S ') + line + '\n')
                self.log.flush()

    def progress(self, frac, text, new_stage=False):
        frac = min(1.0, max(self.frac, float(frac)))
        if new_stage:
            self.stage_t0 = self.clock()
        self.frac, self.text = frac, text
        self._write(f'progress {frac:.3f} {text}')

    def say(self, line):
        """a plain line for the player (shown in the last-10-lines box on failure)"""
        self._write(line)

    def note(self, line):
        """log only"""
        self._write(line, to_stdout=False)

    def wrong_input(self, input_id, reason):
        self._write(f'wrong-input {input_id} {reason}')

    def tick(self):
        """called by the heartbeat thread (and by tests): repeat the current line when nothing was printed lately"""
        if self.clock() - self.last_emit >= self.heartbeat:
            mins = int((self.clock() - self.stage_t0) // 60)
            # written as it is: self.text stays the stage's own line, or every repeat would add its note to the last
            more = f'(still working, {mins} min)' if mins else '(still working)'
            self._write(f'progress {self.frac:.3f} {self.text} {more}')

    def start(self):
        def loop():
            while not self.stop_event.wait(1.0):
                self.tick()
        self.thread = threading.Thread(target=loop, daemon=True)
        self.thread.start()

    def close(self):
        self.stop_event.set()
        if self.thread:
            self.thread.join(timeout=2)
        if self.log:
            self.log.close()
            self.log = None


# --------------------------------------------------------------------------------------- convert.py -> progress
class StageMap:
    """Maps convert.py's output (and the progress files it writes) to one fraction for the whole step. The fraction is
    the share of the measured build time done: rl_build's checks, then each convert.py stage by its measured seconds,
    then the finishing work."""

    def __init__(self, stage_seconds=STAGE_SECONDS, pre=PRE_SECONDS, post=POST_SECONDS, groups=REWIND_GROUPS,
                 patches=294, entries=CONTENT_ENTRIES, assemblies=24):
        total = pre + sum(s for _, s in stage_seconds) + post
        self.pre_end = pre / total
        self.start, self.span, t = {}, {}, pre
        for name, s in stage_seconds:
            self.start[name] = t / total
            self.span[name] = s / total
            t += s
        self.post_start = t / total
        self.groups, self.patches, self.entries, self.assemblies = groups, patches, entries, assemblies
        self.stage, self.sub, self.sub_text = None, 0.0, ''
        self.group_i, self.compiled = 0, 0

    def fraction(self):
        if self.stage is None:
            return self.pre_end
        return self.start[self.stage] + self.span[self.stage] * min(1.0, max(0.0, self.sub))

    def text(self):
        if self.stage is None:
            return 'Starting the conversion'
        t = STAGE_TEXT.get(self.stage, self.stage)
        return f'{t} ({self.sub_text})' if self.sub_text else t

    LINE = re.compile(r'^[0-9]{2}:[0-9]{2}:[0-9]{2} (\w+): (.*)$')   # convert.py's log(): 'HH:MM:SS stage: message'
    RUN_DONE = re.compile(r'^\s*[0-9.]+ s, peak ')   # 'recover:   35.6 s, peak 4.45 GB  [names]': a Rewind run finished

    def feed(self, line):
        """one line of convert.py's output; returns True when the shown progress changed"""
        m = self.LINE.match(line.strip())
        if not m:
            return False
        stage, msg = m.groups()
        if stage not in self.start:
            return False
        if msg == 'running' or msg.startswith('output changed on disk'):
            self.stage, self.sub, self.sub_text, self.group_i, self.compiled = stage, 0.0, '', 0, 0
            return True
        if msg == 'up to date' or msg.startswith('done in'):
            self.stage, self.sub, self.sub_text = stage, 1.0, 'done' if msg != 'up to date' else 'already done'
            return True
        if stage == 'recover' and msg.startswith('Rewind '):
            # several Rewind runs go at once (convert.py recover_jobs): the count shown is of the runs finished
            self.stage = 'recover'
            text = f'{self.group_i} of {self.groups} parts done' if self.groups > 1 else ''   # one run: nothing to count
            changed, self.sub_text = text != self.sub_text, text
            return changed
        if stage == 'recover' and self.RUN_DONE.match(msg):
            self.stage = 'recover'
            self.group_i = min(self.groups, self.group_i + 1)
            self.sub = self.group_i / max(1, self.groups)
            self.sub_text = f'{self.group_i} of {self.groups} parts done' if self.groups > 1 else ''
            return True
        if stage == 'textures' and re.match(r'^\d+ %$', msg):
            self.stage = 'textures'
            self.sub = min(0.999, int(msg.split()[0]) / 100)
            self.sub_text = msg
            return True
        if stage == 'compile' and re.search(r'\berrors\s+\d+', msg):
            self.stage = 'compile'
            self.compiled += 1
            self.sub = self.compiled / max(1, self.assemblies)
            self.sub_text = f'{self.compiled} of {self.assemblies} assemblies'
            return True
        return False

    def patch_progress(self, done):
        if self.stage == 'patch' and self.sub < 1.0:
            text = f'{done} of {self.patches}'
            if text == self.sub_text:
                return False
            self.sub = min(0.999, done / max(1, self.patches))
            self.sub_text = text
            return True
        return False

    def content_progress(self, done, total=None):
        if self.stage == 'content' and self.sub < 1.0:
            total = total or self.entries
            text = f'{done} of {total} bundles'
            if text == self.sub_text:
                return False
            # the bundles are about 87 % of the content stage (268.7 s of 308.6 s); resources, loading scene and the
            # key check follow
            self.sub = min(0.87, 0.87 * done / max(1, total))
            self.sub_text = text
            return True
        return False


def count_patch_lines(path):
    """patches started so far (convert.py writes '== NNN_name.py' per patch to <work>/patch/patch.log)"""
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            return sum(1 for ln in f if ln.startswith('== '))
    except OSError:
        return None


CONTENT_RE = re.compile(r'^\s*(\d+)/(\d+) entries')


def content_entries(path):
    """the last 'N/T entries' line of <work>/content.log"""
    try:
        with open(path, 'rb') as f:
            f.seek(0, 2)
            n = f.tell()
            f.seek(max(0, n - 65536))
            tail = f.read().decode('utf-8', 'replace').splitlines()
    except OSError:
        return None
    for ln in reversed(tail):
        m = CONTENT_RE.match(ln)
        if m:
            return int(m.group(1)), int(m.group(2))
    return None


# ------------------------------------------------------------------------------------------------- helpers
def sha256_file(path, bufsize=8 << 20):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for b in iter(lambda: f.read(bufsize), b''):
            h.update(b)
    return h.hexdigest()


def identity(path):
    st = os.stat(path)
    return {'path': os.path.abspath(path), 'size': st.st_size, 'mtime_ns': st.st_mtime_ns}


def known_hash(path, previous):
    """the file's SHA-256, reusing the stamp's value when path, size and time are unchanged"""
    ident = identity(path)
    if previous and all(previous.get(k) == v for k, v in ident.items()) and previous.get('sha256'):
        return previous['sha256'], ident
    return sha256_file(path), ident


def free_bytes(path):
    return shutil.disk_usage(path).free


def tree_size(path):
    n = 0
    for dp, _, fns in os.walk(path):
        for fn in fns:
            try:
                n += os.path.getsize(os.path.join(dp, fn))
            except OSError:
                pass
    return n


def apk_version(path):
    """(versionCode, versionName) of an APK (headset.apk_version), or (None, None)"""
    if RECOMP not in sys.path:
        sys.path.insert(0, RECOMP)
    import headset
    return headset.apk_version(path)


def addons_beside(data, kept=None):
    """the add-on content files a build takes along (headset.addons_beside: <datadir>/addons, then beside
    footlong.base.hdog), as the build stamp records them: [[name, size], ...]. convert_content.py converts them with
    the game (RECOMP_ADDONS_DIR names <datadir>/addons to it); the game loads the ones it finds."""
    if RECOMP not in sys.path:
        sys.path.insert(0, RECOMP)
    import headset
    if kept and os.path.exists(os.path.join(os.path.dirname(kept), 'addons_off')):
        os.environ['RECOMP_ADDONS_OFF'] = '1'          # the window's "Import pre-order DLC" box, unticked (gui.py)
    return [[name, os.path.getsize(path)] for name, path in headset.addons_beside(data, kept).items()]


def long_paths_enabled():
    if os.environ.get('RETUBED_LONG_PATHS') in ('0', '1'):       # tests: as if the Windows setting were off / on
        return os.environ['RETUBED_LONG_PATHS'] == '1'
    if sys.platform != 'win32':
        return True
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r'SYSTEM\CurrentControlSet\Control\FileSystem') as k:
            return winreg.QueryValueEx(k, 'LongPathsEnabled')[0] == 1
    except OSError:
        return False


def supported_container_sha256():
    """footlong.base.hdog of the supported build: the pin in recomp/player/convert_content.py (SUPPORTED)"""
    with open(os.path.join(RECOMP, 'player', 'convert_content.py'), encoding='utf-8') as f:
        m = re.search(r"'footlong\.base\.hdog':\s*'([0-9a-fA-F]{64})'", f.read())
    if not m:
        raise Stop(EXIT['release'], ['recomp/player/convert_content.py has no pinned content file hash.'])
    return m.group(1)


def kill_tree(proc):
    """end a child and everything it started (Rewind, csc, the content workers)"""
    if proc is None or proc.poll() is not None:
        return
    if sys.platform == 'win32':
        subprocess.run(['taskkill', '/T', '/F', '/PID', str(proc.pid)], capture_output=True, creationflags=NO_WINDOW)
    else:
        proc.kill()
    try:
        proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        proc.kill()


def load_json(path, default=None):
    try:
        with open(path, encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def write_json(path, obj):
    tmp = path + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(obj, f, indent=1)
    os.replace(tmp, path)


# ------------------------------------------------------------------------------------------------- one at a time
# One build at a time per data folder. Two builds in one folder clear each other's work files (cache\work\recover\runs:
# "Rewind wrote no source for Assembly-CSharp"), so a build, an update being staged or put in place, and the pre-order
# DLC being taken in all hold <datadir>\setup.lock: the file open, its first byte locked (LockFile on Windows, the same
# lock RETUBED.exe takes with FileStream.Lock; flock elsewhere). Windows lets go of the lock when the process ends,
# however it ends (a crash, Stop, Task Manager), so no lock outlives its owner and there is nothing stale to clean up.
# The file itself stays, empty. Whoever finds it locked changes nothing and says BUSY_LINE.
LOCK = 'setup.lock'
LOCK_WAIT = 3.0           # seconds a lock is waited for: Windows lets go of an ended process's lock a moment after it ends
BUSY_LINE = 'RETUBED is already setting up the game in another window.'


def _lock_fd(fd):
    """lock the first byte of an open file without waiting -> True, or False when another process holds it"""
    try:
        if sys.platform == 'win32':
            import msvcrt
            os.lseek(fd, 0, os.SEEK_SET)
            msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)      # a byte past the end of an empty file can be locked
        else:
            import fcntl
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except OSError:
        return False


def _unlock_fd(fd):
    try:
        if sys.platform == 'win32':
            import msvcrt
            os.lseek(fd, 0, os.SEEK_SET)
            msvcrt.locking(fd, msvcrt.LK_UNLCK, 1)
        else:
            import fcntl
            fcntl.flock(fd, fcntl.LOCK_UN)
    except OSError:
        pass


class SetupLock:
    """<datadir>\\setup.lock, held from acquire() to release() (or the end of the process).
    acquire() -> False when another process holds it; then nothing was created or changed. A lock file that cannot be
    opened at all (a read-only folder) does not stop the work: held is False and the work goes on unlocked, as before."""

    def __init__(self, data):
        self.data = os.path.abspath(data)
        self.path = os.path.join(self.data, LOCK)
        self.fd = None
        self.held = False

    def acquire(self, wait=None, create=True):
        wait = LOCK_WAIT if wait is None else wait
        end = time.time() + wait
        flags = os.O_RDWR | getattr(os, 'O_BINARY', 0) | getattr(os, 'O_NOINHERIT', 0)
        while True:
            try:
                fd = os.open(self.path, flags)                 # the file is there: opening it changes nothing
            except FileNotFoundError:
                if not create:
                    return True
                try:
                    os.makedirs(self.data, exist_ok=True)
                    fd = os.open(self.path, flags | os.O_CREAT)
                except OSError:
                    return True
            except OSError:
                return True
            if _lock_fd(fd):
                self.fd, self.held = fd, True
                return True
            os.close(fd)
            if time.time() >= end:
                return False
            time.sleep(0.1)

    def release(self):
        if self.fd is not None:
            _unlock_fd(self.fd)
            try:
                os.close(self.fd)
            except OSError:
                pass
        self.fd, self.held = None, False


def setup_busy(data, wait=None):
    """another process holds <data>\\setup.lock (a build, an update, the pre-order DLC). Looks only: never creates the
    file or the folder."""
    lock = SetupLock(data)
    if lock.acquire(wait, create=False):
        lock.release()
        return False
    return True


# ------------------------------------------------------------------------------------------------- the step
class Stop(Exception):
    def __init__(self, code, lines=()):
        super().__init__(code)
        self.code, self.lines = code, list(lines)


STAMPED = re.compile(r'^\d\d:\d\d:\d\d ')      # a line convert.py logged (HH:MM:SS first)


class Build:
    def __init__(self, a, proto):
        self.a, self.p = a, proto
        self.install = os.path.abspath(a.install)
        self.data = os.path.abspath(a.datadir)
        self.release = load_json(os.path.join(self.install, 'release.json'))
        self.game = os.path.join(self.data, 'game')
        self.build = os.path.join(self.data, 'build')
        self.work = os.path.join(self.data, 'cache', 'work')
        self.child = None
        self.convert_program = self._default_convert_program()   # tests put a fake here
        self.poll_seconds = 5.0

    def _default_convert_program(self):
        if os.environ.get('RECOMP_USE_PYTHON_CONVERT') != '1':
            for cand in (
                os.path.join(self.install, 'retubed-recomp.exe'),
                os.path.join(os.path.dirname(self.install), 'retubed-recomp.exe'),
            ):
                if os.path.isfile(cand):
                    return [cand, 'convert', '--patch-mode', 'native-only', '--port-root', CONVERTER, '--python', sys.executable]
        return [sys.executable, os.path.join(RECOMP, 'convert.py')]

    # -- the release's own files
    def rel(self, key):
        return os.path.join(self.install, *self.release['layout'][key].split('/'))

    def check_release(self):
        if not self.release:
            raise Stop(EXIT['release'], [f'This folder is not a complete RETUBED release: release.json is missing '
                                         f'in {self.install}. Install the game again.'])
        listing = os.path.join(self.install, self.release.get('files', 'RELEASE_FILES.tsv'))
        layout = self.release.get('layout') or {}
        if (self.release.get('standalone_overlay')
                or (self.release.get('native_rust') and not ('player' in layout and 'dotnet' in layout))
                or (not self.release.get('tools') and not os.path.isfile(listing))):
            raise Stop(EXIT['release'], [
                'This folder only contains the RETUBED native update/overlay — it does not include the Unity player, '
                '.NET runtime, tools, or audio libraries (app/player, app/tools, app/dotnet, app/vendor).',
                'Run RETUBED-Setup again and install it directly into your existing official RETUBED release folder '
                '(for example ' + ('C:' + '\\RETUBED') + '), or build an all-in-one setup from the release zip with '
                'build_setup.py --release-dir.',
            ])
        bad = []
        try:
            with open(listing, encoding='utf-8') as f:
                rows = [ln.rstrip('\n').split('\t') for ln in f if ln.strip() and not ln.startswith('path\t')]
        except OSError:
            rows, bad = [], ['RELEASE_FILES.tsv']
        for row in rows:
            rel, size, digest = row[0], int(row[1]), row[2]
            p = os.path.join(self.install, *rel.split('/'))
            try:
                if os.path.getsize(p) != size or (self.a.verify_release and sha256_file(p) != digest):
                    bad.append(rel)
            except OSError:
                bad.append(rel)
        if bad:
            raise Stop(EXIT['release'], [f'{len(bad)} files of the release are missing or changed, e.g. {bad[0]}.',
                                         'Install the game again (RecompLauncher: Manage > Verify / Reinstall).'])
        self.p.note(f'release {self.release.get("version")}: {len(rows)} files present')

    # -- inputs
    def check_inputs(self, stamp):
        sup = load_json(os.path.join(RECOMP, 'supported.json'))
        g = sup['game']
        build = f'{g["build"]}'
        apk, data = self.a.apk, self.a.data
        prev = (stamp or {}).get('inputs', {})
        self.built_from = prev
        if not apk or not os.path.isfile(apk):
            raise Stop(EXIT['wrong_input'], [(INPUT_APK, 'That file is not there any more. Pick the APK you copied off '
                                                     'your Quest (com.rustltd.h3vr2.apk).')])
        if not zipfile.is_zipfile(apk):
            raise Stop(EXIT['wrong_input'], [(INPUT_APK, 'That is not an Android APK. Pick com.rustltd.h3vr2.apk, the app '
                                                     'you copied off your Quest.')])
        self.p.progress(0.002, 'Checking your APK')
        h, ident_apk = known_hash(apk, prev.get('apk'))
        carry = None
        if h.upper() != g['apk_sha256'].upper():
            code, name = apk_version(apk)
            what = (f'version {name} (build v{code})' if name and code else f'build v{code}' if code else 'another build') \
                + f' of the game (SHA-256 {h[:12]}...)'
            ours = f'version {g.get("version_name")} (build {build})' if g.get('version_name') else f'build {build}'
            refuse_apk = Stop(EXIT['wrong_input'], [(INPUT_APK, f'This APK is {what}. This release of RETUBED converts only '
                                                                f'{ours}. Update the game where the file came from, or '
                                                                f'get the RETUBED release for your version.')])
            if getattr(self.a, 'any_build', False):
                self.p.note(f'UNSUPPORTED BUILD, checks bypassed by the player: this APK is {what}; this release converts {ours}')
            elif self.bypass_may_carry(h, code, name, g):
                carry = (code, name, what, ours, refuse_apk)      # decided once the content file's hash is known
            else:
                print(f'wrong-build {code or 0} {name or "?"}', flush=True)       # the window offers the bypass on this
                raise refuse_apk
        if not data or not os.path.isfile(data):
            raise Stop(EXIT['wrong_input'], [(INPUT_DATA, 'That file is not there any more. Pick footlong.base.hdog from '
                                                      'the com.rustltd.h3vr2 folder you copied off your Quest.')])
        with open(data, 'rb') as f:
            magic = f.read(5)
        if magic != b'HDOG\x00':
            raise Stop(EXIT['wrong_input'], [(INPUT_DATA, "That is not the game's content file. Pick footlong.base.hdog "
                                                      '(about 2.8 GB) from Android/obb/com.rustltd.h3vr2 on your '
                                                      'Quest.')])
        self.p.progress(0.004, 'Checking the content file (2.8 GB)')
        hd, ident_data = known_hash(data, prev.get('data'))
        want = supported_container_sha256()
        if not getattr(self.a, 'any_build', False) and (carry or hd.lower() != want.lower()):
            # an earlier bypass carries over to this build (an update's rebuild, say) when the files are the very ones
            # the player bypassed the check for and the APK is still the game version this release converts
            code, name = (carry[0], carry[1]) if carry else apk_version(apk)
            if self.bypass_carries(h, hd, code, name, g):
                self.a.any_build = True
                self.p.note('UNSUPPORTED BUILD, the player\'s earlier bypass carried over: the same files, and the APK is '
                            f'version {name} (build v{code}), the version this release converts'
                            + (f'; this APK is {carry[2]}; this release converts {carry[3]}' if carry else ''))
            elif carry:
                print(f'wrong-build {carry[0] or 0} {carry[1] or "?"}', flush=True)
                raise carry[4]
        if getattr(self.a, 'any_build', False) and (h.upper() != g['apk_sha256'].upper() or hd.lower() != want.lower()):
            self.remember_bypass(h, hd, apk)
        if hd.lower() != want.lower() and getattr(self.a, 'any_build', False):
            self.p.note(f'UNSUPPORTED BUILD, checks bypassed by the player: the content file is not the supported one (SHA-256 {hd[:12]}...)')
        elif hd.lower() != want.lower():
            print('wrong-build 0 ?', flush=True)
            raise Stop(EXIT['wrong_input'], [(INPUT_DATA, f'This content file is not the one build {build} downloads '
                                                      f'(SHA-256 {hd[:12]}...). Copy footlong.base.hdog again from '
                                                      f'a Quest with build {build} installed, after the game has '
                                                      f'finished its download.')])
        return {'apk': dict(ident_apk, sha256=h.upper()), 'data': dict(ident_data, sha256=hd.lower())}

    # -- the bypass of the build check, remembered for later builds of the same files
    @staticmethod
    def version_is_ours(code, name, g):
        """the APK says it is the game version this release converts (its file differs: repacked or re-signed)"""
        if not code or f'v{code}' != f'{g.get("build")}':
            return False
        return not g.get('version_name') or name == g.get('version_name')

    def bypassed_before(self):
        """the file pairs (APK hash, content hash) the player has bypassed the check for: the record of this folder,
        and the files the game here was last built from (a finished build from files the check refuses can only have
        been a bypassed one: games built by a release from before the record are covered that way)"""
        pairs = []
        rec = load_json(os.path.join(self.data, BYPASS))
        built = getattr(self, 'built_from', None) or {}
        for a, d in ((rec or {}).get('apk_sha256') if isinstance(rec, dict) else None,
                     (rec or {}).get('data_sha256') if isinstance(rec, dict) else None), \
                    ((built.get('apk') or {}).get('sha256'), (built.get('data') or {}).get('sha256')):
            if a and d:
                pairs.append((f'{a}'.upper(), f'{d}'.lower()))
        return pairs

    def bypass_may_carry(self, apk_hash, code, name, g):
        return self.version_is_ours(code, name, g) and any(a == apk_hash.upper() for a, _ in self.bypassed_before())

    def bypass_carries(self, apk_hash, data_hash, code, name, g):
        return self.version_is_ours(code, name, g) and (apk_hash.upper(), data_hash.lower()) in self.bypassed_before()

    def remember_bypass(self, apk_hash, data_hash, apk):
        code, name = apk_version(apk)
        try:
            os.makedirs(self.data, exist_ok=True)
            write_json(os.path.join(self.data, BYPASS), {
                'apk_sha256': apk_hash.upper(), 'data_sha256': data_hash.lower(), 'version_code': code,
                'version_name': name, 'release': self.release.get('version') if getattr(self, 'release', None) else None,
                'when': time.strftime('%Y-%m-%dT%H:%M:%S')})
        except OSError as e:
            self.p.note(f'the bypass could not be remembered for later builds: {e}')

    def texture_room(self):
        """convert.py's texture stage rewrites one content file at a time beside the old one: room for the largest
        (none once the content is tagged; recomp/player/mipgroups.py need_bytes)"""
        try:
            sys.path.insert(0, os.path.join(RECOMP, 'player'))
            import mipgroups as MG
            return MG.need_bytes(os.path.join(self.work, 'content'))
        except Exception:  # noqa: BLE001 - when in doubt, the most it can need
            return TEXTURE_ROOM_BYTES

    def check_space(self):
        os.makedirs(self.data, exist_ok=True)
        have_work = tree_size(self.work) if os.path.isdir(self.work) else 0
        textures = self.texture_room()
        need = max(0, NEED_BYTES - have_work) + MARGIN_BYTES + textures
        free = free_bytes(self.data)
        self.p.note(f'disk: free {free / 2**30:.1f} GB, work folder {have_work / 2**30:.2f} GB, need {need / 2**30:.1f} GB '
                    f'({textures / 2**30:.1f} GB of it for the texture stage)')
        if free < need:
            raise Stop(EXIT['disk'], [f'Not enough free space on the drive of {self.data}: '
                                      f'{free / 2**30:.1f} GB free, the build needs {need / 2**30:.1f} GB '
                                      f'(8.2 GB for the converted content, and up to 4 GB more while the build runs).',
                                      'Free some space, or move the game to another drive, then press Set Up again.'])

    def check_path(self):
        longest = len(self.work) + 1 + WORK_PATH_TAIL
        if longest > MAX_PATH and not long_paths_enabled():
            raise Stop(EXIT['path'], [f'The filename or extension is too long: the build writes paths of up to {longest} '
                                      f'characters under {self.work}, and Windows allows {MAX_PATH} unless its long '
                                      f'paths setting is on.',
                                      f'Move the RETUBED folder to a short place such as C:\\RETUBED (its path must be '
                                      f'under {MAX_PATH - WORK_PATH_TAIL - len(os.sep + "recompdata/cache/work") - 1} '
                                      'characters) and start it there, or turn on long paths in Windows.'])

    def check_memory(self):
        try:
            sys.path.insert(0, RECOMP)
            from recomplib import procmon
            total, free = procmon.machine_memory()
        except Exception:  # noqa: BLE001
            return
        low = low_memory()
        self.p.note(f'memory: {total / 2**30:.1f} GB, {free / 2**30:.1f} GB free'
                    + ('; under 16 GB fitted: the page file carries the build' if low else ''))
        if low:
            self.p.say(LOW_MEMORY_LINE)
        elif free and free < 6 * 2**30:
            self.p.say(f'Note: only {free / 2**30:.1f} GB of memory is free right now, so the build goes slower. '
                       'Closing other programs (browsers, games) speeds it up.')

    # -- tools and vendor files
    def tools_json(self):
        t = self.release['tools']
        res = {'rewind': os.path.join(self.install, *t['rewind'].split('/')),
               'roslyn': os.path.join(self.install, *t['roslyn'].split('/')),
               'netstandard': [os.path.join(self.install, *x.split('/')) for x in t['netstandard']]}
        if t.get('unity_packages'):
            res['unity_packages'] = os.path.join(self.install, *t['unity_packages'].split('/'))
        os.makedirs(self.build, exist_ok=True)
        path = os.path.join(self.build, 'tools.json')
        write_json(path, res)
        return path

    def vendor(self):
        """<datadir>/build/vendor: what assemble.py --vendor takes (FMOD for Unity, atmoky, optional Meta haptics)"""
        out = os.path.join(self.build, 'vendor')
        sys.path.insert(0, os.path.join(RECOMP, 'player'))
        import build_vendor as BV  # noqa: E402  (its pins: package and file hashes)
        variant = self.release.get('vendor', 'bundled')
        haptics = None
        if self.a.fetch_haptics or self.a.haptics:
            haptics = self.haptics_dll(BV)
        if variant == 'bundled':
            src = self.rel('vendor')
            want = sorted(f for f in os.listdir(src) if f.lower().endswith('.dll'))
            tmp = out + '.part'
            if os.path.isdir(tmp):
                shutil.rmtree(tmp)
            os.makedirs(tmp)
            for f in want:
                shutil.copy2(os.path.join(src, f), tmp)
            if haptics:
                with open(os.path.join(tmp, 'haptics_sdk.dll'), 'wb') as fh:
                    fh.write(haptics)
            if os.path.isdir(out):
                shutil.rmtree(out)
            os.replace(tmp, out)
        else:
            if not self.a.fmod:
                raise Stop(EXIT['wrong_input'], [('fmod', 'FMOD for Unity 2.03.12 is needed: pick '
                                                          'fmodstudio20312.unitypackage (fmod.com/download, free account).')])
            if sha256_file(self.a.fmod) != BV.FMOD_PACKAGE:
                raise Stop(EXIT['wrong_input'], [('fmod', 'This is not FMOD for Unity 2.03.12. Pick '
                                                          'fmodstudio20312.unitypackage from fmod.com/download (Unity '
                                                          'integration, version 2.03.12).')])
            cmd = [sys.executable, os.path.join(RECOMP, 'player', 'build_vendor.py'), '--out', out,
                   '--player', self.player_managed(), '--roslyn', json.load(open(self.tools_path))['roslyn'],
                   '--fmod', self.a.fmod]
            if self.a.atmoky:
                cmd += ['--atmoky', self.a.atmoky]
            r = subprocess.run(cmd, capture_output=True, encoding='utf-8', errors='replace', env=self.env,
                               creationflags=NO_WINDOW)
            self.p.note(r.stdout + r.stderr)
            if r.returncode:
                last = (r.stdout + r.stderr).strip().splitlines()[-1:] or ['build_vendor.py failed']
                if self.a.atmoky and 'atmoky' in last[0].lower():
                    raise Stop(EXIT['wrong_input'], [('atmoky', 'This is not atmoky trueSpatial for FMOD 2.2.1 '
                                                                '(atmokyTrueSpatial_FMOD_v2.2.1.zip).')])
                raise Stop(EXIT['convert'], ['Building the FMOD files failed: ' + last[0]])
            if haptics:
                with open(os.path.join(out, 'haptics_sdk.dll'), 'wb') as fh:
                    fh.write(haptics)
        return out

    def haptics_dll(self, BV):
        import io
        import tarfile
        if self.a.haptics:
            tgz = open(self.a.haptics, 'rb').read()
        else:
            if not self.a.accept_oculus_license:
                raise Stop(EXIT['args'], ['--fetch-haptics needs --accept-oculus-license (the player accepts the '
                                          'Oculus SDK License Agreement by selecting the option).'])
            cache = os.path.join(self.data, 'cache', 'downloads')
            os.makedirs(cache, exist_ok=True)
            f = os.path.join(cache, os.path.basename(BV.HAPTICS_URL))
            if not (os.path.isfile(f) and sha256_file(f) == BV.HAPTICS_PACKAGE):
                self.p.progress(self.p.frac, "Downloading Meta's haptics library (1 MB)")
                try:
                    import urllib.request
                    req = urllib.request.Request(BV.HAPTICS_URL, headers={'User-Agent': 'RETUBED-setup'})
                    with urllib.request.urlopen(req, timeout=120) as r, open(f + '.part', 'wb') as out:
                        shutil.copyfileobj(r, out, 1 << 20)
                    os.replace(f + '.part', f)
                except OSError as e:
                    raise Stop(EXIT['download'], [f"Downloading Meta's haptics package failed ({e.__class__.__name__}). "
                                                  'Check the internet connection and press Set Up again, or uncheck '
                                                  'the haptics option.'])
            tgz = open(f, 'rb').read()
        if hashlib.sha256(tgz).hexdigest() != BV.HAPTICS_PACKAGE:
            raise Stop(EXIT['download'], ["Meta's haptics package is not version 83.0.4 (hash differs)."])
        with tarfile.open(fileobj=io.BytesIO(tgz), mode='r:gz') as t:
            dll = t.extractfile('package/Plugins/libs/Windows/x86-64/haptics_sdk.dll').read()
        if hashlib.sha256(dll).hexdigest() != BV.NATIVE['haptics_sdk.dll']:
            raise Stop(EXIT['download'], ['haptics_sdk.dll in the package is not the tested version.'])
        return dll

    def player_managed(self):
        p = self.rel('player')
        datas = [d for d in os.listdir(p) if d.endswith('_Data')]
        return os.path.join(p, datas[0], 'Managed')

    # -- environment for every program the build runs
    def make_env(self):
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith(('PYTHONPATH', 'PYTHONHOME',
                                                                                 'PYTHONSTARTUP', 'PYTHONUSERBASE'))}
        py = os.path.dirname(os.path.abspath(sys.executable))
        dn = self.rel('dotnet')
        env['PATH'] = os.pathsep.join([dn, py, env.get('PATH', '')])
        env.update({'DOTNET_ROOT': dn, 'DOTNET_ROOT_X64': dn, 'DOTNET_MULTILEVEL_LOOKUP': '0', 'DOTNET_NOLOGO': '1',
                    'DOTNET_CLI_TELEMETRY_OPTOUT': '1', 'DOTNET_ROLL_FORWARD': 'Major',
                    'PYTHONNOUSERSITE': '1', 'PYTHONUTF8': '1', 'PYTHONIOENCODING': 'utf-8',
                    'PYTHONPYCACHEPREFIX': os.path.join(self.data, 'cache', 'pycache')})
        tmp = env.get('TEMP') or ''
        roots = [self.install.lower(), self.data.lower()]
        up = os.path.dirname(self.install)
        if os.path.basename(self.install).lower() == 'app' and os.path.isfile(os.path.join(up, 'RETUBED.exe')):
            roots.append(up.lower())    # RecompLauncher's TEMP is {install}\.recomplauncher-tmp, next to app\
        if not tmp or not os.path.abspath(tmp).lower().startswith(tuple(roots)):
            tmp = os.path.join(self.data, 'cache', 'tmp')   # never the user's own temp folder
        os.makedirs(tmp, exist_ok=True)
        env['TEMP'] = env['TMP'] = env['TMPDIR'] = tmp
        env['RECOMP_ADDONS_DIR'] = os.path.join(self.data, 'addons')      # add-ons kept here (convert_content.py)
        if os.path.exists(os.path.join(self.data, 'addons_off')):
            env['RECOMP_ADDONS_OFF'] = '1'             # the player chose not to import add-ons
        if getattr(self.a, 'any_build', False):
            env['RECOMP_ALLOW_UNKNOWN_BUILD'] = '1'    # convert.py and convert_content.py do not refuse another build
        return env

    # -- the conversion
    def convert(self, tools, vendor):
        cmd = self.convert_program + [os.path.abspath(self.a.apk),
               '--data', os.path.abspath(self.a.data), '--work', self.work, '--out', self.game, '--tools', tools,
               '--empty-player', self.rel('player'), '--vendor', vendor,
               '--no-xr-layer']    # the OpenXR layer comes from the release (place_xr_layer), never built here
        if self.a.jobs:
            cmd += ['--content-jobs', str(self.a.jobs)]
        if self.a.rebuild:
            cmd += ['--force', 'verify']
        try:
            from recomplib import procmon
            beside = procmon.machine_memory()[0] >= BESIDE_GB * 2**30 and not procmon.low_memory()
        except Exception:  # noqa: BLE001
            beside = True
        sm = StageMap(stage_seconds=STAGE_SECONDS if beside else STAGE_SECONDS_SERIAL, groups=self.rewind_groups(),
                      patches=self.patch_count())
        self.p.note('convert: ' + ' '.join(f'"{c}"' if ' ' in c else c for c in cmd))
        self.child = subprocess.Popen(cmd, cwd=CONVERTER, env=self.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                      encoding='utf-8', errors='replace', creationflags=NO_WINDOW | NEW_GROUP)
        tail = []
        done = threading.Event()

        def poll_files():
            while not done.wait(self.poll_seconds):
                changed = False
                if sm.stage == 'patch':
                    n = count_patch_lines(os.path.join(self.work, 'patch', 'patch.log'))
                    if n is not None:
                        changed = sm.patch_progress(n)
                elif sm.stage == 'content':
                    e = content_entries(os.path.join(self.work, 'content.log'))
                    if e:
                        changed = sm.content_progress(*e)
                if changed:
                    self.p.progress(sm.fraction(), sm.text())
        poller = threading.Thread(target=poll_files, daemon=True)
        poller.start()
        try:
            for line in self.child.stdout:
                line = line.rstrip('\n')
                self.p.note('| ' + line)
                tail = (tail + [line])[-40:]
                before = sm.stage
                if sm.feed(line):
                    self.p.progress(sm.fraction(), sm.text(), new_stage=sm.stage != before)
            rc = self.child.wait()
        finally:
            done.set()
            poller.join(timeout=6)
        self.child = None
        if rc:
            raise Stop(*self.convert_failure(rc, tail))

    def convert_failure(self, rc, tail):
        text = '\n'.join(tail)
        meaningful = [ln for ln in tail if ln.strip() and not ln.startswith('Traceback') and not ln.startswith('  ')]
        # convert.py's own lines start with the time, what stopped it (its exit message, an exception's last line) does
        # not: that line is the reason, even when a line with a time follows it (issue 8: the content side's 'least
        # free memory' line came after the failed patch and was shown as the reason)
        said = [ln for ln in meaningful if not STAMPED.match(ln)]
        last = said[-1] if said else meaningful[-1] if meaningful else f'convert.py exit code {rc}'
        if 'free memory fell below' in text or 'low memory' in text:
            return EXIT['memory'], ['The build ran out of memory: close other programs (browsers, games) and press '
                                    'Set Up again. It continues where it stopped.', last]
        if 'is not the supported build' in text:
            return EXIT['wrong_input'], [(INPUT_APK, 'This APK is not build v200609 (20261221A), the one this release '
                                                 'converts.')]
        if 'filename or extension is too long' in text.lower() or 'PathTooLongException' in text:
            return EXIT['path'], ['The filename or extension is too long. Use a library folder with a shorter path, '
                                  'or turn on long paths in Windows.']
        return EXIT['convert'], [f'The conversion stopped: {last}',
                                 f'Full log: {self.log_path}. Press Set Up again to retry from where it stopped; if it '
                                 'stops at the same place, report it with the log.']

    def rewind_groups(self):
        s = load_json(os.path.join(RECOMP, 'supported.json'), {})
        return len(s.get('rewind', {}).get('groups', [])) or REWIND_GROUPS

    def patch_count(self):
        import glob
        return len(glob.glob(os.path.join(CONVERTER, 'port', 'patches', '[0-9][0-9][0-9]_*.py'))) or 318

    # -- after the conversion
    def finish(self, inputs):
        """the APK copy the launcher reads the FMOD key from, recomp_player.json with this folder's paths, the key check"""
        src = os.path.join(self.game, 'source')
        os.makedirs(src, exist_ok=True)
        dst = os.path.join(src, 'com.rustltd.h3vr2.apk')
        if not (os.path.isfile(dst) and os.path.getsize(dst) == inputs['apk']['size']
                and sha256_file(dst).upper() == inputs['apk']['sha256']):
            if os.path.exists(dst):
                os.remove(dst)
            try:
                os.link(self.a.apk, dst)
            except OSError:
                shutil.copy2(self.a.apk, dst)
        self.place_xr_layer()
        sys.path.insert(0, HERE)
        import rl_play
        rl_play.fix_player_json(self.game, CONVERTER)
        self.p.progress(self.p.frac, 'Checking that the sound key can be read (it is never shown)')
        r = subprocess.run([sys.executable, os.path.join(HERE, 'rl_play.py'), '--game', self.game, '--key-check'],
                           capture_output=True, encoding='utf-8', errors='replace', env=self.env, creationflags=NO_WINDOW)
        self.p.note('key check: ' + (r.stdout + r.stderr).strip())
        if r.returncode:
            raise Stop(EXIT['convert'], ['The game was built, but the FMOD sound key cannot be read from your files '
                                         '(the game would be silent). Pick your APK and content file again.'])

    def place_xr_layer(self):
        """RETUBED's OpenXR layer for the Vulkan start, from the release (release.json layout "xr_layer", built by
        build_release.py) into <game>\\xr_layer (assemble.place_xr_layer). A release without it, or a failure here,
        leaves the game without it: it then starts as before."""
        rel = (self.release.get('layout') or {}).get('xr_layer')
        src = os.path.join(self.install, *rel.split('/')) if rel else None
        try:
            sys.path.insert(0, os.path.join(RECOMP, 'player'))
            import assemble
            placed = assemble.place_xr_layer(src, self.game)
            self.p.note('OpenXR layer: ' + (f'{", ".join(placed)} in {assemble.XR_LAYER_DIR}' if placed
                                            else 'not in this release, the game starts without it'))
        except Exception as e:  # noqa: BLE001  (never the reason the build fails)
            self.p.note(f'OpenXR layer: not placed ({e.__class__.__name__}: {e}), the game starts without it')

    # -- the stamp: what was built, from what
    def stamp_record(self, inputs):
        return {'release': self.release.get('version'), 'release_id': self.release.get('build_id'),
                'inputs': inputs, 'addons': addons_beside(self.a.data, os.path.join(self.data, 'addons')), 'options': {'haptics': bool(self.a.fetch_haptics or self.a.haptics),
                                              'fmod': bool(self.a.fmod), 'atmoky': bool(self.a.atmoky)},
                'finished': time.strftime('%Y-%m-%dT%H:%M:%S')}

    def done_files(self):
        return [os.path.join(self.game, 'RETUBED.exe'), os.path.join(self.game, 'recomp_assembly.json'),
                os.path.join(self.game, 'source', 'com.rustltd.h3vr2.apk'), os.path.join(self.game, STAMP)]

    def already_built(self, stamp):
        if not stamp or self.a.rebuild:
            return False
        if stamp.get('release_id') != self.release.get('build_id'):
            return False
        want = {'haptics': bool(self.a.fetch_haptics or self.a.haptics), 'fmod': bool(self.a.fmod),
                'atmoky': bool(self.a.atmoky)}
        if stamp.get('options') != want:
            return False
        if not all(os.path.isfile(f) for f in self.done_files()):
            return False
        if stamp.get('addons', []) != addons_beside(self.a.data, os.path.join(self.data, 'addons')):   # the pre-order pack came, or went
            return False
        for key, path in (('apk', self.a.apk), ('data', self.a.data)):
            prev = stamp.get('inputs', {}).get(key)
            if not prev or not path or not os.path.isfile(path):
                return False
            h, _ = known_hash(path, prev)
            if h.lower() != prev['sha256'].lower():
                return False
        return True

    def cleanup_leftovers(self):
        """RecompLauncher ends a canceled step's whole process tree, so no `finally` of ours runs then: tidy up what
        such a run leaves (convert.py's own manifest makes every stage resumable; only our scratch needs removing).
        build\\rl_build.lock only says whether the last run finished (a note in the log); the lock that keeps a second
        build out is <datadir>\\setup.lock (SetupLock, taken in main)."""
        lock = os.path.join(self.build, 'rl_build.lock')
        if os.path.exists(lock):
            self.p.note('an earlier run did not finish (lock left behind): continuing where it stopped')
        for d in (os.path.join(self.build, 'vendor.part'),):
            if os.path.isdir(d):
                shutil.rmtree(d, ignore_errors=True)
        os.makedirs(self.build, exist_ok=True)
        with open(lock, 'w', encoding='utf-8') as f:
            f.write(str(os.getpid()))
        return lock

    def run(self):
        os.makedirs(self.data, exist_ok=True)
        stamp_path = os.path.join(self.game, STAMP)
        stamp = load_json(stamp_path)
        self.check_release()
        lock = self.cleanup_leftovers()
        try:
            self._run(stamp, stamp_path)
        finally:
            try:
                os.remove(lock)
            except OSError:
                pass

    def _run(self, stamp, stamp_path):
        if self.already_built(stamp):
            self.p.progress(1.0, 'Already built')
            return
        self.check_path()
        inputs = self.check_inputs(stamp)
        self.check_space()
        self.check_memory()
        # a build that is cut short must never look finished: the stamp goes first, and comes back last
        if os.path.exists(stamp_path):
            os.remove(stamp_path)
        self.env = self.make_env()
        self.tools_path = self.tools_json()
        self.p.progress(0.006, 'Preparing the sound libraries')
        vendor = self.vendor()
        self.p.progress(StageMap().pre_end, 'Starting the conversion')
        self.convert(self.tools_path, vendor)
        self.p.progress(StageMap().post_start, 'Finishing the game folder')
        self.finish(inputs)
        write_json(stamp_path, self.stamp_record(inputs))
        self.p.progress(1.0, 'Ready to play')


NO_WINDOW = 0x08000000 if sys.platform == 'win32' else 0       # CREATE_NO_WINDOW
NEW_GROUP = 0x00000200 if sys.platform == 'win32' else 0       # CREATE_NEW_PROCESS_GROUP (Ctrl-C stays with us)


def parse(argv):
    ap = argparse.ArgumentParser(prog='rl_build.py', description=__doc__.split('\n')[0])
    ap.add_argument('--apk', required=True, help='com.rustltd.h3vr2.apk (the player\'s own)')
    ap.add_argument('--data', required=True, help='footlong.base.hdog (the player\'s own)')
    ap.add_argument('--install', required=True, help='the release folder ({install})')
    ap.add_argument('--datadir', required=True, help='where everything is built ({data})')
    ap.add_argument('--fmod', help='fmodstudio20312.unitypackage (release built with --vendor supplied)')
    ap.add_argument('--atmoky', help='atmokyTrueSpatial_FMOD_v2.2.1.zip (release built with --vendor supplied)')
    ap.add_argument('--fetch-haptics', action='store_true', help="download Meta's haptics package (needs the next flag)")
    ap.add_argument('--accept-oculus-license', action='store_true', help='the player accepted the Oculus SDK License')
    ap.add_argument('--haptics', help='a local com.meta.xr.sdk.haptics-83.0.4.tgz')
    ap.add_argument('--jobs', type=int, help='content conversion workers (default: convert_content.py\'s)')
    ap.add_argument('--verify-release', action='store_true', help='hash every file of the release first')
    ap.add_argument('--rebuild', action='store_true', help='build again even when the stamp says it is current')
    ap.add_argument('--any-build', action='store_true',
                    help='do not refuse game files of another build than the supported one (unsupported: the repairs '
                         'are made for that build\'s code, so the build may stop or the game may misbehave)')
    return ap.parse_args(argv)


def main(argv=None, out=None):
    try:
        a = parse(argv if argv is not None else sys.argv[1:])
    except SystemExit as e:
        return EXIT['args'] if e.code else 0
    data = os.path.abspath(a.datadir)
    # before anything is written here, a log included: another build (or an update) in this data folder means no
    lock = SetupLock(data)
    if not lock.acquire():
        try:
            stream = out or sys.stdout
            stream.write(BUSY_LINE + '\n')
            stream.flush()
        except (OSError, ValueError, AttributeError):
            pass
        return EXIT['busy']
    try:
        return run_locked(a, data, out, lock.held)
    finally:
        lock.release()


def run_locked(a, data, out, held=True):
    logs = os.path.join(data, 'logs')
    os.makedirs(logs, exist_ok=True)
    log_path = os.path.join(logs, 'build_' + time.strftime('%Y%m%d_%H%M%S') + '.log')
    p = Protocol(out=out, log_path=log_path)
    b = Build(a, p)
    b.log_path = log_path
    p.note(f'RETUBED setup step; RECOMPLAUNCHER={os.environ.get("RECOMPLAUNCHER", "")} '
           f'version={os.environ.get("RECOMPLAUNCHER_VERSION", "")}; python {sys.version.split()[0]}; '
           + (f'holding {os.path.join(data, LOCK)}' if held else f'{LOCK} could not be opened: going on without it'))
    p.start()

    def on_break(signum, frame):  # noqa: ARG001
        raise KeyboardInterrupt
    try:
        signal.signal(signal.SIGBREAK if hasattr(signal, 'SIGBREAK') else signal.SIGTERM, on_break)
    except (ValueError, OSError):
        pass
    try:
        b.run()
        return EXIT['ok']
    except Stop as s:
        for x in s.lines:
            if isinstance(x, tuple):
                p.wrong_input(*x)
            else:
                p.say(x)
        return s.code
    except KeyboardInterrupt:
        kill_tree(b.child)
        p.say('Stopped. Press Set Up again to continue where it stopped.')
        return EXIT['stopped']
    except Exception as e:  # noqa: BLE001
        import traceback
        p.note(traceback.format_exc())
        p.say(f'The setup step failed: {e.__class__.__name__}: {e}')
        p.say(f'Full log: {log_path}')
        return EXIT['convert']
    finally:
        p.close()


if __name__ == '__main__':
    try:
        sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
    except (AttributeError, ValueError):
        pass
    sys.exit(main())
