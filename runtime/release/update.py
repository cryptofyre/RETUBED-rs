"""RETUBED update: get a newer RETUBED release into this folder.

  RETUBED.exe --update              look on the project's release page for a newer RETUBED, download it, put it in place
  RETUBED.exe --update <zip>        the same with a release zip already on this PC
  (dragging a RETUBED zip onto RETUBED.exe does the second)

RETUBED.exe's window runs it through gui.py (update); from a command line:
  <app>\\python\\python.exe -E -s <app>\\converter\\recomp\\release\\update.py --data <data> [ZIP] [--yes]

What happens:
  1. which release is here (app\\release.json) and which is offered: the newest release on the project page that
     carries RETUBED-update.json (written by build_release.py beside the zip: version, the game build it supports,
     the zip's name, size and SHA-256, and what is new), or the release.json inside the given zip
  2. the new release is put together in <data>\\update\\staged:
       from the project page: only the files that differ from the release that is here are downloaded - they are read
       out of the release zip on the server piece by piece (HTTP Range requests; stage_delta) - and the rest is copied
       from the app folder here. Every file is checked against the new release's own list (RELEASE_FILES.tsv: size and
       SHA-256), so the result is the unpacked zip, file for file. Two releases usually differ by about 2.5 MB of
       a 206 MB zip. Where that does not work (a server that sends no pieces), the whole zip is downloaded into
       <data>\\update (resumed if a part is there), checked against its SHA-256 and unpacked.
       from a zip on this PC: the zip is unpacked.
  3. <data>\\update\\ready.json is written and this script ends with exit code 30. RETUBED.exe - which cannot be
     replaced while this window runs on the release's own Python - then moves the new files into place (the old app
     folder is set aside as app.old and removed once the new RETUBED.exe has started), and opens the setup: the game
     has to be built again with the new RETUBED, and from new game files when the release is for another build of the
     game. The person has said yes to the update by then (accepted.json), so the setup does not ask again.
Saves and settings are not touched: they live in the Windows user folder (or recompdata\\userdata), not in app.

By itself (a person starting RETUBED.exe, in its window; never under RecompLauncher), and only when the person said
yes to it: the window asks once ("Check for updates automatically", gui.py; first_run.py in a console) and the answer
is "check" in <data>\\update\\settings.json. Until it is answered, and after a no, nothing below happens.
  * when the window opens (gui.py status --start), start_check(): at most every 20 hours it starts `update.py --check`
    in the background, which reads the release page and writes what it found to <data>\\update\\offer.json. Nothing is
    downloaded by it.
  * when offer.json names a newer release, the window shows it beside Play (pending(), offer_view()); the person
    presses Update or does not. The window then runs this script's run() without questions (gui.py update).
  * the window's Options has the switch; `update.py on | off --data <data>` is the same from a command line.

The only network use is here: the list of releases and the files of one release, from github.com, with nothing about
this PC or its user in the request.
For tests of a whole release folder (and for a mirror of the release page): the environment variable
RETUBED_UPDATE_FEED is the address of the list of releases in place of github.com's.
Exit codes: 0 nothing to do (up to date) or declined, 30 staged: RETUBED.exe finishes the update, 1 failed (said why).
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
APP = os.path.normpath(os.path.join(HERE, '..', '..', '..'))      # <app>
REPO = 'cryptofyre/RETUBED-rs'
FEED = 'https://api.github.com/repos/{repo}/releases?per_page=10'
FEED_ASSET = 'RETUBED-update.json'
AGENT = 'RETUBED-updater'
EXIT_OK, EXIT_FAILED, EXIT_STAGED = 0, 1, 30
NEEDED_BASE = ('RETUBED.exe', 'app/release.json', 'app/python/python.exe')
NEEDED_LAYOUTS = (
    ('app/converter/runtime/release/rl_build.py', 'app/converter/runtime/release/update.py'),
    ('app/converter/recomp/release/rl_build.py', 'app/converter/recomp/release/update.py'),
)
SUPPORTED_CANDIDATES = ('app/converter/runtime/supported.json', 'app/converter/recomp/supported.json')
NEEDED = NEEDED_BASE + NEEDED_LAYOUTS[0]


def _missing_needed(has_file):
    missing = [n for n in NEEDED_BASE if not has_file(n)]
    if not any(all(has_file(p) for p in layout) for layout in NEEDED_LAYOUTS):
        missing.extend(NEEDED_LAYOUTS[0])
    return missing
TABLE = 'app/RELEASE_FILES.tsv'      # size and SHA-256 of every file in app/ (not of itself and release.json)
SETTINGS, OFFER, ACCEPTED = 'settings.json', 'offer.json', 'accepted.json'     # in <data>\update
CHECK_EVERY = 20 * 3600              # looking at the release page by itself: at most this often

INPUT = input   # tests replace it


def say(*lines):
    for ln in lines:
        print(ln, flush=True)


def ask_yes(prompt, default=True):
    while True:
        try:
            s = INPUT(prompt + (' [Y/n] ' if default else ' [y/N] ')).strip().lower()
        except EOFError:
            raise KeyboardInterrupt
        if not s:
            return default
        if s in ('y', 'yes'):
            return True
        if s in ('n', 'no'):
            return False
        say('  Please type y (yes) or n (no) and press Enter.')


class Stop(Exception):
    pass


class NoDelta(Exception):
    """the changed files could not be read out of the zip on the server: the whole zip is downloaded instead"""


def version_key(v):
    """'0.10.2' -> (0, 10, 2): versions compare by their numbers"""
    out = []
    for part in str(v or '').lstrip('vV').split('.'):
        digits = ''.join(ch for ch in part if ch.isdigit())
        out.append(int(digits) if digits else 0)
    return tuple(out)


def describe(rel):
    game = rel.get('game_build')
    return f'RETUBED {rel.get("version", "?")}' + (f' (for game build {game})' if game else '')


def read_json(path, default=None):
    try:
        with open(path, encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def write_json(path, doc):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + '.tmp', 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1)
    os.replace(path + '.tmp', path)


def local_release(app=APP):
    rel = read_json(os.path.join(app, 'release.json'), {})
    return rel if isinstance(rel, dict) else {}


def local_game_build(app):
    for rel in ('runtime/supported.json', 'recomp/supported.json'):
        try:
            data = read_json(os.path.join(app, 'converter', *rel.split('/')), {})
            return data['game']['build']
        except (KeyError, TypeError):
            continue
    return None


def here_now(app):
    """the release in <app>, with the game build it is for filled in"""
    have = local_release(app)
    have.setdefault('game_build', game_build_of(have) or local_game_build(app))
    return have


def game_build_of(rel):
    """the game build a release.json or feed entry is for (older release.json files do not say: None)"""
    return rel.get('game_build') or (rel.get('game') or {}).get('build')


def newer(offer, have):
    """is the offered release one to move to? A higher version, or the same version built again (other build id)"""
    a, b = version_key(offer.get('version')), version_key(have.get('version'))
    if a != b:
        return a > b
    if have.get('native_recomp'):
        return False
    return bool(offer.get('build_id')) and offer.get('build_id') != have.get('build_id') \
        and str(offer.get('built', '')) > str(have.get('built', ''))


# ------------------------------------------------------------------------------------------------- the release page
def fetch(url, timeout=30):
    req = urllib.request.Request(url, headers={'User-Agent': AGENT, 'Accept': 'application/vnd.github+json'})
    return urllib.request.urlopen(req, timeout=timeout)


def find_offer(feed_url):
    """the newest release that carries RETUBED-update.json -> that document (with 'url' of the zip), or None"""
    try:
        with fetch(feed_url) as r:
            releases = json.loads(r.read().decode('utf-8'))
    except urllib.error.HTTPError as e:
        raise Stop(f'The release page could not be read ({e.code} {e.reason}).' + (
            ' The project page is not public (yet): download the zip yourself and drag it onto RETUBED.exe.'
            if e.code in (401, 403, 404) else ''))
    except (OSError, ValueError) as e:
        raise Stop(f'The release page could not be read: {e}. Check the internet connection, or download the zip '
                   'yourself and drag it onto RETUBED.exe.')
    best = None
    for rel in releases if isinstance(releases, list) else []:
        if rel.get('draft'):
            continue
        assets = {a.get('name'): a.get('browser_download_url') for a in rel.get('assets') or []}
        if FEED_ASSET not in assets:
            continue
        try:
            with fetch(assets[FEED_ASSET]) as r:
                doc = json.loads(r.read().decode('utf-8'))
        except (OSError, ValueError):
            continue
        if doc.get('zip') not in assets:
            continue
        doc['url'] = assets[doc['zip']]
        doc['page'] = rel.get('html_url')
        if best is None or version_key(doc.get('version')) > version_key(best.get('version')):
            best = doc
    return best


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while True:
            b = f.read(4 << 20)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def download(offer, folder, progress=None):
    """the offered zip into <folder>, resuming a part; checked by size and SHA-256 -> its path"""
    os.makedirs(folder, exist_ok=True)
    dst = os.path.join(folder, os.path.basename(offer['zip']))
    want_size, want_sha = int(offer.get('size') or 0), str(offer.get('sha256') or '').lower()
    if os.path.isfile(dst) and (not want_sha or sha256_file(dst) == want_sha):
        return dst
    part = dst + '.part'
    have = os.path.getsize(part) if os.path.isfile(part) else 0
    if want_size and have > want_size:
        os.remove(part)
        have = 0
    req = urllib.request.Request(offer['url'], headers={'User-Agent': AGENT, **({'Range': f'bytes={have}-'} if have else {})})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            if have and r.status != 206:      # the server sent the whole file again
                have = 0
            with open(part, 'ab' if have else 'wb') as f:
                done, last = have, 0.0
                while True:
                    b = r.read(1 << 20)
                    if not b:
                        break
                    f.write(b)
                    done += len(b)
                    if progress and time.time() - last > 0.5:
                        last = time.time()
                        progress(done, want_size)
    except (OSError, ValueError) as e:
        raise Stop(f'The download stopped: {e}. Start the update again: it continues where it stopped.')
    if want_size and os.path.getsize(part) != want_size:
        raise Stop('The download is incomplete. Start the update again: it continues where it stopped.')
    if want_sha and sha256_file(part) != want_sha:
        os.remove(part)
        raise Stop('The downloaded file is damaged (its SHA-256 is not the release\'s). It was deleted; try again.')
    os.replace(part, dst)
    return dst


# ------------------------------------------------------------------------------------------------- staging
def unsafe_name(name):
    name = name.replace('\\', '/')
    return name.startswith('/') or '..' in name.split('/') or ':' in name


def release_in_zip(path):
    """the release.json inside a RETUBED release zip (its game build filled in), or raises Stop"""
    try:
        with zipfile.ZipFile(path) as z:
            names = set(z.namelist())
            missing = _missing_needed(lambda n: n in names)
            if missing:
                older = ('app/converter/runtime/release/update.py' in missing
                         or 'app/converter/recomp/release/update.py' in missing) and len(missing) == 1
                raise Stop(f'{path} is not a RETUBED release zip this version can update to'
                           + (' (it is an older release, from before updates).' if older else f' ({missing[0]} is not in it).'))
            rel = json.loads(z.read('app/release.json').decode('utf-8'))
            if not game_build_of(rel):
                for sup_name in SUPPORTED_CANDIDATES:
                    if sup_name in names:
                        try:
                            sup = json.loads(z.read(sup_name).decode('utf-8'))
                            rel['game_build'] = sup['game']['build']
                            break
                        except (KeyError, ValueError):
                            pass
            return rel
    except (OSError, zipfile.BadZipFile) as e:
        raise Stop(f'{path} could not be read as a zip: {e}')


def new_staged(data):
    """an empty <data>\\update\\staged (and no ready.json of an earlier try) -> (staged, ready)"""
    up = os.path.join(data, 'update')
    staged, ready = os.path.join(up, 'staged'), os.path.join(up, 'ready.json')
    if os.path.exists(ready):
        os.remove(ready)
    shutil.rmtree(staged, ignore_errors=True)
    os.makedirs(staged)
    return staged, ready


def finish_staged(staged, ready, rel):
    missing = _missing_needed(lambda n: os.path.isfile(os.path.join(staged, *n.split('/'))))
    if missing:
        shutil.rmtree(staged, ignore_errors=True)
        raise Stop(f'The unpacked release is incomplete ({missing[0]} is missing).')
    write_json(ready, {'version': rel.get('version'), 'build_id': rel.get('build_id'), 'game_build': game_build_of(rel),
                       'staged': staged, 'made': time.strftime('%Y-%m-%dT%H:%M:%S')})
    return staged


def stage(zip_path, data, rel):
    """unpack the release into <data>\\update\\staged, check it, write ready.json -> the staged folder"""
    staged, ready = new_staged(data)
    try:
        with zipfile.ZipFile(zip_path) as z:
            for info in z.infolist():
                if unsafe_name(info.filename):
                    raise Stop(f'{zip_path} has a file path that does not belong in a release ({info.filename}).')
            z.extractall(staged)
    except (OSError, zipfile.BadZipFile) as e:
        shutil.rmtree(staged, ignore_errors=True)
        raise Stop(f'The new release could not be unpacked: {e}')
    return finish_staged(staged, ready, rel)


class RangeFile:
    """A file on a web server as the seekable file object zipfile wants, read in pieces by HTTP Range requests.
    What was read is kept, a read that carries on where the last one ended asks for more at a time (a large member
    is a few requests, not thousands), and the end of the file - where a zip keeps its directory - comes first.
    Every request names both ends of its piece: GitHub's file server answers a request for "the last n bytes"
    (bytes=-n) with 501. The length is the release's own (size in RETUBED-update.json); without it, a first one-byte
    request tells it. A server that answers a Range request with the whole file raises NoDelta."""
    FIRST, MOST = 64 << 10, 4 << 20

    def __init__(self, url, size=0, tail=128 << 10, timeout=60):
        self.url = self.url0 = url
        self.timeout = timeout
        self.pos, self.parts, self.requests, self.fetched = 0, [], 0, 0      # parts: [(start, bytes)], no overlaps needed
        self.ahead, self.last_end = self.FIRST, None
        if not size or size <= 0:
            start, data, size = self._get('bytes=0-0')
            self.parts.append((start, data))
        first = max(0, size - tail)
        start, data, self.size = self._get(f'bytes={first}-{size - 1}')
        if self.size != size or start != first:
            raise NoDelta(f'the zip on the server is {self.size} bytes, not {size}')
        self.parts.append((start, data))

    def _get(self, rng):
        last = None
        for url in dict.fromkeys((self.url, self.url0)):       # the address a redirect led to, then the first again
            req = urllib.request.Request(url, headers={'User-Agent': AGENT, 'Range': rng})
            try:
                with urllib.request.urlopen(req, timeout=self.timeout) as r:
                    if getattr(r, 'status', None) != 206:
                        raise NoDelta('the server does not send parts of a file')
                    cr = r.headers.get('Content-Range') or ''       # bytes 0-99/1234
                    try:
                        span, total = cr.split(' ', 1)[1].split('/')
                        start = int(span.split('-')[0])
                        total = int(total)
                    except (IndexError, ValueError):
                        raise NoDelta(f'unexpected Content-Range {cr!r}')
                    data = r.read()
                    self.url = r.geturl() or url
            except urllib.error.HTTPError as e:
                last = e
                if e.code in (401, 403) and url != self.url0:   # a signed address that ran out: ask the first again
                    continue
                raise NoDelta(f'{e.code} {e.reason}')
            self.requests += 1
            self.fetched += len(data)
            return start, data, total
        raise NoDelta(str(last))

    def _have(self, pos):
        for start, data in self.parts:
            if start <= pos < start + len(data):
                return start, data
        return None

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.pos

    def seek(self, off, whence=0):
        self.pos = off if whence == 0 else self.pos + off if whence == 1 else self.size + off
        return self.pos

    def read(self, n=-1):
        if n is None or n < 0:
            n = self.size - self.pos
        out = []
        while n > 0 and self.pos < self.size:
            got = self._have(self.pos)
            if not got:
                self.ahead = min(self.MOST, self.ahead * 2) if self.pos == self.last_end else self.FIRST
                want = max(n, self.ahead)
                nxt = min((s for s, _ in self.parts if s > self.pos), default=self.size)   # up to what is here already
                end = min(self.pos + want, nxt, self.size)
                start, data, _ = self._get(f'bytes={self.pos}-{end - 1}')
                if start != self.pos or not data:
                    raise NoDelta('the server sent another part than the one asked for')
                self.parts.append((start, data))
                self.last_end = start + len(data)
                got = (start, data)
            start, data = got
            piece = data[self.pos - start:self.pos - start + n]
            out.append(piece)
            self.pos += len(piece)
            n -= len(piece)
        return b''.join(out)

    def close(self):
        self.parts = []


def copy_checked(src, dst, size, sha=None, crc=None):
    """copy src to dst when it is the wanted file (size, and SHA-256 or else CRC-32) -> True; else no dst, False"""
    try:
        if os.path.getsize(src) != size:
            return False
        h, c = hashlib.sha256(), 0
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        with open(src, 'rb') as f, open(dst, 'wb') as g:
            while True:
                b = f.read(1 << 20)
                if not b:
                    break
                h.update(b)
                c = zlib.crc32(b, c)
                g.write(b)
    except OSError:
        return False
    ok = h.hexdigest() == sha if sha else (crc is not None and c == crc)
    if not ok:
        os.remove(dst)
    return ok


def stage_delta(offer, app, data, progress=None):
    """Put the offered release together in <data>\\update\\staged from the files of the release in <app> and, for
    what differs, the members of the release zip on the server (read with Range requests; the zip is never downloaded
    whole). Every file of app/ is checked against the new release's RELEASE_FILES.tsv, the two lists against the
    release's build id, RETUBED.exe against release.json: the staged folder is the unpacked zip.
    -> {'rel': the new release.json, 'reused': files, 'downloaded': files, 'bytes': downloaded, 'requests': n}
    Raises NoDelta when it cannot be done this way (nothing is left staged), Stop when the release is not right."""
    url = str(offer.get('url') or '')
    if not url.lower().startswith(('http://', 'https://')):
        raise NoDelta('not a web address')
    top = os.path.dirname(os.path.abspath(app))
    staged = None
    try:
        try:
            size = int(offer.get('size') or 0)
        except (TypeError, ValueError):
            size = 0
        rf = RangeFile(url, size)
        z = zipfile.ZipFile(rf)
        infos = {i.filename.replace('\\', '/'): i for i in z.infolist()}
        for name in infos:
            if unsafe_name(name):
                raise Stop(f'The release has a file path that does not belong in it ({name}).')
        missing = _missing_needed(lambda n: n in infos)
        if TABLE not in infos:
            missing.append(TABLE)
        if missing:
            raise NoDelta(f'{missing[0]} is not in the zip')
        table = z.read(TABLE)
        rel = json.loads(z.read('app/release.json').decode('utf-8'))
        if offer.get('build_id') and rel.get('build_id') != offer['build_id']:
            raise Stop('The zip on the release page is not the release the page describes. Nothing was changed.')
        if hashlib.sha256(table).hexdigest() != rel.get('build_id'):
            raise NoDelta('the list of files is not the one the release names')
        want = {}
        for line in table.decode('utf-8').splitlines()[1:]:
            path, size, sha = line.split('\t')
            want['app/' + path] = (int(size), sha)
        lost = [n for n in want if n not in infos]
        if lost:
            raise NoDelta(f'{lost[0]} is listed but not in the zip')
        staged, ready = new_staged(data)
        files = [(n, i) for n, i in infos.items() if not i.is_dir()]
        total = sum(i.file_size for _, i in files) or 1
        done, last, get = 0, 0.0, []
        for name, info in files:
            dst = os.path.join(staged, *name.split('/'))
            src = os.path.join(app, *name.split('/')[1:]) if name.startswith('app/') else os.path.join(top, *name.split('/'))
            size, sha = want.get(name, (info.file_size, None))
            if not copy_checked(src, dst, size, sha, info.CRC):
                get.append((name, info))
            done += info.file_size
            if progress and time.time() - last > 0.5:
                last = time.time()
                progress('Checking what is here', done, total)
        need = sum(i.compress_size for _, i in get) or 1
        done = 0
        for name, info in sorted(get, key=lambda x: x[1].header_offset):
            dst = os.path.join(staged, *name.split('/'))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            h = hashlib.sha256()
            with z.open(info) as src, open(dst, 'wb') as g:       # zipfile checks the member's CRC-32 at its end
                while True:
                    b = src.read(1 << 20)
                    if not b:
                        break
                    h.update(b)
                    g.write(b)
            if name in want and (os.path.getsize(dst), h.hexdigest()) != want[name]:
                raise NoDelta(f'{name} arrived damaged')
            done += info.compress_size
            if progress:
                progress('Downloading what changed', done, need)
        for name, info in infos.items():
            if info.is_dir():
                os.makedirs(os.path.join(staged, *name.rstrip('/').split('/')), exist_ok=True)
        exe = (rel.get('launcher') or {}).get('sha256')
        if exe and sha256_file(os.path.join(staged, 'RETUBED.exe')) != exe:
            raise NoDelta('RETUBED.exe is not the one the release names')
        finish_staged(staged, ready, rel)
        return {'rel': rel, 'reused': len(files) - len(get), 'downloaded': len(get), 'bytes': rf.fetched,
                'requests': rf.requests}
    except (Stop, NoDelta):
        if staged:
            shutil.rmtree(staged, ignore_errors=True)
        raise
    except (OSError, ValueError, KeyError, zipfile.BadZipFile) as e:
        if staged:
            shutil.rmtree(staged, ignore_errors=True)
        raise NoDelta(f'{e.__class__.__name__}: {e}')


def free_bytes(path):
    p = path
    while not os.path.isdir(p) and os.path.dirname(p) != p:
        p = os.path.dirname(p)
    try:
        return shutil.disk_usage(p).free
    except OSError:
        return None


# ------------------------------------------------------------------------------------------------- by itself
def settings(data):
    s = read_json(os.path.join(data, 'update', SETTINGS), {})
    return s if isinstance(s, dict) else {}


def save_settings(data, **kw):
    s = settings(data)
    s.update(kw)
    write_json(os.path.join(data, 'update', SETTINGS), s)
    return s


def wanted(s):
    """looking for a new version by itself: only when the person said yes to it (the setup's question, or --update on)"""
    return isinstance(s, dict) and s.get('check') is True


def asked(data):
    """has the person answered the question yet (first_run.py asks it once)"""
    return isinstance(settings(data).get('check'), bool)


def check(data, app=APP, feed=None, force=False, now=None):
    """--check, in the background: read the release page (at most every CHECK_EVERY seconds) and leave what it
    offers in <data>\\update\\offer.json, or remove that file when this is the newest. Quiet; never raises."""
    now = time.time() if now is None else now
    s = settings(data)
    if not force and (not wanted(s) or now - float(s.get('last_check') or 0) < CHECK_EVERY):
        return None
    try:
        save_settings(data, last_check=now)
        offer = find_offer(feed or FEED.format(repo=REPO))
        path = os.path.join(data, 'update', OFFER)
        if offer and newer(offer, here_now(app)):
            write_json(path, dict(offer, found=now))
            return offer
        if os.path.exists(path):
            os.remove(path)
    except (Stop, OSError, ValueError):
        pass
    return None


def pending(data, app=APP):
    """the newer release an earlier look found, or None (nothing newer known, or looking is not switched on)"""
    if not wanted(settings(data)):
        return None
    offer = read_json(os.path.join(data, 'update', OFFER))
    if not isinstance(offer, dict) or not newer(offer, here_now(app)):
        return None
    return offer


def offer_view(offer, have):
    """what the window says about an offered release"""
    game = game_build_of(offer)
    return {'version': str(offer.get('version', '?')), 'have': str(have.get('version', '?')),
            'notes': [str(n).strip() for n in offer.get('notes') or [] if str(n).strip()][:6],
            'game_build': game, 'needs_quest': bool(game and game != have.get('game_build'))}


def spawn_check(data):
    """`update.py --check` as a process of its own that nothing waits for (no window, no handles of this one)"""
    exe = sys.executable
    w = os.path.join(os.path.dirname(exe), 'pythonw.exe')
    cmd = [w if os.path.isfile(w) else exe, '-E', '-s', os.path.abspath(__file__), '--check', '--data', data]
    flags = 0x00000008 | 0x08000000 if sys.platform == 'win32' else 0     # DETACHED_PROCESS | CREATE_NO_WINDOW
    try:
        subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         creationflags=flags, close_fds=True)
    except OSError:
        pass


def start_check(data, spawn=None, now=None):
    """the window has opened: start the background look at the release page when it is wanted and due. True when
    it was started. Never raises, and never waits for the network."""
    try:
        if os.environ.get('RECOMPLAUNCHER') == '1':
            return False
        now = time.time() if now is None else now
        s = settings(data)
        if not wanted(s) or now - float(s.get('last_check') or 0) < CHECK_EVERY:
            return False
        (spawn or spawn_check)(data)
        return True
    except Exception:  # noqa: BLE001  (never the reason the window does not open)
        return False


def show_progress(text, end=False):
    """one line that is rewritten in place (a console); gui.py replaces it"""
    print('\r  ' + text + '   ', end='\n' if end else '', flush=True)


# ------------------------------------------------------------------------------------------------- the window
def run(a):
    have = here_now(a.app)
    say('RETUBED update', '==============', f'Here now: {describe(have)}.', '')
    up = os.path.join(a.data, 'update')
    yes = a.yes or a.accepted
    if a.zip:
        zip_path = os.path.abspath(a.zip)
        if not os.path.isfile(zip_path):
            raise Stop(f'There is no file {zip_path}.')
        offer = release_in_zip(zip_path)
        say(f'In that zip: {describe(offer)}.')
        if not newer(offer, have):
            if offer.get('build_id') == have.get('build_id'):
                say('That is the release already here. Nothing to do.')
                return EXIT_OK
            if not yes and not ask_yes('That is not newer than what is here. Put it in place anyway?', default=False):
                return EXIT_OK
    else:
        say('Looking on the project page for a newer RETUBED...')
        offer = find_offer(a.feed or FEED.format(repo=REPO))
        if not offer:
            say('No release with update information was found there. Nothing to do.')
            return EXIT_OK
        if not newer(offer, have):
            say(f'This is the newest release ({describe(offer)}). Nothing to do.')
            return EXIT_OK
        say(f'Available: {describe(offer)}.')
        for n in (offer.get('notes') or [])[:8]:
            say(f'  - {n}')
        zip_path = None
    same_game = game_build_of(offer) and game_build_of(offer) == have.get('game_build')
    say('',
        'After the update the game is built again with the new RETUBED'
        + (' from the game files you already copied (no headset needed).' if same_game else
           '. It is for another version of the game: you will need your Quest with the updated game, connected by USB, '
           'to copy the new game files.' if game_build_of(offer) else '.'),
        'Your saves and your settings are kept.')
    need = (2 if zip_path else 3) * int(offer.get('size') or 250 << 20) + (300 << 20)
    free = free_bytes(a.data)
    if free is not None and free < need:
        raise Stop(f'There is not enough free space for the update on this drive: {free / 2**30:.1f} GB free, about '
                   f'{need / 2**30:.1f} GB needed.')
    if not yes and not ask_yes('Update now?', default=True):
        say('Nothing was changed.')
        return EXIT_OK
    staged = False
    if not zip_path and not a.full:
        def step(what, done, total):
            show_progress(f'{what}: {100 * done // total}%')
        try:
            got = stage_delta(offer, a.app, a.data, step)
            show_progress('', end=True)
            say(f'  {got["downloaded"]} files downloaded ({got["bytes"] / 1e6:.1f} MB), {got["reused"]} are the same as '
                'in the version here.')
            offer = dict(got['rel'], **{k: v for k, v in offer.items() if k in ('game_build',)})
            staged = True
        except NoDelta as e:
            show_progress('', end=True)
            say(f'  The changed files alone could not be fetched ({e}).', '  Downloading the whole release.')
    if not staged:
        if not zip_path:
            def progress(done, total):
                pct = f'{100 * done // total}%' if total else ''
                show_progress(f'Downloading: {pct} ({done / 1e6:.0f} MB' + (f' of {total / 1e6:.0f} MB' if total else '') + ')')
            zip_path = download(offer, up, progress)
            show_progress('', end=True)
            offer_in_zip = release_in_zip(zip_path)
            if offer.get('build_id') and offer_in_zip.get('build_id') != offer['build_id']:
                raise Stop('The downloaded zip is not the release the page describes. Nothing was changed.')
            offer = dict(offer_in_zip, **{k: v for k, v in offer.items() if k in ('game_build',)})
        say('Unpacking the new release...')
        stage(zip_path, a.data, offer)
    # the person has agreed to the update and knows the game is built again: the window that follows does not ask
    write_json(os.path.join(up, ACCEPTED), {'version': offer.get('version'), 'build_id': offer.get('build_id'),
                                            'made': time.strftime('%Y-%m-%dT%H:%M:%S')})
    for name in (OFFER,):
        try:
            os.remove(os.path.join(up, name))
        except OSError:
            pass
    say('', 'Ready. RETUBED now puts the new files in place and builds the game again.')
    return EXIT_STAGED


def switch(a, on):
    save_settings(a.data, check=bool(on))
    say('RETUBED looks for a new version by itself again when you start it (at most once a day), and asks before it '
        'updates.' if on else
        'RETUBED no longer looks for new versions by itself. "Check for updates now" in its Options still does.')
    return EXIT_OK


def main(argv=None):
    try:
        sys.stdout.reconfigure(errors='replace')
    except (AttributeError, ValueError):
        pass
    ap = argparse.ArgumentParser(prog='update.py', description=__doc__.split('\n')[0])
    ap.add_argument('zip', nargs='?', help='a RETUBED release zip on this PC (default: look on the project page); or '
                                           'on / off: look for new versions by itself or not')
    ap.add_argument('--data', required=True, help='the data folder (recompdata)')
    ap.add_argument('--app', default=APP, help='the app folder of the release that is here')
    ap.add_argument('--feed', help='the address of the list of releases (tests)')
    ap.add_argument('--yes', action='store_true', help='do not ask')
    ap.add_argument('--accepted', action='store_true', help='the person has said yes already: do not ask again; '
                                                            'the window stays open only when it failed')
    ap.add_argument('--full', action='store_true', help='download the whole zip, not only the changed files')
    ap.add_argument('--check', action='store_true', help='quiet: look at the release page when it is due and leave '
                                                         'what it offers in <data>/update/offer.json')
    ap.add_argument('--force', action='store_true', help='with --check: look now')
    ap.add_argument('--no-pause', action='store_true')
    a = ap.parse_args(sys.argv[1:] if argv is None else argv)
    a.data = os.path.abspath(a.data)
    a.feed = a.feed or os.environ.get('RETUBED_UPDATE_FEED') or None
    if a.check:
        check(a.data, a.app, a.feed, a.force)
        return EXIT_OK
    try:
        code = switch(a, a.zip.lower() == 'on') if a.zip and a.zip.lower() in ('on', 'off') else run(a)
    except Stop as e:
        say('', str(e))
        code = EXIT_FAILED
    except KeyboardInterrupt:
        say('', 'Stopped. Nothing was changed.')
        code = EXIT_OK
    # staged: RETUBED.exe carries on by itself, nothing to read here
    if code != EXIT_STAGED and not a.no_pause and (a.accepted or not a.yes):
        try:
            INPUT('\nPress Enter to close this window.')
        except (EOFError, KeyboardInterrupt):
            pass
    return code


if __name__ == '__main__':
    sys.exit(main())
