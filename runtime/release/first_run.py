"""RETUBED setup as questions in a console window: `RETUBED.exe --console`. (RETUBED.exe's own window, with gui.py
behind it, is what a person normally sees; this is the same setup for a console, and the headset tool's host.)

RETUBED.exe (recomp/release/launcher/Retubed.cs) runs it with the release's own Python, in a console window:

  <app>\\python\\python.exe -E -s <app>\\converter\\recomp\\release\\first_run.py --data <data> [--again]
  <app>\\python\\python.exe -E -s <app>\\converter\\recomp\\release\\first_run.py --data <data> --headset [ARGS...]

  (no option)  RETUBED.exe started by a person, game not built: the guided setup below
  --again      RETUBED.exe --console with the game built: the same, also when the game is built (copy the files again, bring saves over)
  --updated    RETUBED.exe found a game built by another RETUBED release than the one in <app> (after an update):
               build it again with this one - from the game files already here when they are for the game build
               this release supports, else after copying the new ones from the Quest. "Later" ends with exit code
               31 and RETUBED.exe plays the game as it is.
  --headset    RETUBED.exe --headset [ARGS]: recomp/headset.py with ARGS (no ARGS: its menu); the window stays open
               until Enter is pressed

The guided setup, in plain words, with Enter-to-accept defaults:
  1. the game files: copied from the Quest with the headset tool (recomp/headset.py extract), or two files the person
     already has (a folder or the two paths; drag-and-drop paths with quotes work); skipped when both files are in
     <data>\\game_files and checked already
  2. the saves from the headset (headset.py import-saves), when a headset with saves is connected
     and, once (until it is answered): whether RETUBED may look for a new version of itself when it is started
     (update.py: "check" in <data>\\update\\settings.json; nothing is looked up before the answer is yes)
  3. the build: rl_build.py, its progress shown as lines with a percentage and the time so far; a picked file that is
     wrong (`wrong-input`) goes back to step 1; any other stop names the log. Starting again continues where it stopped
     (rl_build.py resumes by itself).
  4. "RETUBED is ready." and, when an OpenXR runtime is registered, the offer to start the game.
The window stays open until Enter is pressed; Ctrl+C stops cleanly (the build is stopped with everything it started).
What it remembers between runs: <data>\\setup.json (the two files picked last time, whether the saves were brought over
or declined). It never prints or writes the FMOD bank key (it never reads it). Exit codes: 0 ready, 10 stopped by the
person before the build, 15 stopped during the build, 18 another RETUBED builds or updates in this data folder (said
at once, nothing done: rl_build.py's setup.lock), else rl_build.py's code.
"""
import argparse
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))                 # <app>\converter\recomp\release
RECOMP = os.path.normpath(os.path.join(HERE, '..'))
APP = os.path.normpath(os.path.join(RECOMP, '..', '..'))          # <app>: the release's own files (release.json)
sys.path.insert(0, HERE)
sys.path.insert(0, RECOMP)
import headset as H  # noqa: E402
import rl_build as RB  # noqa: E402
import rl_play as RP  # noqa: E402
import update as U  # noqa: E402

TOP = RP.top_folder()           # the folder with RETUBED.exe (and recompdata) in it
RL_BUILD = os.path.join(HERE, 'rl_build.py')     # tests put a fake here
STATE = 'setup.json'
BUILD_MINUTES = '10 to 30'   # 8 on the development PC (16 processors, 96 GB); more on a smaller one
BUILD_GB = 14              # rl_build.py check_space: 9 GB written, a 1 GB margin, 4 GB for the texture stage
FILES_GB = 3
EXIT_QUIT = 10
EXIT_LATER = 31     # --updated: not now; RETUBED.exe plays the game that is built
INPUT_LABEL = {RB.INPUT_APK: 'The game (APK)', RB.INPUT_DATA: 'The content file'}


def say(*lines):
    H.say(*lines)


def ask(prompt, default=''):
    return H.ask(prompt, default)


def ask_yes(prompt, default=True):
    return H.ask_yes(prompt, default)


def pause():
    try:
        H.INPUT('\nPress Enter to close this window.')
    except (EOFError, KeyboardInterrupt):
        pass


def clean_path(s):
    """a path as typed or dragged into a console: "<folder>\\a b" or '<folder>\\a b' (PowerShell: & '<folder>\\a b')"""
    s = s.strip()
    if s.startswith('& '):
        s = s[2:].strip()
    if len(s) >= 2 and s[0] == s[-1] and s[0] in '"\'':
        s = s[1:-1]
    return os.path.abspath(os.path.expanduser(os.path.expandvars(s.strip())))


def kind_of(path):
    """'apk', 'content' or None, from the file's first bytes"""
    try:
        with open(path, 'rb') as f:
            head = f.read(5)
    except OSError:
        return None
    if head == b'HDOG\x00':
        return 'content'
    if head[:4] == b'PK\x03\x04' and zipfile.is_zipfile(path):
        return 'apk'
    return None


def find_in(folder, depth=3):
    """(apk, content) found in a folder and its subfolders (a few levels), either may be None"""
    apks, contents = [], []
    base = folder.rstrip('\\/').count(os.sep)
    for dp, dns, fns in os.walk(folder):
        if dp.count(os.sep) - base >= depth:
            dns[:] = []
        for fn in fns:
            low = fn.lower()
            if low == H.CONTENT_NAME:
                contents.append(os.path.join(dp, fn))
            elif low.endswith('.apk'):
                apks.append(os.path.join(dp, fn))
    apks.sort(key=lambda p: (os.path.basename(p).lower() != H.APK_NAME, os.path.basename(p).lower() != 'base.apk', p))
    return (apks[0] if apks else None), (contents[0] if contents else None)


def headset_args(**kw):
    """the argparse namespace headset.py's commands expect, with its defaults"""
    d = dict(adb=None, serial=None, connect=None, yes=False, out=None, dest=None, game_folder=None, vault=None,
             glob=None, all=False, from_slot=None, to_slot=None, dry_run=False, restore=None, list_backups=False)
    d.update(kw)
    return argparse.Namespace(**d)


def newest_log(data):
    logs = os.path.join(data, 'logs')
    try:
        names = sorted(n for n in os.listdir(logs) if n.startswith('build_') and n.endswith('.log'))
    except OSError:
        return logs
    return os.path.join(logs, names[-1]) if names else logs


PLAIN = [(re.compile(r'\s*\(RecompLauncher:[^)]*\)'), ''),
         (re.compile(r'\bpress Set Up again\b'), 'start RETUBED.exe again'),
         (re.compile(r'\bPress Set Up again\b'), 'Start RETUBED.exe again'),
         (re.compile(r'\bpress Set Up\b'), 'start RETUBED.exe'),
         (re.compile(r'\bInstall the game again\b'), 'Unpack the RETUBED zip again')]


def plain(line):
    """rl_build.py's messages are written for RecompLauncher's window; say the same for this one"""
    for rx, to in PLAIN:
        line = rx.sub(to, line)
    return line


class Setup:
    def __init__(self, data, again=False, adb=None, build_cmd=None, updated=False):
        self.data = os.path.abspath(data)
        self.again = again
        self.updated = updated
        self.adb = adb                       # an explicit adb (tests); else headset.py finds the bundled one
        self.files_dir = os.path.join(self.data, 'game_files')
        self.build_cmd = build_cmd or [sys.executable, '-E', '-s', RL_BUILD]
        self.state = self.load_state()
        self.saves_done = False

    # -- what is remembered between runs
    def load_state(self):
        try:
            with open(os.path.join(self.data, STATE), encoding='utf-8') as f:
                s = json.load(f)
            return s if isinstance(s, dict) else {}
        except (OSError, ValueError):
            return {}

    def save_state(self, **kw):
        self.state.update(kw)
        os.makedirs(self.data, exist_ok=True)
        p = os.path.join(self.data, STATE)
        with open(p + '.tmp', 'w', encoding='utf-8') as f:
            json.dump(self.state, f, indent=1)
        os.replace(p + '.tmp', p)

    def default_files(self):
        return (os.path.join(self.files_dir, H.APK_NAME),
                os.path.join(self.files_dir, H.PACKAGE, H.CONTENT_NAME))

    def built_from(self):
        """The two game files the game here was last built from (the build's stamp), when they are still where they
        were and unchanged (size and time) and are this release's game build (the SHA-256 the build recorded):
        (apk, content), else None. A game set up from files on the PC, not copied by this setup, has only these."""
        ins = (RB.load_json(os.path.join(self.data, 'game', RB.STAMP), {}) or {}).get('inputs') or {}
        out = []
        for key, want in (('apk', H.SUPPORTED.get('apk_sha256')), ('data', H.SUPPORTED.get('content_sha256'))):
            e = ins.get(key) or {}
            try:
                same = e.get('path') and all(e.get(k) == v for k, v in RB.identity(e['path']).items())
            except OSError:
                same = False
            if not same or not want or str(e.get('sha256') or '').lower() != want:
                return None
            out.append(e['path'])
        return tuple(out)

    # -- the whole setup
    def run(self):
        if RB.setup_busy(self.data):
            # another RETUBED builds or updates in this data folder: nothing is copied, asked, or built here
            say(RB.BUSY_LINE)
            return RB.EXIT['busy']
        say('RETUBED setup', '=============',
            'This window builds RETUBED, the PC VR version of Hot Dogs, Horseshoes & Hand Grenades 2, from your own',
            'copy of the game on your Quest. When a question shows an answer in [brackets], just press Enter to take',
            'it. To stop at any time, press Ctrl+C or close this window; starting RETUBED.exe again continues.')
        if self.again:
            say('', 'Here you can copy the game files again, bring your saves over from the headset, or build again.')
        if self.updated and not self.ask_update():
            return EXIT_LATER
        self.space_note()
        files, force_ask = None, False
        while True:
            if files is None:
                files = self.step_files(force_ask)
                if files is None:
                    say('', 'Nothing more to do now. Start RETUBED.exe again when you are ready.')
                    return EXIT_QUIT
                if not self.updated:      # the saves on this PC are the player's own by now
                    self.step_saves()
                self.ask_updates()
            rc = self.step_build(*files)
            if rc == RB.EXIT['ok']:
                return self.step_play()
            if rc == RB.EXIT['wrong_input']:
                files, force_ask = None, True       # back to step 1, and ask (the files there were not right)
                continue
            if rc in (RB.EXIT['stopped'], RB.EXIT['busy']):
                return rc
            if not ask_yes('Try again? It continues where it stopped.', default=True):
                say('', 'Start RETUBED.exe again later: it continues where it stopped.')
                return rc

    def ask_update(self):
        """--updated: say what happened and what it takes; False = later"""
        rel = RB.load_json(os.path.join(APP, 'release.json'), {}) or {}
        ready = H.game_files_ready(self.files_dir) or bool(self.built_from())
        build = H.SUPPORTED.get('build') or 'the new one'
        say('', f'RETUBED was updated to version {rel.get("version", "?")}. The game on this PC was built with the version',
            'before, so it has to be built again. Your saves and your settings are kept.', '')
        # update.py leaves accepted.json when the person has just said yes to this very release, knowing that the
        # game is built again: no second question then
        marker = os.path.join(self.data, 'update', 'accepted.json')
        agreed = (RB.load_json(marker, {}) or {}).get('build_id')
        try:
            os.remove(marker)
        except OSError:
            pass
        if agreed and agreed == rel.get('build_id'):
            if ready:
                say(f'Building it now from the game files you copied before (game build {build}): no headset is needed.',
                    'Parts that did not change are not built again, so this is often much quicker than the first time.')
            else:
                say(f'This version is for another version of the game (build {build}): the new game files are copied',
                    'from your Quest next. If the game on the Quest has not updated itself yet: put the headset on,',
                    'connect it to the internet, and update the game in its Library first.')
            return True
        if ready:
            say(f'The game files you copied before are the right ones (game build {build}): no headset is needed.',
                f'Building takes about {BUILD_MINUTES} minutes.')
        else:
            say(f'This version is for another version of the game (build {build}) than the files copied before.',
                'You will need your Quest, with the game updated on it, connected by USB to copy the new game files.',
                'If the game on the Quest has not updated itself yet: put the headset on, connect it to the internet,',
                'and update the game in its Library first.',
                f'Copying takes a few minutes and building about {BUILD_MINUTES} minutes.')
        say('', '  b  Build it again now', '  l  Later: play the game as it is for now')
        while True:
            c = ask('Type b or l and press Enter [b]:', 'b').lower()
            if c in ('b', 'l'):
                break
            say('  Please type b or l and press Enter.')
        if c == 'l':
            say('', 'Starting the game that is built. RETUBED will ask again next time.')
            return False
        return True

    def ask_updates(self):
        """once, before the build (so nothing is asked while it runs): may RETUBED look for a new version by itself"""
        if U.asked(self.data):
            return
        say('', 'Updates', '-------',
            'RETUBED can check for a newer version of itself when you start it: at most once a day, in the background,',
            "on the project's release page on GitHub. Nothing about you or this PC is sent. When there is a newer",
            'version it asks you first; nothing is downloaded or changed without your yes.')
        on = ask_yes('Check for updates automatically?', default=True)
        U.save_settings(self.data, check=on)
        say('RETUBED will tell you when there is a newer version.' if on else
            'RETUBED will not check by itself. "RETUBED.exe --update" checks when you ask for it.',
            'To change this later: Options in the RETUBED window.')

    def space_note(self):
        try:
            p = self.data
            while not os.path.isdir(p) and os.path.dirname(p) != p:
                p = os.path.dirname(p)
            free = shutil.disk_usage(p).free
        except OSError:
            return
        want = BUILD_GB + (0 if H.game_files_ready(self.files_dir) else FILES_GB)
        if free < want * 2**30:
            say('', f'Note: the drive of {self.data} has {free / 2**30:.1f} GB free. RETUBED needs about {want} GB '
                    '(the game files and the build). Free some space before the build starts.')

    # -- step 1: the game files
    def step_files(self, force_ask=False):
        say('', 'Step 1 of 3: your game files', '-----------------------------')
        apk, content = self.default_files()
        if not force_ask and H.game_files_ready(self.files_dir):
            say(f'Your game files are already here and checked ({self.files_dir}).')
            if not self.again or not ask_yes('Copy them again from the headset?', default=False):
                if not self.again:
                    say('Skipping this step.')
                return apk, content
        elif self.updated and not force_ask and self.built_from():
            apk, content = self.built_from()
            say('The game files the game was built from before are still here and the right ones:',
                f'  the game (APK):    {apk}', f'  the content file:  {content}', 'Skipping this step.')
            return apk, content
        else:
            prev = self.state.get('files') or {}
            if not force_ask and prev.get('apk') and prev.get('content') and \
                    os.path.isfile(prev['apk']) and os.path.isfile(prev['content']):
                say('Last time you picked these files:', f'  the game (APK):    {prev["apk"]}',
                    f'  the content file:  {prev["content"]}')
                if ask_yes('Use them again?', default=True):
                    return prev['apk'], prev['content']
        while True:
            say('', 'Where should RETUBED get the game files from?',
                '  a  Copy them from my Quest now (about 3 GB; takes a few minutes)',
                '  b  I already have them on this PC (com.rustltd.h3vr2.apk and footlong.base.hdog)',
                '  q  Quit for now')
            c = ask('Type a, b, or q and press Enter [a]:', 'a').lower()
            if c == 'q':
                return None
            if c not in ('a', 'b'):
                say('  Please type a, b, or q and press Enter.')
                continue
            got = self.from_headset() if c == 'a' else self.from_pc()
            if got:
                return got

    def from_headset(self):
        say('', 'Put your headset on, switch it on, and connect it to this PC with a USB cable. Developer mode must be',
            'on, and when the headset asks "Allow USB debugging?", choose Allow.', '')
        a = headset_args(adb=self.adb, out=self.files_dir)
        try:
            code = H.cmd_extract(a)
        except H.Fail as e:
            if e.lines:
                say('', *e.lines)
            code = e.code
        if code == H.EXIT_OK:
            apk, content = self.default_files()
            self.save_state(files={'apk': apk, 'content': content})
            return apk, content
        say('', 'The game files were not copied. You can try again (a), or pick files you already have (b).')
        return None

    def from_pc(self):
        while True:
            say('', 'Drag the folder that holds the two files (or one of the two files) into this window, then press',
                'Enter. You can also type the full path. Press Enter alone to go back.')
            s = ask('Folder or file:', '')
            if not s:
                return None
            p = clean_path(s)
            if os.path.isdir(p):
                apk, content = find_in(p)
            elif os.path.isfile(p):
                k = kind_of(p)
                apk, content = (p, None) if k == 'apk' else (None, p) if k == 'content' else (None, None)
                if not k:
                    say(f'  {p} is neither the game (an .apk file) nor the content file (footlong.base.hdog).')
                    continue
            else:
                say(f'  There is nothing at {p}. Check the spelling, or drag the folder in.')
                continue
            if not apk:
                apk = self.ask_file('the game (APK, com.rustltd.h3vr2.apk)', 'apk')
                if not apk:
                    continue
            if not content:
                content = self.ask_file('the content file (footlong.base.hdog, about 2.8 GB)', 'content')
                if not content:
                    continue
            say('Using:', f'  the game (APK):    {apk}', f'  the content file:  {content}')
            self.save_state(files={'apk': apk, 'content': content})
            return apk, content

    def ask_file(self, what, kind):
        while True:
            s = ask(f'Drag {what} into this window and press Enter (Enter alone: go back):', '')
            if not s:
                return None
            p = clean_path(s)
            if os.path.isdir(p):
                found = find_in(p)[0 if kind == 'apk' else 1]
                if found:
                    return found
                say(f'  {what[0].upper() + what[1:]} is not in {p}.')
                continue
            if kind_of(p) == kind:
                return p
            say(f'  {p} is not {what}.' if os.path.isfile(p) else f'  There is nothing at {p}.')

    # -- step 2: the saves
    def quiet_headset(self):
        """(Adb, device) when exactly one headset is connected and allowed; None otherwise, without asking"""
        try:
            adb = H.Adb(H.find_adb(self.adb))
            ready = [d for d in adb.devices() if d['state'] == 'device']
        except H.Fail:
            return None
        if len(ready) != 1:
            return None
        adb.serial = ready[0]['serial']
        return adb, ready[0]

    def step_saves(self):
        if self.saves_done:
            return
        self.saves_done = True
        if not self.again and self.state.get('saves') in ('imported', 'declined'):
            return
        got = self.quiet_headset()
        if not got:
            return
        adb, dev = got
        try:
            saves = H.device_saves(adb)
        except H.Fail:
            return
        slots = sorted(H.slot_of(k) for k in saves if H.slot_of(k))
        say('', 'Step 2 of 3: your saves', '-----------------------')
        if not slots:
            say('Your headset has no saves of the game yet, so there is nothing to bring over.')
            return
        say('Your headset has saves in ' + ', '.join(f'slot {n}' for n in slots) + '.')
        if not ask_yes('Bring your saves over to this PC?', default=True):
            self.save_state(saves='declined')
            say('OK. To bring them over later, see README.txt.')
            return
        a = headset_args(adb=self.adb, serial=dev['serial'])
        try:
            code = H.cmd_import(a)
        except H.Fail as e:
            if e.lines:
                say('', *e.lines)
            code = e.code
        if code == H.EXIT_OK:
            self.save_state(saves='imported')
        else:
            say('Your saves were not brought over; Saves in the RETUBED window can do it later. Going on with the build.')

    # -- step 3: the build
    def step_build(self, apk, content):
        say('', 'Step 3 of 3: building RETUBED', '-----------------------------',
            f'This takes about {BUILD_MINUTES} minutes and needs about {BUILD_GB} GB of free disk space.',
            'Keep this window open; you can use your PC in the meantime.', '')
        cmd = self.build_cmd + ['--apk=' + apk, '--data=' + content, '--install', APP, '--datadir', self.data]
        env = {k: v for k, v in os.environ.items() if k.upper() not in ('RECOMPLAUNCHER', 'RECOMPLAUNCHER_DATA')}
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                             encoding='utf-8', errors='replace', env=env, cwd=APP if os.path.isdir(APP) else None)
        lines = queue.Queue()

        def read():
            for ln in p.stdout:
                lines.put(ln.rstrip('\r\n'))
            lines.put(None)
        threading.Thread(target=read, daemon=True).start()
        t0 = time.time()
        shown = {'pct': None, 'base': None, 't': 0.0}
        wrong = []
        try:
            while True:
                try:
                    ln = lines.get(timeout=0.5)     # short waits: Ctrl+C is noticed at once
                except queue.Empty:
                    continue
                if ln is None:
                    break
                self.show(ln, t0, shown, wrong)
            rc = p.wait()
        except KeyboardInterrupt:
            self.stop_build(p)
            say('', 'Stopped. Start RETUBED.exe again to continue where it stopped.')
            return RB.EXIT['stopped']
        p.stdout.close()        # the reader has seen its end
        say('')
        if rc == RB.EXIT['ok']:
            say('The build is finished.')
        elif rc == RB.EXIT['wrong_input'] and wrong:
            say('There is a problem with your game files:')
            for i, reason in wrong:
                say(f'  {INPUT_LABEL.get(i, i)}: {plain(reason)}')
            say('Let us pick the game files again.')
            self.save_state(files=None)
        elif rc == RB.EXIT['stopped']:
            say('Stopped. Start RETUBED.exe again to continue where it stopped.')
        elif rc == RB.EXIT['busy']:
            pass                    # rl_build.py's own line (BUSY_LINE) is shown above: nothing was built here
        else:
            say(f'The build stopped (code {rc}). The lines above say why.',
                f'The full log is here: {newest_log(self.data)}',
                'Starting again continues where it stopped. If it stops at the same place again, report it on the '
                'project page with that log.')
        return rc

    @staticmethod
    def show(ln, t0, shown, wrong):
        m = re.match(r'^progress ([0-9.]+) (.*)$', ln)
        if m:
            pct = int(float(m.group(1)) * 100)
            text = m.group(2)
            base = text.split(' (')[0]
            now = time.time()
            if pct != shown['pct'] or base != shown['base'] or now - shown['t'] >= 60:
                el = int(now - t0)
                say(f'  {pct:3d}%  {el // 60:2d}:{el % 60:02d}  {text}')
                shown.update(pct=pct, base=base, t=now)
            return
        m = re.match(r'^wrong-input (\S+) (.*)$', ln)
        if m:
            wrong.append((m.group(1), m.group(2)))
            return
        if ln.strip():
            say('  ' + plain(ln))

    @staticmethod
    def stop_build(p):
        """Ctrl+C reaches rl_build.py too (same console); give it a moment to stop its children, then end the tree"""
        try:
            p.wait(timeout=5)
        except (subprocess.TimeoutExpired, KeyboardInterrupt):
            pass
        RB.kill_tree(p)         # nothing to do when it has ended; else rl_build.py and all it started

    # -- step 4: play
    def step_play(self):
        say('', 'RETUBED is ready.')
        if RP.runtime_or_wine():
            if ask_yes('Start the game now?', default=True):
                self.start_game()
                say('The game is starting. You can close this window.')
        else:
            say('To play, first start Quest Link (or Air Link), Virtual Desktop, or SteamVR and put your headset on.',
                'Then double-click RETUBED.exe again.')
        say('', 'Next time, just double-click RETUBED.exe.')
        return RB.EXIT['ok']

    def start_game(self):
        exe = os.path.join(TOP, 'RETUBED.exe')
        flags = (0x00000008 | 0x00000200) if os.name == 'nt' else 0    # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        env = {k: v for k, v in os.environ.items() if k.upper() not in ('RECOMPLAUNCHER', 'RECOMPLAUNCHER_DATA')}
        if os.path.isfile(exe):
            cmd = [exe, '--play']
        else:     # a source checkout: the start wrapper itself
            pyw = os.path.join(os.path.dirname(sys.executable), 'pythonw.exe')
            cmd = [pyw if os.path.isfile(pyw) else sys.executable, os.path.join(HERE, 'rl_play.py'),
                   '--game', os.path.join(self.data, 'game')]
        subprocess.Popen(cmd, cwd=TOP, env=env, creationflags=flags, close_fds=True, stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def set_title(text):
    if os.name == 'nt':
        try:
            import ctypes
            ctypes.windll.kernel32.SetConsoleTitleW(text)
        except (OSError, AttributeError):
            pass


def main(argv=None):
    try:
        sys.stdout.reconfigure(errors='replace')
    except (AttributeError, ValueError):
        pass
    ap = argparse.ArgumentParser(prog='first_run.py', description=__doc__.split('\n')[0])
    ap.add_argument('--data', help='the data folder (default: RECOMPLAUNCHER_DATA, else recompdata next to RETUBED.exe)')
    ap.add_argument('--again', action='store_true', help='run the setup also when the game is built')
    ap.add_argument('--updated', action='store_true', help='the built game is from another RETUBED release: build it again')
    ap.add_argument('--headset', nargs=argparse.REMAINDER, help='the headset tool with these arguments')
    a = ap.parse_args(sys.argv[1:] if argv is None else argv)
    if a.headset is not None:
        set_title('RETUBED headset tool')
        code = H.main(a.headset)            # stops the adb server it started itself
        if a.headset:                       # its menu (no arguments) waits for Enter by itself
            pause()
        return code
    set_title('RETUBED setup')
    data = a.data or H.data_dir() or os.path.join(TOP, 'recompdata')
    H.GUIDED = True
    code = 1
    try:
        code = Setup(data, again=a.again, updated=a.updated).run()
        if code == EXIT_LATER:
            H.Adb.stop_started_server()
            return code                     # no "press Enter": the game starts
    except KeyboardInterrupt:
        say('', 'Stopped. Start RETUBED.exe again whenever you like; it continues where it stopped.')
        code = RB.EXIT['stopped']
    except H.Fail as e:
        say('', *(e.lines or ['Something went wrong.']))
        code = e.code
    except Exception as e:  # noqa: BLE001
        import traceback
        say('', f'Something unexpected went wrong: {e.__class__.__name__}: {e}')
        try:
            os.makedirs(os.path.join(data, 'logs'), exist_ok=True)
            p = os.path.join(data, 'logs', 'setup_' + time.strftime('%Y%m%d_%H%M%S') + '.log')
            with open(p, 'w', encoding='utf-8') as f:
                f.write(traceback.format_exc())
            say(f'Details: {p}. Report it on the project page with that file.')
        except OSError:
            pass
    finally:
        H.Adb.stop_started_server()
    pause()
    return code


if __name__ == '__main__':
    sys.exit(main())
