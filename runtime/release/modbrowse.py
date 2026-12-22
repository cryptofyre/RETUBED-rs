"""RETUBED mod browser: the list of mods at github.com/TimBuckrue/RETUBED-Mods, and a mod from it installed with a click.

The window's Mods page opens it with Mod browser (gui.py `mods browse`, `mods browse install ID`); modman.py installs.

The list is index.json of that repository: one entry per mod, versions newest first, each pinning a file on the
author's own GitHub release by size and SHA-256. It holds no files. What is looked at and what is refused:
  * the list is read only when the player opens it or presses Refresh (opening it is the player asking to look, so
    it does not wait for "Check for updates automatically"), never in the background and never by status. GET INDEX_URL
    (RETUBED_MOD_INDEX: another address) with a generic User-Agent and the ETag of the copy kept in
    <data>\\cache\\mod_index.json, at most MAX_INDEX bytes, redirects only to INDEX_HOSTS (or the host the address
    names). The copy is what an install reads, so the mod installed is the one the player saw
  * the list is untrusted input: every field used is checked (types, lengths, the ID's and the version's form, the
    file a plain name with a mod's extension, its address a release download on github.com, size and SHA-256), a bad
    entry or version is left out and the rest still shows. Unknown fields are ignored. A "format" other than FORMAT
    says the list needs a newer RETUBED. Texts are made plain (Markdown's marks out, control and format characters
    out, cut to their length) and are only ever shown as text. "picture" is ignored. "home" is kept only on github.com
  * each mod offers the newest version this RETUBED can use: a "retubed_min" newer than this RETUBED leaves that
    version out (no version left: the row says which RETUBED it needs). A game build not in "game_builds" is said,
    and does not block
  * installed: matched by ID with the Mods page's rows (a BepInEx plugin's GUID, a package's folder name, a Quest
    mod's id). A listed version higher than the installed one is offered as an update (modupdate.newer)
  * install: the mods it needs first ("dependencies", by ID or by another mod's "provides"), each only when what is
    installed is missing or older than asked. A dependency that is not in the list, cannot be used, or loops stops
    everything before anything is downloaded or changed. Every file is downloaded before the first is installed:
    HTTPS only, from github.com, redirects only to GitHub's download hosts (modupdate.DOWNLOAD_HOSTS), never a byte
    past the pinned size, then size and SHA-256 checked, into <data>\\cache\\mod_browse\\<sha256>\\<file>. Then each file
    goes through modman.install, the Install from PC button's own path, with every check of a mod file. A file is never
    run, repaired, or changed here. Refused while the game runs
For tests: NET is the network (replaced by a fake); RETUBED_MOD_INDEX_FAKE: the network as files (modupdate.FileNet,
the same JSON as RETUBED_MOD_UPDATE_FAKE), for the window.
"""
import hashlib
import json
import os
import re
import shutil
import sys
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import modman as MM  # noqa: E402
import modupdate as MU  # noqa: E402
import update as U  # noqa: E402

INDEX_URL = 'https://raw.githubusercontent.com/TimBuckrue/RETUBED-Mods/main/index.json'
INDEX_ENV = 'RETUBED_MOD_INDEX'            # another address of the list (tests)
FAKE_ENV = 'RETUBED_MOD_INDEX_FAKE'        # the network as files (modupdate.FileNet), for tests of the whole window
INDEX_HOSTS = {'raw.githubusercontent.com'}
DOWNLOAD_HOSTS = MU.DOWNLOAD_HOSTS
FILE_HOST = 'github.com'                   # an entry's file address, and its home page
AGENT = 'RETUBED-mod-list'                 # the same for everyone: nothing about this PC or its player
FORMAT = 1
MAX_INDEX = 4 << 20                        # bytes of index.json
MAX_MODS = 2000                            # entries read from it
MAX_VERSIONS = 50
MAX_DEPS = 30
MAX_PROVIDES = 20
MAX_BUILDS = 20
MAX_FILE = 1 << 30                         # one mod's file (the Mods page installs at most 1 GB of a mod)
MAX_URL = 500
MAX_REDIRECTS = 5
TIMEOUT, DOWNLOAD_TIMEOUT = 15, 60
CACHE = 'mod_index.json'                   # <data>\cache
DOWNLOADS = 'mod_browse'                   # <data>\cache

ID_RX = re.compile(r'^[A-Za-z0-9][A-Za-z0-9_.\-]{0,99}$')
VERSION_RX = re.compile(r'^\d{1,9}(\.\d{1,9}){0,3}$')
RETUBED_RX = re.compile(r'^\d{1,4}\.\d{1,4}\.\d{1,4}$')
BUILD_RX = re.compile(r'^v\d{4,9}$')
SHA_RX = re.compile(r'^[0-9a-f]{64}$')
TAGS = ('weapons', 'items', 'levels', 'gameplay', 'interface', 'visuals', 'audio', 'tools', 'library')
EXT = {'bepinex': ('.dll', '.zip'), 'h3mod': ('.h3mod', '.hdog', '.zip')}
CAPS = {'name': 60, 'author': 60, 'description': 200, 'license': 60}

T = MM.T


class Refused(Exception):
    """not installed: the sentence says why (loop: a loop of needs through the mod being installed)"""
    def __init__(self, text, loop=False):
        super().__init__(text)
        self.loop = loop


def _net():
    return MU.FileNet(os.environ[FAKE_ENV]) if os.environ.get(FAKE_ENV) else MU.Net()


NET = _net()


def index_url():
    return os.environ.get(INDEX_ENV) or INDEX_URL


# ------------------------------------------------------------------------------------------------- reading the list
def plain(v, cap):
    """a text of the list as the player reads it, or None: one line, Markdown's marks and link addresses out, control and
    format characters out, at most cap characters"""
    if not isinstance(v, str):
        return None
    s = MU.plain_line(v[:cap * 4 + 64].replace('\r', ' ').replace('\n', ' '))
    s = MM.clean(s, cap) if s is not None else None
    return s or None


def safe_id(v):
    return v if isinstance(v, str) and ID_RX.match(v) else None


def home_of(v):
    """the mod's home page when it is an https address on github.com (else None: no link is offered)"""
    if not isinstance(v, str) or len(v) > MAX_URL or re.search(r'[\s<>"\\^`{|}\x00-\x1f\x7f]', v):
        return None
    return v if MU.host_of(v) == FILE_HOST else None


def file_address(url, file):
    """https://github.com/<owner>/<repo>/releases/download/<tag>/<file>, and nothing else"""
    if not isinstance(url, str) or len(url) > MAX_URL or re.search(r'[\s<>"\\^`{|}\x00-\x1f\x7f]', url):
        return False
    if MU.host_of(url) != FILE_HOST:
        return False
    p = urllib.parse.urlsplit(url)
    seg = p.path.split('/')
    return (len(seg) == 7 and seg[0] == '' and MU.valid_repo(f'{seg[1]}/{seg[2]}') is not None
            and seg[3:5] == ['releases', 'download'] and seg[5] != '' and urllib.parse.unquote(seg[6]) == file
            and not p.query and not p.fragment)


def plain_file(name, kind):
    """a file name that stays a file name (no folder, no drive, no device) with an extension of this kind of mod"""
    return (isinstance(name, str) and MM.safe_part(name) and name.isprintable()
            and name.lower().endswith(EXT[kind]) and not MM.GAME_HDOG.match(name)
            and name.lower() != MM.PACK_FILE)


def read_version(v, kind):
    """one version of an entry, checked -> a dict, or None when anything about it is not as it must be"""
    if not isinstance(v, dict):
        return None
    ver, url, file, size, sha = v.get('version'), v.get('url'), v.get('file'), v.get('size'), v.get('sha256')
    if not isinstance(ver, str) or not VERSION_RX.match(ver):
        return None
    if not plain_file(file, kind) or not file_address(url, file):
        return None
    if not isinstance(size, int) or isinstance(size, bool) or not 0 < size <= MAX_FILE:
        return None
    if not isinstance(sha, str) or not SHA_RX.match(sha):
        return None
    builds = v.get('game_builds')
    if not isinstance(builds, list) or not builds:
        return None
    builds = [b for b in builds[:MAX_BUILDS] if isinstance(b, str) and BUILD_RX.match(b)]
    if not builds:
        return None
    rmin = v.get('retubed_min')
    if not isinstance(rmin, str) or not RETUBED_RX.match(rmin):
        return None
    deps = v.get('dependencies', [])
    if deps is None:
        deps = []
    if not isinstance(deps, list) or len(deps) > MAX_DEPS:
        return None
    needs = []
    for d in deps:
        if not isinstance(d, dict) or not safe_id(d.get('id')):
            return None                          # a need that cannot be read: the version cannot be met safely
        least = d.get('min_version')
        if least is not None and (not isinstance(least, str) or not VERSION_RX.match(least)):
            return None
        needs.append((d['id'], least))
    return {'version': ver, 'url': url, 'file': file, 'size': size, 'sha256': sha, 'game_builds': builds,
            'retubed_min': rmin, 'deps': needs}


def read_entry(e):
    """one entry of the list, checked -> a dict, or None"""
    if not isinstance(e, dict):
        return None
    mid, kind = safe_id(e.get('id')), e.get('kind')
    if not mid or kind not in EXT:
        return None
    out = {'id': mid, 'kind': kind}
    for k, cap in CAPS.items():
        out[k] = plain(e.get(k), cap)
        if not out[k]:
            return None
    out['home'] = home_of(e.get('home'))
    tags = e.get('tags')
    out['tags'] = list(dict.fromkeys(t for t in tags[:10] if isinstance(t, str) and t in TAGS))[:3] \
        if isinstance(tags, list) else []
    prov = e.get('provides')
    out['provides'] = [p for p in prov[:MAX_PROVIDES] if safe_id(p)] if isinstance(prov, list) and kind == 'bepinex' else []
    vs = e.get('versions')
    if not isinstance(vs, list):
        return None
    versions, seen = [], set()
    for v in vs[:MAX_VERSIONS]:
        got = read_version(v, kind)
        if got and MM.version_tuple(got['version']) not in seen:
            seen.add(MM.version_tuple(got['version']))
            versions.append(got)
    if not versions:
        return None
    versions.sort(key=lambda v: MM.version_tuple(v['version']), reverse=True)
    out['versions'] = versions
    return out


def read_index(doc):
    """index.json's document -> (state, [entries], how many were left out). state: ok, empty, damaged, format"""
    if not isinstance(doc, dict):
        return 'damaged', [], 0
    fmt = doc.get('format')
    if isinstance(fmt, bool) or not isinstance(fmt, int):
        return 'damaged', [], 0
    if fmt != FORMAT:
        return 'format', [], 0
    mods = doc.get('mods')
    if not isinstance(mods, list):
        return 'damaged', [], 0
    entries, bad, count = [], 0, {}
    for e in mods[:MAX_MODS]:
        got = read_entry(e)
        if got is None:
            bad += 1
            continue
        entries.append(got)
        count[got['id'].lower()] = count.get(got['id'].lower(), 0) + 1
    bad += max(0, len(mods) - MAX_MODS)
    # an ID listed twice: neither is used (which one the list meant cannot be told)
    twice = sum(1 for e in entries if count[e['id'].lower()] > 1)
    entries = [e for e in entries if count[e['id'].lower()] == 1]
    entries.sort(key=lambda e: (e['name'].lower(), e['id'].lower()))
    return ('ok' if entries else 'empty'), entries, bad + twice


# ------------------------------------------------------------------------------------------------- the network
def cache_path(data):
    return os.path.join(data, 'cache', CACHE)


def cached(data):
    doc = U.read_json(cache_path(data), None)
    return doc if isinstance(doc, dict) and isinstance(doc.get('index'), dict) else None


def fetch(data, net=None, now=None, say=None):
    """read the list now -> (index document or None, problem: None | 'offline' | 'damaged'). The copy is kept with its
    ETag; an unchanged list (304) is the copy."""
    net = net or NET
    say = say or (lambda *_: None)
    url = index_url()
    hosts = INDEX_HOSTS | ({MU.host_of(url)} - {None})
    old = cached(data)
    if old is not None and old.get('url') != url:
        old = None
    headers = {'User-Agent': AGENT, 'Accept': 'application/json'}
    if old and isinstance(old.get('etag'), str) and old['etag']:
        headers['If-None-Match'] = old['etag']
    try:
        if not MU.allowed(url, hosts):
            raise MU.Blocked(url)
        for _ in range(MAX_REDIRECTS + 1):
            r = net.open(url, headers, timeout=TIMEOUT)
            if r.status in (301, 302, 303, 307, 308):
                loc = r.header('Location')
                r.close()
                nxt = urllib.parse.urljoin(url, loc or '')
                if not loc or not MU.allowed(nxt, hosts):
                    raise MU.Blocked(nxt)
                url = nxt
                continue
            break
        else:
            raise MU.Blocked(url)
        try:
            if r.status == 304 and old:
                say(f'mod list: unchanged since {time.ctime(float(old.get("fetched") or 0))}')
                return old['index'], None
            if r.status != 200:
                say(f'mod list: HTTP {r.status} from {url}')
                return None, 'offline'
            blob = r.read(MAX_INDEX + 1)
        finally:
            r.close()
    except MU.Blocked as e:
        say(f'mod list: refused address {e}')
        return None, 'offline'
    except (OSError, ValueError) as e:
        say(f'mod list: could not be read ({e.__class__.__name__}: {e})')
        return None, 'offline'
    if len(blob) > MAX_INDEX:
        say(f'mod list: larger than {MAX_INDEX} bytes')
        return None, 'damaged'
    try:
        doc = json.loads(blob.decode('utf-8-sig'))
    except (ValueError, RecursionError) as e:
        say(f'mod list: not JSON ({e.__class__.__name__})')
        return None, 'damaged'
    if not isinstance(doc, dict):
        return None, 'damaged'
    etag = r.header('ETag')
    try:
        U.write_json(cache_path(data), {'url': index_url(), 'etag': etag if isinstance(etag, str) else None,
                                        'fetched': time.time() if now is None else now, 'index': doc})
    except OSError as e:
        say(f'mod list: the copy could not be kept ({e})')
    return doc, None


# ------------------------------------------------------------------------------------------------- what is installed
def _row_key(r):
    if r.get('kind') == 'bepinex' and r.get('guid'):
        return r['guid'].lower()
    return re.sub(r'#\d+$', '', str(r.get('id') or '').split(':', 1)[-1]).lower()


def installed(rows):
    """the Mods page's rows by ID (lower case): {id: [row, ...]}"""
    out = {}
    for r in rows or []:
        k = _row_key(r)
        if k:
            out.setdefault(k, []).append(r)
    return out


def _best(rows):
    return max(rows, key=lambda r: MM.version_tuple(r.get('version'))) if rows else None


def installed_row(e, have):
    """the installed row of this entry (same ID, same kind), or None"""
    kind = 'quest' if e['kind'] == 'h3mod' else 'bepinex'
    return _best([r for r in have.get(e['id'].lower(), []) if r.get('kind') == kind])


def _vtuple(v):
    return tuple(int(x) for x in v.split('.'))


# ------------------------------------------------------------------------------------------------- choosing
def choose(e, here):
    """the version to offer -> (version dict or None, the reason when None). here: this RETUBED's version (None: not
    known, a source tree, and nothing is left out for it)"""
    if not here:
        return e['versions'][0], ''
    usable = [v for v in e['versions'] if MM.version_tuple(v['retubed_min']) <= MM.version_tuple(here)]
    if usable:
        return usable[0], ''
    least = min((v['retubed_min'] for v in e['versions']), key=MM.version_tuple)
    return None, T('browse_needs_retubed', version=least)


class _Lookup:
    """the list's entries by ID, and by the plugin GUIDs an entry provides"""
    def __init__(self, entries):
        self.by_id = {e['id'].lower(): e for e in entries}
        self.provided = {}
        for e in entries:
            for p in e['provides']:
                self.provided.setdefault(p.lower(), e)

    def get(self, mid):
        return self.by_id.get(mid.lower()) or self.provided.get(mid.lower())


def plan(entries, target, have, here, quest_ok=True):
    """what installing target takes: [(entry, version)], what it needs first and target last. Raises Refused with
    the reason, before anything is downloaded. entries: the list's entries, or their _Lookup"""
    look = entries if isinstance(entries, _Lookup) else _Lookup(entries)
    order, path = [], []

    def placed(e):
        return next((v for o, v in order if o is e), None)

    def satisfied(mid, least):
        rows = have.get(mid.lower(), [])
        if not rows:
            return False
        return not least or MM.version_tuple(_best(rows).get('version')) >= MM.version_tuple(least)

    def visit(e):
        """e and what it needs into order (what it needs first); Refused with e's own reason"""
        if e['kind'] == 'h3mod' and not quest_ok:
            raise Refused(T('problem_quest_unavailable'))
        v, why = choose(e, here)
        if v is None:
            raise Refused(why)
        path.append(e)
        for mid, least in v['deps']:
            if satisfied(mid, least):
                continue
            dep = look.get(mid)
            if dep is None:
                raise Refused(T('browse_dep_missing', id=mid))
            if dep is e:
                raise Refused(T('problem_dep_self'))
            if any(p is dep for p in path):
                # a loop. Through the mod being installed: "It and B need each other", B the one it needs. Further
                # down: the mod it needs cannot be installed
                raise Refused(T('problem_dep_loop', name=path[1]['name']), loop=dep is path[0])
            got = placed(dep)
            if got is None:
                try:
                    visit(dep)
                except Refused as r:
                    if r.loop:
                        raise
                    raise Refused(T('browse_dep_blocked', name=dep['name']))
                got = placed(dep)
            if least and MM.version_tuple(got['version']) < MM.version_tuple(least):
                raise Refused(T('browse_dep_old', name=dep['name'], version=least))
        path.pop()
        if placed(e) is None:
            order.append((e, v))

    visit(target)
    return order


def tested_text(v, build):
    """(sentence, untested): the game build it was tested on, and whether this RETUBED's is not among them"""
    if build and build in v['game_builds']:
        return T('browse_tested', build=build), False
    if build:
        return T('browse_untested', build=v['game_builds'][0], here=build), True
    return T('browse_tested', build=v['game_builds'][0]), False


def item(e, entries, have, here, build, quest_ok):
    """one row of the browser, for the window. entries: the list's entries, or their _Lookup"""
    look = entries if isinstance(entries, _Lookup) else _Lookup(entries)
    v, why = choose(e, here)
    if v is None or (e['kind'] == 'h3mod' and not quest_ok):
        why = why or T('problem_quest_unavailable')
    row = installed_row(e, have)
    inst = (row.get('version') or '') if row else None
    shown = v or e['versions'][0]
    action = None
    if not why:
        if row is None:
            action = 'install'
        elif inst and MU.newer(_vtuple(shown['version']), inst):
            action = 'update'
    said = False                                     # the reason already names what it needs
    if action:
        try:
            plan(look, e, have, here, quest_ok)
        except Refused as r:
            why, action, said = str(r), None, True
    needs = []
    for mid, least in ([] if said else shown['deps']):
        dep = look.get(mid)
        name = dep['name'] if dep else mid
        needs.append(f'{name} {least}' if least else name)
    tested, untested = tested_text(shown, build)
    if why:
        state = MM.shorten(why).split(',')[0]        # "needs Example Library": the row is narrow
    elif row is not None and action == 'update':
        state = T('state_update', version=shown['version'])
    elif row is not None:
        state = T('browse_state_installed')
    else:
        state = ''
    return {'id': e['id'], 'kind': e['kind'], 'name': e['name'], 'author': e['author'],
            'description': e['description'], 'license': e['license'], 'tags': list(e['tags']), 'home': e['home'],
            'version': shown['version'], 'size': shown['size'], 'installed': inst, 'row': row['id'] if row else None,
            'action': action, 'state': state, 'problem': bool(why), 'why': why, 'tested': tested,
            'untested': untested, 'needs': needs}


def view(data, rows=None, fetch_now=True, net=None, here=None, build=None, running=False, say=None):
    """the browser's list -> {'state': ok | empty | offline | damaged | format, 'line' (what the window says about the
    list, or ''), 'running', 'items', 'left_out'}. fetch_now: read the list from the network (the player opened the
    browser or pressed Refresh); else the copy that was read last."""
    say = say or (lambda *_: None)
    if fetch_now:
        doc, problem = fetch(data, net, say=say)
    else:
        c = cached(data)
        doc, problem = (c['index'], None) if c and c.get('url') == index_url() else (None, 'offline')
    out = {'state': problem or 'ok', 'line': '', 'running': bool(running), 'items': [], 'left_out': 0}
    if doc is not None:
        state, entries, bad = read_index(doc)
        out.update(state=state, left_out=bad)
        if bad:
            say(f'mod list: {bad} entr{"y" if bad == 1 else "ies"} left out (not as the list format says)')
        if entries:
            rows = MM.list_mods(data) if rows is None else rows
            have = installed(rows)
            quest_ok = MM.importer() is not None
            look = _Lookup(entries)
            out['items'] = [item(e, look, have, here, build, quest_ok) for e in entries]
    out['line'] = {'offline': T('browse_offline'), 'damaged': T('browse_damaged'),
                   'format': T('browse_format')}.get(out['state'], '')
    if not out['line'] and running:
        out['line'] = T('browse_running')
    return out


# ------------------------------------------------------------------------------------------------- downloading
def downloads_dir(data):
    return os.path.join(data, 'cache', DOWNLOADS)


def download(data, v, net=None, progress=None):
    """the version's file, checked by size and SHA-256 -> its path, <data>\\cache\\mod_browse\\<sha256>\\<file> (the
    file keeps the list's name: the install reads it). Raises Refused('damaged' | 'address'), OSError (offline)"""
    net = net or NET
    size, want = int(v['size']), v['sha256']
    folder = os.path.join(downloads_dir(data), want)
    dst = os.path.join(folder, v['file'])
    if os.path.isfile(dst) and os.path.getsize(dst) == size and MM.sha256_file(dst) == want:
        return dst
    url = v['url']
    if not MU.allowed(url, DOWNLOAD_HOSTS):
        raise Refused('address')
    for _ in range(MAX_REDIRECTS + 1):
        r = net.open(url, {'User-Agent': AGENT, 'Accept': 'application/octet-stream'}, timeout=DOWNLOAD_TIMEOUT)
        if r.status in (301, 302, 303, 307, 308):
            loc = r.header('Location')
            r.close()
            nxt = urllib.parse.urljoin(url, loc or '')
            if not loc or not MU.allowed(nxt, DOWNLOAD_HOSTS):
                raise Refused('address')
            url = nxt
            continue
        break
    else:
        raise Refused('address')
    part = dst + '.part'
    try:
        shutil.rmtree(folder, ignore_errors=True)
        os.makedirs(folder, exist_ok=True)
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
    except BaseException:
        shutil.rmtree(folder, ignore_errors=True)
        raise
    finally:
        r.close()


def _drop(path):
    shutil.rmtree(os.path.dirname(path), ignore_errors=True)


# ------------------------------------------------------------------------------------------------- installing
def install(data, mid, net=None, progress=None, here=None, build=None, running=False, say=None):
    """Install one mod of the list (the copy the window shows), what it needs first -> {'ok', 'ids', 'lines', 'code'}.
    progress(n, total, name) -> the file's progress(done, size), or None. Never raises for a refusal."""
    say = say or (lambda *_: None)
    if running:
        return {'ok': False, 'ids': [], 'lines': [T('browse_running')], 'code': 'running'}
    c = cached(data)
    doc = c['index'] if c and c.get('url') == index_url() else fetch(data, net, say=say)[0]
    if doc is None:
        return {'ok': False, 'ids': [], 'lines': [T('browse_offline')], 'code': 'offline'}
    state, entries, _ = read_index(doc)
    if state == 'format':
        return {'ok': False, 'ids': [], 'lines': [T('browse_format')], 'code': 'format'}
    target = next((e for e in entries if e['id'].lower() == str(mid).lower()), None)
    if target is None:
        return {'ok': False, 'ids': [], 'lines': [T('browse_unknown', id=MM.clean(str(mid), 100))], 'code': 'unknown'}
    rows = MM.list_mods(data)
    have = installed(rows)
    it = item(target, entries, have, here, build, MM.importer() is not None)
    if it['problem']:
        return {'ok': False, 'ids': [], 'lines': [it['why']], 'code': 'refused'}
    if not it['action']:
        return {'ok': False, 'ids': [], 'lines': [T('browse_have', name=target['name'])], 'code': 'installed'}
    try:
        steps = plan(entries, target, have, here, MM.importer() is not None)
    except Refused as e:
        return {'ok': False, 'ids': [], 'lines': [str(e)], 'code': 'refused'}
    say('mod list: ' + ', '.join(f'{e["id"]} {v["version"]}' for e, v in steps))
    # every file first: nothing is changed until all of them are here and match the list
    paths = []
    for n, (e, v) in enumerate(steps, 1):
        try:
            paths.append(download(data, v, net, progress(n, len(steps), e['name']) if progress else None))
        except Refused as r:
            say(f'mod list: {e["id"]} {v["version"]}: {r} ({v["url"]})')
            key = 'browse_bad_address' if str(r) == 'address' else 'browse_damaged_file'
            return {'ok': False, 'ids': [], 'lines': [T(key, name=e['name'])], 'code': str(r)}
        except (OSError, ValueError, MU.Blocked) as r:
            say(f'mod list: {e["id"]} {v["version"]}: download failed ({r})')
            return {'ok': False, 'ids': [], 'lines': [T('browse_no_download', name=e['name'])], 'code': 'offline'}
    ids, lines = [], []
    for (e, v), path in zip(steps, paths):
        got = MM.install(data, path)
        ids += got['ids']
        lines += got['lines']
        _drop(path)
        if not got['ok']:
            return {'ok': False, 'ids': ids, 'lines': lines, 'code': 'refused'}
        want = ('quest:' if e['kind'] == 'h3mod' else 'bepinex:') + e['id']
        if not any(i.lower() == want.lower() for i in got['ids']):
            say(f'mod list: {e["id"]} installed as {", ".join(got["ids"]) or "nothing"}, not under its listed ID')
    return {'ok': True, 'ids': ids, 'lines': lines, 'code': 'installed'}
