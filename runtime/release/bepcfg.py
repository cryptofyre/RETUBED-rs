"""BepInEx 5 config files (BepInEx\\config\\*.cfg), read for the Mods page and written back in place.

A plugin's settings are in BepInEx\\config\\<GUID>.cfg, written by BepInEx the first time the plugin starts. BepInEx's
own settings are in BepInEx.cfg, in the same format. As BepInEx 5's ConfigFile writes and reads it:

  ## Settings file was created by plugin Name v1.0     a comment: a line that starts with # (after spaces)
  [Section]                                            a section: a line in square brackets
  ## What the setting does (a ## line per line)        above each entry BepInEx writes its description,
  # Setting type: Boolean                              its type,
  # Default value: true                                its default,
  # Acceptable values: A, B, C                         a list of values, or
  # Acceptable value range: From 0 to 10               a range; and for a flags enum
  # Multiple values can be set at the same time by separating them with , (e.g. Debug, Warning)
  Key = value                                          an entry: split at the first =, both sides trimmed

Any other line (blank, no =) is skipped by BepInEx, and kept here as it is. A key that is in one section twice counts
once, the last one (BepInEx reads them in order).

Writing changes only the values that changed: the text between "= " and the line's trailing spaces. Every other byte
stays: comments, order, line endings, a BOM, unknown lines, and bytes that are not UTF-8. A value is written so that
BepInEx reads back the same value. Strings use BepInEx's own escaping. It leaves a backslash single (C:\\Games\\H3VR
stays as it is, and BepInEx reads a drive path as it is); when that would not read back the same (a \\\\server path,
a backslash before a letter BepInEx unescapes), backslashes are doubled.

The file belongs to the mod and may be edited by hand or hostile: nothing in it raises. Callers cap what they show
(modman.settings).
"""
import hashlib
import math
import re

BOM = '\ufeff'
_LINE = re.compile(r'([^\r\n]*)(\r\n|\r|\n|$)')
_PATHLIKE = re.compile(r'^"?\w:\\(?!\\)(?!.+\\\\)')   # TomlTypeConverter: a drive path with single backslashes is kept
_ESCAPE = {'\0': '\\0', '\a': '\\a', '\b': '\\b', '\t': '\\t', '\n': '\\n', '\v': '\\v', '\f': '\\f', '\r': '\\r',
           "'": "\\'", '"': '\\"'}
_UNESCAPE = {'0': '\0', 'a': '\a', 'b': '\b', 't': '\t', 'n': '\n', 'v': '\v', 'f': '\f', 'r': '\r', "'": "'",
             '"': '"', '\\': '\\'}
_RANGE = re.compile(r'^from\s+(\S+)\s+to\s+(\S+)\s*$', re.I)
_INT = re.compile(r'^[+-]?\d+$')
_FLOAT = re.compile(r'^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$')
FOLDER_KEY = re.compile(r'(path|folder|dir|directory)$', re.I)
INT_RANGE = {'Byte': (0, 255), 'SByte': (-128, 127), 'Int16': (-32768, 32767), 'UInt16': (0, 65535),
             'Int32': (-2 ** 31, 2 ** 31 - 1), 'UInt32': (0, 2 ** 32 - 1), 'Int64': (-2 ** 63, 2 ** 63 - 1),
             'UInt64': (0, 2 ** 64 - 1)}
FLOAT_TYPES = ('Single', 'Double', 'Decimal')


class Invalid(ValueError):
    """a value that cannot be written: reason is one of 'whole', 'number', 'range', 'choice', 'one_line'"""

    def __init__(self, entry, reason):
        super().__init__(reason)
        self.entry, self.reason = entry, reason


# ------------------------------------------------------------------------------------------------- bytes and lines
def decode(blob):
    """(bom, text): UTF-8, with bytes that are not UTF-8 kept for the way back (surrogateescape)"""
    if blob.startswith(b'\xef\xbb\xbf'):
        return BOM, blob[3:].decode('utf-8', 'surrogateescape')
    return '', blob.decode('utf-8', 'surrogateescape')


def encode(bom, text):
    return (bom + text).encode('utf-8', 'surrogateescape')


def split_lines(text):
    """[[body, end]]: the line ends as .NET's ReadAllLines splits them (\\r\\n, \\n, \\r); end is '' for a last line
    without one. ''.join of body + end is the text again."""
    out = []
    for m in _LINE.finditer(text):
        if not m.group(0):
            break
        out.append([m.group(1), m.group(2)])
    return out


# ------------------------------------------------------------------------------------------------- strings as BepInEx
def unescape(s):
    """TomlTypeConverter.Unescape"""
    out, i, n = [], 0, len(s)
    while i < n:
        j = s.find('\\', i)
        if j < 0 or j == n - 1:
            out.append(s[i:])
            break
        out.append(s[i:j])
        c = s[j + 1]
        out.append(_UNESCAPE.get(c, '\\' + c))
        i = j + 2
    return ''.join(out)


def read_string(raw):
    """the string BepInEx reads from a value as written in the file"""
    return raw if _PATHLIKE.match(raw) else unescape(raw)


def escape(s, double=False):
    """TomlTypeConverter.Escape (a backslash stays single), or with backslashes doubled"""
    return ''.join(_ESCAPE.get(c, '\\\\' if c == '\\' and double else c) for c in s)


def write_string(s):
    """the text to write so that BepInEx reads s back (s without spaces at either end: BepInEx trims them)"""
    for double in (False, True):
        w = escape(s, double)
        if read_string(w) == s:
            return w
    return escape(s, True)


# ------------------------------------------------------------------------------------------------- reading
def ref_of(section, key):
    """a short, stable name of an entry for the window to send back"""
    return hashlib.sha1((section + '\0' + key).encode('utf-8', 'surrogatepass')).hexdigest()[:16]


def _meta(comments):
    desc, typ, default, choices, rng, multi = [], '', None, None, None, False
    for c in comments:
        if c.startswith('##'):
            desc.append(c[2:].strip())
            continue
        body = c[1:].strip()
        low = body.lower()
        rest = body.split(':', 1)[1].strip() if ':' in body else ''
        if low.startswith('setting type:'):
            typ = rest
        elif low.startswith('default value:'):
            default = rest
        elif low.startswith('acceptable values:'):
            choices = [x.strip() for x in rest.split(',') if x.strip()]
        elif low.startswith('acceptable value range:'):
            m = _RANGE.match(rest)
            rng = (m.group(1), m.group(2)) if m else None
        elif low.startswith('multiple values can be set'):
            multi = True
    return {'description': desc, 'type': typ, 'default': default, 'choices': choices, 'range': rng, 'multi': multi}


def kind_of(e):
    """the editor an entry gets: bool, choice, int, number, folder, or text"""
    t = e['type']
    if t == 'Boolean':
        return 'bool'
    if e['choices'] and not e['multi']:
        return 'choice'
    if t in INT_RANGE:
        return 'int'
    if t in FLOAT_TYPES:
        return 'number'
    if t == 'String' and FOLDER_KEY.search(e['key']):
        return 'folder'
    return 'text'


def parse(text):
    """-> (lines, entries). lines: split_lines(text). entries, in file order: {'line': index into lines, 'section',
    'key', 'raw' (the value as written), 'description' [lines], 'type', 'default' (as written, or None), 'choices'
    (or None), 'range' ((low, high) as written, or None), 'multi', 'kind', 'ref'}"""
    lines = split_lines(text)
    section, comments, found = '', [], {}
    for i, (body, _) in enumerate(lines):
        s = body.strip()
        if i == 0 and s.startswith(BOM):
            s = s[1:].strip()
        if s.startswith('#'):
            comments.append(s)
            continue
        if s.startswith('[') and s.endswith(']'):
            section, comments = s[1:-1], []
            continue
        if '=' not in s:
            comments = []
            continue
        key, raw = (x.strip() for x in s.split('=', 1))
        e = dict(_meta(comments), line=i, section=section, key=key, raw=raw)
        comments = []
        if not key:
            continue
        e['kind'] = kind_of(e)
        e['ref'] = ref_of(section, key)
        found.pop((section, key), None)               # the later one counts, at its own place
        found[(section, key)] = e
    return lines, list(found.values())


def value_of(e, raw=None):
    """what the window shows and edits: the string BepInEx reads for String entries, the text as written otherwise;
    a Boolean as true or false"""
    raw = e['raw'] if raw is None else raw
    if e['type'] == 'String':
        return read_string(raw)
    if e['kind'] == 'bool':
        return raw.strip().lower()
    return raw


def default_of(e):
    return None if e['default'] is None else value_of(e, e['default'])


def find(entries, section, key):
    return next((e for e in entries if e['section'] == section and e['key'] == key), None)


# ------------------------------------------------------------------------------------------------- writing
def _number(text):
    if _INT.match(text):
        return int(text)
    if _FLOAT.match(text):
        v = float(text)
        return v if math.isfinite(v) else None
    return None


def to_file(e, value):
    """the text to write for value (as the window edits it). Raises Invalid."""
    value = ''.join(c for c in str(value) if not 0xD800 <= ord(c) <= 0xDFFF).strip()
    kind = e['kind']
    if kind == 'bool':
        if value.lower() not in ('true', 'false'):
            raise Invalid(e, 'choice')
        return value.lower()
    if kind == 'choice':
        hit = next((c for c in e['choices'] if c.lower() == value.lower()), None)
        if hit is None and value != e['raw']:
            raise Invalid(e, 'choice')
        return hit if hit is not None else value
    if kind in ('int', 'number'):
        if kind == 'int' and not _INT.match(value):
            raise Invalid(e, 'whole')
        v = _number(value)
        if v is None:
            raise Invalid(e, 'number')
        low, high = INT_RANGE.get(e['type'], (None, None))
        if e['range']:
            lo, hi = _number(e['range'][0]), _number(e['range'][1])
            low = lo if lo is not None else low
            high = hi if hi is not None else high
        if (low is not None and v < low) or (high is not None and v > high):
            raise Invalid(e, 'range')
        return value
    if e['type'] == 'String':
        return write_string(value)
    if '\r' in value or '\n' in value:
        raise Invalid(e, 'one_line')
    return value


def set_line(body, written):
    """an entry's line with its value replaced: the key, the spaces around =, and trailing spaces stay"""
    eq = body.index('=')
    head, rest = body[:eq + 1], body[eq + 1:]
    if not rest.strip():
        return head + (rest or ' ') + written
    lead = len(rest) - len(rest.lstrip())
    trail = len(rest) - len(rest.rstrip())
    return head + rest[:lead] + written + rest[len(rest) - trail:]


def apply(text, changes):
    """changes: {ref: value as the window edits it}. Only entries whose value differs from what is there are written.
    -> (text, [refs written], [refs not found]). Raises Invalid (nothing written then)."""
    lines, entries = parse(text)
    by_ref = {e['ref']: e for e in entries}
    written, missing = [], []
    for ref, value in changes.items():
        e = by_ref.get(ref)
        if e is None:
            missing.append(ref)
            continue
        if str(value).strip() == value_of(e):
            continue
        out = to_file(e, value)
        if out == e['raw']:
            continue
        lines[e['line']][0] = set_line(lines[e['line']][0], out)
        written.append(ref)
    return ''.join(b + n for b, n in lines), written, missing


def set_value(text, section, key, value, add=None):
    """one entry set (BepInEx.cfg, by RETUBED): in place when it is there; else added to the end of its section, or
    as a new section at the end, with add (the lines above it: description, type, default) -> text"""
    lines, entries = parse(text)
    e = find(entries, section, key)
    if e is not None:
        if value_of(e) == value:
            return text
        lines[e['line']][0] = set_line(lines[e['line']][0], to_file(e, value))
        return ''.join(b + n for b, n in lines)
    nl = next((n for _, n in lines if n), '\r\n')
    block = [ln for ln in (add or [])] + [f'{key} = {value}']
    starts = [i for i, (b, _) in enumerate(lines) if b.strip() == f'[{section}]']
    if not starts:
        body = ''.join(b + n for b, n in lines)
        if body and not body.endswith(('\n', '\r')):
            body += nl
        return body + ('' if not body or body.endswith(nl + nl) else nl) + f'[{section}]{nl}{nl}' + nl.join(block) + nl
    # after the last entry of the section (before the blank lines and the next section)
    at = starts[-1] + 1
    for i in range(starts[-1] + 1, len(lines)):
        s = lines[i][0].strip()
        if s.startswith('[') and s.endswith(']'):
            break
        if s:
            at = i + 1
    if at > 0 and not lines[at - 1][1]:
        lines[at - 1][1] = nl
    lines[at:at] = [['', nl]] + [[ln, nl] for ln in block]
    return ''.join(b + n for b, n in lines)
