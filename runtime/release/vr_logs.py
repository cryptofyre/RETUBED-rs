"""The PC VR apps' own recent logs, for "Zip my logs" (gui.py cmd_logs): SteamVR, Virtual Desktop (its streamer and
its OpenXR runtime), and the Quest Link PC app's service. Reads only. Nothing is uploaded: the files go into the zip
the player saves on their own PC.

Where each one keeps its logs (Windows):
  SteamVR          <Steam>\\logs: vrserver.txt, vrcompositor.txt, vrmonitor.txt, vrclient_<program>.txt (and their
                   .previous.txt). Steam's folder from the registry (HKCU Software\\Valve\\Steam SteamPath, else HKLM
                   SOFTWARE\\WOW6432Node\\Valve\\Steam or SOFTWARE\\Valve\\Steam InstallPath), never a fixed drive.
                   vrclient_ logs: only RETUBED's own and SteamVR's own programs (STEAMVR_OWN): another game's is
                   that game's business and is left out, counted in list.txt but not named.
  Virtual Desktop  %ProgramData%\\Virtual Desktop: OpenXR.log (its OpenXR runtime, rewritten at every VR app's start)
                   and the streamer's *Log*.txt files.
  Quest Link       %LOCALAPPDATA%\\Oculus: the service's logs (Service_*.txt, OVRServer*.txt, OVRServiceLauncher*.txt).
                   The PC app's own window log (OculusClient_*.txt) is left out: it is about the account and the store,
                   not the headset.
Rules: only files directly in those folders (no subfolders, no links leaving them), changed in the last RECENT_DAYS,
at most PER_APP of each app (the newest), each at most FILE_CAP (the end of a larger one, from a whole line), at most
TOTAL_CAP in all. Every taken file is scrubbed (scrub): the Windows user folder and user name, the PC's name, e-mail
addresses, account and device numbers (15 to 20 digits, Steam's [U:1:n]), sign-in tokens and passwords, and public
IP addresses (the home network's own addresses stay: they say which device is which). list.txt says what was taken,
what was left out, and which folders were not found.

Under Wine or Proton (Linux, Steam Deck) SteamVR is the Linux host's own program and writes to the host's Steam folder,
not to the prefix this program sees as Windows: <Steam>/logs, Steam's folder from STEAM_COMPAT_CLIENT_INSTALL_PATH (set
for a game started through Steam), else the usual places below HOME (LINUX_STEAM). The host's root is drive Z: there
(host_path). When such a folder is there it is the SteamVR source, and the Linux user's name goes the way the Windows
one does (scrub).

RETUBED_VR_LOGS (tests): a folder that stands in for this PC: <it>\\Steam\\logs, <it>\\ProgramData\\Virtual Desktop and
<it>\\LocalAppData\\Oculus. RETUBED_HOST_ROOT (tests): a folder that stands in for drive Z:, the Linux host's root.
"""
import os
import re
import stat
import time

RECENT_DAYS = 2
FILE_CAP = 1 << 20              # 1 MiB of a file's end
TOTAL_CAP = 6 << 20             # all of them together
PER_APP = 8
ZIP_DIR = 'vr apps/'

STEAM_NAMES = re.compile(r'^(vrserver|vrcompositor|vrmonitor|vrclient_.+?)(\.previous)?\.txt$', re.I)
VD_NAMES = re.compile(r'^(openxr.*\.log|[^.]*log[^.]*\.txt)$', re.I)
# SteamVR's own programs (vrclient_<program>.txt); VRChat and other games named vr... are not among them
STEAMVR_OWN = re.compile(r'^(vrcompositor|vrdashboard|vrmonitor|vrserver|vrstartup|vrpathreg|vrcmd|vrservice|'
                         r'vrprismhost|vrwebhelper(_\w+)?)$', re.I)
OTHER = "another program's"         # never named in list.txt: which games a player has is not ours to send
OCULUS_NAMES = re.compile(r'^(service|ovrserver|ovrservicelauncher)[^\\/]*\.txt$', re.I)


def _reg(hive_name, path, value):
    try:
        import winreg
        hive = getattr(winreg, hive_name)
        with winreg.OpenKey(hive, path) as k:
            v = winreg.QueryValueEx(k, value)[0]
            return v if isinstance(v, str) and v else None
    except (ImportError, OSError, AttributeError):
        return None


def steam_dir():
    """Steam's folder from the registry, or None"""
    for hive, path, value in (('HKEY_CURRENT_USER', r'Software\Valve\Steam', 'SteamPath'),
                              ('HKEY_LOCAL_MACHINE', r'SOFTWARE\WOW6432Node\Valve\Steam', 'InstallPath'),
                              ('HKEY_LOCAL_MACHINE', r'SOFTWARE\Valve\Steam', 'InstallPath')):
        v = _reg(hive, path, value)
        if v and os.path.isdir(v):
            return os.path.normpath(v)
    return None


# Steam's folder below the Linux user's home: the usual one, its two links, and Flatpak's
LINUX_STEAM = ('.local/share/Steam', '.steam/steam', '.steam/root', '.var/app/com.valvesoftware.Steam/.local/share/Steam')
HOST_WHERE = 'Steam/logs on the Linux host'


def host_path(unix, env=None):
    """an absolute path of the Linux host as this program sees it under Wine or Proton (the host's root is drive Z:),
    or None for anything else"""
    env = os.environ if env is None else env
    if not isinstance(unix, str) or not unix.startswith('/') or unix.startswith('//') or '\\' in unix:
        return None
    parts = [x for x in unix.split('/') if x]
    if not parts or any(x in ('.', '..') for x in parts):
        return None
    return os.path.join(env.get('RETUBED_HOST_ROOT') or 'Z:\\', *parts)


def host_home(env=None):
    """the Linux user's home folder as the host names it (/home/name), or None: HOME, else what Steam's own variables
    say (their paths start with it)"""
    env = os.environ if env is None else env
    for n in ('HOME', 'STEAM_COMPAT_CLIENT_INSTALL_PATH', 'STEAM_COMPAT_DATA_PATH', 'WINEPREFIX'):
        m = re.match(r'^(/home/[^/\\]+)(/|$)', env.get(n) or '')
        if m:
            return m.group(1)
    return None


def host_steam_logs(env=None):
    """under Wine or Proton: the logs folder of the Linux host's Steam, where SteamVR writes, or None"""
    env = os.environ if env is None else env
    places = [env.get('STEAM_COMPAT_CLIENT_INSTALL_PATH')]
    home = env.get('HOME') if (env.get('HOME') or '').startswith('/') else host_home(env)
    if home:
        places += [home.rstrip('/') + '/' + x for x in LINUX_STEAM]
    for unix in places:
        p = host_path(unix, env)
        if p and os.path.isdir(os.path.join(p, 'logs')):
            return os.path.join(p, 'logs')
    return None


def sources(env=None):
    """[(app name, folder in the zip, folder on this PC or None, name rule, what the folder is)]"""
    env = os.environ if env is None else env
    fake = env.get('RETUBED_VR_LOGS')
    if fake:
        steam = os.path.join(fake, 'Steam')
        program_data = os.path.join(fake, 'ProgramData')
        local = os.path.join(fake, 'LocalAppData')
    else:
        steam = steam_dir()
        program_data = env.get('ProgramData') or env.get('PROGRAMDATA')
        local = env.get('LOCALAPPDATA')
    host = host_steam_logs(env)
    return [
        ('SteamVR', 'steamvr', host or (os.path.join(steam, 'logs') if steam else None), STEAM_NAMES,
         HOST_WHERE if host else r'Steam\logs'),
        ('Virtual Desktop', 'virtual desktop', os.path.join(program_data, 'Virtual Desktop') if program_data else None,
         VD_NAMES, r'%ProgramData%\Virtual Desktop'),
        ('Quest Link', 'quest link', os.path.join(local, 'Oculus') if local else None, OCULUS_NAMES,
         r'%LOCALAPPDATA%\Oculus'),
    ]


def own_programs(data):
    """the game's program names (vrclient_<name>.txt is that program's SteamVR log)"""
    names = {'retubed'}
    try:
        for n in os.listdir(os.path.join(data, 'game')):
            if n.lower().endswith('.exe'):
                names.add(n[:-4].lower())
    except (OSError, TypeError):
        pass
    return names


def wanted(app, name, own):
    """None when a file of this name is taken, else why it is left out"""
    if app == 'SteamVR':
        m = STEAM_NAMES.match(name)
        if m and m.group(1).lower().startswith('vrclient_'):
            prog = m.group(1)[len('vrclient_'):].lower()
            if not (STEAMVR_OWN.match(prog) or prog in own or 'retubed' in prog):
                return OTHER
    return None


def safe_name(name):
    """a file name as it goes into the zip: plain characters only, never a path"""
    s = re.sub(r'[^A-Za-z0-9._ -]', '_', name).strip(' .') or 'log'
    return s[:100]


def _plain_file(folder, name):
    """the file's stat when it is an ordinary file directly in folder (no link, no junction, no device), else None"""
    p = os.path.join(folder, name)
    try:
        st = os.lstat(p)
    except OSError:
        return None
    if not stat.S_ISREG(st.st_mode) or getattr(st, 'st_file_attributes', 0) & 0x400:     # FILE_ATTRIBUTE_REPARSE_POINT
        return None
    try:
        if os.path.normcase(os.path.dirname(os.path.realpath(p))) != os.path.normcase(os.path.realpath(folder)):
            return None
    except OSError:
        return None
    return st


def read_tail(path, cap):
    """(bytes, cut): the whole file, or its last `cap` bytes from the first whole line"""
    with open(path, 'rb') as f:
        f.seek(0, os.SEEK_END)
        size = f.tell()
        if size <= cap:
            f.seek(0)
            return f.read(), False
        f.seek(size - cap)
        b = f.read(cap)
    nl = b.find(b'\n')
    return (b[nl + 1:] if 0 <= nl < len(b) - 1 else b), True


# ------------------------------------------------------------------------------------------- scrubbing
PRIVATE_IP = re.compile(r'^(10\.|127\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.|0\.|255\.)')
IPV4 = re.compile(r'(?<![\d.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![\d.])')
# bounded, and starting only where a run of such characters starts: a long line without @ stays linear
EMAIL = re.compile(r'(?<![A-Za-z0-9._%+-])[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9.-]{1,253}\.[A-Za-z]{2,24}')
LONG_ID = re.compile(r'(?<![\dA-Za-z])\d{15,20}(?![\dA-Za-z])')
STEAM3 = re.compile(r'\[U:1:\d+\]')
_SECRET_WORDS = (r'(?i)\b(access[_ ]?token|auth[_ ]?token|refresh[_ ]?token|token|password|passwd|secret|'
                 r'session[_ ]?ticket|ticket|authorization|bearer|cookie)')
# "token: value" / "token=value": any value; "token value": only a long value with a digit (not an ordinary word)
SECRET = re.compile(_SECRET_WORDS + r'(["\']?\s*[:=]\s*["\']?)([^\s"\',;)}\]]{4,})')
SECRET_SPACED = re.compile(_SECRET_WORDS + r'(\s+)((?=[^\s"\',;)}\]]*\d)[^\s"\',;)}\]]{16,})')
META_TOKEN = re.compile(r'\b(OC|FRL)[A-Za-z0-9|_\-]{12,}')


def scrub(text, env=None):
    """text with the player's personal details replaced (see the module's notes)"""
    env = os.environ if env is None else env
    home = env.get('USERPROFILE') or ''
    if len(home) > 3:
        for form in {home, home.replace('\\', '/'), home.replace('\\', '\\\\')}:
            text = re.sub(re.escape(form), lambda m: '%USERPROFILE%', text, flags=re.I)
    user = env.get('USERNAME') or ''
    if len(user) >= 3:
        text = re.sub(r'(?<![A-Za-z0-9])' + re.escape(user) + r'(?![A-Za-z0-9])', lambda m: '<user>', text, flags=re.I)
    linux = host_home(env)                           # under Wine or Proton: /home/name, also as Z:\home\name
    if linux:
        text = re.sub(r'([\\/]home[\\/])[^\\/\s"\'<>|*?:]+', lambda m: m.group(1) + '<user>', text)
        name = linux.rsplit('/', 1)[-1]
        if len(name) >= 3:
            text = re.sub(r'(?<![A-Za-z0-9])' + re.escape(name) + r'(?![A-Za-z0-9])', lambda m: '<user>', text, flags=re.I)
    pc = env.get('COMPUTERNAME') or ''
    if len(pc) >= 3:
        text = re.sub(r'(?<![A-Za-z0-9])' + re.escape(pc) + r'(?![A-Za-z0-9])', lambda m: '<PC>', text, flags=re.I)
    text = EMAIL.sub('<e-mail>', text)
    text = META_TOKEN.sub('<removed>', text)
    for rx in (SECRET_SPACED, SECRET):            # "Bearer <token>" before "Authorization: <word>"
        text = rx.sub(lambda m: m.group(1) + m.group(2) + '<removed>', text)
    text = STEAM3.sub('[U:1:<id>]', text)
    text = LONG_ID.sub('<id>', text)

    def ip(m):
        if any(int(g) > 255 for g in m.groups()):
            return m.group(0)
        return m.group(0) if PRIVATE_IP.match(m.group(0)) else '<ip>'
    return IPV4.sub(ip, text)


# ------------------------------------------------------------------------------------------- collecting
def collect(data=None, now=None, env=None):
    """(files, list.txt text): files = [(name in the zip, bytes)], scrubbed"""
    now = time.time() if now is None else now
    env = os.environ if env is None else env
    own = own_programs(data) if data else {'retubed'}
    files, lines, total = [], [], 0
    lines.append(f'The PC VR apps\' own logs, changed in the last {RECENT_DAYS} days (RETUBED "Zip my logs").')
    lines.append(f'Each at most {FILE_CAP >> 10} KB (the end of a longer one). Personal details are replaced: the Windows '
                 'user folder and name, the PC name, e-mail addresses, account numbers, sign-in tokens, and public IP '
                 'addresses.')
    for app, sub, folder, rule, where in sources(env):
        lines.append('')
        if not folder or not os.path.isdir(folder):
            lines.append(f'{app}: not found ({where})')
            continue
        try:
            names = sorted(os.listdir(folder))
        except OSError as e:
            lines.append(f'{app}: {where} could not be read ({e.__class__.__name__})')
            continue
        found = []
        for n in names:
            if not rule.match(n):
                continue
            st = _plain_file(folder, n)
            if st is None:
                continue
            found.append((st.st_mtime, n, st.st_size))
        found.sort(reverse=True)
        taken, left, others, old = [], [], 0, 0
        for mtime, n, size in found:
            why = wanted(app, n, own)
            if why is None and now - mtime > RECENT_DAYS * 86400:
                why = f'older than {RECENT_DAYS} days'
            if why is None and len(taken) >= PER_APP:
                why = f'more than {PER_APP} files'
            if why is None and total >= TOTAL_CAP - (64 << 10):        # no stubs of a few lines
                why = 'the VR app logs are full'
            if why == OTHER:
                others += 1
                continue
            if why and why.startswith('older'):
                old += 1
                continue
            if why:
                left.append(f'    left out: {safe_name(n)} ({why})')
                continue
            try:
                raw, cut = read_tail(os.path.join(folder, n), min(FILE_CAP, TOTAL_CAP - total))
            except OSError as e:
                left.append(f'    left out: {safe_name(n)} (could not be read: {e.__class__.__name__})')
                continue
            text = scrub(raw.decode('utf-8', errors='replace'), env)
            blob = text.encode('utf-8')
            total += len(blob)
            zname = ZIP_DIR + sub + '/' + safe_name(n)
            while any(z == zname for z, _ in files):
                zname += '_'
            files.append((zname, blob))
            when = time.strftime('%Y-%m-%d %H:%M', time.localtime(mtime))
            taken.append(f'    {zname[len(ZIP_DIR):]} (changed {when}, {size:,} bytes' + (', the end only)' if cut else ')'))
        lines.append(f'{app}: {len(taken)} taken from {where}' + ('' if found else ', no log files there'))
        lines += taken + left
        if old:
            lines.append(f'    left out: {old} older than {RECENT_DAYS} days')
        if others:
            lines.append(f'    left out: {others} of other programs (not named here)')
    return files, '\n'.join(lines) + '\n'


def about_line(files):
    """about.txt's line"""
    return f'VR app logs: {len(files)} (see {ZIP_DIR}list.txt)'
