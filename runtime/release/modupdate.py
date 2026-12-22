"""RETUBED mod updates: a newer release of an installed BepInEx mod, from the GitHub repository the mod itself names.

The window's Mods page shows them (gui.py `mods update | undo | notes | auto | autoupdate`); modman.py lists the mods.

Which mods: a BepInEx mod installed from a zip (a unit with a key, modman.py) whose installed manifest.json has
  "github": "owner/repo"
(MANIFEST_FIELD; TubeKit's `tubekit.py package` writes it from tubekit.json). No field, or one that is not exactly
owner/repo, and the mod is never looked up: as before. Quest mods (.h3mod, .hdog) have no manifest of ours: never.

Trust: an update comes from the repository the installed mod named itself, so the player trusts the author they already
installed from, and nothing else. What is looked at and what is refused:
  * the repository's latest release, GET https://api.github.com/repos/<owner>/<repo>/releases/latest (GitHub gives the
    newest release that is neither a draft nor a prerelease). A redirect there (a renamed or transferred repository)
    is not followed: the row says the repository moved, and the player installs once by hand from the new place
  * its tag is the version: v1.2.3 or 1.2.3, three numbers and nothing else (a tag with a suffix is never offered);
    offered only when higher than the version installed (no downgrade, the same version never again)
  * exactly one asset of the release is this mod's zip: <Author>-<Name>-<version>.zip with the Author and Name of the
    zip the mod was installed from (or, when that name did not read as Author-Name-Version, any name of that form) and
    the tag's version. None, or two: not offered
  * the asset has a size (at most MAX_ASSET) and the SHA-256 digest GitHub computed at upload (since June 2025; an
    asset without one is not offered), and its address is the repository's own release download address
  * the download: HTTPS only, redirects followed only to GitHub's download hosts (DOWNLOAD_HOSTS), never more bytes
    than the asset's size, then its size and SHA-256 checked against the API's. Kept in <data>\\cache\\mod_updates
    under its SHA-256 until it is installed, so a retry downloads nothing
  * the zip goes through the Mods page's own install checks (modman.stage_zip: no path out of its folder, no links,
    limits, no BepInEx or game files, never a Quest mod here), then: its manifest names the same repository, it holds
    the same plugin GUIDs as the installed mod (not one more, not one fewer), its manifest version and its plugin's
    version are the tag's, and every plugin it needs ([BepInDependency] with a minimum, and the manifest's
    Author-Name-x.y.z entries that name an installed mod) is installed and new enough. Anything else: not installed,
    and the row says why
  * it replaces only that mod's own folders (plugins\\<key>, patchers\\<key>, or disabled\\<key>), keeps it on or off as
    it was, and adds only the update's own new settings files (named after one of its plugin GUIDs or its key) that
    are not there yet. Settings that are there are never changed
  * the version it replaced is kept in <data>\\mods\\updates\\undo\\<key>: Undo update puts it back (and that version is
    then never installed by itself again)

Manners: nothing is contacted unless the player said yes to "Check for updates automatically" (update.py's setting,
for RETUBED and its mods) or to "Update mods automatically" (for the mods alone), never under RecompLauncher, at most one look per mod every CHECK_EVERY seconds,
from a background process started when the window opens (start_check), never waiting for the network. GitHub's
unauthenticated limit is 60 requests an hour per address: at most MAX_LOOKS looks a run, none once fewer than SPARE
remain, ETag sent so an unchanged release is not sent again (GitHub still counts that request when it is not signed
in), and after a 403 or 429 nothing until GitHub's reset time. Offline or limited is silent. The request carries
only a generic User-Agent.
"Update mods automatically" (off by default): the window runs `gui.py mods autoupdate` when it opens and the game is
not running, before Play can be pressed: every offer without a problem is installed, and the result lists them.

Files: <data>\\mods\\updates.json (what the looks found, ETags, the back-off), <data>\\mods\\mods.json "mod_updates"
(the player's: "auto", "skip" {key: version undone}), <data>\\mods\\updates\\undo\\<key> (the replaced version).
For tests: NET is the network (replaced by a fake); RETUBED_MOD_UPDATE_FAKE: GitHub as files (FileNet), for the window.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import mods as M  # noqa: E402
import modman as MM  # noqa: E402
import update as U  # noqa: E402

MANIFEST_FIELD = 'github'
API = 'https://api.github.com'
AGENT = 'RETUBED-mod-updates'                  # the same for everyone: nothing about this PC or its player
DOWNLOAD_HOSTS = {'github.com', 'objects.githubusercontent.com', 'release-assets.githubusercontent.com',
                  'github-releases.githubusercontent.com', 'objects-origin.githubusercontent.com'}
MAX_REDIRECTS = 5
MAX_ASSET = 1 << 30                            # one update's zip (the Mods page unpacks at most 1 GB from a mod)
MAX_API = 1 << 20                              # bytes of one API answer
MAX_NOTES, MAX_NOTE_LINES = 2000, 40           # release notes: characters and lines kept
CHECK_EVERY = 20 * 3600                        # one look per mod at most this often
MAX_LOOKS = 20                                 # API requests of one run
SPARE = 10                                     # stop when GitHub says fewer requests than this are left this hour
BACKOFF_DEFAULT, BACKOFF_MOST = 3600, 24 * 3600
TIMEOUT = 20
STATE = 'updates.json'
MARKER, MARKER_STALE = 'updates.running', 120
UNDO = os.path.join('updates', 'undo')

# owner: letters, digits, single hyphens inside, up to 39; repository: letters, digits, ".", "-", "_", up to 100
REPO_RX = re.compile(r'^(?P<owner>[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38})/(?P<repo>[A-Za-z0-9._-]{1,100})$')
TAG_RX = re.compile(r'^[vV]?(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$')
DIGEST_RX = re.compile(r'^sha256:([0-9a-f]{64})$')

# a problem code -> the TEXT keys of the row's short state and its sentence below the list (modman.py TEXT)
PROBLEMS = {
    'no_file': ('state_update_unusable', 'note_update_no_file'),
    'two_files': ('state_update_unusable', 'note_update_two_files'),
    'no_checksum': ('state_update_unusable', 'note_update_no_checksum'),
    'too_large': ('state_update_unusable', 'note_update_too_large'),
    'bad_address': ('state_update_unusable', 'note_update_bad_address'),
    'damaged': ('state_update_refused', 'note_update_damaged'),
    'other_repo': ('state_update_refused', 'note_update_other_repo'),
    'other_mod': ('state_update_refused', 'note_update_other_mod'),
    'other_version': ('state_update_refused', 'note_update_other_version'),
    'unsafe': ('state_update_refused', 'note_update_unsafe'),
    'needs': ('state_update_needs', 'note_update_needs'),
}
RETRY = {'needs'}               # problems that may go away by themselves (another mod updated): tried again


class Blocked(Exception):
    """an address outside GitHub's own hosts, or not HTTPS"""


class Refused(Exception):
    """this update is not installed: code (PROBLEMS), and what goes into the sentence"""
    def __init__(self, code, **values):
        super().__init__(code)
        self.code, self.values = code, values


T = MM.T


# ------------------------------------------------------------------------------------------------- the network
class Response:
    def __init__(self, status, headers, fp, url):
        self.status, self.headers, self.fp, self.url = status, headers, fp, url

    def header(self, name):
        try:
            if isinstance(self.headers, dict):
                return next((v for k, v in self.headers.items() if k.lower() == name.lower()), None)
            return self.headers.get(name) if self.headers is not None else None
        except Exception:  # noqa: BLE001
            return None

    def read(self, n=-1):
        return self.fp.read(n) if self.fp is not None else b''

    def close(self):
        try:
            if self.fp is not None:
                self.fp.close()
        except Exception:  # noqa: BLE001
            pass


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """urllib follows no redirect by itself: every one is looked at here first (Net.download)"""
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Net:
    """the one way out: HTTPS GETs, no redirect followed by urllib, every HTTP status returned as a Response"""
    def __init__(self):
        self.opener = urllib.request.build_opener(_NoRedirect)

    def open(self, url, headers, timeout=TIMEOUT):
        if not str(url).lower().startswith('https://'):
            raise Blocked(url)
        req = urllib.request.Request(url, headers=headers)
        try:
            r = self.opener.open(req, timeout=timeout)
            return Response(getattr(r, 'status', 200), r.headers, r, url)
        except urllib.error.HTTPError as e:
            return Response(e.code, e.headers, e, url)


class FileNet:
    """tests of the whole window (RETUBED.exe --auto): GitHub as files. RETUBED_MOD_UPDATE_FAKE names a JSON file
    {address: [status, {headers}, file or null]}; an address it does not name is offline"""
    def __init__(self, path):
        self.path = path

    def open(self, url, headers, timeout=TIMEOUT):
        if not str(url).lower().startswith('https://'):
            raise Blocked(url)
        routes = U.read_json(self.path, {}) or {}
        got = routes.get(url)
        if not isinstance(got, list) or len(got) != 3:
            raise OSError('offline (fake)')
        status, hdrs, f = got
        if hdrs.get('ETag') and headers.get('If-None-Match') == hdrs['ETag']:
            status, f = 304, None
        fp = open(os.path.join(os.path.dirname(self.path), f), 'rb') if f else None
        return Response(int(status), {str(k): str(v) for k, v in (hdrs or {}).items()}, fp, url)


NET = FileNet(os.environ['RETUBED_MOD_UPDATE_FAKE']) if os.environ.get('RETUBED_MOD_UPDATE_FAKE') else Net()


def host_of(url):
    try:
        p = urllib.parse.urlsplit(url)
    except ValueError:
        return None
    if p.scheme != 'https' or p.username or p.password or (p.port not in (None, 443)):
        return None
    return (p.hostname or '').lower() or None


def allowed(url, hosts):
    """an https address on one of these hosts (no user, no other port)"""
    return host_of(url) in hosts



def api_headers(etag=None):
    h = {'User-Agent': AGENT, 'Accept': 'application/vnd.github+json', 'X-GitHub-Api-Version': '2022-11-28'}
    if etag:
        h['If-None-Match'] = etag
    return h


# ------------------------------------------------------------------------------------------------- the rules
def valid_repo(s):
    """owner/repo in GitHub's own spelling rules, or None"""
    if not isinstance(s, str):
        return None
    m = REPO_RX.match(s)
    if not m or m.group('repo') in ('.', '..') or m.group('repo').lower().endswith('.git'):
        return None
    return s


def same_repo(a, b):
    return isinstance(a, str) and isinstance(b, str) and a.lower() == b.lower()


def tag_version(tag):
    """'v4.3.1' -> (4, 3, 1); anything else (a suffix, four numbers, leading zeros) -> None"""
    m = TAG_RX.fullmatch(tag) if isinstance(tag, str) else None
    return tuple(int(x) for x in m.groups()) if m else None


def vtext(t):
    return '.'.join(str(x) for x in t)


def newer(offered, installed):
    """the tag's (a, b, c) against the installed version as the Mods page reads versions (padded to four numbers)"""
    return MM.version_tuple(vtext(offered)) > MM.version_tuple(installed)


def zip_parts(name, download=False):
    """'H3VR2-F45_Redux-4.3.1.zip' -> ('H3VR2', 'F45_Redux', '4.3.1'), or None. download: the name of a zip the
    player installed, where a browser's " (1)" is taken off as the install does (never for a release's asset)"""
    if not isinstance(name, str) or not name.lower().endswith('.zip'):
        return None
    stem = re.sub(r' \(\d+\)$', '', name[:-4]) if download else name[:-4]
    m = MM.THUNDERSTORE_NAME.match(stem)
    return (m.group('author'), m.group('name'), m.group('version')) if m else None


MD_LINK = re.compile(r'!?\[([^\]\n]*)\]\([^)\n]*\)')           # [text](address) and ![alt](address): the text only
MD_REF = re.compile(r'!?\[([^\]\n]*)\]\[[^\]\n]*\]')            # [text][ref]
MD_AUTOLINK = re.compile(r'<(?:https?|mailto):[^>\s]*>', re.I)   # <https://...>: left out


def plain_line(line):
    """one line of Markdown as the words it says: no #, **, __, backticks, list marks, or link addresses"""
    s = line.strip()
    if re.fullmatch(r'(?:[-*_]\s*){3,}', s) or re.fullmatch(r'\[[^\]]*\]:\s*\S+.*', s):
        return None                                            # a rule, or a link's address on its own line
    s = re.sub(r'^#{1,6}\s+', '', s)
    s = re.sub(r'\s+#+\s*$', '', s)
    s = re.sub(r'^>\s?', '', s)
    s = re.sub(r'^[-*+]\s+(\[[ xX]\]\s+)?', '', s)
    s = MD_LINK.sub(r'\1', s)
    s = MD_REF.sub(r'\1', s)
    s = MD_AUTOLINK.sub('', s)
    s = s.replace('**', '').replace('__', '').replace('`', '')
    return re.sub(r'[ ]{2,}', ' ', s).strip()


def clean_notes(body):
    """the release's notes as plain text (never rendered): Markdown's marks taken out (plain_line), control and format
    characters out, at most MAX_NOTES characters and MAX_NOTE_LINES lines"""
    if not isinstance(body, str):
        return ''
    body = '\n'.join(x for x in (plain_line(ln) for ln in body[:MAX_NOTES * 4].replace('\r\n', '\n').replace('\r', '\n')
                                 .split('\n')) if x is not None)
    out = []
    for c in body[:MAX_NOTES * 2].replace('\r\n', '\n').replace('\r', '\n'):
        cat = unicodedata.category(c)
        if c == '\n' or c == '\t':
            out.append(' ' if c == '\t' else c)
        elif cat in ('Cc', 'Cf', 'Cs', 'Co', 'Cn', 'Zl', 'Zp'):
            continue
        else:
            out.append(c)
    text = re.sub(r'\n{3,}', '\n\n', ''.join(out)).strip()
    lines = [ln.rstrip() for ln in text.split('\n')]
    cut = len(lines) > MAX_NOTE_LINES or len(text) > MAX_NOTES
    text = '\n'.join(lines[:MAX_NOTE_LINES])[:MAX_NOTES].rstrip()
    return text + ('\n...' if cut else '')


def pick_asset(release, repo, tag, version, want):
    """the one asset of the release that is this mod's zip -> (asset, None) or (None, problem code).
    want: (Author, Name) of the zip the mod was installed from, or None when that name did not read so"""
    hits = []
    for a in release.get('assets') or []:
        if not isinstance(a, dict):
            continue
        parts = zip_parts(a.get('name'))
        if not parts or parts[2] != version:
            continue
        if want and (parts[0].lower(), parts[1].lower()) != (want[0].lower(), want[1].lower()):
            continue
        hits.append(a)
    if not hits:
        return None, 'no_file'
    if len(hits) > 1:
        return None, 'two_files'
    a = hits[0]
    size = a.get('size')
    if not isinstance(size, int) or isinstance(size, bool) or size <= 0:
        return None, 'no_file'
    if size > MAX_ASSET:
        return None, 'too_large'
    if not isinstance(a.get('digest'), str) or not DIGEST_RX.match(a['digest']):
        return None, 'no_checksum'
    url = a.get('browser_download_url')
    if not isinstance(url, str) or host_of(url) != 'github.com':
        return None, 'bad_address'
    p = urllib.parse.urlsplit(url)
    seg = p.path.split('/')
    owner, name = repo.split('/')
    # /<owner>/<repo>/releases/download/<tag>/<asset>
    if (len(seg) != 7 or seg[0] != '' or seg[1].lower() != owner.lower() or seg[2].lower() != name.lower()
            or seg[3:5] != ['releases', 'download'] or urllib.parse.unquote(seg[5]) != tag
            or urllib.parse.unquote(seg[6]) != a.get('name') or p.query or p.fragment):
        return None, 'bad_address'
    return a, None


def evaluate(release, mod):
    """What a release offers an installed mod: None (not newer, a draft, a prerelease, a tag that is not x.y.z), or
    {'version', 'tag', 'asset', 'size', 'sha256', 'url', 'notes', 'page', 'published', 'problem'} where problem is a
    PROBLEMS code when the release has nothing installable for it (None when it can be installed).
    mod: {'repo', 'version' (installed), 'want' (Author, Name) or None}"""
    if not isinstance(release, dict) or release.get('draft') is not False or release.get('prerelease') is not False:
        return None
    tag = release.get('tag_name')
    v = tag_version(tag)
    if not v or not newer(v, mod.get('version')):
        return None
    version = vtext(v)
    offer = {'version': version, 'tag': tag, 'notes': clean_notes(release.get('body')),
             'page': release.get('html_url') if isinstance(release.get('html_url'), str) else None,
             'published': release.get('published_at') if isinstance(release.get('published_at'), str) else None,
             'asset': None, 'size': None, 'sha256': None, 'url': None, 'problem': None}
    a, problem = pick_asset(release, mod['repo'], tag, version, mod.get('want'))
    if problem:
        offer['problem'] = problem
        return offer
    offer.update(asset=a['name'], size=a['size'], sha256=DIGEST_RX.match(a['digest']).group(1),
                 url=a['browser_download_url'])
    return offer


# ------------------------------------------------------------------------------------------------- state
def state_path(data):
    return os.path.join(MM.root(data), STATE)


def load(data):
    s = U.read_json(state_path(data), {})
    s = s if isinstance(s, dict) else {}
    if not isinstance(s.get('mods'), dict):
        s['mods'] = {}
    return s


def save(data, s):
    U.write_json(state_path(data), s)


def prefs(data):
    p = M.state(data).get('mod_updates')
    p = dict(p) if isinstance(p, dict) else {}
    if not isinstance(p.get('skip'), dict):
        p['skip'] = {}
    return p


def save_prefs(data, **kw):
    p = prefs(data)
    p.update(kw)
    M.save_state(data, mod_updates=p)
    return p


def consent(data):
    """the player said yes to looking for mod updates: "Check for updates automatically" (RETUBED and its mods), or
    "Update mods automatically" by itself (asking for mod updates to be installed is asking to look for them)"""
    return U.wanted(U.settings(data)) or auto_on(data)


def looking(data):
    """mod updates are looked for and offered: the player said yes to looking, and mods are on"""
    return consent(data) and MM.master_on(data)


def auto_on(data):
    return prefs(data).get('auto') is True


def set_auto(data, on):
    save_prefs(data, auto=bool(on))
    return bool(on)


# ------------------------------------------------------------------------------------------------- the mods
def unit_version(unit, rows):
    """the installed package's version: its manifest's version_number, else the record's, else its plugin's"""
    man = MM._manifest(unit)
    for v in (man.get('version_number'), unit['rec'].get('version')):
        if isinstance(v, str) and v.strip():
            return v.strip()
    for r in rows:
        if r.get('version'):
            return r['version']
    return None


def candidates(data, rows=None):
    """the installed mods that name a repository: {key: {'key', 'repo', 'version', 'want', 'guids', 'name', 'unit',
    'rows'}}"""
    rows = MM.list_mods(data) if rows is None else rows
    out = {}
    for unit in MM._units(data):
        if not unit['key'] or unit['hand']:
            continue
        repo = valid_repo(MM._manifest(unit).get(MANIFEST_FIELD))
        if not repo:
            continue
        mine = [r for r in rows if r.get('kind') == 'bepinex' and r.get('group') == unit['key']]
        parts = zip_parts(str(unit['rec'].get('source') or ''), download=True)
        out[unit['key']] = {'key': unit['key'], 'repo': repo, 'version': unit_version(unit, mine),
                            'want': parts[:2] if parts else None, 'unit': unit, 'rows': mine,
                            'guids': sorted({r['guid'] for r in mine if r.get('guid')}),
                            'name': (mine[0]['name'] if mine else unit['key'])}
    return out


def offer_for(data, cand, s=None, p=None):
    """what the last look found for this mod and still applies: the offer (with 'problem' and 'detail' of an install
    that was refused), or None"""
    s = load(data) if s is None else s
    rec = s['mods'].get(cand['key'])
    if not isinstance(rec, dict) or not same_repo(rec.get('repo'), cand['repo']):
        return None
    release = rec.get('release')
    if not isinstance(release, dict):
        return None
    offer = evaluate(release, cand)
    if not offer:
        return None
    ref = rec.get('refused')
    if offer['problem'] is None and isinstance(ref, dict) and ref.get('version') == offer['version']:
        offer['problem'], offer['detail'] = ref.get('code'), ref.get('values') or {}
    p = prefs(data) if p is None else p
    offer['skipped'] = p['skip'].get(cand['key']) == offer['version']
    return offer


def undo_dir(data, key):
    return os.path.join(MM.root(data), UNDO, key)


def undo_info(data, key):
    doc = U.read_json(os.path.join(undo_dir(data, key), 'undo.json'), None)
    return doc if isinstance(doc, dict) and doc.get('key') == key else None


def problem_text(offer, name):
    st, note = PROBLEMS.get(offer['problem'], ('state_update_refused', 'note_update_unsafe'))
    values = dict(offer.get('detail') or {})
    if offer['problem'] == 'needs' and not values.get('need_version'):
        st, note = 'state_update_needs_any', 'note_update_needs_any'
    values.update(version=offer['version'], name=name)
    try:
        return T(st, **values), T(note, **values)
    except (KeyError, IndexError):
        return T('state_update_refused'), T('note_update_unsafe', version=offer['version'], why='')


def annotate(data, rows):
    """each BepInEx row of a mod that updates from GitHub gets 'update': {'repo', 'version' (offered or None), 'state'
    (short, for the row), 'note' (the sentence below the list), 'notes' (the release's, plain text), 'can_update',
    'undo' (the version Undo update puts back, or None)}. Offers only while the player said yes to looking."""
    try:
        cands = candidates(data, rows)
    except Exception:  # noqa: BLE001  (the list still shows)
        return rows
    s, p, on = load(data), prefs(data), looking(data)
    for key, c in cands.items():
        u = {'repo': c['repo'], 'version': None, 'state': '', 'note': '', 'notes': '', 'can_update': False, 'undo': None,
             'problem': None, 'skipped': False}
        info = undo_info(data, key)
        if info and str(info.get('to')) == str(c['version']):
            u['undo'] = str(info.get('from') or '')
        offer = offer_for(data, c, s, p) if on else None
        if offer:
            u['version'] = offer['version']
            u['notes'] = offer['notes']
            u['problem'], u['skipped'] = offer['problem'], offer['skipped']
            if offer['problem']:
                u['state'], u['note'] = problem_text(offer, c['name'])
                u['can_update'] = offer['problem'] in RETRY
            else:
                u['state'] = T('state_update', version=offer['version'])
                u['note'] = T('note_update', version=offer['version'], repo=c['repo'])
                u['can_update'] = True
        elif on and (s['mods'].get(key) or {}).get('status') == 'moved' and \
                same_repo((s['mods'].get(key) or {}).get('repo'), c['repo']):
            u['state'], u['note'] = T('state_update_moved'), T('note_update_moved')
        for r in c['rows']:
            r['update'] = dict(u)
    return rows


def summary(data, rows):
    """for the mods block of gui.py status: how many offers, whether the automatic mode has something to do"""
    ups = {r['group']: r['update'] for r in rows if (r.get('update') or {}).get('can_update')}
    ready = 0
    if auto_on(data) and looking(data):
        ready = sum(1 for u in ups.values() if not u.get('problem') and not u.get('skipped'))
    return {'auto': auto_on(data), 'looking': looking(data), 'available': len(ups), 'ready': ready,
            'checking': checking(data)}


def marker_path(data):
    """<data>\\mods\\updates.running: a background look is under way (the window refreshes the list when it ends)"""
    return os.path.join(MM.root(data), MARKER)


def end_marker(data):
    try:
        os.remove(marker_path(data))
    except OSError:
        pass


def checking(data, now=None):
    """a background look is under way (a marker older than MARKER_STALE is one that ended without removing it)"""
    try:
        age = (time.time() if now is None else now) - os.path.getmtime(marker_path(data))
    except OSError:
        return False
    return age < MARKER_STALE


# ------------------------------------------------------------------------------------------------- looking
def _backoff(s, r, now):
    """after a 403 or 429: nothing until GitHub's reset time (or Retry-After), at most a day"""
    wait = BACKOFF_DEFAULT
    try:
        ra = r.header('Retry-After')
        if ra is not None:
            wait = int(ra)
        else:
            reset = r.header('X-RateLimit-Reset')
            if reset is not None:
                wait = int(float(reset) - now)
    except (TypeError, ValueError):
        pass
    s['backoff_until'] = now + max(60, min(BACKOFF_MOST, wait))


def look(net, repo, etag):
    """one request -> (status, headers Response, release dict or None)"""
    r = net.open(f'{API}/repos/{repo}/releases/latest', api_headers(etag))
    try:
        body = None
        if r.status == 200:
            blob = r.read(MAX_API + 1)
            if len(blob) > MAX_API:
                raise ValueError('answer too large')
            body = json.loads(blob.decode('utf-8'))
            if not isinstance(body, dict):
                raise ValueError('not an object')
        return r, body
    finally:
        r.close()


def check(data, net=None, now=None, force=False, rows=None, say=None):
    """Look at the latest release of each mod that is due (quiet; never raises). -> how many requests were made.
    Nothing at all unless the player said yes to looking (force: the command line's `mods check --force`, and tests)."""
    net = net or NET
    now = time.time() if now is None else now
    say = say or (lambda *_: None)
    if not looking(data):
        return 0
    try:
        s = load(data)
        if not force and now < float(s.get('backoff_until') or 0):
            return 0
        cands = candidates(data, rows)
        due = [c for c in cands.values()
               if force or not same_repo((s['mods'].get(c['key']) or {}).get('repo'), c['repo'])
               or now - float((s['mods'].get(c['key']) or {}).get('last') or 0) >= CHECK_EVERY]
        due.sort(key=lambda c: float((s['mods'].get(c['key']) or {}).get('last') or 0))
        made = 0
        for c in due[:MAX_LOOKS]:
            rec = s['mods'].get(c['key'])
            if not isinstance(rec, dict) or not same_repo(rec.get('repo'), c['repo']):
                rec = {'repo': c['repo']}
            rec['last'] = now
            s['mods'][c['key']] = rec
            try:
                r, release = look(net, c['repo'], rec.get('etag') if rec.get('release') else None)
            except (OSError, ValueError, Blocked) as e:
                say(f'mod updates: {c["repo"]} could not be read ({e.__class__.__name__}); trying again later')
                rec['last'] = float(rec.get('last_ok') or 0)      # offline: the next start tries again
                break
            made += 1
            if r.status == 200 and release is not None:
                rec.update(release=release, etag=r.header('ETag'), status='ok', last_ok=now)
                if (rec.get('refused') or {}).get('version') != tag_version_text(release):
                    rec.pop('refused', None)
            elif r.status == 304:
                rec.update(status='ok', last_ok=now)
            elif r.status in (301, 302, 307, 308):
                rec.update(status='moved', release=None, etag=None)
            elif r.status == 404:
                rec.update(status='missing', release=None, etag=None)
            elif r.status in (403, 429):
                rec['last'] = float(rec.get('last_ok') or 0)
                _backoff(s, r, now)
                say(f'mod updates: GitHub says {r.status}; no more looks until {time.ctime(s["backoff_until"])}')
                break
            else:
                rec['status'] = f'http {r.status}'
            say(f'mod updates: {c["repo"]}: {r.status}')
            left = r.header('X-RateLimit-Remaining')
            try:
                if left is not None and int(left) < SPARE:
                    say(f'mod updates: {left} requests left this hour; the rest waits')
                    break
            except ValueError:
                pass
        s['mods'] = {k: v for k, v in s['mods'].items() if k in cands}
        save(data, s)
        return made
    except Exception as e:  # noqa: BLE001  (a background look never fails loudly)
        say(f'mod updates: look stopped ({e.__class__.__name__}: {e})')
        return 0


def tag_version_text(release):
    v = tag_version(release.get('tag_name')) if isinstance(release, dict) else None
    return vtext(v) if v else None


def spawn_check(data):
    """`modupdate.py --check` as a process of its own that nothing waits for"""
    exe = sys.executable
    w = os.path.join(os.path.dirname(exe), 'pythonw.exe')
    cmd = [w if os.path.isfile(w) else exe, '-E', '-s', os.path.abspath(__file__), '--check', '--data', data]
    flags = 0x00000008 | 0x08000000 if sys.platform == 'win32' else 0     # DETACHED_PROCESS | CREATE_NO_WINDOW
    try:
        subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         creationflags=flags, close_fds=True)
    except OSError:
        pass


def due(data, now=None):
    """a look would do something now: the player said yes, no back-off, and a mod with a repository is due"""
    now = time.time() if now is None else now
    if not looking(data):
        return False
    s = load(data)
    if now < float(s.get('backoff_until') or 0):
        return False
    for unit in MM._units(data):
        if not unit['key'] or unit['hand']:
            continue
        repo = valid_repo(MM._manifest(unit).get(MANIFEST_FIELD))
        if not repo:
            continue
        rec = s['mods'].get(unit['key']) or {}
        if not same_repo(rec.get('repo'), repo) or now - float(rec.get('last') or 0) >= CHECK_EVERY:
            return True
    return False


def start_check(data, spawn=None, now=None):
    """the window has opened: start the background look when it is wanted and due. Never raises, never waits."""
    try:
        if os.environ.get('RECOMPLAUNCHER') == '1':
            return False
        if not due(data, now):
            return False
        # the window knows a look is under way from the moment it is started (the look removes this when it ends)
        U.write_json(marker_path(data), {'pid': os.getpid(), 'started': time.time()})
        try:
            (spawn or spawn_check)(data)
        except Exception:  # noqa: BLE001
            end_marker(data)
            raise
        return True
    except Exception:  # noqa: BLE001
        return False


# ------------------------------------------------------------------------------------------------- downloading
def cache_dir(data):
    return os.path.join(data, 'cache', 'mod_updates')


def sha256_file(path):
    return MM.sha256_file(path)


def download(data, offer, net=None, progress=None):
    """the offered zip, checked by size and SHA-256 -> its path in the cache. Raises Refused('damaged'), Blocked,
    OSError (offline: said as such)"""
    net = net or NET
    folder = cache_dir(data)
    os.makedirs(folder, exist_ok=True)
    size, want = int(offer['size']), offer['sha256']
    dst = os.path.join(folder, want + '.zip')
    if os.path.isfile(dst) and os.path.getsize(dst) == size and sha256_file(dst) == want:
        return dst
    url = offer['url']
    if not allowed(url, DOWNLOAD_HOSTS):
        raise Blocked(url)
    for _ in range(MAX_REDIRECTS + 1):
        r = net.open(url, {'User-Agent': AGENT, 'Accept': 'application/octet-stream'}, timeout=60)
        if r.status in (301, 302, 303, 307, 308):
            loc = r.header('Location')
            r.close()
            nxt = urllib.parse.urljoin(url, loc or '')
            if not loc or not allowed(nxt, DOWNLOAD_HOSTS):
                raise Blocked(nxt)
            url = nxt
            continue
        break
    else:
        raise Blocked(url)
    part = dst + '.part'
    try:
        if r.status != 200:
            raise OSError(f'HTTP {r.status}')
        h, done = hashlib.sha256(), 0
        with open(part, 'wb') as f:
            while True:
                b = r.read(min(1 << 20, size - done + 1))
                if not b:
                    break
                done += len(b)
                if done > size:
                    raise Refused('damaged')
                h.update(b)
                f.write(b)
                if progress:
                    progress(done, size)
        if done != size or h.hexdigest() != want:
            raise Refused('damaged')
        os.replace(part, dst)
        return dst
    finally:
        r.close()
        if os.path.exists(part):
            try:
                os.remove(part)
            except OSError:
                pass


# ------------------------------------------------------------------------------------------------- installing
def _plugins_by_guid(rows, but_group):
    out = {}
    for r in rows:
        if r.get('kind') == 'bepinex' and r.get('guid') and r.get('group') != but_group:
            out.setdefault(r['guid'], []).append(r)
    return out


def needs_of(stage, man, cand, rows):
    """what the staged update needs that is not here: (name, version) or None"""
    others = _plugins_by_guid(rows, cand['key'])
    own = set(cand['guids'])
    for pl in MM._incoming(stage):
        for dep in pl.get('deps') or []:
            guid, least = dep[0], dep[1] if len(dep) > 1 else None
            if guid in own:
                continue
            have = others.get(guid)
            if not have:
                return guid, least or ''
            best = max(have, key=lambda r: MM.version_tuple(r.get('version')))
            if least and MM.version_tuple(best.get('version')) < MM.version_tuple(least):
                return best['name'], least
    groups = {}
    for r in rows:
        if r.get('kind') == 'bepinex' and r.get('group') != cand['key']:
            groups.setdefault(str(r['group']).lower(), r)
    for d in man.get('dependencies') or [] if isinstance(man.get('dependencies'), list) else []:
        m = re.match(r'^([A-Za-z0-9_]+)-([A-Za-z0-9_]+)-(\d+\.\d+\.\d+)$', str(d))
        if not m or m.group(1).lower() == 'bepinex':
            continue
        r = groups.get(f'{m.group(1)}-{m.group(2)}'.lower()) or groups.get(f'{m.group(1)}-{m.group(2).replace("_", "-")}'.lower())
        if r and MM.version_tuple(r.get('version')) < MM.version_tuple(m.group(3)):
            return r['name'], m.group(3)
    return None


def _own_config(stage, cand):
    """an update adds only its own settings files: <guid>* or <key>* at the top of config, or a folder of that name.
    Everything else in its config is left out (said in Details)"""
    cfg = os.path.join(stage, 'config')
    dropped = []
    if not os.path.isdir(cfg):
        return dropped
    mine = [g.lower() for g in cand['guids']] + [cand['key'].lower()]
    for name in os.listdir(cfg):
        low = name.lower()
        if not any(low == m or low.startswith(m + '.') for m in mine):
            p = os.path.join(cfg, name)
            shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
            dropped.append(name)
    return dropped


def _move_entries(unit, to):
    """the unit's files into to\\<sub>\\<name> -> [(sub, name, was_at)]"""
    moved = []
    for sub, name, path, _ in unit['entries']:
        dst = os.path.join(to, sub, name)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        os.replace(path, dst)
        moved.append((sub, name, path))
    return moved


def _put_back(moved, frm):
    for sub, name, path in moved:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        os.replace(os.path.join(frm, sub, name), path)


def update_mod(data, key, net=None, progress=None, running=False, rows=None, say=None):
    """Install the offered update of one mod -> {'ok', 'key', 'line', 'code'}. Never raises for a refusal."""
    say = say or (lambda *_: None)
    rows = MM.list_mods(data) if rows is None else rows
    cand = candidates(data, rows).get(key)
    if not cand:
        return {'ok': False, 'key': key, 'line': T('update_none', name=key), 'code': 'none'}
    name = cand['name']
    if running:
        return {'ok': False, 'key': key, 'line': T('update_running'), 'code': 'running'}
    s = load(data)
    offer = offer_for(data, cand, s) if looking(data) else None
    if not offer or (offer['problem'] and offer['problem'] not in RETRY):
        return {'ok': False, 'key': key, 'line': T('update_none', name=name), 'code': 'none'}
    stage = None
    try:
        try:
            path = download(data, offer, net, progress)
        except Blocked as e:
            say(f'mod updates: {name}: the download left GitHub ({e}); refused')
            raise Refused('bad_address')
        except OSError as e:
            say(f'mod updates: {name}: download failed ({e})')
            return {'ok': False, 'key': key, 'line': T('update_offline', name=name), 'code': 'offline'}
        try:
            got = MM.stage_zip(data, path, offer['asset'], quest=False)
        except MM.Refuse as e:
            raise Refused('unsafe', why=str(e))
        _, stage, _key, rec = got
        man = MM.read_manifest(os.path.join(stage, 'plugins', 'manifest.json'))
        if not same_repo(man.get(MANIFEST_FIELD), cand['repo']):
            raise Refused('other_repo', other=str(man.get(MANIFEST_FIELD) or '-')[:100])
        incoming = MM._incoming(stage)
        guids = sorted({p['guid'] for p in incoming})
        if guids != cand['guids']:
            raise Refused('other_mod')
        if MM.version_tuple(man.get('version_number')) != MM.version_tuple(offer['version']) or (
                len(incoming) == 1 and MM.version_tuple(incoming[0]['version']) != MM.version_tuple(offer['version'])):
            raise Refused('other_version')
        need = needs_of(stage, man, cand, rows)
        if not need and MM.needs_retubed(man):
            need = ('RETUBED', man['retubed'])
        if need:
            raise Refused('needs', need=need[0], need_version=need[1])
        dropped = _own_config(stage, cand)
        if dropped:
            say(f'mod updates: {name}: settings files that are not its own were left out: {", ".join(dropped[:10])}')
        # the version that is here goes to undo; the new one takes its key, on or off as it was
        unit = cand['unit']
        enabled = all(e[3] for e in unit['entries'])
        und = undo_dir(data, key)
        shutil.rmtree(und, ignore_errors=True)
        os.makedirs(und)
        old_rec = dict(unit['rec'])
        moved = _move_entries(unit, und)
        try:
            new_rec = dict(rec, name=old_rec.get('name') or rec.get('name'), source=offer['asset'],
                           author=old_rec.get('author') or rec.get('author'), updated_from=cand['version'],
                           repo=cand['repo'])
            plugins = MM._incoming(stage)
            new_rec['version'] = (plugins[0]['version'] if len(plugins) == 1 else None) or rec.get('version')
            gone = dict(unit, entries=[])
            MM._commit(data, stage, key, new_rec, enabled, [gone])
        except BaseException:
            try:
                _put_back(moved, und)
            except OSError:
                pass
            raise
        U.write_json(os.path.join(und, 'undo.json'), {'key': key, 'from': cand['version'], 'to': offer['version'],
                                                       'rec': old_rec, 'moved': [[a, b] for a, b, _ in moved],
                                                       'made': time.strftime('%Y-%m-%dT%H:%M:%S')})
        rec_s = s['mods'].get(key) or {}
        rec_s.pop('refused', None)
        s['mods'][key] = rec_s
        save(data, s)
        p = prefs(data)
        if p['skip'].pop(key, None) is not None:
            save_prefs(data, skip=p['skip'])
        try:
            os.remove(path)
        except OSError:
            pass
        line = T('updated_from_to', name=name, old=MM._vtext(cand['version']), new=MM._vtext(offer['version']))
        if not enabled:
            line += T('stays_off')
        return {'ok': True, 'key': key, 'line': line, 'code': 'updated', 'version': offer['version']}
    except Refused as e:
        rec_s = s['mods'].get(key) or {}
        rec_s['refused'] = {'version': offer['version'], 'code': e.code, 'values': e.values}
        s['mods'][key] = rec_s
        save(data, s)
        _, note = problem_text(dict(offer, problem=e.code, detail=e.values), name)
        say(f'mod updates: {name} {offer["version"]} refused: {e.code} {e.values}')
        if e.code not in RETRY and offer.get('sha256'):
            try:
                os.remove(os.path.join(cache_dir(data), offer['sha256'] + '.zip'))
            except OSError:
                pass
        return {'ok': False, 'key': key, 'line': note, 'code': e.code}
    except OSError as e:
        return {'ok': False, 'key': key, 'line': T('refuse_in_use', file=name, why=e.strerror or str(e)), 'code': 'in_use'}
    finally:
        if stage:
            shutil.rmtree(stage, ignore_errors=True)
        shutil.rmtree(os.path.join(MM.root(data), '.install'), ignore_errors=True)


def update_all(data, net=None, progress=None, running=False, automatic=False, say=None):
    """every mod with an offer (automatic: not a version the player undid, and not one refused for good) ->
    {'ok', 'results': [...], 'lines': [...]}"""
    rows = MM.list_mods(data)
    annotate(data, rows)
    keys = []
    for r in rows:
        u = r.get('update') or {}
        if u.get('can_update') and r['group'] not in keys:
            keys.append(r['group'])
    if automatic:
        p = prefs(data)
        s = load(data)
        cands = candidates(data, rows)
        keys = [k for k in keys if k in cands and (offer_for(data, cands[k], s, p) or {}).get('skipped') is False]
    out = []
    names = {r['group']: r['name'] for r in reversed(rows)}
    for n, key in enumerate(keys, 1):
        # progress(n, total, name) -> the download's progress(done, size), or None
        out.append(update_mod(data, key, net, progress(n, len(keys), names.get(key, key)) if progress else None,
                              running, None, say))
    return {'ok': all(x['ok'] for x in out), 'results': out, 'lines': [x['line'] for x in out]}


def undo(data, key):
    """the version an update replaced, back in place (on or off as the mod is now); that version is not installed by
    itself again -> {'ok', 'line'}"""
    info = undo_info(data, key)
    units = [u for u in MM._units(data) if u['key'] == key]
    if not info or not units:
        return {'ok': False, 'line': T('undo_none', name=key)}
    unit = units[0]
    rows = [r for r in MM.list_mods(data) if r.get('group') == key]
    name = rows[0]['name'] if rows else key
    cand = candidates(data).get(key)
    now = cand['version'] if cand else unit_version(unit, rows)
    if str(now) != str(info.get('to')):
        return {'ok': False, 'line': T('undo_changed', name=name)}
    und = undo_dir(data, key)
    enabled = all(e[3] for e in unit['entries'])
    trash = os.path.join(MM.root(data), '.install', 'undo_' + key)
    shutil.rmtree(trash, ignore_errors=True)
    moved = _move_entries(unit, trash)
    entries = []
    try:
        b = MM.bep(data)
        for sub, nm in info.get('moved') or []:
            if sub not in MM.SUBS or not MM.safe_part(nm):
                continue
            dst = os.path.join(b, sub, nm) if enabled else os.path.join(MM.disabled_dir(data), key, sub, nm)
            if os.path.lexists(dst):
                raise OSError(f'{dst} is in the way')
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            os.replace(os.path.join(und, sub, nm), dst)
            entries.append([sub, nm])
    except OSError as e:
        _put_back(moved, trash)
        return {'ok': False, 'line': T('refuse_in_use', file=name, why=e.strerror or str(e))}
    recs = MM._recs(data)
    recs[key] = dict(info.get('rec') or {}, entries=entries)
    MM._save(data, bepinex_mods=recs)
    shutil.rmtree(trash, ignore_errors=True)
    shutil.rmtree(und, ignore_errors=True)
    p = prefs(data)
    p['skip'][key] = str(info.get('to'))
    save_prefs(data, skip=p['skip'])
    return {'ok': True, 'line': T('undone', name=name, version=MM._vtext(info.get('from')))}


def key_of(data, ident, rows=None):
    """a row id ("bepinex:<guid>") -> its unit's key"""
    rows = MM.list_mods(data) if rows is None else rows
    return MM.find(data, ident, rows)['group']


def main(argv=None):
    import argparse
    ap = argparse.ArgumentParser(prog='modupdate.py', description=__doc__.split('\n')[0])
    ap.add_argument('--data', required=True)
    ap.add_argument('--check', action='store_true', help='quiet: look for mod updates that are due')
    ap.add_argument('--force', action='store_true', help='with --check: every mod now (still only with the yes)')
    a = ap.parse_args(argv)
    if a.check:
        try:
            check(os.path.abspath(a.data), force=a.force)
        finally:
            end_marker(os.path.abspath(a.data))
    return 0


if __name__ == '__main__':
    sys.exit(main())
