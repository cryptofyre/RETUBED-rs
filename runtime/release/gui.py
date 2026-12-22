"""RETUBED window: the work behind the window of RETUBED.exe (launcher/Retubed.cs).

The window does nothing itself but show and ask. For everything else it runs this script with the release's own
Python, hidden, one command per run, and reads what it prints: every line on stdout is one JSON object.

  <app>\\python\\python.exe -E -s <app>\\converter\\recomp\\release\\gui.py COMMAND --data <data> [options]

  status [--start]        what is here: the release, whether the game is built (and by which release), the game files
                          it can be built from, the update setting and a newer release an earlier look found, whether
                          VR software is set up. --start (the window has just opened) also starts the background look
                          for a newer release when that is wanted and due (update.py start_check).
  quest [--saves]         copy the game files from the connected Quest into <data>\\game_files (headset.py extract),
                          only when the game on it is the build this release converts; --saves then brings the saves
                          over as well (headset.py import-saves: every slot into the same slot, the Vault merged; saves
                          on this PC are backed up first and newer ones are never replaced)
  logs --out ZIP          the logs of the last 5 play sessions and the newest setup as one zip under 20 MB, to send
                          (a Play (Debug) session's files too; a debug log too large is shortened, see trim_debug_log),
                          and the PC VR apps' own recent logs, scrubbed (vr_logs.py; left out first when too large)
  addons                  look in Venture and on the connected Quest for the pre-order pack the game here was set up
                          without, and put it beside the game files (a build then adds it)
  venture-look            what Venture has of the game on this PC (installed, game, build, saves): reads only
  venture [--saves]       the game files are in the Venture emulator on this PC (it downloads the Quest game itself):
                          they are found below its data folder and used where they are
  pick --path P [...] [--saves]
                          the game files are on this PC: a folder, or one or both of the files
With --saves, quest, venture and pick also bring over the saves the Venture emulator on this PC has of the game
(headset.py import-venture --only-empty: only into slots that are still empty here, so nothing is replaced).
  build [--apk A --content C]
                          build the game (rl_build.py) from the given files, else from the ones status names;
                          continues where an earlier build stopped
  update [--zip Z]        get a newer RETUBED (update.py run, without questions): leaves it staged, exit code 30, and
                          the window puts it in place
  check                   look on the release page now
  set --updates on|off    the update setting
  mods on|off [--source S]
                          the Mods switch (mods.py): on downloads BepInEx once and unpacks it into <data>\\mods; off
                          leaves it there unused (and takes the Quest mods' modules out of the game). --source (tests):
                          another address or a local file for the zip
  mods list               every mod, BepInEx plugins and Quest mods (modman.py): "items", one per mod
  mods install PATH [...] install mod files (.dll, .zip, .h3mod, .hdog); an installed mod of the same id is replaced
  mods uninstall|enable|disable ID
                          one mod, by its id from the list ("bepinex:<guid>", "quest:<id>"). uninstall
                          --drop-settings: the plugins' own settings files go too ("Keep settings" unticked)
  mods move ID up|down    a Quest mod one place up or down in the load order (lower in the list wins when two
                          Quest mods change the same thing)
  mods option ID OPTION on|off
                          one option of a Quest mod (ticking one turns the mod on too, as on the Quest)
  mods kind PATH [...]    what dropped files are (a RETUBED release, a mod, ...): "files"
  mods prepare            compile and place the enabled Quest mods now (the window does it before Play when "pending")
  mods console on|off     BepInEx's console window: [Logging.Console] Enabled in BepInEx.cfg, changed in place
                          ("mods" says "console": true, false, or null without BepInEx)
  mods browse             the mod list (modbrowse.py), read from the network now: "browse" (the player opened the
                          list or pressed Refresh; nothing else reads it)
  mods browse install ID  that mod of the list, what it needs first, through the same install as mods install;
                          refused while the game runs. "browse" again, from the copy read last
  mods settings ID [CHANGES]
                          a BepInEx plugin's settings (BepInEx\\config\\<GUID>.cfg): "settings" (modman.settings); with
                          CHANGES (base64 of [[ref, value], ...] JSON, or @FILE with it) the changed values are written
                          in place. Refused while the game runs
Every mods command's result has "mods" (the block status gives) and, but for kind, "items" (the list).
quest, pick and build also take --updates on|off (the window's first page asks it once, with the setup).

What is printed (ASCII JSON, one object per line):
  {"e": "line", "text": ...}                  something to read (the window keeps these under Details)
  {"e": "progress", "pct": 0-100 or null, "text": ...}
  {"e": "result", "ok": true|false, ...}      the last line: the outcome, with "lines" to show when it is not ok
It never waits for an answer and never prints or writes the FMOD bank key (it never reads it). The window stops a
command by ending this process and everything it started; a build then continues where it stopped the next time.
Exit code: 0 when ok, 30 update staged, else the step's own code.
One at a time per data folder: while another RETUBED builds or updates there (a command line, the console setup,
RecompLauncher; it holds rl_build.py's <data>\\setup.lock), build, update and addons change nothing and end at once
with code 18 and "busy": true, and status says "busy": true.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))                 # <app>\converter\recomp\release
RECOMP = os.path.normpath(os.path.join(HERE, '..'))
sys.path.insert(0, HERE)
sys.path.insert(0, RECOMP)
import first_run as FR  # noqa: E402
import headset as H  # noqa: E402
import mods as M  # noqa: E402
import modbrowse as MB  # noqa: E402
import modman as MM  # noqa: E402
import modupdate as MU  # noqa: E402
import rl_build as RB  # noqa: E402
import rl_play as RP  # noqa: E402
import update as U  # noqa: E402
import vr_logs as VL  # noqa: E402

OUT = None      # tests: a list that collects the objects instead of stdout

# ------------------------------------------------------------------------------------------------- what the player reads
# gui.py's own sentences that reach the window (its messages and notes), in one table so they can be reworded without
# touching the code: TEXT[key] = (where it appears and what its {placeholders} are; the text). The mod manager's are in
# modman.py, TEXT; the window's own in recomp/release/launcher/*.cs. Lines of headset.py, update.py, and rl_build.py are
# shown as those print them.
TEXT = {
    'note_no_quest_saves': ('setup page, after the copy from the Quest (a note on the next page)', 'Your Quest has no saves yet.'),
    'note_quest_saves': ('the same', 'Your Quest saves were brought over.'),
    'note_saves_not_brought': ('the same, when they could not be', 'Your saves were not brought over. Use Saves to bring them later.'),
    'note_venture_taken': ('the same, Venture saves whose slots hold saves on this PC', 'Your Venture saves were not brought over. Those slots already have saves on this PC. Use Saves to replace them.'),
    'note_venture_saves': ('the same', 'Your Venture saves were brought over.'),
    'quest_game': ('"The game on your Quest is another version" message: the start of headset.py\'s line about the game ("Game: ...")', 'The game on your Quest: '),
    'not_copied': ('"The game files were not copied" message', 'The game files could not be copied from the Quest.'),
    'venture_missing': ('"The game was not found in Venture" message', 'The game files were not found in Venture on this PC.'),
    'venture_looked': ('the same; {folders}: the folders looked in', 'Looked in {folders}.'),
    'venture_hint': ('the same', 'Install the game in Venture and start it once. If Venture keeps its games in another folder, press From this PC... and choose it.'),
    'pick_not_game': ('"The game files were not found" message: a file that is neither; {path}: it, {apk}, {content}: the two file names', '{path} is not {apk} or {content}.'),
    'pick_nothing': ('the same; {path}: what was chosen', 'There is nothing at {path}.'),
    'pick_no_apk': ('the same; {name}: the game\'s file name', '{name} was not found there.'),
    'pick_no_content': ('the same; {name}: the content file\'s name', '{name} was not found there. It is about 2.8 GB.'),
    'pick_hint': ('the same', 'Choose the folder that has both files. From my Quest gets them for you.'),
    'logs_too_large': ('"The logs were not zipped" message; {mb}: the limit', 'Even the newest session is over {mb} MB zipped. Open the log folder in Options and send its newest files.'),
    'logs_not_written': ('the same; {error}: Windows\' reason', 'The zip could not be written. {error}'),
    'dlc_wrong_file': ('"That did not work" message: a file that is not the pre-order DLC; {file}: it, {names}: the right file name', '{file} is not the pre-order DLC file. That file is named {names}.'),
    'dlc_other_version': ('the same: the pre-order DLC of another game version; {build}: the build RETUBED converts', 'That pre-order DLC file is for another game version. RETUBED needs build {build}. Update the game it came from, then choose it again.'),
    'dlc_not_copied': ('the same; {error}: Windows\' reason', 'The file could not be copied. {error}'),
    'dlc_no_files': ('the same: the game files are gone', 'The game files are no longer on this PC.'),
    'dlc_no_files_hint': ('the same', 'Use Restart setup in Options. The pre-order DLC comes along then.'),
    'dlc_in_venture': ('"Pre-order DLC not found" message, what was looked at', 'Found in Venture.'),
    'dlc_not_in_venture': ('the same', 'Not in Venture.'),
    'dlc_no_venture_game': ('the same', 'The game is not in Venture on this PC.'),
    'dlc_venture_unreadable': ('the same', 'Venture could not be read.'),
    'dlc_on_quest': ('the same', 'Found on your Quest.'),
    'dlc_not_on_quest': ('the same', 'Not on your Quest.'),
    'dlc_quest_unconnected': ('the same, when headset.py gives no reason', 'Your Quest is not connected.'),
    'dlc_quest_not_copied': ('the same', 'Could not copy it from your Quest.'),
    'build_no_files': ('"There is a problem with your game files" message', 'The game files to build from are missing.'),
    'busy': ('"Setup in progress" message: build, update, or pre-order DLC while another RETUBED holds this data folder '
             '(rl_build.BUSY_LINE says the same)', 'RETUBED is already setting up the game in another window.'),
    'build_code': ('"The build stopped" message, when the build said nothing; {code}: its exit code', 'The build stopped with code {code}.'),
    'newest': ('"No newer version" message; {version}: this one', 'Version {version} is the newest.'),
    'stopped': ('a message after Stop', 'Stopped.'),
    'unexpected': ('"Something went wrong" message; {error}: what Python said', 'Something unexpected went wrong. {error}'),
    'unexpected_report': ('the same; {path}: the file with the details', 'Report it on the project page with {path}.'),
}


def T(key, **values):
    """the player's text for key, with its {placeholders} filled in"""
    return TEXT[key][1].format(**values)



def emit(e, **kw):
    doc = dict(e=e, **kw)
    if OUT is not None:
        OUT.append(doc)
        return
    sys.stdout.write(json.dumps(doc, ensure_ascii=True) + '\n')
    sys.stdout.flush()


def line(*texts):
    for t in texts:
        for part in str(t).splitlines() or ['']:
            emit('line', text=part.rstrip())


def percent(text):
    m = re.search(r'(\d{1,3})%', text)
    return min(100, int(m.group(1))) if m else None


def progress(text, pct=None):
    text = text.strip()
    if text:
        emit('progress', pct=percent(text) if pct is None else pct, text=text)


def result(ok, code=None, **kw):
    code = (0 if ok else 1) if code is None else code
    emit('result', ok=bool(ok), code=code, **kw)
    return code


# build, update and addons change this data folder (or the app folder): one at a time per data folder. update and
# addons hold rl_build.py's <data>\setup.lock themselves while they run; build only looks, because the build step it
# starts (rl_build.py) takes the lock itself, and says so (exit code 18) if another one got there first.
LOCKED = ('build', 'update', 'addons')


def busy_result():
    """another RETUBED holds this data folder (a build from a command line or the console setup, RecompLauncher, an
    update): nothing was changed. busy: the window says so and offers Try again"""
    line(T('busy'))
    return result(False, RB.EXIT['busy'], busy=True, lines=[T('busy')])


def hook_headset():
    """headset.py talks to a console; here its lines and its progress go to the window, and it never asks"""
    H.GUIDED = True
    H.IS_TTY = False
    H.say = line
    H.progress_line = lambda text, end=False: progress(text)


# ------------------------------------------------------------------------------------------------- what is here
def release_here():
    return RB.load_json(os.path.join(FR.APP, 'release.json'), {}) or {}


def build_state(data):
    """(built, stale): the game is built; it was built by another release than the one here"""
    game = os.path.join(data, 'game')
    stamp = RB.load_json(os.path.join(game, RB.STAMP), None)
    built = isinstance(stamp, dict) and os.path.isfile(os.path.join(game, 'recomp_player.json'))
    made, here = (stamp or {}).get('release_id') if built else None, release_here().get('build_id')
    return built, bool(built and made and here and made != here)


def files_now(setup, stale=False):
    """the game files a build would use -> (apk, content, how), or None.
    how: 'copied' (from the Quest, checked as this release's game build), 'built' (the files the game here was built
    from, still the same and this release's game build), 'picked' (chosen on this PC; the build checks them)"""
    if H.game_files_ready(setup.files_dir):
        return setup.default_files() + ('copied',)
    b = setup.built_from()
    if b:
        return b + ('built',)
    prev = setup.state.get('files') or {}
    # After an update (stale) files chosen before it would be the earlier game build, so they are not used. Files
    # chosen with this release (quest, venture, and pick stamp them with its build id) are: 0.2.15 dropped those
    # too, and a player coming from Venture or from files on the PC could never build after an update to a release
    # for a new game build.
    here = release_here().get('build_id')
    chosen_here = bool(here) and prev.get('release') == here
    if (not stale or chosen_here) and prev.get('apk') and prev.get('content') and os.path.isfile(prev['apk']) \
            and os.path.isfile(prev['content']):
        return prev['apk'], prev['content'], 'picked'
    return None


def free_gb(path):
    try:
        p = path
        while not os.path.isdir(p) and os.path.dirname(p) != p:
            p = os.path.dirname(p)
        return round(shutil.disk_usage(p).free / 2**30, 1)
    except OSError:
        return None


def path_room(data):
    """Is this folder's path short enough for the build (rl_build.check_path stops it otherwise)? Said on the first
    page, before anything is copied. folder: the one to move (the RETUBED folder when the data folder is inside it)."""
    data = os.path.abspath(data)
    folder = os.path.dirname(data) if os.path.basename(data).lower() == 'recompdata' else data
    most = RB.MAX_PATH - RB.WORK_PATH_TAIL - 1 - len(os.path.join('cache', 'work')) - 1 - (len(data) - len(folder))
    return {'folder': folder, 'length': len(folder), 'most': most,
            'long': len(folder) > most and not RB.long_paths_enabled()}


def status(data, start=False):
    setup = FR.Setup(data)
    rel = release_here()
    built, stale = build_state(data)
    files = files_now(setup, stale)
    accepted = (RB.load_json(os.path.join(data, 'update', U.ACCEPTED), {}) or {}).get('build_id')
    offer = U.pending(data, FR.APP)
    if start:
        U.start_check(data)
        MU.start_check(data)
    need = FR.BUILD_GB + (0 if files else FR.FILES_GB)
    free = free_gb(data)
    return {
        'release': {'version': str(rel.get('version', '?')), 'game_build': H.SUPPORTED.get('build') or '?',
                    'game_version': H.SUPPORTED.get('version_name') or ''},
        'built': built, 'stale': stale,
        'accepted': bool(accepted and accepted == rel.get('build_id')),
        'files': {'apk': files[0], 'content': files[1], 'how': files[2]} if files else None,
        'updates': {'asked': U.asked(data), 'on': U.wanted(U.settings(data)),
                    'last_check': float(U.settings(data).get('last_check') or 0),      # 0: never
                    'offer': U.offer_view(offer, U.here_now(FR.APP)) if offer else None},
        'runtime': RP.runtime_or_wine(),
        'saves': setup.state.get('saves'),
        'venture': bool(H.venture_folders()),
        'space': {'free_gb': free, 'need_gb': need, 'low': free is not None and not built and free < need},
        'path': path_room(data),
        'addons': [H.ADDONS[n]['label'] for n in H.addons_beside(files[1] if files else None, addons_dir(data))],
        # what is there whatever the player chose, and the choice ("Import pre-order DLC")
        'addons_found': [H.ADDONS[n]['label'] for n in H.addons_beside(files[1] if files else None, addons_dir(data), found=True)],
        'addons_on': not H.addons_off(),
        'build_minutes': FR.BUILD_MINUTES,
        # less than 16 GB of memory: the build page says so in red (LauncherText.LowMemory, rl_build.LOW_MEMORY_LINE)
        'low_memory': RB.low_memory(),
        # another RETUBED is building or updating in this data folder: the window says so instead of its pages
        'busy': RB.setup_busy(data, wait=1.0),
        'logs': os.path.join(data, 'logs'),
        'mods': MM.view(data),
    }


def cmd_status(a):
    emit('result', ok=True, code=0, **status(a.data, a.start))
    return 0


ADDONS_OFF = 'addons_off'     # <data>\addons_off: the player chose not to import the pre-order pack


def addons_choice(data, want=None):
    """Whether add-ons are imported (default: yes). want 'on'/'off' keeps the choice (a marker file in the data
    folder); either way this process and the build it starts follow it (RECOMP_ADDONS_OFF, headset.addons_off)."""
    marker = os.path.join(data, ADDONS_OFF)
    try:
        if want == 'off':
            os.makedirs(data, exist_ok=True)
            open(marker, 'w').close()
        elif want == 'on' and os.path.exists(marker):
            os.remove(marker)
    except OSError:
        pass
    off = os.path.exists(marker)
    if off:
        os.environ['RECOMP_ADDONS_OFF'] = '1'
    else:
        os.environ.pop('RECOMP_ADDONS_OFF', None)
    return not off


def apply_setting(a):
    if getattr(a, 'updates', None) in ('on', 'off'):
        U.save_settings(a.data, check=a.updates == 'on')


def cmd_set(a):
    apply_setting(a)
    return result(True, on=U.wanted(U.settings(a.data)))


# ------------------------------------------------------------------------------------------------- the game files
def bring_saves(setup, a, serial):
    """after the copy: the saves too, as far as that is safe without a question. Never the reason the setup stops."""
    if setup.state.get('saves') == 'imported':
        return
    try:
        code = H.cmd_import(FR.headset_args(adb=a.adb, serial=serial, all=True, yes=True, vault=True, glob=False))
    except H.Fail as e:
        if e.code == H.EXIT_NOTHING:
            emit('note', text=T('note_no_quest_saves'))
            return
        line(*e.lines)
        code = e.code
    if code == H.EXIT_OK:
        setup.save_state(saves='imported')
        emit('note', text=T('note_quest_saves'))
    else:
        emit('note', text=T('note_saves_not_brought'))


def bring_venture(a):
    """the saves Venture has of the game, into the slots that are empty here. Never the reason the setup stops."""
    try:
        if not H.venture_folders():
            return
        code = H.cmd_import_venture(FR.headset_args(yes=True, only_empty=True, vault=True, venture=None, replace_newer=False))
    except H.Fail as e:
        if e.code != H.EXIT_NOTHING:
            line(*e.lines)
        else:
            emit('note', text=T('note_venture_taken'))
        return
    except OSError as e:
        line(f'Venture saves not read: {e}')
        return
    if code == H.EXIT_OK:
        emit('note', text=T('note_venture_saves'))


def cmd_quest(a):
    hook_headset()
    setup = FR.Setup(a.data)
    try:
        progress('Looking for your Quest...')
        adb, dev = H.connect(FR.headset_args(adb=a.adb), quiet=True)
        info = H.game_info(adb)
        if not info['installed'] or not (H.version_supported(info) or a.any_build):
            lines = [ln.strip() for ln in H.describe_game(info)]
            line(*lines)
            return result(False, H.EXIT_NOT_INSTALLED if not info['installed'] else H.EXIT_BUILD, why='game',
                          wrong_build=bool(info['installed']),
                          lines=[re.sub(r'^Game: ', T('quest_game'), ln) for ln in lines])
        code = H.cmd_extract(FR.headset_args(adb=a.adb, serial=adb.serial, out=setup.files_dir, yes=True))
        if code != H.EXIT_OK:
            return result(False, code, why='copy', lines=[T('not_copied')])
        apk, content = setup.default_files()
        setup.save_state(files={'apk': apk, 'content': content, 'release': release_here().get('build_id')})
        if a.saves:
            progress('Bringing your saves over...')
            bring_saves(setup, a, adb.serial)
            bring_venture(a)
        # the pre-order pack the copy brought along (or one kept from before): the window asks when it looked for one
        return result(True, apk=apk, content=content,
                      addons=[H.ADDONS[n]['label'] for n in H.addons_beside(content, addons_dir(a.data))])
    except H.Fail as e:
        line(*e.lines)
        return result(False, e.code, why='headset' if e.code in (H.EXIT_NO_DEVICE, H.EXIT_NO_ADB) else 'copy',
                      lines=[ln.strip() for ln in e.lines] or [T('not_copied')])
    finally:
        H.Adb.stop_started_server()


def cmd_venture_look(a):
    """What Venture has of the game on this PC, for the "Coming from Venture?" page. Reads only."""
    hook_headset()
    roots = [r for r in H.venture_roots() if os.path.isdir(r)]
    apk = content = build = None
    build_ok = False
    saves = []
    if roots:
        apk, content = H.venture_game_files()
        if apk:
            try:
                build_ok = os.path.getsize(apk) == H.SUPPORTED.get('apk_size')
            except OSError:
                pass
            folder = os.path.basename(os.path.dirname(apk))          # Venture keeps a game in games/<package>/<build>
            build = folder if folder.isdigit() else None
        try:
            folders = H.venture_folders()
            if folders:
                saves = [{'slot': s['slot'], 'saved': s['saved']}
                         for s in H.describe_slots(H.pc_saves(folders[0]), lambda n: None) if not s['empty']]
        except OSError as e:
            line(f'Venture saves not read: {e}')
    line(f'Venture: installed {bool(roots)}, game {apk} / {content}, build {build} (fits: {build_ok}), saves {saves}')
    addons = [H.ADDONS[n]['label'] for n in H.addons_beside(content, addons_dir(a.data), found=True)] if content else []
    return result(True, installed=bool(roots), game=bool(apk and content), build=build, build_ok=build_ok, saves=saves,
                  addons=addons,
                  wanted_build=str(H.SUPPORTED.get('build') or '?'), looked=H.venture_roots())


def cmd_venture(a):
    setup = FR.Setup(a.data)
    hook_headset()
    progress('Looking for the game in Venture...')
    apk, content = H.venture_game_files()
    if not apk or not content:
        return result(False, lines=[T('venture_missing'), T('venture_looked', folders=', '.join(H.venture_roots())),
                                    T('venture_hint')])
    line(f'In Venture: {apk}', f'and {content}')
    for n, p in H.addons_beside(content, addons_dir(a.data)).items():
        line(f'with {H.ADDONS[n]["label"]}: {p}')
    setup.save_state(files={'apk': apk, 'content': content, 'release': release_here().get('build_id')})
    if a.saves:
        bring_venture(a)
    return result(True, apk=apk, content=content)


def cmd_pick(a):
    setup = FR.Setup(a.data)
    apk = content = None
    near = []
    for raw in a.path:
        p = FR.clean_path(raw)
        if os.path.isdir(p):
            fa, fc = FR.find_in(p)
            apk, content = apk or fa, content or fc
            near.append(p)
        elif os.path.isfile(p):
            k = FR.kind_of(p)
            if k == 'apk':
                apk = apk or p
            elif k == 'content':
                content = content or p
            else:
                return result(False, lines=[T('pick_not_game', path=p, apk=H.APK_NAME, content=H.CONTENT_NAME)])
            near.append(os.path.dirname(p))
        else:
            return result(False, lines=[T('pick_nothing', path=p)])
    for d in near:                       # one of the two was given: the other is usually beside it
        if apk and content:
            break
        fa, fc = FR.find_in(d, depth=2)
        apk, content = apk or fa, content or fc
    missing = [what for what, got in ((T('pick_no_apk', name=H.APK_NAME), apk),
                                      (T('pick_no_content', name=H.CONTENT_NAME), content)) if not got]
    if missing:
        return result(False, lines=missing + [T('pick_hint')])
    setup.save_state(files={'apk': apk, 'content': content, 'release': release_here().get('build_id')})
    if a.saves:
        hook_headset()
        bring_venture(a)
    return result(True, apk=apk, content=content)


# ------------------------------------------------------------------------------------------- the logs, to send
LOGS_SESSIONS = 5                    # the last so many play sessions go into the zip
LOGS_MAX_BYTES = 20 * 1000 * 1000    # the zip stays under this (what a chat or mail attachment takes)


CRASH_DUMP_MAX = 5 * 1000 * 1000     # a crash report's dump goes into the zip when it is no larger


def crash_folders():
    """where Unity writes the game's crash reports: <temp>\\RETUBED\\<product>\\Crashes (RETUBED_CRASHES: tests)"""
    import glob, tempfile
    over = os.environ.get('RETUBED_CRASHES')
    return [over] if over else glob.glob(os.path.join(tempfile.gettempdir(), 'RETUBED', '*', 'Crashes'))


def crash_files(start, end, folders=None):
    """The crash reports (Crash_* folders) written during a session that began at `start` and whose play log was last
    written at `end`: [(path, name in the zip)]. The report's text files always; its dump when it is small enough."""
    out = []
    for root in (crash_folders() if folders is None else folders):
        try:
            names = sorted(os.listdir(root))
        except OSError:
            continue
        for d in names:
            folder = os.path.join(root, d)
            try:
                if not os.path.isdir(folder) or not (start - 5 <= os.path.getmtime(folder) <= end + 120):
                    continue
                for f in sorted(os.listdir(folder)):
                    p = os.path.join(folder, f)
                    if os.path.isfile(p) and (not f.lower().endswith('.dmp') or os.path.getsize(p) <= CRASH_DUMP_MAX):
                        out.append((p, f'crash/{d}/{f}'))
            except OSError:
                continue
    return out


ENGINE_LOG_LATE = 600                # an engine log named this many seconds after its play log still goes with it


def listdir(folder):
    try:
        return os.listdir(folder)
    except OSError:
        return []


def stamped(names, prefix):
    """{stamp: local time in seconds} of the <prefix><stamp>.log files among names"""
    out = {}
    for n in names:
        m = re.match('^' + prefix + r'(\d{8}_\d{6})\.log$', n)
        if m:
            try:
                out[m.group(1)] = time.mktime(time.strptime(m.group(1), '%Y%m%d_%H%M%S'))
            except ValueError:
                pass
    return out


def late_engine_log(logs, play, when, starts, plays, engines):
    """The stamp of the engine log of the play session that began at `when` when its name is not the play log's: a
    launch.py before 0.2.14 named it by its own clock, seconds after the window's (placing mods' files in between). The
    first engine log named at or after the start, before the next session began and before the play log's last line,
    that is not another session's own. None when there is none."""
    try:
        end = os.path.getmtime(os.path.join(logs, play)) + 2
    except OSError:
        return None
    nxt = min([s for s in starts if s > when] or [float('inf')])
    late = [(t, s) for s, t in engines.items()
            if s not in plays and when <= t < nxt and t <= end and t - when <= ENGINE_LOG_LATE]
    return min(late)[1] if late else None


def log_sessions(data, game_logs=None, crashes=None):
    """The play sessions there are logs of, newest first: [{'when': seconds, 'files': [(path, name in the zip)]}].
    A session is one start of the game: the window's play_<stamp>.log, the engine's game/player_<stamp>.log (and its
    summary) of the same stamp (from a release before 0.2.14 the one named seconds later: late_engine_log), and the
    game's own log_<UTC time>.txt that was begun right after (they are in the
    Windows user folder, shared by every RETUBED on this PC; one that no play log goes with is a session too)."""
    logs = os.path.join(data, 'logs')
    game_logs = game_logs or os.path.join(H.locallow_dir(), 'Logs')
    sessions = []
    try:
        names = os.listdir(logs)
    except OSError:
        names = []
    plays, engines = stamped(names, 'play_'), stamped(listdir(os.path.join(logs, 'game')), 'player_')
    starts = sorted(plays.values())
    for n in names:
        m = re.match(r'^play_(\d{8}_\d{6})\.log$', n)
        if not m:
            continue
        try:
            when = time.mktime(time.strptime(m.group(1), '%Y%m%d_%H%M%S'))
        except ValueError:
            continue
        files = [(os.path.join(logs, n), 'launcher/' + n)]
        engine = m.group(1) if m.group(1) in engines else late_engine_log(logs, n, when, starts, plays, engines) or m.group(1)
        # .vrlost.txt: the game ended itself because the VR session was lost (RecompXrLossGuard; rl_play.VR_LOST_SUFFIX)
        # xr_layer_<stamp>.txt: the log of RETUBED's OpenXR layer for the Vulkan start (launch.py xr_layer_env)
        for extra in (f'player_{engine}.log', f'player_{engine}.log.summary.txt', f'player_{engine}.log.vrlost.txt',
                      f'xr_layer_{engine}.txt'):
            p = os.path.join(logs, 'game', extra)
            if os.path.isfile(p):
                files.append((p, 'engine/' + extra))
        # .try<n>.txt: the engine log of a start the PC VR app refused, started again by itself (rl_play.keep_try_log)
        for extra in sorted(x for x in listdir(os.path.join(logs, 'game'))
                            if re.match(r'^player_' + re.escape(engine) + r'\.log\.try\d+\.txt$', x)):
            files.append((os.path.join(logs, 'game', extra), 'engine/' + extra))
        files += debug_files(logs, m.group(1))
        try:
            files += crash_files(when, os.path.getmtime(os.path.join(logs, n)), crashes)
        except OSError:
            pass
        sessions.append({'when': when, 'files': files})
    # a crash report goes with one session only: the latest one that had begun when it was written. The time after a
    # session's last log line (crash_files' 120 s) also reaches into the next session when the game was started again
    # within two minutes (a player's bundle had a 17:26:16 crash under the 17:25 session and the 17:26 one).
    owner = {}
    for s in sessions:
        for _, z in s['files']:
            if z.startswith('crash/'):
                d = z.split('/')[1]
                if d not in owner or s['when'] > owner[d]['when']:
                    owner[d] = s
    for s in sessions:
        s['files'] = [(p, z) for p, z in s['files'] if not z.startswith('crash/') or owner.get(z.split('/')[1]) is s]
    own = []
    try:
        for n in os.listdir(game_logs):
            m = re.match(r'^log_(\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d)\.txt$', n)
            if m:
                import calendar
                own.append((calendar.timegm(time.strptime(m.group(1), '%Y-%m-%d_%H-%M-%S')), os.path.join(game_logs, n), n))
    except (OSError, ValueError):
        pass
    for when, path, n in sorted(own):
        # the game writes its first line a moment after the window started it
        near = [s for s in sessions if -5 <= when - s['when'] <= 180 and not any(z.startswith('game/') for _, z in s['files'])]
        if near:
            min(near, key=lambda s: abs(when - s['when']))['files'].append((path, 'game/' + n))
        else:
            sessions.append({'when': when, 'files': [(path, 'game/' + n)]})
    return sorted(sessions, key=lambda s: -s['when'])


GPU_MEM_START = re.compile(r'\[Recomp\] Graphics memory: .*? with (\d+) MB\.')          # RecompGpuMemory.Boot (0.2.12)
GPU_MEM_FULL = re.compile(r'\[Recomp\] Graphics memory is full\. The game uses (\d+) MB of its (\d+) MB budget')
ENGINE_CARD = re.compile(r'\[D3D12 Device Filter\] Graphics Memory: (\d+) MB')         # the engine's own, every release
ENGINE_LOW = re.compile(r'Vulkan - Suboptimal memory type used for \w+ because of low memory')


def graphics_memory_facts(path, most=200_000_000):
    """What an engine log says about the graphics card's memory: {'card_mb', 'start' (the game's start line seen),
    'full' ((used MB, budget MB) of its one-time "Graphics memory is full" line, or None), 'low' (the engine's own
    low-memory messages)}, or None when the file cannot be read"""
    facts = {'card_mb': None, 'start': False, 'full': None, 'low': 0}
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            read = 0
            for line in f:
                read += len(line)
                if read > most:
                    break
                if '[Recomp] Graphics memory' in line:
                    m = GPU_MEM_START.search(line)
                    if m:
                        facts['start'] = True
                        facts['card_mb'] = int(m.group(1))
                    elif facts['full'] is None:
                        m = GPU_MEM_FULL.search(line)
                        if m:
                            facts['full'] = (int(m.group(1)), int(m.group(2)))
                elif 'Graphics Memory' in line and not facts['start']:
                    m = ENGINE_CARD.search(line)
                    if m:
                        facts['card_mb'] = int(m.group(1))
                elif 'because of low memory' in line and ENGINE_LOW.search(line):
                    facts['low'] += 1
    except OSError:
        return None
    return facts


def graphics_memory_about(files):
    """about.txt's line for a session: the card's memory size and whether the game said it was full (None: no engine log)"""
    engine = [p for p, z in files if re.match(r'^engine/player_\d{8}_\d{6}\.log$', z)]
    facts = graphics_memory_facts(engine[0]) if engine else None
    if facts is None:
        return None
    card = f'{facts["card_mb"]} MB card.' if facts['card_mb'] else 'card size not in the log.'
    if facts['full']:
        full = f'The game said it was full: yes, at {facts["full"][0]} of {facts["full"][1]} MB.'
    elif facts['start']:
        full = 'The game said it was full: no.'
    else:
        full = 'The game said it was full: not checked by this release.'
    return f'    Graphics memory: {card} {full} Engine low-memory messages: {facts["low"]}.'


DRIVER_ERRORS = re.compile(r'^Graphics driver errors during this session: \d+ .*$', re.M)     # rl_debug.DRIVER_ERRORS


def driver_errors_about(files):
    """about.txt's line for a Play (Debug) session with graphics driver errors (rl_debug.py writes it into the session's
    system file), or None"""
    for p, z in files:
        if re.match(r'^debug/debug_\d{8}_\d{6}_system\.txt$', z):
            try:
                with open(p, encoding='utf-8', errors='replace') as f:
                    m = DRIVER_ERRORS.search(f.read(4_000_000))
            except OSError:
                return None
            return '    ' + m.group(0).strip() if m else None
    return None


PATCH_LOG_KEEP = 4000        # lines of the repair log's summary kept for the zip


def patch_log_summary(path):
    """The repair log (<work>/patch/patch.log) for the logs zip: each repair's header, its own lines and a failure
    mark. Indented lines are left out (the listings under a repair quote lines of the game's code, which stays on the
    player's PC) and a line said many times over (an anchor a repair looked for in every file) is written once with
    its count. None when there is no log."""
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            lines = f.read().splitlines()
    except OSError:
        return None
    out, counts, order = [], {}, []

    def flush():
        for ln in order:
            out.append(ln if counts[ln] == 1 else f'{ln}  (x{counts[ln]})')
        counts.clear(); order.clear()

    for ln in lines:
        if not ln.strip() or ln[0] in ' \t':
            continue
        if ln.startswith(('== ', '!! ')):
            flush()
            out.append(ln)
        elif ln in counts:
            counts[ln] += 1
        else:
            counts[ln] = 1; order.append(ln)
    flush()
    if len(out) > PATCH_LOG_KEEP:
        out = [f'(the first {len(out) - PATCH_LOG_KEEP} lines are left out)'] + out[-PATCH_LOG_KEEP:]
    return ('\n'.join(out) + '\n').encode('utf-8')


def conversion_files(data):
    """What the logs zip takes of the conversion's own records in <data>/cache/work, for a setup that stops: the stage
    record, the decompiler's own log of its runs and the methods it left as stubs (names and reasons), and the listing
    convert.py writes when the code recovered on this PC differs from the reference (names, sizes and hashes).
    Returns [(path, name in the zip)]."""
    work = os.path.join(data, 'cache', 'work')
    found = [(os.path.join(work, 'manifest.json'), 'setup/conversion/manifest.json'),
             (os.path.join(work, 'recover', 'files.tsv'), 'setup/conversion/recovered_files.tsv')]
    runs = os.path.join(work, 'recover', 'runs')
    try:
        found += [(os.path.join(runs, n), 'setup/conversion/recover_' + n) for n in sorted(os.listdir(runs))
                  if re.match(r'^g\d+(\.first)?(\.log|\.unemitted\.tsv)$', n)]
    except OSError:
        pass
    return [(p, z) for p, z in found if os.path.isfile(p)]


def cmd_logs(a):
    """"Zip my logs": the last LOGS_SESSIONS play sessions and the newest setup log as one zip at --out, to send with
    a report. The zip stays under LOGS_MAX_BYTES: when it would not, the oldest sessions are left out one by one (and
    said: dropped). Reads the logs only."""
    import zipfile, io
    logs = os.path.join(a.data, 'logs')
    sessions = log_sessions(a.data)[:LOGS_SESSIONS]
    always = []
    try:
        builds = sorted(n for n in os.listdir(logs) if re.match(r'^build_\d{8}_\d{6}\.log$', n))
        always += [(os.path.join(logs, n), 'setup/' + n) for n in builds[-2:]]          # the newest setup, and the one before
    except OSError:
        pass
    for p, z in ((os.path.join(H.locallow_dir(), 'recomp_settings.json'), 'recomp_settings.json'),
                 # the PSVR2 extras' own log (and the run before): why the PSVR2 tab is or is not there
                 (os.path.join(H.locallow_dir(), 'psvr2_log.txt'), 'psvr2_log.txt'),
                 (os.path.join(H.locallow_dir(), 'psvr2_log_prev.txt'), 'psvr2_log_prev.txt'),
                 (os.path.join(a.data, 'setup.json'), 'setup.json')):
        if os.path.isfile(p):
            always.append((p, z))
    always += M.log_files(a.data)                                  # BepInEx's LogOutput.log, when mods were used
    always += conversion_files(a.data)                             # how the conversion went (issue 8)
    repairs = patch_log_summary(os.path.join(a.data, 'cache', 'work', 'patch', 'patch.log'))
    rel = release_here()
    limit = a.max_bytes or LOGS_MAX_BYTES
    gpu_mem = {id(s): graphics_memory_about(s['files']) for s in sessions}     # read once, not per zip attempt
    drv_err = {id(s): driver_errors_about(s['files']) for s in sessions}
    try:                                       # the PC VR apps' own recent logs, scrubbed (vr_logs.py)
        vr_files, vr_list = VL.collect(a.data)
    except Exception as e:                     # never a reason not to zip the game's own logs
        vr_files, vr_list = [], f'The PC VR apps\' logs were not collected: {e.__class__.__name__}\n'

    def build(keep, tail=None, vr=True):
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            about = [f'RETUBED {rel.get("version", "?")} for game build {H.SUPPORTED.get("build") or "?"} '
                     f'({H.SUPPORTED.get("version_name") or "?"})',
                     f'Zipped {time.strftime("%Y-%m-%d %H:%M:%S")}',
                     f'Play sessions in this zip: {len(keep)} (the last {LOGS_SESSIONS} are taken; '
                     f'{len(sessions) - len(keep)} left out to stay under {limit // 1000000} MB)', '']
            about += MM.about_lines(a.data) + ['']
            about += [VL.about_line(vr_files) if vr else 'VR app logs: left out to stay under the size limit', '']
            for i, s in enumerate(keep, 1):
                about.append(f'session {i}: started {time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(s["when"]))}')
                if gpu_mem.get(id(s)):
                    about.append(gpu_mem[id(s)])
                if drv_err.get(id(s)):
                    about.append(drv_err[id(s)])
                for p, name in s['files']:
                    about.append(f'    {name}' + (' (shortened: see its "shortened for the zip" line)' if trimmed(p, name, tail) else ''))
            z.writestr('about.txt', '\n'.join(about) + '\n')
            for p, name in always:
                try:
                    z.write(p, name)
                except OSError:
                    pass
            if repairs:
                z.writestr('setup/conversion/patch_summary.log', repairs)
            if vr:
                z.writestr(VL.ZIP_DIR + 'list.txt', vr_list)
                for name, blob in vr_files:
                    z.writestr(name, blob)
            for i, s in enumerate(keep, 1):
                folder = f'session {i} ({time.strftime("%Y-%m-%d %H.%M", time.localtime(s["when"]))})/'
                for p, name in s['files']:
                    try:
                        add_log(z, p, folder + name, tail)
                    except OSError:
                        pass
        return buf.getvalue()

    keep = list(sessions)
    blob = build(keep)
    while len(blob) >= limit and len(keep) > 1:
        keep.pop()                                   # the oldest of what is left
        blob = build(keep)
    tail = None
    for tail in DEBUG_TAILS if len(blob) >= limit else ():
        blob = build(keep, tail)                     # the newest session's debug log, shortened: never dropped whole
        if len(blob) < limit:
            break
    vr = True
    if len(blob) >= limit and vr_files:
        vr = False                                   # the game's own logs come first
        blob = build(keep, tail, vr=False)
    if len(blob) >= limit:
        return result(False, lines=[T('logs_too_large', mb=limit // 1000000)])
    try:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, 'wb') as f:
            f.write(blob)
    except OSError as e:
        return result(False, lines=[T('logs_not_written', error=e)])
    line(f'logs: {len(keep)} of {len(sessions)} sessions, {len(blob)} bytes -> {a.out}')
    return result(True, path=os.path.abspath(a.out), size=len(blob), sessions=len(keep), found=len(sessions),
                  dropped=len(sessions) - len(keep), wanted=LOGS_SESSIONS, limit_mb=limit // 1000000,
                  vr_logs=len(vr_files) if vr else 0,
                  trimmed=any(trimmed(p, n, tail) for s in keep for p, n in s['files']))


# Play (Debug) sessions (rl_debug.py): <data>\logs\debug\debug_<stamp>.log (the game's), _system.txt and _gpu.csv
DEBUG_TAILS = (8 << 20, 4 << 20, 2 << 20, 1 << 20, 256 << 10)     # how much of a debug log's end is kept, tried in turn
DEBUG_KEEP = re.compile(rb'^\d\d:\d\d:\d\d\.\d{3} f-?\d+ (STALL|EV|SLOW|SHOT|ESHOT|HIT|DMG|DIE|XR|WRN|ERR|EXC|AST|CAP) ')
DEBUG_HEADER_END = b'=== end of header ==='


DEBUG_VIEWS = 10            # the game's pictures of its view (RecompDebugView.cs: at most so many a session)
DEBUG_VIEW_MAX = 2 << 20    # one of them is about 100 KB; anything far larger is not one of the game's


def debug_files(logs, stamp):
    out = []
    for n in (f'debug_{stamp}.log', f'debug_{stamp}_system.txt', f'debug_{stamp}_gpu.csv', f'debug_{stamp}_gpu_engine.csv'):
        p = os.path.join(logs, 'debug', n)
        if os.path.isfile(p):
            out.append((p, 'debug/' + n))
    # the game's own pictures of its view (a few a session, the scene from the player's head)
    for i in range(1, DEBUG_VIEWS + 1):
        p = os.path.join(logs, 'debug', f'debug_{stamp}_view{i}.jpg')
        if os.path.isfile(p) and os.path.getsize(p) <= DEBUG_VIEW_MAX:
            out.append((p, f'debug/debug_{stamp}_view{i}.jpg'))
    # stall snapshots (rl_debug.py): small ones go along; what each thread was in is in the system file anyway
    for i in range(1, 9):
        p = os.path.join(logs, 'debug', f'debug_{stamp}_stall{i}.dmp')
        if os.path.isfile(p) and os.path.getsize(p) <= CRASH_DUMP_MAX:
            out.append((p, f'debug/debug_{stamp}_stall{i}.dmp'))
    return out


def trimmed(path, name, tail):
    """is this file the game's debug log, and too large to go into the zip whole with this tail?"""
    try:
        return bool(tail) and re.search(r'debug/debug_\d{8}_\d{6}\.log$', name) is not None and os.path.getsize(path) > 2 * tail
    except OSError:
        return False


def trim_debug_log(path, tail):
    """A debug log too large for the zip, shortened: its header, then every stall, event, slow frame, error, and
    exception line of the part that is cut, and its warning and shot lines (each with its stack trace lines; warnings
    and shots have their own budget of twice the tail, the newest kept, so that a flood of them never pushes out a
    stall), then the last `tail` bytes whole. A line says what was cut."""
    import collections
    size = os.path.getsize(path)
    cut_at = size - tail
    head = []
    kept = {True: collections.deque(), False: collections.deque()}        # True: stalls, events, errors
    budget, used, dropped = {True: 8 * tail, False: 2 * tail}, {True: 0, False: 0}, {True: 0, False: 0}
    cut_lines, seq, entry = 0, 0, None
    with open(path, 'rb') as f:
        for ln in f:
            head.append(ln)
            if ln.startswith(DEBUG_HEADER_END) or sum(map(len, head)) > (1 << 20):
                break
        while f.tell() < cut_at:
            ln = f.readline()
            if not ln:
                break
            if ln.startswith(b'    | '):
                if entry is not None:
                    entry[1].append(ln)
                    used[entry[2]] += len(ln)
                else:
                    cut_lines += 1
                continue
            m = DEBUG_KEEP.match(ln)
            if not m:
                entry = None
                cut_lines += 1
                continue
            high = m.group(1) not in (b'WRN', b'SHOT')
            seq += 1
            entry = (seq, [ln], high)
            kept[high].append(entry)
            used[high] += len(ln)
            while used[high] > budget[high] and len(kept[high]) > 1:
                old = kept[high].popleft()
                used[high] -= sum(map(len, old[1]))
                dropped[high] += 1
        rest = f.read()                               # from the first whole line at or after cut_at
    lines = b''.join(b''.join(e[1]) for e in sorted(list(kept[True]) + list(kept[False])))
    more = ''.join(f', and the {n} oldest {what} lines too (over their budget)' for n, what in
                   ((dropped[False], 'warning and shot'), (dropped[True], 'stall, event, and error')) if n)
    note = (f'--- shortened for the zip (RETUBED "Zip my logs"): {cut_lines} heartbeat and message lines of the middle were '
            f'cut{more}; every other stall, event, slow frame, shot, warning, and error line of that part follows, then the '
            f'last {len(rest) >> 10} KB whole ---\n').encode()
    return b''.join(head) + note + lines + b'--- the end of the log, whole ---\n' + rest


def add_log(z, path, name, tail):
    if trimmed(path, name, tail):
        z.writestr(name, trim_debug_log(path, tail))
    else:
        z.write(path, name)


# ------------------------------------------------------------------------------------------- the pre-order pack
def addons_dir(data):
    """where RETUBED keeps add-on files that were found later or chosen by hand (rl_build.py names it to the build)"""
    return os.path.join(data, 'addons')


def cmd_addons(a):
    """The pre-order pack for someone whose game files came without it.
    Options > "Look for the pre-order pack": looks in Venture and on the connected Quest for the add-on files
    (headset.ADDONS) the game here would be built without, and copies them into <data>\\addons (checked by SHA-256;
    the game files, Venture's and the Quest's are only read).
    --file PATH ("Browse this PC..."): that file in place of looking; also before the game files are here.
    rebuild: the game here is built without what is there now, so "build" adds it (minutes: only the changed parts)."""
    setup = FR.Setup(a.data)
    hook_headset()
    files = files_now(setup, build_state(a.data)[1])
    content = files[1] if files else None
    kept = addons_dir(a.data)
    stamp = RB.load_json(os.path.join(a.data, 'game', RB.STAMP), {}) or {}
    built = sorted(x[0] for x in (stamp.get('addons') or []))
    new, looked = [], []

    def missing():
        return [n for n in sorted(H.ADDONS) if n not in H.addons_beside(content, kept)]

    def take(name, src, where, pull=None):
        """a candidate file -> <data>/addons when it is the add-on of this game build"""
        os.makedirs(kept, exist_ok=True)
        tmp = os.path.join(kept, name + '.part')
        try:
            pull(tmp) if pull else shutil.copyfile(src, tmp)
            if H.sha256_file(tmp) != H.ADDONS[name]['sha256']:
                line(f'{name} {where}: another version than this RETUBED converts, left out')
                return False
            os.replace(tmp, os.path.join(kept, name))
            new.append(H.ADDONS[name]['label'])
            return True
        finally:
            if os.path.exists(tmp):
                os.remove(tmp)

    if a.file:
        name = os.path.basename(a.file).lower()
        if name not in H.ADDONS or not os.path.isfile(a.file):
            return result(False, lines=[T('dlc_wrong_file', file=a.file, names=', '.join(sorted(H.ADDONS)))])
        try:
            if not take(name, a.file, 'chosen', None):
                return result(False, lines=[T('dlc_other_version', build=H.SUPPORTED.get('build') or '?')])
        except OSError as e:
            return result(False, lines=[T('dlc_not_copied', error=e)])
    elif not files:
        return result(False, need_files=True, lines=[T('dlc_no_files'), T('dlc_no_files_hint')])
    else:
        if missing():                                   # Venture on this PC
            try:
                vcontent = H.venture_game_files()[1]
                vhave = H.addons_beside(vcontent) if vcontent else {}
                for n in missing():
                    if n in vhave:
                        take(n, vhave[n], 'in Venture')
                looked.append(T('dlc_in_venture') if vhave else T('dlc_not_in_venture') if vcontent
                              else T('dlc_no_venture_game'))
            except OSError as e:
                line(f'Venture could not be read: {e}')
                looked.append(T('dlc_venture_unreadable'))
        if missing():                                   # the connected Quest
            try:
                progress('Looking for your Quest...')
                adb, dev = H.connect(FR.headset_args(adb=getattr(a, 'adb', None)), quiet=True)
                remote_content = H.find_content(adb)
                found = False
                for n in missing():
                    remote = (remote_content.rsplit('/', 1)[0] + '/' + n) if remote_content else None
                    if remote and adb.exists(remote):
                        found = True
                        progress('Copying ' + H.ADDONS[n]['label'] + ' from your Quest...')
                        take(n, None, 'on the Quest', lambda tmp, r=remote, n=n: adb.pull(r, tmp, adb.size(r), H.ADDONS[n]['label']))
                looked.append(T('dlc_on_quest') if found else T('dlc_not_on_quest'))
            except H.Fail as e:
                looked.append(e.lines[0].strip() if e.lines else T('dlc_quest_unconnected'))
            except OSError as e:
                line(f'Quest copy failed: {e}')
                looked.append(T('dlc_quest_not_copied'))
            finally:
                H.Adb.stop_started_server()
    now = sorted(H.addons_beside(content, kept))
    line(f'add-ons for {content}: {now}; built with {built}; new {new}; {" ".join(looked)}')
    return result(True, have=[H.ADDONS[n]['label'] for n in now], new=new,
                  rebuild=bool(files) and build_state(a.data)[0] and now != built, lines=looked)


# ------------------------------------------------------------------------------------------------- the build
def cmd_build(a):
    setup = FR.Setup(a.data)
    if a.apk and a.content:
        apk, content = a.apk, a.content
    else:
        files = files_now(setup, build_state(a.data)[1])
        if not files:
            return result(False, RB.EXIT['wrong_input'], need_files=True,
                          lines=[T('build_no_files')])
        apk, content = files[:2]
    try:
        os.remove(os.path.join(a.data, 'update', U.ACCEPTED))      # said once
    except OSError:
        pass
    cmd = [sys.executable, '-E', '-s', FR.RL_BUILD, '--apk=' + apk, '--data=' + content, '--install', FR.APP,
           '--datadir', a.data] + (['--any-build'] if a.any_build else [])
    env = {k: v for k, v in os.environ.items() if k.upper() not in ('RECOMPLAUNCHER', 'RECOMPLAUNCHER_DATA')}
    line(f'Building from {apk}', f'and {content}')
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                         encoding='utf-8', errors='replace', env=env, cwd=FR.APP if os.path.isdir(FR.APP) else None,
                         creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    wrong, said, wrong_build = [], [], None
    try:
        for ln in p.stdout:
            ln = ln.rstrip('\r\n')
            m = re.match(r'^progress ([0-9.]+) (.*)$', ln)
            if m:
                progress(m.group(2), int(float(m.group(1)) * 100))
                continue
            m = re.match(r'^wrong-build (\d+) (.*)$', ln)       # another build of the game: the window offers the bypass
            if m:
                wrong_build = {'code': int(m.group(1)), 'name': m.group(2).strip()}
                continue
            m = re.match(r'^wrong-input (\S+) (.*)$', ln)
            if m:
                wrong.append(f'{FR.INPUT_LABEL.get(m.group(1), m.group(1))}: {FR.plain(m.group(2))}')
                continue
            if ln.strip():
                said.append(FR.plain(ln).strip())
                line(said[-1])
        rc = p.wait()
    finally:
        RB.kill_tree(p)
        p.stdout.close()
    if rc == RB.EXIT['ok']:
        return result(True)
    if rc == RB.EXIT['busy']:           # another build took the lock between the look in main and this one's start
        return busy_result()
    if rc == RB.EXIT['wrong_input'] and wrong:
        setup.save_state(files=None)
        # apk / content: the files that were refused, for the window's bypass (build --any-build --apk --content)
        return result(False, rc, need_files=True, lines=wrong, wrong_build=wrong_build, apk=apk, content=content)
    return result(False, rc, log=FR.newest_log(a.data),
                  lines=said[-3:] or [T('build_code', code=rc)])


# ------------------------------------------------------------------------------------------------- a newer RETUBED
def feed_of(a):
    return a.feed or os.environ.get('RETUBED_UPDATE_FEED') or U.FEED.format(repo=U.REPO)


def cmd_check(a):
    try:
        offer = U.find_offer(feed_of(a))
    except U.Stop as e:
        return result(False, lines=[str(e)])
    now = time.time()
    U.save_settings(a.data, last_check=now)
    path = os.path.join(a.data, 'update', U.OFFER)
    have = U.here_now(FR.APP)
    if offer and U.newer(offer, have):
        U.write_json(path, dict(offer, found=now))
        return result(True, offer=U.offer_view(offer, have), last_check=now)
    if os.path.exists(path):
        os.remove(path)
    return result(True, offer=None, last_check=now, lines=[T('newest', version=have.get('version', '?'))])


def cmd_update(a):
    said = []

    def say(*lines):
        for ln in lines:
            if str(ln).strip():
                said.append(str(ln).strip())
        line(*lines)
    U.say = say
    U.show_progress = lambda text, end=False: progress(text)
    ns = argparse.Namespace(app=FR.APP, data=a.data, zip=a.zip, feed=feed_of(a), yes=True, accepted=True, full=False)
    try:
        code = U.run(ns)
    except U.Stop as e:
        line(str(e))
        return result(False, U.EXIT_FAILED, lines=[str(e)])
    if code == U.EXIT_STAGED:
        return result(True, code, staged=True)
    return result(True, code, staged=False, lines=said[-1:] or ['Nothing to do.'])


# ------------------------------------------------------------------------------------------------- mods
def mods_result(ok, data, **kw):
    """a mods command's result: the status block and the list"""
    rows = MM.list_mods(data)
    return result(ok, mods=MM.view(data, rows), items=rows, **kw)


def cmd_mods(a):
    """The window's Mods page (modman.py; mods.py for the switch itself).
    on: BepInEx is downloaded from its release page the first time (checked against its pin) and unpacked into
    <data>\\mods; mods stay off when that does not work. off: the state says so, RETUBED's winhttp.dll leaves the game
    folder, and the Quest mods' modules leave its content; BepInEx and every mod stay for later.
    list, install, uninstall, enable, disable, kind, prepare: see the top of this file."""
    data, args = a.data, list(a.args or [])
    if a.state in ('on', 'off') and args:
        return result(False, lines=[f'mods {a.state} takes no more arguments.'])
    if a.state == 'off':
        removed = MM.switch_off(data)
        line(f'mods off; winhttp.dll removed from the game folder: {removed}')
        return mods_result(True, data)
    if a.state == 'on':
        progress(MM.T('progress_getting_bepinex', version=M.PIN['version']))
        try:
            got = M.enable(data, a.source, lambda done, total: progress(
                MM.T('progress_downloading_bepinex', version=M.PIN['version']),
                int(min(done, total) * 100 / total) if total else None))
        except M.Stop as e:
            line(str(e) + (f' ({e.__cause__.__class__.__name__}: {e.__cause__})' if e.__cause__ else ''))
            return mods_result(False, data, lines=[str(e)])
        line(f'mods on: BepInEx {M.PIN["version"]} in {M.bepinex_dir(data)}'
             + (f', downloaded from {M.source_of(a.source)}' if got['downloaded'] else ', already here')
             + ('; BepInEx.cfg written' if got['config'] else ''))
        return mods_result(True, data, downloaded=got['downloaded'])
    if a.state == 'list':
        return mods_result(True, data)
    if a.state == 'kind':
        return result(True, files=[MM.what(p) for p in args], mods=MM.view(data))
    if a.state == 'install':
        if not args:
            return result(False, lines=['Name the mod files to install.'])
        ids, said, ok, refused = [], [], True, 0
        for n, path in enumerate(args, 1):
            name = os.path.basename(path.rstrip('\\/'))
            what = MM.T('progress_installing_n', file=name, n=n, total=len(args)) if len(args) > 1 else \
                MM.T('progress_installing', file=name)
            progress(what + '...')
            got = MM.install(data, path, lambda done, total, what=what: progress(
                what, int(min(done, total) * 100 / total) if total else None))
            ids += got['ids']
            said += got['lines']
            ok = ok and got['ok']
            refused += 0 if got['ok'] else 1
            line(*got['lines'])
        # refused: how many files were not installed (the window's one-line summary counts them)
        return mods_result(ok, data, installed=ids, lines=said, refused=refused)
    if a.state in ('uninstall', 'enable', 'disable'):
        if len(args) != 1:
            return result(False, lines=[f'mods {a.state} takes one mod id.'])
        try:
            got = MM.uninstall(data, args[0], a.drop_settings) if a.state == 'uninstall' else \
                MM.set_enabled(data, args[0], a.state == 'enable')
        except MM.Refuse as e:
            line(str(e))
            return mods_result(False, data, lines=[str(e)])
        line(got['line'])
        return mods_result(True, data, id=got['id'], lines=[got['line']])
    if a.state in ('move', 'option'):
        want = (2, ('up', 'down')) if a.state == 'move' else (3, ('on', 'off'))
        if len(args) != want[0] or args[-1] not in want[1]:
            return result(False, lines=[f'mods {a.state} takes: ID ' + ('up|down' if a.state == 'move' else 'OPTION on|off') + '.'])
        try:
            got = MM.move(data, args[0], args[1]) if a.state == 'move' else MM.set_option(data, args[0], args[1], args[2] == 'on')
        except MM.Refuse as e:
            line(str(e))
            return mods_result(False, data, lines=[str(e)])
        line(got['line'])
        return mods_result(True, data, id=got['id'], lines=[got['line']])
    if a.state == 'console':
        if len(args) != 1 or args[0] not in ('on', 'off'):
            return result(False, lines=['mods console takes on|off.'])
        try:
            M.set_console(data, args[0] == 'on')
        except OSError as e:
            line(f'BepInEx.cfg not changed: {e}')
            return mods_result(False, data, lines=[MM.T('settings_not_saved', why=e.strerror or e.__class__.__name__)])
        line(MM.T('console_on' if args[0] == 'on' else 'console_off'))
        return mods_result(True, data)
    if a.state == 'settings':
        # settings ID: the plugin's settings (the Settings view); settings ID CHANGES: the changed values saved, CHANGES
        # base64 of [[ref, value], ...] JSON, or @FILE holding it (the file is deleted once read)
        if len(args) not in (1, 2):
            return result(False, lines=['mods settings takes: ID [CHANGES].'])
        running = bool(H.game_running())
        try:
            if len(args) == 1:
                return result(True, settings=MM.settings(data, args[0], running))
            blob = args[1]
            if blob.startswith('@'):
                try:
                    with open(blob[1:], encoding='utf-8') as f:
                        blob = f.read(8 << 20)
                    os.remove(args[1][1:])
                except OSError:
                    raise MM.Refuse(MM.T('settings_bad_request'))
            got = MM.save_settings(data, args[0], MM.read_changes(blob), running)
        except MM.Refuse as e:
            line(str(e))
            return result(False, lines=[str(e)])
        line(got['line'] + (f' ({got["written"]} value(s) written'
                            + (f', {got["missing"]} no longer in the file' if got['missing'] else '') + ')'))
        return mods_result(True, data, id=got['id'], lines=[got['line']])
    if a.state in ('update', 'undo', 'notes', 'auto', 'autoupdate', 'check'):
        return cmd_mod_updates(a, data, args)
    if a.state == 'browse':
        return cmd_mod_browse(data, args)
    if a.state == 'prepare':
        progress(MM.T('progress_preparing'))
        got = MM.prepare(data, progress=lambda pct, text: progress(text, pct), log=line)
        q = got['quest']
        return mods_result(got['ok'], data, modules=len(q.get('modules') or []), compiled=bool(q.get('compiled')),
                           lines=q.get('problems') or [])
    return result(False, lines=[f'Unknown mods command: {a.state}.'])


def cmd_mod_updates(a, data, args):
    """Updates from a mod's GitHub repository (modupdate.py):
      update ID | all   the offered version of one mod (or of every mod that has one) installed now; refused while the
                        game runs. "updated": the row ids of the mods updated
      undo ID           the version the last update replaced, back in place (it is then not installed by itself again)
      notes ID          the offered release's notes, plain text: "notes"
      auto on|off       "Update mods automatically"
      autoupdate        what the window runs when it opens with that on: every offer installed, none while the game runs;
                        "updated": the names with their versions, for the main page
      check [--force]   look now, quietly (the window never runs this: a look runs by itself in the background)"""
    running = bool(H.game_running())
    if a.state == 'auto':
        if len(args) != 1 or args[0] not in ('on', 'off'):
            return result(False, lines=['mods auto takes on|off.'])
        MU.set_auto(data, args[0] == 'on')
        line(MM.T('auto_on' if args[0] == 'on' else 'auto_off'))
        return mods_result(True, data)
    if a.state == 'check':
        n = MU.check(data, force=a.force, say=line)
        return mods_result(True, data, requests=n)
    if a.state == 'notes':
        if len(args) != 1:
            return result(False, lines=['mods notes takes one mod id.'])
        try:
            row = MM.find(data, args[0])
        except MM.Refuse as e:
            return result(False, lines=[str(e)])
        u = row.get('update') or {}
        return result(True, id=row['id'], version=u.get('version'), notes=u.get('notes') or '')
    if a.state == 'undo':
        if len(args) != 1:
            return result(False, lines=['mods undo takes one mod id.'])
        if running:
            return mods_result(False, data, lines=[MM.T('update_running')])
        try:
            key = MU.key_of(data, args[0])
        except MM.Refuse as e:
            return mods_result(False, data, lines=[str(e)])
        got = MU.undo(data, key)
        line(got['line'])
        return mods_result(got['ok'], data, lines=[got['line']])

    def step(n, total, name):
        what = MM.T('progress_updating_n', name=name, n=n, total=total) if total > 1 else MM.T('progress_updating', name=name)
        progress(what + '...')
        return lambda done, size: progress(what, int(min(done, size) * 100 / size) if size else None)

    if a.state == 'update' and len(args) == 1 and args[0] != 'all':
        try:
            row = MM.find(data, args[0])
        except MM.Refuse as e:
            return mods_result(False, data, lines=[str(e)])
        got = MU.update_mod(data, row['group'], progress=step(1, 1, row['name']), running=running, say=line)
        line(got['line'])
        return mods_result(got['ok'], data, updated=[row['id']] if got['ok'] else [], lines=[got['line']])
    if a.state == 'update' and args != ['all']:
        return result(False, lines=['mods update takes one mod id, or all.'])
    automatic = a.state == 'autoupdate'
    if automatic and (running or not MU.auto_on(data)):
        return mods_result(True, data, updated=[], lines=[])
    names = {}
    for r in MM.list_mods(data):
        names.setdefault(r['group'], r['name'])
    got = MU.update_all(data, running=running, automatic=automatic, say=line, progress=step)
    done_names, lines = [], []
    for res in got['results']:
        line(res['line'])
        lines.append(res['line'])
        if res['ok']:
            done_names.append(f'{names.get(res["key"], res["key"])} {MM._vtext(res.get("version"))}'.strip())
    if automatic:
        # the main page says what was updated; a refusal waits on the Mods page (its row says why)
        return mods_result(True, data, updated=done_names, lines=lines)
    return mods_result(got['ok'], data, updated=done_names, lines=lines)


def cmd_mod_browse(data, args):
    """The mod list (modbrowse.py):
      browse              the list, read from the network now (the window runs it when the player opens the list or
                          presses Refresh): "browse" {state, line, running, items}
      browse install ID   that mod, with what it needs first, installed as mods install installs a file; refused while
                          the game runs. "installed": the row ids, "browse": the list again (from the copy read last)"""
    running = bool(H.game_running())
    here = str(release_here().get('version') or '').strip() or None
    build = H.SUPPORTED.get('build') or None
    if not args:
        rows = MM.list_mods(data)
        v = MB.view(data, rows, fetch_now=True, here=here, build=build, running=running, say=line)
        return result(True, browse=v, mods=MM.view(data, rows))
    if len(args) != 2 or args[0] != 'install':
        return result(False, lines=['mods browse takes nothing, or install ID.'])

    def step(n, total, name):
        what = MM.T('progress_installing_n', file=name, n=n, total=total) if total > 1 else \
            MM.T('progress_installing', file=name)
        progress(what + '...')
        return lambda done, size: progress(what, int(min(done, size) * 100 / size) if size else None)

    got = MB.install(data, args[1], progress=step, here=here, build=build, running=running, say=line)
    line(*got['lines'])
    rows = MM.list_mods(data)
    v = MB.view(data, rows, fetch_now=False, here=here, build=build, running=running, say=line)
    return result(got['ok'], mods=MM.view(data, rows), items=rows, browse=v, installed=got['ids'],
                  lines=got['lines'], outcome=got['code'])


# ------------------------------------------------------------------------------------------------- main
def parser():
    ap = argparse.ArgumentParser(prog='gui.py', description=__doc__.split('\n')[0])
    sub = ap.add_subparsers(dest='cmd', required=True)

    def add(name, fn, **kw):
        p = sub.add_parser(name, **kw)
        p.set_defaults(fn=fn)
        p.add_argument('--data', help='the data folder (default: recompdata next to RETUBED.exe)')
        p.add_argument('--updates', choices=('on', 'off'), help='look for a newer RETUBED by itself, or not')
        p.add_argument('--addons', choices=('on', 'off'), help='import the pre-order pack with the game, or leave it out')
        return p
    add('status', cmd_status).add_argument('--start', action='store_true')
    p = add('quest', cmd_quest)
    p.add_argument('--saves', action='store_true')
    p.add_argument('--adb', help='tests: this adb')
    p.add_argument('--any-build', action='store_true', help='copy the game files even when the game is another build')
    add('venture', cmd_venture).add_argument('--saves', action='store_true')
    add('venture-look', cmd_venture_look)
    p = add('logs', cmd_logs)
    p.add_argument('--out', required=True, help='the zip to write')
    p.add_argument('--max-bytes', type=int, help='tests: another size limit')
    p = add('addons', cmd_addons)
    p.add_argument('--adb', help='tests: this adb')
    p.add_argument('--file', help='the pre-order pack file chosen on this PC')
    p = add('pick', cmd_pick)
    p.add_argument('--path', action='append', required=True)
    p.add_argument('--saves', action='store_true')
    p = add('build', cmd_build)
    p.add_argument('--apk')
    p.add_argument('--content')
    p.add_argument('--any-build', action='store_true', help='build from another build of the game (unsupported)')
    p = add('update', cmd_update)
    p.add_argument('--zip')
    p.add_argument('--feed', help='tests: the address of the list of releases')
    add('check', cmd_check).add_argument('--feed')
    add('set', cmd_set)
    p = add('mods', cmd_mods)
    p.add_argument('state', choices=('on', 'off', 'list', 'install', 'uninstall', 'enable', 'disable', 'move', 'option', 'kind',
                                     'prepare', 'console', 'settings', 'update', 'undo', 'notes', 'auto', 'autoupdate',
                                     'check', 'browse'))
    p.add_argument('args', nargs='*', help='install, kind: files; uninstall, enable, disable: a mod id; move: ID up|down; '
                                           'option: ID OPTION on|off; console: on|off; settings: ID [CHANGES]; '
                                           'browse: nothing, or install ID')
    p.add_argument('--source', help='tests: another address or a local file for the BepInEx zip')
    p.add_argument('--drop-settings', action='store_true', help="uninstall: the plugin's settings file goes too")
    p.add_argument('--force', action='store_true', help='check: every mod now')
    return ap


def main(argv=None):
    for s in (sys.stdout, sys.stderr):
        try:
            s.reconfigure(encoding='utf-8', errors='replace')
        except (AttributeError, ValueError):
            pass
    a = parser().parse_args(sys.argv[1:] if argv is None else argv)
    a.data = os.path.abspath(a.data or H.data_dir() or os.path.join(FR.TOP, 'recompdata'))
    lock = RB.SetupLock(a.data)
    try:
        # before anything is written (the --addons and --updates choices included): refused at once when busy
        if a.cmd == 'build' and RB.setup_busy(a.data):
            return busy_result()
        if a.cmd in LOCKED and a.cmd != 'build' and not lock.acquire():
            return busy_result()
        addons_choice(a.data, getattr(a, 'addons', None))
        if a.cmd not in ('status', 'set'):
            apply_setting(a)
        return a.fn(a)
    except KeyboardInterrupt:
        return result(False, RB.EXIT['stopped'], lines=[T('stopped')])
    except Exception as e:  # noqa: BLE001
        import traceback
        lines = [T('unexpected', error=f'{e.__class__.__name__}, {e}')]
        try:
            os.makedirs(os.path.join(a.data, 'logs'), exist_ok=True)
            p = os.path.join(a.data, 'logs', 'window_' + time.strftime('%Y%m%d_%H%M%S') + '.log')
            with open(p, 'w', encoding='utf-8') as f:
                f.write(traceback.format_exc())
            lines.append(T('unexpected_report', path=p))
        except OSError:
            pass
        line(*lines)
        return result(False, 1, lines=lines)
    finally:
        lock.release()


if __name__ == '__main__':
    sys.exit(main())
