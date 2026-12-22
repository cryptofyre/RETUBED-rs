"""RETUBED: Quest mods for the PC game. Reads the mods made for the Quest version of the game and compiles them into
content modules the PC game loads.

    python recomp/h3mod.py inspect <file>...
    python recomp/h3mod.py check <file> --content <dir>
    python recomp/h3mod.py compile --content <dir> --out <dir> [--force] <file>[::option,option]...
    python recomp/h3mod.py place --out <dir> --game-content <dir>      (and: unplace --game-content <dir>)
    python recomp/h3mod.py stage --game <game folder> --out <dir> --to <new folder>   (a test copy, for the probe)

--content is the converted PC content folder (the one with footlong.base.hdog, .1, .2: the game folder's Content, or
the converter's output); it is only read. Every command prints JSON.

For the launcher's mod manager (all return dicts or lists, never raise on a bad mod file):
  inspect(path)                            what a file is, its metadata and problems; fast, needs no game content
  icon(path)                               the mod's icon.png bytes, or None
  check(path, content_dir)                 does it fit this game content ("fits": False = made for another version)
  compile(content_dir, mods, out_dir, progress=None, force=False, cache_dir=None)
                                           the enabled mods, in order -> modules in out_dir; returns at once when
                                           out_dir is already up to date (up_to_date())
  place(out_dir, game_content_dir)         before a start: copy the modules into the game's Content (refuses stale
                                           ones; notes them in h3mods_placed.json there); unplace(game_content_dir):
                                           take them all out (mods off)
"warnings" of a compiled mod: things that also go wrong on the Quest (a recipe naming an icon its bundle does not
have: the icon stays blank); show them, they do not stop the mod.
Sound banks: the launcher takes the game's sound key from the first Content *.hdog (by name) with a bank entry; the
two mod modules never carry one, and a converted module that does is named so it is listed after footlong.base.
Before each start with Quest mods on: compile(game Content, enabled, out_dir), then place(out_dir, game Content).

Options (the only optional parts the format has: "options" of mod.json, on/off each; no groups, variants, or
descriptions in the Quest manager, which shows each as a checkbox under its mod, starts every one off whatever the
file's "default" says, and ticks the mod when one of its options is ticked). inspect(path)["options"]:
  [{"id": str (stable: the mod's own id, also the "path::id" form), "name": str, "description": str | None (only
    if the mod gives one), "kind": "toggle", "group": None, "default": False (as the Quest manager starts it),
    "file_default": bool (what the file says), "available": bool, "reason": str | None (why not)}]
  check(path, content_dir)["options"]: [{"id", "ok", "fits", "problems"}]: each option on its own on this game build.
  Two options with one id are one checkbox, applied together (as on the Quest).
Choosing options: compile(..., mods=[path | "path::id,id" | (path, [ids]) | {"path": p, "options": [ids]}, ...]).
  An option is applied after the mod's own recipe, in the mod's order, not the order given. An id the mod does not
  have is left out with a warning. per_mod[path]["options"] = the ids asked for, ["options_applied"] = those applied.
  Changing an option recompiles everything (the Quest manager rebuilds both files from scratch on "Apply selection"
  too); with the texture cache that takes about a second.
Order: mods are applied in the order of the list; the Quest manager has no way to order them (its list is the
  order it found the files in), and its rule is the same: each mod is applied after the ones before it, so for a
  field both set the LATER mod wins; list edits (append, duplicate) of both apply, the earlier first; a content ID
  (container name) or bundle name both add stays with the EARLIER mod and the later mod is left out, unless the
  later one marks it "shared" (then it uses the earlier one's); an asset GUID both map goes to the later mod. The
  order and the options are part of what up_to_date() compares, so a reorder recompiles.
Conflicts (after compile): compile(...)["conflicts"] (also in h3mods.json), one entry per pair of mods and thing:
  [{"kind": "field" | "list" | "shared" | "content_id" | "bundle" | "asset", "first": path (earlier in the order),
    "second": path (later), "winner": path | None (None: both apply), "class": the object's class or "",
    "field": the field path ("_roundContainers[0].Capacity") or the name, "objects": [up to 50 names], "count": int,
    "text": sentences for the player from TEXT ("A and B both change the mass of M1911A1_7rd_Magazine. B is lower in
    the list, so its value is used.")}]
Every sentence a player can read is in TEXT (key -> where it shows, text); text_list() / "h3mod.py text --out F"
writes them as a list to rewrite.

The Quest mod format (".h3mod", format 2, the Quest mod manager's: github.com/faulteatscabages/H3VR2-Mod-Manager,
MIT; its compiler Patcher.java is ported here, see "The compiler" below and the notices in NOTICE.md)
-----------------------------------------------------------------------------------------------------------------------
A zip with mod.json (UTF-8 JSON), an optional icon.png, and optional files that mod.json names. mod.json:
  format       2 (the manager refuses any other number: "made for a different version of the mod manager")
  id           the mod's identity: the manager keeps one copy per id (the higher "version" wins); it also seeds the
               path ids of the objects the mod creates
  name, description, kind ("weapon", "npc", "tweak", ...; display only; default "mod")
  version      an integer the author bumps for each release (the manager's online catalog updates by it); missing = 0
               for the manager; inspect() returns it as a string, or None when the mod has none
  min_app      the manager's feature level the mod needs (app 1.3 = 4); a higher one is refused
  core         operations on the game's core bundle (the persistent bundle "footlong.base", which holds every item,
               loot table, room profile ... definition):
                 new        [{"as", "from", "unless_exists"?, "edits"}]: clone a game object (from: {"key": container
                            name} | {"prop_of": item key, "script": sub-definition class} | {"local": an earlier "as"}),
                            then edit the clone; "unless_exists": <key> reuses that object instead when the game has it
                 edit       [{"target", "edits"}]: change existing objects; target as "from", or {"where": {"script":
                            class, "contains": string?}}: every object of that class whose fields mention the string
                 container  [{"key", "asset", "preload", "shared"?}]: give a new object a name the game finds it by
                            (the core's m_Container); preload {"like": key} copies that entry's preload list (with the
                            mod's clones in place of their sources), or a list of references; "shared": true skips a
                            key that already exists (two mods both making the "Modded" spawner folder)
  options      [{"id", "name", "default", "core"}]: checkboxes under the mod, each one more "core" block, applied
               after the mod's own core with the same "as" names; off unless the player turns them on
  bundles      [{"name", "donor" | "file", "cab", "types", "new", "edit", "rename", "preload_add", "guids", "deps"?}]:
               item bundles. donor {"item": key} is that item's prefab bundle ({"key", "path"}: the bundle of the
               asset GUID at that field); the clone gets the CAB name "cab" (same length), the type trees "types"
               (base64), new objects "new" [{"path", "class", "data" (base64) | "file", "ext": [{"cab", "off"}]}],
               field edits on the donor's objects "edit" [{"path": path id, "edits"}], container names renamed
               "rename" [{"from": {"of", "path"}, "to"}], preload lists extended "preload_add" {key: [path ids]}; its
               "guids" are added to the catalog's AssetToBundleMap, its dependencies are the donor's unless "deps".
               "file": a ready-made bundle inside the zip instead of a donor.
  Edits: {"path": [field | index | {"first": key}], one of "set", "append", "insert" (+"index"), "remove" (index),
  "remove_match" (value), "duplicate_where" ({"contains"} + "replace" [a, b] + "with" {field: value})}. Values may
  hold {"$ref": source} (an object reference) and {"$bytes": base64}.
  There is no author, game build, or dependency field: author credits, when given, are in the description; the game
  build a mod was made for is not stated (a mod is a recipe against whatever build the player has, so it either
  resolves against it or it does not: check()). No other format number exists in the manager's source.

Output and how the game loads it
--------------------------------
The game reads every *.hdog of its content folder; each starts with an INFO entry (gzip JSON: ModuleNamespace,
FileIndex, AssetToBundleMap, BundleDependencyMap, RefIdRemaps) and groups files by namespace. Within a namespace the
persistent bundle (UABP) is taken from the FIRST file listed, the catalog from the LAST file with FileIndex 0, and
every referenced bundle (UABR) name must be unique (a duplicate stops the content system). So, like the Quest manager,
this writes two files of the footlong.base module:
  footlong.aaa_mods.hdog   the core bundle with every mod's edits (listed before footlong.base*.hdog, so it is the
                           one the game takes) + the mods' item bundles + the catalog
  footlong.zzz_mods.hdog   the catalog only, with the mods' AssetToBundleMap / BundleDependencyMap entries (listed
                           after footlong.base.hdog, so it is the one the game takes)
  h3mods.json              what was compiled (inputs, per-mod results) and what the in-game probe checks; not a
                           game file
All mods share the one core bundle, so they are compiled together (one module per mod cannot carry its own core).
Listing order: the game lists the folder with the system (on Windows NTFS: sorted by name, which this layout needs;
place() checks it). The core in footlong.aaa_mods.hdog is the WHOLE base core with the edits: placed beside other
base files than the ones it was compiled from, it would hide them, so place() refuses stale modules.

The compiler (Patcher.java, ported; same order and rules, so a mod behaves as on the Quest)
-----------------------------------------------------------------------------------------
Mods are applied in the given order, each fully (core, its chosen options, bundles) before the next: a later mod's
"set" wins over an earlier one's; a container key that exists makes the later mod fail unless "shared"; a bundle name
that exists makes it fail. A mod that fails is left out with its reason and the others are compiled without it
(the Quest manager rebuilds from scratch without it; here its changes are rolled back, which is the same).
New object path ids: the first 8 bytes of SHA-256("<id>:<as>"), as the manager makes them.
PC differences handled here: the PC content's bundles are LZ4 with the block info at the end (the manager reads
neither); textures are BC7 where the Quest has ASTC: new ASTC (and ETC) textures are re-encoded to BC7 (HDR ASTC to
RGBAHalf) with the converter's own transcoder (port/unity_test_kit/tools/pc_transcode.py); a mod's raw ASTC data
written over a donor texture that is BC7 on PC is recognized by its size and re-encoded; uncompressed overwrites
(RGBA32 ...) pass through; an edit that points a donor texture at the Quest bundle's .resS is dropped where the PC
donor keeps its pixels inline. Prebuilt bundles ("file") and prebuilt .hdog modules are re-targeted to Windows by
the same transcoder (pc_transcode.patch_bundle).

Mod files are untrusted: nothing in them is executed, nothing is unpacked to disk (entries are read into memory by
name, with limits on count and sizes), and every field is checked before use; a bad mod fails alone.
Python 3.12 with the converter's packages (UnityPy, lz4, etcpak, texture2ddecoder, astc-encoder-py; see
recomp/player/requirements-content.txt). No network.
"""
import base64
import copy
import gzip
import hashlib
import json
import os
import re
import shutil
import struct
import sys
import time
import unicodedata
import zipfile
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..'))
KIT_TOOLS = os.path.join(ROOT, 'port', 'unity_test_kit', 'tools')

FIRST, LAST = 'footlong.aaa_mods.hdog', 'footlong.zzz_mods.hdog'
MODULES = (FIRST, LAST)
RECORD = 'h3mods.json'
RECORD_FORMAT = 1
CORE = 'footlong.base'
FORMAT_LEVEL = 4            # the Quest manager's feature level this port has (app 1.3): a higher "min_app" is refused
MOD_FORMAT = 2

# limits for untrusted files
MAX_FILE = 1 << 30          # a mod file on disk
MAX_ENTRIES = 4096          # zip entries
MAX_ENTRY = 256 << 20       # one zip entry, uncompressed
MAX_TOTAL = 1 << 30         # all zip entries we read, uncompressed
MAX_ICON = 8 << 20
MAX_TEXT = 4000             # description shown in a UI
MAX_NAME = 200
MAX_LIST = 1 << 20          # a list in an object after edits
MAX_OBJECT = 256 << 20      # one written object
MAX_TEX_SIDE = 8192
MAX_INFO = 64 << 20         # a module's gzip catalog, uncompressed
MAX_BUNDLE = 2 << 30        # a bundle, uncompressed

CAB_RE = re.compile(r'^CAB-[0-9a-f]{32}$')
NAME_RE = re.compile(r'^[A-Za-z0-9_.\-]{1,200}$')       # bundle and module names
BASE_PART_RE = re.compile(r'^footlong\.base(\.\d+)?\.hdog$', re.I)


# ---------------------------------------------------------------------------------------------- what the player reads
# Every sentence inspect(), check(), compile(), and place() can show, in one place: key -> (where it shows, text).
# {name} placeholders are filled with cleaned values. Style: short plain sentences, one fact each, no semicolons,
# colons, or asides (the tests check the table).
#   where: "list" a problem under a mod on the Mods page, "fit" why a mod is left out when the mods are set up,
#          "warning" a note under a mod that still loads, "option" under an option, "conflict" below the list,
#          "start" when the mods are put into the game before Play
TEXT = {
    # what a file is
    'not_found': ('list', 'The file does not exist.'),
    'file_damaged': ('list', 'The file is damaged.'),
    'not_a_mod': ('list', 'This is not a mod file.'),
    'not_quest_mod': ('list', 'This is not a Quest mod.'),
    'quest_native': ('list', 'This is a native Quest mod. It cannot run on a PC.'),
    'apk': ('list', 'This is an Android app, not a mod.'),
    'thunderstore': ('list', 'This is a Thunderstore package, not a Quest mod.'),
    'h3vr1': ('list', 'This is a mod for the first H3VR. It does not work with H3VR2.'),
    'pc_plugin': ('list', 'This is a PC plugin, not a Quest mod. Add BepInEx plugins on the Mods page.'),
    'zipped_pack': ('list', 'This zip holds a content pack. Unzip it and add the .hdog file.'),
    'single_bundle': ('list', 'This is a single game asset, not a mod.'),
    'other_format': ('list', 'Made for a different version of the Quest mod manager. RETUBED reads format 2, and this '
                             'mod is format {format}.'),
    'newer_manager': ('list', 'The mod needs a newer Quest mod manager than RETUBED supports.'),
    'no_id': ('list', 'The mod has no ID.'),
    'mod_broken': ('list', 'The mod file is broken.'),
    'missing_file': ('list', 'The mod is missing {name}.'),
    # content packs (.hdog)
    'pack_no_name': ('list', 'The content pack has no name.'),
    'pack_game_name': ('list', 'The content pack uses a name of the game\'s own content.'),
    'pack_bad_name': ('list', 'The content pack\'s name has characters the game cannot use.'),
    'pack_windows_name': ('list', 'The content pack\'s name is reserved by Windows.'),
    'game_part': ('list', 'This file is part of the game. Add the .h3mod files instead.'),
    'preorder': ('list', 'This is the game\'s pre-order pack. RETUBED takes it from your Quest during setup.'),
    'pack_no_main': ('list', 'The content pack has no main part. The game would not load it.'),
    'pack_partial': ('list', 'This is one part of a larger content pack. The main part is missing.'),
    'pack_clash': ('fit', 'The content pack has parts with the same names as the game\'s. The game would not load.'),
    'pack_sounds': ('fit', 'The content pack has sounds under a name RETUBED cannot use.'),
    'pack_same_name': ('fit', 'Another content pack that is on has the same name. This one is left out.'),
    'pack_too_large': ('fit', 'The content pack would be too large after converting.'),
    'pack_not_converted': ('fit', 'The content pack could not be converted.'),
    # converting ready-made parts of a mod
    'convert_damaged': ('fit', '{what} is damaged.'),
    'convert_failed': ('fit', '{what} could not be converted.'),
    'convert_slow': ('fit', '{what} could not be converted. It took too long.'),
    'convert_stopped': ('fit', '{what} could not be converted. The converter stopped with code {code}.'),
    'tex_short': ('fit', '{what} has a damaged texture, {name}.'),
    'tex_too_large': ('fit', '{what} has a texture that is too large, {name}.'),
    'textures_too_large': ('fit', 'The mod\'s textures are too large for RETUBED to convert.'),
    # textures and models in a mod
    'tex_outside': ('fit', 'The texture {name} keeps its pixels outside the mod. RETUBED cannot carry that.'),
    'mesh_outside': ('fit', 'A model in the mod keeps its data outside the mod. RETUBED cannot carry that.'),
    'tex_array': ('fit', 'The texture {name} is a texture array. RETUBED cannot convert those.'),
    'tex_bad_size': ('fit', 'The texture {name} has a size the game cannot use.'),
    'tex_damaged': ('fit', 'The texture {name} is damaged.'),
    # limits
    'too_large': ('fit', 'The mod is too large.'),
    'too_slow': ('fit', 'The mod took too long to set up.'),
    'unsupported_data': ('fit', 'The mod changes a kind of game data RETUBED cannot change yet.'),
    'mods_too_large': ('fit', 'Together, the mods are larger than 4 GB. Turn some off.'),
    # meeting another mod
    'item_exists': ('fit', 'The game already has {name}. Another mod may add it too.'),
    'part_exists': ('fit', 'Another mod or the game already has {name}.'),
    'same_id': ('fit', 'Another copy of this mod is already on. Only the upper one is used.'),
    # made for another game version
    'other_version': ('fit', 'Made for another version of the game. This game is build {build}.'),
    'other_version_unknown': ('fit', 'Made for another version of the game.'),
    'v_missing': ('fit', 'The game has no {name}.'),
    'v_missing_in': ('fit', '{item} has no {name}.'),
    'v_mismatch': ('fit', 'The game\'s data does not match the mod.'),
    'v_item_changed': ('fit', 'The item the mod is based on has changed.'),
    'v_no_fit': ('fit', 'The mod does not fit this game.'),
    # options
    'option_missing': ('warning', 'This version of the mod has no option {name}. It was left out.'),
    'option_broken': ('option', 'The option is broken.'),
    'option_unfit': ('option', 'The mod does not fit with this option on.'),
    'option_mod_unfit': ('option', 'The mod itself does not fit.'),
    # a mod that names a picture or model it does not have (on the Quest too)
    'blank_icon': ('warning', 'The inventory icon of {item} stays blank. The mod names a picture it does not have. '
                              'This happens on the Quest too.'),
    'blank_spawner': ('warning', 'The item spawner picture of {item} stays blank. The mod names a picture it does not '
                                 'have. This happens on the Quest too.'),
    'blank_item': ('warning', '{item} does not appear. The mod names a model it does not have. This happens on the '
                              'Quest too.'),
    # two mods meeting (the list goes from top to bottom; a lower mod is applied after a higher one)
    'c_field': ('conflict', '{a} and {b} both change the {field} of {what}. {b} is lower in the list, so its value is '
                            'used.'),
    'c_list': ('conflict', '{a} and {b} both add to the {field} of {what}. Both changes are used.'),
    'c_shared': ('conflict', '{a} and {b} both add {name}. {b} uses the one from {a}.'),
    'c_taken': ('conflict', '{a} and {b} both add {name}. {a} is higher in the list, so {b} is left out.'),
    'c_asset': ('conflict', '{a} and {b} both provide {name}. {b} is lower in the list, so its version is used.'),
    'c_many': ('conflict', '{count} {kind} such as {examples}'),
    # the game's content, putting mods into the game
    'content_missing': ('start', 'The game\'s content was not found.'),
    'content_unreadable': ('start', 'The game\'s content could not be read.'),
    'out_is_content': ('start', 'The Quest mods cannot be saved in the game\'s content folder.'),
    'write_failed': ('start', 'The Quest mods could not be saved.'),
    'place_other_content': ('start', 'The Quest mods were set up for other game content. They need to be set up again.'),
    'place_incomplete': ('start', 'The Quest mods are incomplete. They need to be set up again.'),
    'place_foreign': ('start', 'The game folder already has a file named {name}. RETUBED did not put it there, so the '
                               'Quest mods were not added. Remove it or set the game up again.'),
    'place_order': ('start', 'Quest mods need the game on an NTFS drive. They were taken out again.'),
}


WHERE = {'list': 'Mods page, under a mod in the list', 'fit': 'Mods page, why a mod was left out when the mods were set up',
         'warning': 'Mods page, a note under a mod that still loads', 'option': 'Mods page, under an option',
         'conflict': 'Mods page, below the list, when two mods change the same thing',
         'start': 'When Play puts the Quest mods into the game'}


def text_list():
    """TEXT as a list for the user to rewrite: key, where it shows, current text, an empty New: line"""
    out = ['RETUBED Quest mods. Every sentence a player can read, from recomp/h3mod.py.',
           'Words in {braces} are filled in when the sentence is shown. c_many is part of another sentence.',
           'Write the new text after "New:".', '']
    for key, (where, text) in TEXT.items():
        out += [f'Key: {key}', f'Where: {WHERE[where]}', f'Now: {text}', 'New:', '']
    return out


def _t(key, **kw):
    """a sentence of TEXT with its placeholders filled (values cleaned for display)"""
    return TEXT[key][1].format(**{k: _clean(str(v), 200) for k, v in kw.items()})


class ModError(Exception):
    """a mod that cannot be applied. ModError(key, **values): the player reads TEXT[key]; the internal detail (what
    exactly is wrong, for a developer) is .detail"""

    def __init__(self, key, detail=None, **kw):
        self.key, self.kw, self.detail = key, kw, detail
        super().__init__(_t(key, **kw) if key in TEXT else key)


class VersionError(ModError):
    """the mod names something this game build does not have: made for another game version"""


class BadFile(Exception):
    pass


def _clean(s, limit, lines=False):
    """text from a mod (or from game data) for the player to see: no control, format (bidirectional overrides,
    zero-width), private-use, or unassigned characters; whitespace collapsed; line breaks only with lines=True (a
    description: at most one empty line between paragraphs); at most limit characters. Every string inspect(),
    check(), and compile() return passes here."""
    if not isinstance(s, str):
        return None
    out = []
    for ch in s[:limit * 4 + 64]:
        if ch in '\r\n\x85\u2028\u2029':
            out.append('\n' if lines else ' ')
            continue
        cat = unicodedata.category(ch)
        if cat[0] == 'Z' or ch == '\t':
            out.append(' ')
        elif cat in ('Cc', 'Cf', 'Cs', 'Co', 'Cn'):
            continue
        else:
            out.append(ch)
    s = ''.join(out)
    if lines:
        s = '\n'.join(' '.join(x.split()) for x in s.replace('\r', '').split('\n'))
        s = re.sub(r'\n{3,}', '\n\n', s).strip()
    else:
        s = ' '.join(s.split())
    return s[:limit]


# ----------------------------------------------------------------------------------------- per-mod work budget
# A mod may ask for a lot of work with little data (a type tree that reads as millions of values, thousands of list
# edits on a long list): every mod gets a budget of values read and elements moved, and a time limit.
WORK_BUDGET = 50_000_000
TIME_BUDGET = 600.0
_WORK = {'left': None, 'deadline': None, 'tick': 0, 'texels': None}


def _budget(start):
    _WORK['texels'] = 4 * 8192 * 8192 if start else None
    _WORK['left'] = WORK_BUDGET if start else None
    _WORK['deadline'] = time.monotonic() + TIME_BUDGET if start else None
    _WORK['tick'] = 0


def _spend_texels(w, h, mips, images=1):
    if _WORK['texels'] is None:
        return
    for _ in range(max(1, mips)):
        _WORK['texels'] -= w * h * images
        w, h = max(1, w // 2), max(1, h // 2)
    if _WORK['texels'] < 0:
        raise ModError('textures_too_large')


def _spend(n):
    left = _WORK['left']
    if left is None:
        return
    left -= n
    _WORK['left'] = left
    if left < 0:
        raise ModError('too_large', 'work budget')
    _WORK['tick'] += n
    if _WORK['tick'] > 65536:
        _WORK['tick'] = 0
        if time.monotonic() > _WORK['deadline']:
            raise ModError('too_slow')


def _sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for b in iter(lambda: f.read(8 << 20), b''):
            h.update(b)
    return h.hexdigest()


def _read_json(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def _read_bytes(path):
    with open(path, 'rb') as f:
        return f.read()


def _json_loads(data):
    def bad_constant(x):
        raise ValueError(f'not JSON: {x}')
    try:
        text = data.decode('utf-8-sig')
        return json.loads(text, parse_constant=bad_constant)
    except RecursionError:
        raise ValueError('nested too deeply')


# ===================================================================================================== mod files (zip)
class ModFile:
    """a .h3mod (zip) opened for reading by name, within limits; never extracted"""

    def __init__(self, path):
        self.path = path
        size = os.path.getsize(path)
        if size > MAX_FILE:
            raise BadFile(f'the file is too large ({size / 1e6:.0f} MB)')
        self.z = zipfile.ZipFile(path)
        infos = self.z.infolist()
        if len(infos) > MAX_ENTRIES:
            raise BadFile(f'the zip has too many files ({len(infos)})')
        self.entries = {}
        for i in infos:
            if i.is_dir():
                continue
            if (i.external_attr >> 16) & 0o170000 == 0o120000:     # a symbolic link: never followed, never read
                continue
            self.entries.setdefault(i.filename, i)
        self.read_total = 0

    def names(self):
        return list(self.entries)

    def has(self, name):
        return name in self.entries

    def read(self, name, limit=None):
        limit = MAX_ENTRY if limit is None else limit
        i = self.entries.get(name)
        if i is None:
            return None
        if i.file_size > limit:
            raise BadFile(f'{name} in the zip is too large ({i.file_size / 1e6:.0f} MB)')
        if self.read_total + i.file_size > MAX_TOTAL:
            raise BadFile('the zip holds more data than a mod may')
        with self.z.open(i) as f:
            data = f.read(limit + 1)
        if len(data) > limit or len(data) != i.file_size:
            raise BadFile(f'{name} in the zip is damaged')
        self.read_total += len(data)
        return data

    def close(self):
        self.z.close()


class Mod:
    """a parsed .h3mod (format 2)"""

    def __init__(self, path, options=()):
        self.path = path
        self.zf = ModFile(path)
        raw = self.zf.read('mod.json')
        if raw is None:
            raise BadFile('no mod.json in the zip')
        try:
            meta = _json_loads(raw)
        except ValueError as e:
            raise BadFile(f'mod.json is not valid JSON ({e})')
        if not isinstance(meta, dict):
            raise BadFile('mod.json is not a JSON object')
        self.meta = meta
        fmt = meta.get('format')
        if fmt != MOD_FORMAT or isinstance(fmt, bool):
            raise BadFile(f'made for a different version of the Quest mod manager (format {fmt!r}; RETUBED reads format 2)')
        if not isinstance(meta.get('id'), str) or not meta['id']:
            raise BadFile('mod.json has no id')
        self.id = meta['id']
        self.name = _clean(meta.get('name'), MAX_NAME) or _clean(self.id, MAX_NAME)
        self.options = [o for o in options]
        self._entries = {}

    def entry(self, name):
        if not isinstance(name, str):
            raise ModError('mod_broken', 'a file name in mod.json is not text')
        if name not in self._entries:
            data = self.zf.read(name)
            if data is None:
                raise ModError('missing_file', name=name)
            self._entries[name] = data
        return self._entries[name]

    def close(self):
        self.zf.close()


def _version_of(meta):
    v = meta.get('version')
    if isinstance(v, bool) or v is None:
        return None
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float) and v == v:
        return str(int(v)) if v.is_integer() else str(v)
    if isinstance(v, str) and v.strip():
        return _clean(v.strip(), 40)
    return None


# ============================================================================================================ inspect
def _zip_kind(zf):
    """for a zip without a format-2 mod.json: (kind, detail, problem sentence)"""
    names = zf.names()
    low = [n.lower() for n in names]
    if any(n.endswith('.so') for n in low):
        return ('unknown', 'quest-native', _t('quest_native'))
    if 'androidmanifest.xml' in low and any(n.endswith('.dex') for n in low):
        return ('unknown', 'apk', _t('apk'))
    if 'manifest.json' in low:
        try:
            m = _json_loads(zf.read(names[low.index('manifest.json')], 4 << 20))
        except (ValueError, BadFile):
            m = None
        if isinstance(m, dict) and ('version_number' in m and 'website_url' in m):
            return ('unknown', 'thunderstore', _t('thunderstore'))
        if isinstance(m, dict) and any(k in m for k in ('guid', 'assetMappings', 'manifestRevision', 'require')):
            return ('h3vr1-sideloader', None, _t('h3vr1'))
    if any(n.endswith('.dll') for n in low):
        return ('unknown', 'pc-plugin', _t('pc_plugin'))
    if any(n.endswith(('.hdog',)) for n in low):
        return ('unknown', 'zipped-hdog', _t('zipped_pack'))
    return ('unknown', None, _t('not_quest_mod'))


def _hdog_toc(path, f=None, max_entries=200000):
    """the entry table of a .hdog: [(name, offset, size, fourcc)], checked against the file's size"""
    size = os.path.getsize(path)
    own = f is None
    f = f or open(path, 'rb')
    try:
        if f.read(5) != b'HDOG\0' or size < 13:
            raise BadFile('not a content module (.hdog)')
        f.seek(size - 8)
        count, moff = struct.unpack('<II', f.read(8))
        if count > max_entries or moff < 5 or moff > size - 8 or size - 8 - moff > count * 272 + 16:
            raise BadFile('the content module\'s table is damaged')
        f.seek(moff)
        buf = f.read(size - 8 - moff)
    finally:
        if own:
            f.close()
    out, p = [], 0
    for _ in range(count):
        if p + 8 > len(buf):
            raise BadFile('the content module\'s table is damaged')
        off, ln = struct.unpack_from('<II', buf, p); p += 8
        n = shift = 0
        while True:
            if p >= len(buf) or shift > 28:
                raise BadFile('the content module\'s table is damaged')
            b = buf[p]; p += 1; n |= (b & 0x7F) << shift; shift += 7
            if not b & 0x80:
                break
        if n > 255 or p + n + 4 > len(buf):
            raise BadFile('the content module\'s table is damaged')
        name = buf[p:p + n].decode('utf-8', 'replace'); p += n
        cc = buf[p:p + 4].decode('latin1'); p += 4
        if off < 5 or off + ln > moff:
            raise BadFile('the content module\'s table is damaged')
        out.append((name, off, ln, cc))
    # every entry its own bytes, every name once (the game's own files are laid out so; a table listing one region
    # many times would make a converted module many times the size of the file)
    end = 5
    for name, off, ln, cc in sorted(out, key=lambda e: (e[1], e[2])):
        if off < end:
            raise BadFile('the content module\'s table lists overlapping entries')
        end = off + ln
    if len({e[0] for e in out}) != len(out):
        raise BadFile('the content module\'s table lists a name twice')
    return out


def _gunzip(data, limit=MAX_INFO):
    d = zlib.decompressobj(31)
    out = d.decompress(data, limit + 1)
    if len(out) > limit:
        raise BadFile('a catalog is too large')
    return out


def _hdog_info(path, toc=None):
    toc = toc if toc is not None else _hdog_toc(path)
    info = next((e for e in toc if e[3] == 'INFO'), None)
    if info is None:
        raise BadFile('the content module has no catalog')
    if info[2] > MAX_INFO:
        raise BadFile('the content module\'s catalog is too large')
    with open(path, 'rb') as f:
        f.seek(info[1]); raw = f.read(info[2])
    try:
        cat = _json_loads(_gunzip(raw))
    except (ValueError, zlib.error, EOFError) as e:
        raise BadFile(f'the content module\'s catalog is damaged ({e})')
    if not isinstance(cat, dict):
        raise BadFile('the content module\'s catalog is damaged')
    return cat, raw


def _bundle_platform(data):
    """target platform of the first serialized file of a UnityFS bundle (13 Android, 19 Windows), or None"""
    try:
        b = read_bundle(data, max_size=256 << 20, ratio=64)
        node = b.main()
        if node is None:
            return None
        d = node.data
        if struct.unpack_from('>I', d, 8)[0] < 22:
            return None
        p = 48
        e = d.index(b'\0', p)
        little = d[16] == 0
        return struct.unpack_from('<i' if little else '>i', d, e + 1)[0]
    except Exception:
        return None


OFFICIAL_MODULES = {'footlong.base', 'footlong.preorder_meta'}
NS_RE = re.compile(r'^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$')     # a mod module's namespace: lower case only
WIN_DEVICES = {'con', 'prn', 'aux', 'nul'} | {f'{d}{i}' for d in ('com', 'lpt') for i in range(10)}


def _ns_problem(ns):
    """None when a ready-made module's namespace can be added, else the TEXT key of why not. Compared case-insensitively: the
    game's file system ignores case (FOOTLONG.BASE.1 is footlong.base.1.hdog)"""
    if not isinstance(ns, str) or not ns:
        return 'pack_no_name'
    low = ns.casefold()
    if low.startswith('footlong'):
        if low in OFFICIAL_MODULES:
            return 'preorder' if low == 'footlong.preorder_meta' else 'game_part'
        if low.startswith('footlong.base') or low in (FIRST[:-5], LAST[:-5]) or not re.match(r'^footlong\.[a-z_]+$', ns):
            return 'pack_game_name'
    if not NS_RE.match(ns) or len(ns) > 100:
        return 'pack_bad_name'
    if ns.split('.')[0] in WIN_DEVICES:
        return 'pack_windows_name'
    return None


def _inspect_hdog(path, r):
    toc = _hdog_toc(path)
    cat, _ = _hdog_info(path, toc)
    ns = cat.get('ModuleNamespace')
    r['kind'] = 'hdog'
    r['format'] = 'hdog'
    r['id'] = _clean(ns, MAX_NAME) if isinstance(ns, str) else None
    r['name'] = r['id']
    r['module'] = r['id']
    r['file_index'] = cat.get('FileIndex') if isinstance(cat.get('FileIndex'), int) else None
    bundles = [e for e in toc if e[3] in ('UABP', 'UABR')]
    r['bundles'] = len(bundles)
    plat = None
    if bundles:
        with open(path, 'rb') as f:
            f.seek(bundles[0][1]); plat = _bundle_platform(f.read(min(bundles[0][2], 256 << 20)))
    r['platform'] = {13: 'quest', 19: 'pc'}.get(plat, None)
    why = _ns_problem(ns)
    if why:
        r['problems'].append(_t(why))
    if not any(e[3] == 'UABP' for e in toc):
        r['problems'].append(_t('pack_no_main'))
    if r['file_index'] not in (0, None):
        r['problems'].append(_t('pack_partial'))


def inspect(path):
    """the file's metadata, every string cleaned for display (see _inspect)"""
    r = _inspect(path)
    for k in ('id', 'name', 'version', 'author', 'game_build', 'kind_of_mod', 'file', 'module'):
        if isinstance(r.get(k), str):
            r[k] = _clean(r[k], MAX_NAME)
    if isinstance(r.get('description'), str):
        r['description'] = _clean(r['description'], MAX_TEXT, lines=True)
    if isinstance(r.get('format'), str):
        r['format'] = _clean(r['format'], 40)
    r['problems'] = [_clean(x, 600) for x in r['problems']]
    return r


def _inspect(path):
    """what a mod file is, from the file alone (fast; never raises):
    {"kind": "h3mod" | "hdog" | "h3vr1-sideloader" | "unknown", "id", "name", "version" (str or None), "author",
     "description", "format", "game_build", "problems": [sentences], "ok": bool, ...}
    extra keys: "detail" (for "unknown": quest-native, apk, thunderstore, pc-plugin, windows-program, ...), "kind_of_mod"
    (the mod's own "kind": weapon, npc, tweak), "options" [{"id", "name", "default"}], "icon" (bool), "min_app",
    "size", "sha256", "file"."""
    r = {'kind': 'unknown', 'id': None, 'name': None, 'version': None, 'author': None, 'description': None,
         'format': None, 'game_build': None, 'problems': [], 'ok': False, 'detail': None, 'kind_of_mod': None,
         'options': [], 'icon': False, 'min_app': None, 'size': None, 'sha256': None, 'file': os.path.basename(str(path))}
    try:
        if not os.path.isfile(path):
            r['problems'].append(_t('not_found'))
            return r
        r['size'] = os.path.getsize(path)
        with open(path, 'rb') as f:
            head = f.read(8)
        if r['size'] <= MAX_FILE:
            r['sha256'] = _sha256_file(path)
        if head.startswith(b'HDOG\0'):
            _inspect_hdog(path, r)
            r['ok'] = not r['problems']
            return r
        if head.startswith(b'\x7fELF'):
            r['detail'] = 'quest-native'
            r['problems'].append(_t('quest_native'))
            return r
        if head.startswith(b'MZ'):
            r['detail'] = 'windows-program'
            r['problems'].append(_t('pc_plugin'))
            return r
        if head.startswith(b'UnityFS'):
            r['detail'] = 'bundle'
            r['problems'].append(_t('single_bundle'))
            return r
        if not zipfile.is_zipfile(path):
            r['problems'].append(_t('not_a_mod'))
            return r
        zf = ModFile(path)
        try:
            if not zf.has('mod.json'):
                r['kind'], r['detail'], why = _zip_kind(zf)
                r['problems'].append(why)
                return r
            try:
                meta = _json_loads(zf.read('mod.json'))
            except (ValueError, BadFile) as e:
                r['problems'].append(_t('mod_broken'))
                return r
            if not isinstance(meta, dict):
                r['problems'].append(_t('mod_broken'))
                return r
            if any(k in meta for k in ('_QPVersion', 'modFiles', 'libraryFiles', 'packageId')) or \
                    any(n.lower().endswith('.so') for n in zf.names()):
                r['detail'] = 'quest-native'
                r['problems'].append(_t('quest_native'))
                r['name'] = _clean(meta.get('name'), MAX_NAME)
                return r
            r['kind'] = 'h3mod'
            fmt = meta.get('format')
            r['format'] = fmt if isinstance(fmt, (int, str)) and not isinstance(fmt, bool) else None
            r['id'] = _clean(meta.get('id'), MAX_NAME)
            r['name'] = _clean(meta.get('name'), MAX_NAME) or r['id']
            r['version'] = _version_of(meta)
            r['description'] = _clean(meta.get('description'), MAX_TEXT, lines=True)
            r['kind_of_mod'] = _clean(meta.get('kind'), 40) or 'mod'
            a = meta.get('author') if 'author' in meta else meta.get('authors')
            if isinstance(a, list):
                a = ', '.join(x for x in a if isinstance(x, str))
            r['author'] = _clean(a, MAX_NAME) or None
            for k in ('game_build', 'game_version', 'build', 'game'):
                v = meta.get(k)
                if isinstance(v, (str, int)) and not isinstance(v, bool):
                    r['game_build'] = _clean(str(v), 40)
                    break
            ma = meta.get('min_app')
            r['min_app'] = ma if isinstance(ma, int) and not isinstance(ma, bool) else None
            r['icon'] = zf.has('icon.png')
            r['options'] = _options_of(meta)
            if fmt != MOD_FORMAT or isinstance(fmt, bool):
                r['problems'].append(_t('other_format', format=repr(fmt)[:40]))
            if not r['id']:
                r['problems'].append(_t('no_id'))
            if r['min_app'] is not None and r['min_app'] > FORMAT_LEVEL:
                r['problems'].append(_t('newer_manager'))
            r['problems'] += _shape_problems(meta, zf)
        finally:
            zf.close()
        r['ok'] = r['kind'] == 'h3mod' and not r['problems']
        return r
    except (BadFile, zipfile.BadZipFile, OSError, ValueError, EOFError, struct.error) as e:
        r['problems'].append(_t('file_damaged'))
        r['ok'] = False
        return r
    except Exception as e:      # never raise on a bad file
        r['problems'].append(_t('file_damaged'))
        r['ok'] = False
        return r


def _options_of(meta):
    """the mod's optional parts as the launcher shows them (see the module notes, "options")"""
    out, seen = [], set()
    opts = meta.get('options')
    if not isinstance(opts, list):
        return out
    for o in opts:
        if not isinstance(o, dict):
            continue
        oid = o.get('id')
        ok, why = True, None
        if not isinstance(oid, str) or not oid or len(oid) > 80 or ':' in oid or ',' in oid or _clean(oid, 80) != oid:
            continue                                   # no usable id: the Quest manager could not select it either
        if oid in seen:
            continue                                   # one checkbox for both: the Quest manager applies them together
        if not isinstance(o.get('core'), dict):
            ok, why = False, _t('option_broken')
        seen.add(oid)
        desc = o.get('description')
        out.append({'id': oid, 'name': _clean(o.get('name'), MAX_NAME) or oid,
                    'description': _clean(desc, MAX_TEXT) if isinstance(desc, str) else None,
                    'kind': 'toggle', 'group': None,
                    'default': False,                  # the Quest manager starts every option off
                    'file_default': o.get('default') is True,
                    'available': ok, 'reason': why})
    return out


def _shape_problems(meta, zf):
    """structural problems of a format-2 recipe that need no game content"""
    out = []

    def is_list(v):
        return v is None or isinstance(v, list)
    core = meta.get('core')
    if core is not None and not isinstance(core, dict):
        out.append(_t('mod_broken'))
    elif core:
        for k in ('new', 'edit', 'container'):
            if not is_list(core.get(k)):
                out.append(_t('mod_broken'))
    if not is_list(meta.get('options')):
        out.append(_t('mod_broken'))
    bundles = meta.get('bundles')
    if not is_list(bundles):
        out.append(_t('mod_broken'))
    else:
        for b in bundles or []:
            if not isinstance(b, dict) or not isinstance(b.get('name'), str) or not NAME_RE.match(b['name']):
                out.append(_t('mod_broken'))
                continue
            if 'file' in b:
                if not zf.has(b['file']) if isinstance(b['file'], str) else True:
                    out.append(_t('missing_file', name=b['file']))
            elif not isinstance(b.get('donor'), dict) or not isinstance(b.get('cab'), str) or not CAB_RE.match(b['cab']):
                out.append(_t('mod_broken'))
    return list(dict.fromkeys(out))


def icon(path):
    """the mod's icon.png (bytes) or None"""
    try:
        zf = ModFile(path)
        try:
            data = zf.read('icon.png', MAX_ICON)
        finally:
            zf.close()
        return data if data and data.startswith(b'\x89PNG\r\n\x1a\n') else None
    except Exception:
        return None


# ============================================================================================================ UnityFS
class Node:
    __slots__ = ('path', 'flags', 'data')

    def __init__(self, path, flags, data):
        self.path, self.flags, self.data = path, flags, data


class Bundle:
    def __init__(self, fmt, ver, rev, nodes):
        self.fmt, self.ver, self.rev, self.nodes = fmt, ver, rev, nodes

    def main(self):
        for n in self.nodes:
            if not n.path.endswith(('.resS', '.resource')):
                return n
        return None


def _cstr(b, p, limit=1024):
    w = bytes(b[p:p + limit])
    e = w.find(b'\0')
    if e < 0:
        raise BadFile('a bundle header is damaged')
    return w[:e].decode('utf-8', 'replace'), p + e + 1


def _decompress(data, comp, size):
    if comp == 0:
        if len(data) != size:
            raise BadFile('a bundle block is damaged')
        return bytes(data)
    if comp in (2, 3):
        import lz4.block
        return lz4.block.decompress(bytes(data), uncompressed_size=size)
    if comp == 1:
        import lzma
        props = data[:5]
        dict_size = struct.unpack_from('<I', props, 1)[0]
        lc = props[0] % 9; rest = props[0] // 9; lp = rest % 5; pb = rest // 5
        dec = lzma.LZMADecompressor(lzma.FORMAT_RAW, filters=[{'id': lzma.FILTER_LZMA1, 'dict_size': dict_size,
                                                                'lc': lc, 'lp': lp, 'pb': pb}])
        out = dec.decompress(bytes(data[5:]), size)
        if len(out) != size:
            raise BadFile('a bundle block is damaged')
        return out
    raise BadFile(f'a bundle uses an unknown compression ({comp})')


def read_bundle(b, max_size=MAX_BUNDLE, ratio=None):
    """UnityFS (format 6-8): its nodes, uncompressed. ratio (for a mod's bundles): at most that many times the
    bundle's own size (plus 1 MiB) is unpacked, checked before anything is allocated"""
    if ratio:
        max_size = min(max_size, len(b) * ratio + (1 << 20))
    b = memoryview(b)
    sig, p = _cstr(b, 0, 16)
    if sig != 'UnityFS':
        raise BadFile('not a Unity bundle')
    fmt = struct.unpack_from('>I', b, p)[0]; p += 4
    ver, p = _cstr(b, p, 64)
    rev, p = _cstr(b, p, 64)
    total, csize, usize, flags = struct.unpack_from('>qIII', b, p); p += 20
    if fmt >= 7:
        p = (p + 15) // 16 * 16
    if usize > min(64 << 20, max_size) or csize > len(b):
        raise BadFile('a bundle header is damaged')
    if flags & 0x80:
        end = total if 0 < total <= len(b) else len(b)
        info = b[end - csize:end]
    else:
        info = b[p:p + csize]; p += csize
    info = _decompress(info, flags & 0x3F, usize)
    if flags & 0x200:
        p = (p + 15) // 16 * 16
    nb = struct.unpack_from('>i', info, 16)[0]
    if not 0 <= nb <= 1 << 20:
        raise BadFile('a bundle header is damaged')
    blocks = [struct.unpack_from('>IIH', info, 20 + i * 10) for i in range(nb)]
    if sum(x[0] for x in blocks) > max_size:
        raise BadFile('a bundle is too large')
    q = 20 + nb * 10
    nn = struct.unpack_from('>i', info, q)[0]; q += 4
    if not 0 <= nn <= 1024:
        raise BadFile('a bundle header is damaged')
    out = bytearray()
    for us, cs, fl in blocks:
        if p + cs > len(b):
            raise BadFile('a bundle is cut short')
        out += _decompress(b[p:p + cs], fl & 0x3F, us); p += cs
    nodes = []
    for _ in range(nn):
        off, size, fl = struct.unpack_from('>qqI', info, q); q += 20
        path, q = _cstr(info, q, 1024)
        if off < 0 or size < 0 or off + size > len(out):
            raise BadFile('a bundle\'s directory is damaged')
        nodes.append(Node(path, fl, bytes(out[off:off + size])))
    return Bundle(fmt, ver, rev, nodes)


def write_bundle(bundle, chunk=128 << 10):
    """UnityFS as the PC content has it: LZ4 blocks of 128 KiB, the block info (LZ4) at the end (flags 0xC2)"""
    import lz4.block
    data = b''.join(n.data for n in bundle.nodes)
    blocks, parts = [], []
    for i in range(0, len(data), chunk):
        raw = data[i:i + chunk]
        c = lz4.block.compress(raw, mode='default', store_size=False)
        if len(c) < len(raw):
            blocks.append((len(raw), len(c), 2)); parts.append(c)
        else:
            blocks.append((len(raw), len(raw), 0)); parts.append(raw)
    info = bytearray(16) + struct.pack('>i', len(blocks))
    for us, cs, fl in blocks:
        info += struct.pack('>IIH', us, cs, fl)
    info += struct.pack('>i', len(bundle.nodes))
    off = 0
    for n in bundle.nodes:
        info += struct.pack('>qqI', off, len(n.data), n.flags) + n.path.encode('utf-8') + b'\0'
        off += len(n.data)
    cinfo = lz4.block.compress(bytes(info), mode='default', store_size=False)
    head = b'UnityFS\0' + struct.pack('>I', bundle.fmt) + bundle.ver.encode() + b'\0' + bundle.rev.encode() + b'\0'
    hl = len(head) + 20
    pad = ((hl + 15) // 16 * 16 - hl) if bundle.fmt >= 7 else 0
    total = hl + pad + sum(len(x) for x in parts) + len(cinfo)
    head += struct.pack('>qIII', total, len(cinfo), len(info), 0xC2)
    return b''.join([head, b'\0' * pad] + parts + [cinfo])


# ===================================================================================== serialized files and type trees
_COMMON = {0: 'AABB', 5: 'AnimationClip', 19: 'AnimationCurve', 34: 'AnimationState', 49: 'Array', 55: 'Base',
           60: 'BitField', 69: 'bitset', 76: 'bool', 81: 'char', 86: 'ColorRGBA', 96: 'Component', 106: 'data',
           111: 'deque', 117: 'double', 124: 'dynamic_array', 138: 'FastPropertyName', 155: 'first', 161: 'float',
           167: 'Font', 172: 'GameObject', 183: 'Generic Mono', 196: 'GradientNEW', 208: 'GUID', 213: 'GUIStyle',
           222: 'int', 226: 'list', 231: 'long long', 241: 'map', 245: 'Matrix4x4f', 256: 'MdFour', 263: 'MonoBehaviour',
           277: 'MonoScript', 288: 'm_ByteSize', 299: 'm_Curve', 307: 'm_EditorClassIdentifier', 331: 'm_EditorHideFlags',
           349: 'm_Enabled', 359: 'm_ExtensionPtr', 374: 'm_GameObject', 387: 'm_Index', 395: 'm_IsArray',
           405: 'm_IsStatic', 416: 'm_MetaFlag', 427: 'm_Name', 434: 'm_ObjectHideFlags', 452: 'm_PrefabInternal',
           469: 'm_PrefabParentObject', 490: 'm_Script', 499: 'm_StaticEditorFlags', 519: 'm_Type', 526: 'm_Version',
           536: 'Object', 543: 'pair', 548: 'PPtr<Component>', 564: 'PPtr<GameObject>', 581: 'PPtr<Material>',
           596: 'PPtr<MonoBehaviour>', 616: 'PPtr<MonoScript>', 633: 'PPtr<Object>', 646: 'PPtr<Prefab>',
           659: 'PPtr<Sprite>', 672: 'PPtr<TextAsset>', 688: 'PPtr<Texture>', 702: 'PPtr<Texture2D>',
           718: 'PPtr<Transform>', 734: 'Prefab', 741: 'Quaternionf', 753: 'Rectf', 759: 'RectInt', 767: 'RectOffset',
           778: 'second', 785: 'set', 789: 'short', 795: 'size', 800: 'SInt16', 807: 'SInt32', 814: 'SInt64',
           821: 'SInt8', 827: 'staticvector', 840: 'string', 847: 'TextAsset', 857: 'TextMesh', 866: 'Texture',
           874: 'Texture2D', 884: 'Transform', 894: 'TypelessData', 907: 'UInt16', 914: 'UInt32', 921: 'UInt64',
           928: 'UInt8', 934: 'unsigned int', 947: 'unsigned long long', 966: 'unsigned short', 981: 'vector',
           988: 'Vector2f', 997: 'Vector3f', 1006: 'Vector4f', 1015: 'm_ScriptingClassIdentifier', 1042: 'Gradient',
           1051: 'Type*', 1057: 'int2_storage', 1070: 'int3_storage', 1083: 'BoundsInt', 1093: 'm_CorrespondingSourceObject',
           1121: 'm_PrefabInstance', 1138: 'm_PrefabAsset', 1152: 'FileSize', 1161: 'Hash128', 1169: 'RenderingLayerMask',
           1188: 'fixed_array', 1200: 'EntityId', 1209: 'LoadableObjectId', 1226: 'LoadableSceneId'}

# type name -> (struct code, size); values as Python int/float/bool
_PRIM = {'bool': ('B', 1), 'SInt8': ('b', 1), 'UInt8': ('B', 1), 'char': ('B', 1), 'SInt16': ('h', 2), 'short': ('h', 2),
         'UInt16': ('H', 2), 'unsigned short': ('H', 2), 'SInt32': ('i', 4), 'int': ('i', 4), 'Type*': ('i', 4),
         'UInt32': ('I', 4), 'unsigned int': ('I', 4), 'SInt64': ('q', 8), 'long long': ('q', 8), 'UInt64': ('Q', 8),
         'unsigned long long': ('Q', 8), 'FileSize': ('Q', 8), 'float': ('f', 4), 'double': ('d', 8)}
_ALIGN = 0x4000
_BYTES_EL = ('UInt8', 'char')


class TNode:
    __slots__ = ('type', 'name', 'level', 'size', 'flags', 'children', 'kind', 'code', 'width', 'align', 'el', 'elcode',
                 'minsize')

    def __init__(self, type_, name, level, size, flags):
        self.type, self.name, self.level, self.size, self.flags = type_, name, level, size, flags
        self.children = []

    def prepare(self):
        """kind: 0 primitive, 1 string, 2 typeless bytes, 3 array, 4 struct"""
        t = self.type
        self.align = bool(self.flags & _ALIGN)
        self.el = self.elcode = None
        if t in _PRIM:
            self.kind = 0; self.code, self.width = _PRIM[t]
        elif t == 'string':
            self.kind = 1
            if self.children and self.children[0].flags & _ALIGN:
                self.align = True
        elif t == 'TypelessData':
            self.kind = 2
        elif self.children and self.children[0].type == 'Array':
            self.kind = 3
            arr = self.children[0]
            if arr.flags & _ALIGN:
                self.align = True
            if len(arr.children) < 2:
                raise BadFile('a type tree is damaged')
            self.el = arr.children[1]
            if self.el.type in _PRIM and not self.el.children:
                self.elcode = 'bytes' if self.el.type in _BYTES_EL else _PRIM[self.el.type][0]
        else:
            self.kind = 4
        for c in self.children:
            c.prepare()
        # the fewest bytes a value of this node takes: what bounds an array's count by the bytes left
        self.minsize = self.width if self.kind == 0 else 4 if self.kind in (1, 2, 3) else \
            sum(c.minsize for c in self.children)


def _read_value(n, buf, p, E):
    k = n.kind
    if k == 0:
        v = struct.unpack_from(E + n.code, buf, p)[0]; p += n.width
        if n.type == 'bool':
            v = v != 0
    elif k == 1:
        ln = struct.unpack_from(E + 'i', buf, p)[0]; p += 4
        if ln < 0 or p + ln > len(buf):
            raise BadFile('an object is damaged')
        v = bytes(buf[p:p + ln]).decode('utf-8', 'surrogateescape'); p += ln
    elif k == 2:
        ln = struct.unpack_from(E + 'i', buf, p)[0]; p += 4
        if ln < 0 or p + ln > len(buf):
            raise BadFile('an object is damaged')
        v = bytes(buf[p:p + ln]); p += ln
    elif k == 3:
        cnt = struct.unpack_from(E + 'i', buf, p)[0]; p += 4
        if cnt < 0 or cnt > len(buf):
            raise BadFile('an object is damaged')
        if cnt:
            em = n.el.minsize
            if em <= 0:
                raise BadFile('an object has a type this version cannot read (a list of empty values)')
            if cnt * em > len(buf) - p:
                raise BadFile('an object is damaged')
            _spend(cnt)
        ec = n.elcode
        if ec == 'bytes':
            if p + cnt > len(buf):
                raise BadFile('an object is damaged')
            v = bytearray(buf[p:p + cnt]); p += cnt
        elif ec is not None:
            w = struct.calcsize(ec)
            v = list(struct.unpack_from(E + str(cnt) + ec, buf, p)); p += w * cnt
            if n.el.type == 'bool':
                v = [x != 0 for x in v]
            if n.el.flags & _ALIGN and w < 4:
                raise BadFile('an unsupported array layout')
        else:
            el = n.el
            v = []
            for _ in range(cnt):
                x, p = _read_value(el, buf, p, E)
                v.append(x)
    else:
        v = {}
        _spend(len(n.children))
        for c in n.children:
            v[c.name], p = _read_value(c, buf, p, E)
    if n.align:
        p = (p + 3) & ~3
    return v, p


def _num(v, what):
    if isinstance(v, bool):
        return int(v)
    if isinstance(v, (int, float)):
        return v
    raise ModError('mod_broken', f'a value for {what} is not a number')


def _write_value(n, v, out, E):
    k = n.kind
    if k == 0:
        if n.type == 'bool':
            x = 1 if (v if isinstance(v, bool) else _num(v, n.name) != 0) else 0
            out += struct.pack('B', x)
        elif n.code in 'fd':
            out += struct.pack(E + n.code, float(_num(v, n.name)))
        else:
            x = int(_num(v, n.name))
            try:
                out += struct.pack(E + n.code, x)
            except struct.error:
                raise ModError('mod_broken', f'the value {x} does not fit the field {n.name}')
    elif k == 1:
        if not isinstance(v, str):
            raise ModError('mod_broken', f'a value for {n.name} is not text')
        s = v.encode('utf-8', 'surrogateescape')
        out += struct.pack(E + 'i', len(s)) + s
    elif k == 2:
        if not isinstance(v, (bytes, bytearray)):
            raise ModError('mod_broken', f'a value for {n.name} is not binary data')
        out += struct.pack(E + 'i', len(v)) + v
    elif k == 3:
        ec = n.elcode
        if ec == 'bytes':
            if isinstance(v, (bytes, bytearray)):
                b = bytes(v)
            elif isinstance(v, list):
                try:
                    b = bytes(int(_num(x, n.name)) for x in v)
                except ValueError:
                    raise ModError('mod_broken', f'a value for {n.name} is out of range')
            else:
                raise ModError('mod_broken', f'a value for {n.name} is not a list')
            out += struct.pack(E + 'i', len(b)) + b
        else:
            if isinstance(v, (bytes, bytearray)) and n.el.kind == 0 and n.el.width == 1:
                out += struct.pack(E + 'i', len(v)) + bytes(v)
            elif not isinstance(v, list):
                raise ModError('mod_broken', f'a value for {n.name} is not a list')
            else:
                if len(v) > MAX_LIST:
                    raise ModError('too_large', 'a list grew too large')
                out += struct.pack(E + 'i', len(v))
                if ec is not None and n.el.type != 'bool':
                    try:
                        if ec in 'fd':
                            out += struct.pack(E + str(len(v)) + ec, *[float(_num(x, n.name)) for x in v])
                        else:
                            out += struct.pack(E + str(len(v)) + ec, *[int(_num(x, n.name)) for x in v])
                    except struct.error:
                        raise ModError('mod_broken', f'a value in {n.name} does not fit the field')
                else:
                    for x in v:
                        _write_value(n.el, x, out, E)
    else:
        if not isinstance(v, dict):
            raise ModError('mod_broken', f'a value for {n.name} is not a structure')
        for c in n.children:
            if c.name not in v:
                raise ModError('mod_broken', f'a value for {n.name} has no field {c.name}')
            _write_value(c, v[c.name], out, E)
    if n.align:
        while len(out) & 3:
            out.append(0)
    if len(out) > MAX_OBJECT:
        raise ModError('too_large', 'an object grew too large')


class SType:
    __slots__ = ('class_id', 'script_index', 'script_id', 'root', 'raw')


class Obj:
    __slots__ = ('path_id', 'start', 'size', 'type_index', 'data')

    def __init__(self, path_id, start, size, type_index, data=None):
        self.path_id, self.start, self.size, self.type_index, self.data = path_id, start, size, type_index, data


def _parse_type(b, p, E, little):
    t = SType()
    st = p
    t.class_id, _, t.script_index = struct.unpack_from(E + 'iBh', b, p); p += 7
    t.script_id = None
    if t.class_id == 114:
        t.script_id = bytes(b[p:p + 16]); p += 16
    p += 16
    nc, ss = struct.unpack_from(E + 'ii', b, p); p += 8
    if not (0 <= nc <= 1 << 20 and 0 <= ss <= 1 << 24):
        raise BadFile('a type tree is damaged')
    nodes_at = p; p += nc * 32
    strs = bytes(b[p:p + ss]); p += ss
    flat = []
    for i in range(nc):
        _v, lvl, _tf, ts, ns, bs, _ix, mf, _h = struct.unpack_from(E + 'HBBIIiiiQ', b, nodes_at + i * 32)
        flat.append(TNode(_tstr(strs, ts), _tstr(strs, ns), lvl, bs, mf))
    stack = []
    for n in flat:
        while stack and stack[-1].level >= n.level:
            stack.pop()
        if stack:
            stack[-1].children.append(n)
        stack.append(n)
    t.root = flat[0] if flat else None
    if t.root is not None:
        t.root.prepare()
    deps = struct.unpack_from(E + 'i', b, p)[0]; p += 4
    if not 0 <= deps <= 1 << 16:
        raise BadFile('a type tree is damaged')
    p += deps * 4
    t.raw = bytes(b[st:p])
    return t, p


def _tstr(strs, off):
    if off & 0x80000000:
        return _COMMON.get(off & 0x7FFFFFFF, '?%d' % (off & 0x7FFFFFFF))
    e = strs.find(b'\0', off)
    return strs[off:e if e >= 0 else len(strs)].decode('utf-8', 'replace')


class SFile:
    """Unity SerializedFile, format 22, with type trees (Patcher.java's SerializedFile, ported): objects can be read,
    added, and replaced; everything else is kept"""

    @classmethod
    def read(cls, b):
        s = cls()
        b = bytes(b)
        s.b = b
        _a, _b, s.version, _c = struct.unpack_from('>IIII', b, 0)
        if s.version != 22:
            raise BadFile(f'serialized file version {s.version} is not supported')
        s.little = b[16] == 0
        E = s.E = '<' if s.little else '>'
        meta_size, _fs, s.data_offset, _u = struct.unpack_from('>IqqQ', b, 20)
        s.meta_start = p = 48
        _v, p = _cstr(b, p, 64)
        s.platform = struct.unpack_from(E + 'i', b, p)[0]; p += 4
        if b[p] == 0:
            raise BadFile('the bundle has no type trees')
        p += 1
        s.meta_head = b[s.meta_start:p]
        nt = struct.unpack_from(E + 'i', b, p)[0]; p += 4
        s.types = []
        for _ in range(nt):
            t, p = _parse_type(b, p, E, s.little)
            s.types.append(t)
        no = struct.unpack_from(E + 'i', b, p)[0]; p += 4
        s.objects = {}
        s.order = []
        for _ in range(no):
            p = (p + 3) & ~3
            pid, start, size, ti = struct.unpack_from(E + 'qqIi', b, p); p += 24
            s.objects[pid] = Obj(pid, start, size, ti)
            s.order.append(pid)
        ns = struct.unpack_from(E + 'i', b, p)[0]; p += 4
        s.scripts = []
        for _ in range(ns):
            fi = struct.unpack_from(E + 'i', b, p)[0]; p += 4
            p = (p + 3) & ~3
            lid = struct.unpack_from(E + 'q', b, p)[0]; p += 8
            s.scripts.append((fi, lid))
        ne = struct.unpack_from(E + 'i', b, p)[0]; p += 4
        s.externals = []
        for _ in range(ne):
            tmp, p = _cstr(b, p)
            guid = b[p:p + 16]; p += 16
            et = struct.unpack_from(E + 'i', b, p)[0]; p += 4
            path, p = _cstr(b, p)
            s.externals.append([tmp, guid, et, path])
        s.meta_tail = b[p:s.meta_start + meta_size]
        return s

    def clone(self):
        """a copy that shares the original's bytes and types; objects are copied on change"""
        s = SFile.__new__(SFile)
        s.__dict__.update(self.__dict__)
        s.objects = dict(self.objects)
        s.order = list(self.order)
        s.types = list(self.types)
        s.scripts = list(self.scripts)
        s.externals = [list(e) for e in self.externals]
        return s

    def data(self, o):
        if o.data is not None:
            return o.data
        a = self.data_offset + o.start
        return self.b[a:a + o.size]

    def type(self, o):
        return self.types[o.type_index]

    def read_tree(self, o, whole=False):
        """the object's fields; whole=True (before it is written back): the type tree must describe every byte. It
        does not for objects with [SerializeReference] fields (their data follows types kept elsewhere in the file):
        those are refused instead of written back without that data (the Quest manager would cut it off)"""
        t = self.types[o.type_index]
        if t.root is None:
            raise ModError('mod_broken', 'an object has no type tree')
        d = self.data(o)
        try:
            v, end = _read_value(t.root, d, 0, self.E)
        except (BadFile, struct.error, IndexError, UnicodeDecodeError):
            if whole:
                raise ModError('unsupported_data', 'managed references')
            raise BadFile('an object is damaged')
        if whole and end != len(d):
            raise ModError('unsupported_data', 'managed references')
        return v

    def write_tree(self, o, tree):
        out = bytearray()
        _write_value(self.types[o.type_index].root, tree, out, self.E)
        self.set_data(o.path_id, bytes(out))

    def set_data(self, pid, data):
        o = self.objects[pid]
        self.objects[pid] = Obj(pid, o.start, len(data), o.type_index, data)

    def add(self, pid, type_index, data):
        if pid in self.objects:
            raise ModError('mod_broken', f'an object with path id {pid} already exists')
        self.objects[pid] = Obj(pid, 0, len(data), type_index, data)
        self.order.append(pid)

    def find_type(self, class_id, script_id=None):
        for i, t in enumerate(self.types):
            if t.class_id == class_id and (script_id is None or t.script_id == script_id):
                return i
        return -1

    def add_type(self, raw):
        t, _ = _parse_type(raw, 0, self.E, self.little)
        i = self.find_type(t.class_id, t.script_id if t.class_id == 114 else None)
        if i >= 0:
            return i
        self.types.append(t)
        return len(self.types) - 1

    def external_id(self, path):
        for i, e in enumerate(self.externals):
            if e[3] == path:
                return i + 1
        self.externals.append(['', b'\0' * 16, 0, path])
        return len(self.externals)

    def replace_bytes(self, a, b):
        if len(a) != len(b):
            raise ModError('mod_broken', 'bad bundle id')
        for pid in self.order:
            o = self.objects[pid]
            d = self.data(o)
            if a in d:
                self.set_data(pid, bytes(d).replace(a, b))

    def write(self):
        E = self.E
        orig_end = 0
        for pid in self.order:
            o = self.objects[pid]
            if o.data is None:
                orig_end = max(orig_end, o.start + o.size)
        cursor = (orig_end + 7) & ~7
        extra = bytearray()
        starts = {}
        for pid in self.order:
            o = self.objects[pid]
            if o.data is None:
                continue
            while (cursor + len(extra)) % 8:
                extra.append(0)
            starts[pid] = cursor + len(extra)
            extra += o.data
        meta = bytearray(self.meta_head)
        hl = self.meta_start

        def align4():
            while (hl + len(meta)) % 4:
                meta.append(0)
        meta += struct.pack(E + 'i', len(self.types))
        for t in self.types:
            meta += t.raw
        meta += struct.pack(E + 'i', len(self.objects))
        for pid in sorted(self.objects):          # Unity looks objects up by binary search
            o = self.objects[pid]
            align4()
            meta += struct.pack(E + 'qqIi', pid, starts.get(pid, o.start), o.size, o.type_index)
        meta += struct.pack(E + 'i', len(self.scripts))
        for fi, lid in self.scripts:
            meta += struct.pack(E + 'i', fi)
            align4()
            meta += struct.pack(E + 'q', lid)
        meta += struct.pack(E + 'i', len(self.externals))
        for tmp, guid, et, path in self.externals:
            meta += tmp.encode('utf-8') + b'\0' + bytes(guid) + struct.pack(E + 'i', et) + path.encode('utf-8') + b'\0'
        meta += self.meta_tail
        data_offset = max(self.data_offset, (hl + len(meta) + 15) & ~15)
        size = data_offset + cursor + len(extra)
        head = struct.pack('>IIII', 0, 0, self.version, 0) + bytes([0 if self.little else 1, 0, 0, 0]) + \
            struct.pack('>Iqqq', len(meta), size, data_offset, 0)
        parts = [head, bytes(meta), b'\0' * (data_offset - hl - len(meta)),
                 self.b[self.data_offset:self.data_offset + orig_end], b'\0' * (cursor - orig_end), bytes(extra)]
        return b''.join(parts)


# ============================================================================================ recipe operations (Ops)
def pptr(fid, pid):
    return {'m_FileID': fid, 'm_PathID': pid}


def _isnum(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def _java_equals(a, b):
    """Objects.equals on the manager's JSON values: same kind and value (Long 1 is not Double 1.0)"""
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    if _isnum(a) and _isnum(b):
        return type(a) is type(b) and a == b
    return type(a) is type(b) and a == b if not (isinstance(a, (bytes, bytearray)) and isinstance(b, (bytes, bytearray))) else False


def _deep_eq(a, b):
    if _isnum(a) and _isnum(b):
        return float(a) == float(b)
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(_deep_eq(a[k], b[k]) for k in a)
    if isinstance(a, (list, bytearray, bytes)) and isinstance(b, (list, bytearray, bytes)):
        if isinstance(a, (bytes, bytearray)) and isinstance(b, (bytes, bytearray)):
            return bytes(a) == bytes(b)
        if isinstance(a, (bytes, bytearray)) or isinstance(b, (bytes, bytearray)):
            return len(a) == len(b) and all(_deep_eq(x, y) for x, y in zip(list(a), list(b)))
        return len(a) == len(b) and all(_deep_eq(x, y) for x, y in zip(a, b))
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    return type(a) is type(b) and a == b


def _contains(v, needle):
    if isinstance(v, str):
        return v == needle
    if isinstance(v, dict):
        return any(_contains(x, needle) for x in v.values())
    if isinstance(v, list):
        return any(_contains(x, needle) for x in v)
    return False


def _replace_strings(v, a, b):
    if isinstance(v, str):
        return b if v == a else v
    if isinstance(v, dict):
        return {k: _replace_strings(x, a, b) for k, x in v.items()}
    if isinstance(v, list):
        return [_replace_strings(x, a, b) for x in v]
    if isinstance(v, bytearray):
        return bytearray(v)
    return v


def _value(v, r):
    """a recipe value: a deep copy with {"$ref": source} as an object reference and {"$bytes": base64} as bytes"""
    if isinstance(v, dict):
        if '$ref' in v:
            if not isinstance(v['$ref'], dict):
                raise ModError('mod_broken', 'a reference in the mod is not valid')
            return r(v['$ref'])
        if '$bytes' in v:
            if not isinstance(v['$bytes'], str):
                raise ModError('mod_broken', 'binary data in the mod is not valid')
            try:
                return base64.b64decode(v['$bytes'], validate=True)
            except ValueError:
                raise ModError('mod_broken', 'binary data in the mod is not valid')
        return {k: _value(x, r) for k, x in v.items()}
    if isinstance(v, list):
        return [_value(x, r) for x in v]
    return v


def _step(cur, k):
    if isinstance(k, str):
        if not isinstance(cur, dict) or k not in cur:
            raise VersionError('v_missing', name=k)
        return cur[k]
    if isinstance(k, int) and not isinstance(k, bool):
        if not isinstance(cur, (list, bytearray)) or not 0 <= k < len(cur):
            raise VersionError('v_mismatch', f'index {k}')
        return cur[k]
    if isinstance(k, dict) and 'first' in k and isinstance(cur, list):
        for e in cur:
            if isinstance(e, dict) and _java_equals(e.get('first'), k['first']):
                return e
        raise VersionError('v_missing', name=k['first'])
    raise ModError('mod_broken', 'a field path in the mod is not valid')


def ops_get(tree, path):
    if not isinstance(path, list) or len(path) > 64:
        raise ModError('mod_broken', 'a field path in the mod is not valid')
    cur = tree
    for k in path:
        cur = _step(cur, k)
    return cur


def ops_apply(tree, edits, r):
    """Ops.apply: the edits of one object, in order"""
    if not isinstance(edits, list):
        raise ModError('mod_broken', 'the edits of an object are not a list')
    for e in edits:
        if not isinstance(e, dict):
            raise ModError('mod_broken', 'an edit in the mod is not valid')
        path = e.get('path')
        if not isinstance(path, list):
            raise ModError('mod_broken', 'an edit in the mod has no field path')
        if 'set' in e:
            _spend(1)
            if not path:
                raise ModError('mod_broken', 'empty path')
            parent = ops_get(tree, path[:-1])
            last = path[-1]
            val = _value(e['set'], r)
            if isinstance(last, str):
                if not isinstance(parent, dict) or last not in parent:
                    raise VersionError('v_missing', name=last)
                parent[last] = val
            elif isinstance(last, int) and not isinstance(last, bool):
                if not isinstance(parent, (list, bytearray)) or not 0 <= last < len(parent):
                    raise VersionError('v_mismatch', f'index {last}')
                try:
                    parent[last] = val
                except (TypeError, ValueError):
                    raise ModError('mod_broken', 'a value in the mod does not fit the field')
            else:
                pair = _step(parent, last)
                pair['second'] = val
            continue
        lst = ops_get(tree, path)
        if not isinstance(lst, (list, bytearray)):
            raise VersionError('v_mismatch', 'not a list')
        _spend(1 if 'append' in e else len(lst) + 1)
        try:
            if 'append' in e:
                lst.append(_value(e['append'], r))
            elif 'insert' in e:
                i = e.get('index')
                if not isinstance(i, int) or isinstance(i, bool) or not 0 <= i <= len(lst):
                    raise VersionError('v_mismatch', 'insert position')
                lst.insert(i, _value(e['insert'], r))
            elif 'remove' in e:
                i = e['remove']
                if not isinstance(i, int) or isinstance(i, bool) or not 0 <= i < len(lst):
                    raise VersionError('v_mismatch', 'remove position')
                del lst[i]
            elif 'remove_match' in e:
                m = _value(e['remove_match'], r)
                keep = [x for x in lst if not _deep_eq(x, m)]
                lst[:] = keep if isinstance(lst, list) else bytearray(keep)
            elif 'duplicate_where' in e:
                dw = e['duplicate_where']
                rep = e.get('replace')
                if not isinstance(dw, dict) or not isinstance(dw.get('contains'), str) or not isinstance(rep, list) \
                        or len(rep) != 2 or not all(isinstance(x, str) for x in rep):
                    raise ModError('mod_broken', 'a duplicate edit in the mod is not valid')
                over = e.get('with')
                if over is not None and not isinstance(over, dict):
                    raise ModError('mod_broken', 'a duplicate edit in the mod is not valid')
                add = []
                for x in lst:
                    if _contains(x, dw['contains']):
                        c = _replace_strings(x, rep[0], rep[1])
                        if over is not None:
                            if not isinstance(c, dict):
                                raise ModError('mod_broken', 'a duplicate edit in the mod is not valid')
                            for k, ov in over.items():
                                c[k] = _value(ov, r)
                        add.append(c)
                lst.extend(add)
            else:
                raise ModError('mod_broken', 'the mod uses an edit this version does not know (' + ', '.join(sorted(map(str, e)))[:80] + ')')
        except (TypeError, ValueError):
            raise ModError('mod_broken', 'a value in the mod does not fit the field')
        if len(lst) > MAX_LIST:
            raise ModError('too_large', 'a list grew too large')


# ================================================================================================== the PC content
class Content:
    """the PC content folder's footlong.base module: entries of footlong.base.hdog (+ .1, .2), its catalog, its core"""

    def __init__(self, content_dir):
        self.dir = os.path.abspath(content_dir)
        if not os.path.isdir(self.dir):
            raise BadFile('content_missing')
        files = sorted(f for f in os.listdir(self.dir) if BASE_PART_RE.match(f))
        if not any(f.lower() == 'footlong.base.hdog' for f in files):
            raise BadFile('content_missing')
        self.files = files
        self.entries = {}
        self.catalog = None
        self.info_raw = None
        self.core_entry = None
        for f in files:
            path = os.path.join(self.dir, f)
            toc = _hdog_toc(path)
            cat, raw = _hdog_info(path, toc)
            if cat.get('ModuleNamespace') != CORE:
                continue
            if cat.get('FileIndex', 0) == 0:
                self.catalog, self.info_raw = cat, raw
            for name, off, size, cc in toc:
                if cc == 'INFO':
                    continue
                if cc == 'UABP' and name == CORE and self.core_entry is None:
                    self.core_entry = (path, off, size)
                self.entries.setdefault(name, (path, off, size, cc))
        if self.catalog is None or self.core_entry is None:
            raise BadFile('the content folder\'s footlong.base module is incomplete')
        self.a2b = self.catalog.get('AssetToBundleMap') or {}
        self.deps = self.catalog.get('BundleDependencyMap') or {}

    def read(self, name):
        e = self.entries.get(name)
        if e is None:
            return None
        with open(e[0], 'rb') as f:
            f.seek(e[1])
            return f.read(e[2])

    def identity(self):
        """what the compiled modules depend on: the base files (as the converter recorded them) and the catalog"""
        ident = {'files': {}, 'catalog': hashlib.sha256(self.info_raw).hexdigest()}
        rec = {}
        try:
            rc = _read_json(os.path.join(self.dir, 'recomp_content.json'))
            rec = rc.get('stages', {}).get('bundles', {}).get('outputs', {})
        except (OSError, ValueError, AttributeError):
            pass
        for f in self.files:
            size = os.path.getsize(os.path.join(self.dir, f))
            r = rec.get(f) if isinstance(rec, dict) else None
            ident['files'][f] = {'size': size, 'sha256': r['sha256'] if isinstance(r, dict) and r.get('size') == size else None}
        if any(v['sha256'] is None for v in ident['files'].values()):
            path, off, size = self.core_entry
            h = hashlib.sha256()
            with open(path, 'rb') as fh:
                fh.seek(off); left = size
                while left:
                    b = fh.read(min(left, 8 << 20)); h.update(b); left -= len(b)
            ident['core'] = h.hexdigest()
        return ident

    def game_build(self):
        """the game build this content was converted from (e.g. "200596"), or None"""
        try:
            rc = _read_json(os.path.join(self.dir, 'recomp_content.json'))
            got = rc.get('stages', {}).get('bundles', {}).get('inputs', {}).get('footlong.base.hdog')
            sys.path.insert(0, os.path.join(HERE, 'player'))
            try:
                import convert_content as cc
            finally:
                sys.path.pop(0)
            if got and got == cc.SUPPORTED.get('footlong.base.hdog'):
                sup = _read_json(os.path.join(HERE, 'supported.json'))
                return str(sup['game']['build']).lstrip('v')
        except Exception:
            pass
        return None


_CORE_CACHE = {}


class CoreBase:
    """the parsed base core bundle (read-only, cached per content folder)"""

    def __init__(self, content):
        path, off, size = content.core_entry
        with open(path, 'rb') as f:
            f.seek(off)
            raw = f.read(size)
        self.bundle = read_bundle(raw)
        node = self.bundle.main()
        self.node_path = node.path
        self.sf = SFile.read(node.data)
        sf = self.sf
        self.scripts, self.script_of = {}, {}
        self.ab_pid = None
        for pid in sf.order:
            o = sf.objects[pid]
            cid = sf.types[o.type_index].class_id
            if cid == 115:
                s = sf.read_tree(o)
                ns, cn = s.get('m_Namespace') or '', s.get('m_ClassName') or ''
                full = cn if not ns else ns + '.' + cn
                self.scripts[full] = pid
                self.script_of[pid] = full
            elif cid == 142:
                self.ab_pid = pid
        if self.ab_pid is None:
            raise BadFile('the core bundle has no asset bundle index')
        self.ab = sf.read_tree(sf.objects[self.ab_pid], whole=True)
        self.keys = {}
        for e in self.ab['m_Container']:
            self.keys.setdefault(e['first'], e['second']['asset']['m_PathID'])
        # objects by script (for "where"): the type's script index
        self.by_script = {}
        for pid in sf.order:
            o = sf.objects[pid]
            t = sf.types[o.type_index]
            if t.class_id == 114 and 0 <= t.script_index < len(sf.scripts):
                self.by_script.setdefault(sf.scripts[t.script_index][1], []).append(pid)


def _core_base(content):
    key = (content.dir, tuple((f, os.path.getsize(os.path.join(content.dir, f)),
                               os.path.getmtime(os.path.join(content.dir, f))) for f in content.files))
    cb = _CORE_CACHE.get(key)
    if cb is None:
        _CORE_CACHE.clear()
        cb = _CORE_CACHE[key] = CoreBase(content)
    return cb


class Core:
    """the core bundle while mods are applied (Patcher.Core): a copy-on-change view of the base"""

    def __init__(self, base):
        self.base = base
        self.sf = base.sf.clone()
        self.scripts, self.script_of = base.scripts, base.script_of
        self.keys = dict(base.keys)
        self.preload = list(base.ab['m_PreloadTable'])
        self.container = list(base.ab['m_Container'])

    def snapshot(self):
        return (dict(self.sf.objects), list(self.sf.order), dict(self.keys), list(self.preload), list(self.container))

    def restore(self, s):
        self.sf.objects, self.sf.order, self.keys, self.preload, self.container = (dict(s[0]), list(s[1]), dict(s[2]),
                                                                                  list(s[3]), list(s[4]))

    def key(self, k):
        if not isinstance(k, str):
            raise ModError('mod_broken', 'a name in the mod is not text')
        p = self.keys.get(k)
        if p is None:
            raise VersionError('v_missing', name=k)
        return p

    def tree(self, pid):
        o = self.sf.objects.get(pid)
        if o is None:
            raise VersionError('v_mismatch', 'no such object')
        return self.sf.read_tree(o)

    def script_name(self, pid):
        t = self.tree(pid)
        s = t.get('m_Script') if isinstance(t, dict) else None
        return None if not isinstance(s, dict) else self.script_of.get(s.get('m_PathID'))

    def prop_of(self, key, script):
        if not isinstance(script, str):
            raise ModError('mod_broken', 'a class name in the mod is not text')
        props = self.tree(self.key(key)).get('_propertiesList')
        if not isinstance(props, list):
            raise VersionError('v_mismatch', 'no sub-definitions')
        for p in props:
            pid = p['m_PathID']
            if pid not in self.sf.objects:
                continue
            sn = self.script_name(pid)
            if sn == script or (sn is not None and sn.endswith('.' + script)):
                return pid
        raise VersionError('v_missing_in', item=key, name=script)

    def script(self, name):
        if not isinstance(name, str):
            raise ModError('mod_broken', 'a class name in the mod is not text')
        p = self.scripts.get(name)
        if p is not None:
            return p
        for k, v in self.scripts.items():
            if k.endswith('.' + name):
                if p is not None:
                    raise ModError('mod_broken', f'the class name {_clean(name, 120)} is ambiguous')
                p = v
        if p is None:
            raise VersionError('v_missing', name=name)
        return p

    def where(self, w):
        if not isinstance(w, dict):
            raise ModError('mod_broken', 'a "where" in the mod is not valid')
        spid = self.script(w.get('script'))
        needle = w.get('contains')
        if needle is not None and not isinstance(needle, str):
            raise ModError('mod_broken', 'a "where" in the mod is not valid')
        nb = needle.encode('utf-8') if needle is not None else None
        out = []
        for pid in self.base.by_script.get(spid, []):
            o = self.sf.objects.get(pid)
            if o is None:
                continue
            if nb is None:
                out.append(pid)
            elif nb in self.sf.data(o):
                try:
                    hit = _contains(self.sf.read_tree(o), needle)
                except BadFile:
                    raise ModError('unsupported_data', 'managed references')
                if hit:
                    out.append(pid)
        return out

    def resolve(self, s, locals_):
        if not isinstance(s, dict):
            raise ModError('mod_broken', 'a reference in the mod is not valid')
        if 'local' in s:
            p = locals_.get(s['local']) if isinstance(s['local'], str) else None
            if p is None:
                raise ModError('mod_broken', f'the mod refers to an object it did not make ({_clean(str(s["local"]), 80)})')
            return p
        if 'prop_of' in s:
            return self.prop_of(s['prop_of'], s.get('script'))
        if 'key' in s:
            return self.key(s['key'])
        if 'script' in s:
            return self.script(s['script'])
        if 'null' in s:
            return 0
        raise ModError('mod_broken', 'a reference in the mod is not valid')


def _new_path_id(seed, objects):
    h = hashlib.sha256(seed.encode('utf-8')).digest()
    pid = int.from_bytes(h[:8], 'big', signed=True)
    while pid in (0, 1) or pid in objects:
        pid += 1
        if pid >= 1 << 63:
            pid = -(1 << 63)
    return pid


# ============================================================================================================ textures
_PCT = None


def _kit():
    """the converter's transcoder (port/unity_test_kit/tools/pc_transcode.py)"""
    global _PCT
    if _PCT is None:
        if KIT_TOOLS not in sys.path:
            sys.path.insert(0, KIT_TOOLS)
        import pc_transcode
        _PCT = pc_transcode
    return _PCT


class _Tex:
    """what pc_transcode's per-texture functions read from a UnityPy texture"""

    def __init__(self, data, w, h, mips, name, images=1):
        self._d, self.m_Width, self.m_Height, self.m_MipCount, self.m_Name, self.m_ImageCount = data, w, h, mips, name, images

    def get_image_data(self):
        return self._d


BC7, RGBAHALF = 25, 17
# Unity class ids of the asset types the game's references name (InternalReference._subAssetType)
_CLASS_OF = {'GameObject': 1, 'Material': 21, 'Texture2D': 28, 'Mesh': 43, 'AudioClip': 83, 'Sprite': 213}
_NAMED = set(_CLASS_OF.values())
ETC = {34: ('etc1', 8), 45: ('etc2', 8), 46: ('etc2a1', 8), 47: ('etc2a8', 16)}
# Unity's TextureFormat numbers of the ASTC formats -> block size (pc_transcode.LDR / HDR, without importing UnityPy:
# the tests check that the two agree)
ASTC_LDR = {48: 4, 49: 5, 50: 6, 51: 8, 52: 10, 53: 12, 54: 4, 55: 5, 56: 6, 57: 8, 58: 10, 59: 12}
ASTC_HDR = {66: 4, 67: 5, 68: 6, 69: 8, 70: 10, 71: 12}
_CACHE = {'dir': None, 'used': set()}


def _cached(kind, key_parts, make):
    """a re-encoded texture from the cache (<out>/cache), or made and kept there: the encoding is the slow part of a
    compile, and the same input always gives the same bytes"""
    d = _CACHE['dir']
    if not d:
        return make()
    h = hashlib.sha256()
    h.update(_transcoder_hash().encode() + b'\0' + kind.encode())
    for p in key_parts:
        h.update(b'\0' + (p if isinstance(p, (bytes, bytearray)) else str(p).encode()))
    name = h.hexdigest() + '.bin'
    path = os.path.join(d, name)
    _CACHE['used'].add(name)
    try:
        with open(path, 'rb') as f:
            data = f.read()
        if len(data) >= 32 and hashlib.sha256(data[32:]).digest() == data[:32]:
            return data[32:]
    except OSError:
        pass
    out = make()
    try:
        os.makedirs(d, exist_ok=True)
        with open(path + '.part', 'wb') as f:
            f.write(hashlib.sha256(out).digest() + out)
        os.replace(path + '.part', path)
    except OSError:
        pass
    return out


def _prune_cache(limit=1 << 30):
    d = _CACHE['dir']
    if not d or not os.path.isdir(d):
        return
    files = []
    for f in os.listdir(d):
        p = os.path.join(d, f)
        if os.path.isfile(p):
            files.append((f in _CACHE['used'], os.path.getmtime(p), os.path.getsize(p), p))
    total = sum(x[2] for x in files)
    for used, _m, size, p in sorted(files):
        if total <= limit:
            break
        if not used:
            os.remove(p); total -= size


_TRANSCODER_HASH = None


def _transcoder_hash():
    global _TRANSCODER_HASH
    if _TRANSCODER_HASH is None:
        p = os.path.join(KIT_TOOLS, 'pc_transcode.py')
        _TRANSCODER_HASH = hashlib.sha256(_read_bytes(p)).hexdigest() if os.path.isfile(p) else ''
    return _TRANSCODER_HASH


def _astc_size(w, h, mips, blk, images=1):
    n = 0
    for _ in range(max(1, mips)):
        n += -(-w // blk) * -(-h // blk) * 16
        w, h = max(1, w // 2), max(1, h // 2)
    return n * images


def _formats():
    return ASTC_LDR, ASTC_HDR


def _texture_pixels_fix(t, src_fmt, notes, dry):
    """re-encode a texture's Quest pixel data for PC in place (tree t); src_fmt: the format its bytes are in"""
    ldr, hdr = _formats()
    w, h = int(t.get('m_Width', 0)), int(t.get('m_Height', 0))
    mips = max(1, int(t.get('m_MipCount', 1) or 1))
    images = max(1, int(t.get('m_ImageCount', 1) or 1))
    name = t.get('m_Name', '')
    data = t.get('image data')
    if not (0 < w <= MAX_TEX_SIDE and 0 < h <= MAX_TEX_SIDE) or mips > 16:
        raise ModError('tex_bad_size', f'{w}x{h}', name=name)
    if not isinstance(data, (bytes, bytearray)) or not data:
        raise ModError('tex_outside', name=name)
    data = bytes(data)
    if (src_fmt in ldr or src_fmt in hdr or src_fmt in ETC) and images != 1:
        raise ModError('tex_array', name=name)
    if src_fmt in ldr or src_fmt in hdr or src_fmt in ETC:
        _spend_texels(w, h, mips)
    if src_fmt in ldr:
        if images != 1:
            raise ModError('tex_array', name=name)
        if len(data) != _astc_size(w, h, mips, ldr[src_fmt]):
            raise ModError('tex_damaged', name=name)
        if dry:
            return
        blk = ldr[src_fmt]
        out = _cached('ldr', (data, w, h, mips, blk), lambda: _kit()._ldr_to_bc7(_Tex(data, w, h, mips, name), blk)[0])
        t['image data'] = out
        t['m_TextureFormat'] = BC7
        t['m_CompleteImageSize'] = len(out)
        t['m_MipCount'] = mips
        notes['bc7'] = notes.get('bc7', 0) + 1
    elif src_fmt in hdr:
        if len(data) != _astc_size(w, h, mips, hdr[src_fmt], images):
            raise ModError('tex_damaged', name=name)
        if dry:
            return
        blk = hdr[src_fmt]
        out = _cached('hdr', (data, w, h, mips, images, blk), lambda: _kit()._hdr_to_half(_Tex(data, w, h, mips, name, images), blk))
        t['image data'] = out
        t['m_TextureFormat'] = RGBAHALF
        t['m_CompleteImageSize'] = len(out) // images
        notes['rgbahalf'] = notes.get('rgbahalf', 0) + 1
    elif src_fmt in ETC:
        kind, bb = ETC[src_fmt]
        need, ww, hh = 0, w, h
        for _ in range(mips):
            need += -(-ww // 4) * -(-hh // 4) * bb
            ww, hh = max(1, ww // 2), max(1, hh // 2)
        if images != 1 or len(data) != need:
            raise ModError('tex_damaged', name=name)
        if dry:
            return

        def make():
            import texture2ddecoder as T2D
            import etcpak
            P = _kit()
            dec = {'etc1': T2D.decode_etc1, 'etc2': T2D.decode_etc2, 'etc2a1': T2D.decode_etc2a1,
                   'etc2a8': T2D.decode_etc2a8}[kind]
            out, p, ww, hh = bytearray(), 0, w, h
            for _ in range(mips):
                n = -(-ww // 4) * -(-hh // 4) * bb
                bgra = dec(data[p:p + n], ww, hh)
                rgba = bytearray(bgra); rgba[0::4], rgba[2::4] = bgra[2::4], bgra[0::4]
                px, pw, ph = P._pad4(bytes(rgba), ww, hh)
                out += etcpak.compress_bc7(px, pw, ph, None)
                p += n; ww, hh = max(1, ww // 2), max(1, hh // 2)
            return bytes(out)
        out = _cached('etc', (data, w, h, mips, kind), make)
        t['image data'] = out
        t['m_TextureFormat'] = BC7
        t['m_CompleteImageSize'] = len(out)
        notes['bc7'] = notes.get('bc7', 0) + 1
    # anything else (RGBA32, RGB24, Alpha8, R8, ...) is a format the PC reads as it is


def _guess_astc(t, hdr=False):
    """the ASTC format of Quest pixel data written over a texture that is BC7 (RGBAHalf: HDR) on PC, from the data's
    length (the game's LDR textures are ASTC 6x6 or 4x4, tried first; a tie only happens on tiny textures)"""
    ldr, hdrs = _formats()
    table = hdrs if hdr else ldr
    w, h = int(t.get('m_Width', 0)), int(t.get('m_Height', 0))
    mips = max(1, int(t.get('m_MipCount', 1) or 1))
    images = max(1, int(t.get('m_ImageCount', 1) or 1))
    n = len(t.get('image data') or b'')
    hits = [b for b in (6, 4, 8, 5, 10, 12) if 0 < w <= MAX_TEX_SIDE and 0 < h <= MAX_TEX_SIDE
            and _astc_size(w, h, mips, b, images) == n]
    if not hits:
        return None
    return min(k for k, v in table.items() if v == hits[0])


_TEXTURE_OPTIONS = {}


def _mipgroups():
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'player'))
    import mipgroups
    return mipgroups


def texture_options_built(content_dir):
    """the game's content is built for Texture Quality (recomp/player/mipgroups.py game_built): only then a mod's
    world textures join the group, so a mod never stands out from the game around it"""
    if content_dir not in _TEXTURE_OPTIONS:
        try:
            _TEXTURE_OPTIONS[content_dir] = _mipgroups().game_built(content_dir)
        except Exception:  # noqa: BLE001 - without it the mod's textures simply keep their size
            _TEXTURE_OPTIONS[content_dir] = False
    return _TEXTURE_OPTIONS[content_dir]


def _world_textures_to_group(sf, paths, notes):
    """the mod's new textures that are world textures by the converter's rule (mipgroups.is_world: a material of this
    bundle uses it, no sprite does, mips, larger than small, not data by name) get the group's name. A texture whose
    type tree has no group field (an older Unity) is left as it is."""
    MG = _mipgroups()
    mat, spr = set(), set()
    for p in sf.order:
        o = sf.objects[p]
        cid = sf.types[o.type_index].class_id
        if cid not in (21, 213):
            continue
        try:
            t = sf.read_tree(o)
        except Exception:  # noqa: BLE001 - an object it cannot read just does not count
            continue
        if cid == 21:
            for _, v in MG._pairs((t.get('m_SavedProperties') or {}).get('m_TexEnvs')):
                ref = (v or {}).get('m_Texture') or {}
                if ref.get('m_FileID') == 0 and ref.get('m_PathID'):
                    mat.add(ref['m_PathID'])
        else:
            for k in ('texture', 'alphaTexture'):
                ref = (t.get('m_RD') or {}).get(k) or {}
                if ref.get('m_FileID') == 0 and ref.get('m_PathID'):
                    spr.add(ref['m_PathID'])
    for p in paths:
        o = sf.objects.get(p)
        if o is None:
            continue
        t = sf.read_tree(o, whole=True)
        if 'm_MipmapLimitGroupName' not in t:
            continue
        info = dict(name=t.get('m_Name'), width=t.get('m_Width'), height=t.get('m_Height'), mips=t.get('m_MipCount'),
                    ignore=bool(t.get('m_IgnoreMipmapLimit')), group=t.get('m_MipmapLimitGroupName') or '')
        if MG.is_world(info, p in mat, p in spr):
            t['m_MipmapLimitGroupName'] = MG.GROUP
            sf.write_tree(o, t)
            notes['texture_group'] = notes.get('texture_group', 0) + 1


def _fix_new_texture(t, notes, dry):
    sd = t.get('m_StreamData')
    if isinstance(sd, dict) and sd.get('path'):
        raise ModError('tex_outside', name=t.get('m_Name', ''))
    _texture_pixels_fix(t, int(t.get('m_TextureFormat', 0)), notes, dry)


def _fix_edited_texture(before, after, notes, dry):
    """a donor texture after the mod's edits: drop stream edits that do not apply on PC, re-encode Quest pixels"""
    sd_b, sd_a = before.get('m_StreamData'), after.get('m_StreamData')
    if isinstance(sd_a, dict) and isinstance(sd_b, dict) and sd_a.get('path') and not sd_b.get('path'):
        # the Quest donor streams its pixels from the bundle's .resS; the PC donor keeps them inline
        after['m_StreamData'] = copy.deepcopy(sd_b)
        notes['stream_edits_dropped'] = notes.get('stream_edits_dropped', 0) + 1
    data_changed = bytes(after.get('image data') or b'') != bytes(before.get('image data') or b'')
    fmt_b, fmt_a = int(before.get('m_TextureFormat', 0)), int(after.get('m_TextureFormat', 0))
    if not data_changed and fmt_a == fmt_b:
        if any(after.get(k) != before.get(k) for k in ('m_Width', 'm_Height', 'm_MipCount')):
            raise ModError('mod_broken', 'the mod changes a texture\'s size without its pixels')
        return
    if fmt_a == fmt_b and fmt_b in (BC7, RGBAHALF):
        # Quest pixel data over a texture that is BC7 (RGBAHalf) only on PC: its Quest format was ASTC (HDR ASTC)
        src = _guess_astc(after, hdr=fmt_b == RGBAHALF)
        if src is None:
            raise ModError('tex_damaged', name=after.get('m_Name', ''))
        notes['astc_overwrites'] = notes.get('astc_overwrites', 0) + 1
        _texture_pixels_fix(after, src, notes, dry)
    else:
        ldr, hdr = _formats()
        k = 'overwrites_converted' if (fmt_a in ldr or fmt_a in hdr or fmt_a in ETC) else 'overwrites_kept'
        notes[k] = notes.get(k, 0) + 1
        _texture_pixels_fix(after, fmt_a, notes, dry)


# ========================================================================================================= the compiler
class State:
    """everything mods change: the core, the catalog maps, the item bundles made so far"""

    def __init__(self, content, base):
        self.content = content
        self.core = Core(base)
        self.a2b = dict(content.a2b)
        self.deps = {k: list(v) for k, v in content.deps.items()}
        self.bundles = {}            # name -> bytes
        self.bundle_order = []
        self.owner = {}              # ('key' | 'bundle' | 'guid', name) -> the mod (path) that added it
        self.events = []             # meetings of two mods over one name; kept when the second mod is rolled back

    def snapshot(self):
        return (self.core.snapshot(), dict(self.a2b), {k: list(v) for k, v in self.deps.items()}, dict(self.bundles),
                list(self.bundle_order), dict(self.owner))

    def restore(self, s):
        self.core.restore(s[0])
        self.a2b, self.deps, self.bundles, self.bundle_order = dict(s[1]), {k: list(v) for k, v in s[2].items()}, dict(s[3]), list(s[4])
        self.owner = dict(s[5])

    def meet(self, kind, name, mod, result):
        first = self.owner.get((kind, name))
        if first is not None and first != mod.path:
            self.events.append({'kind': kind, 'name': name, 'first': first, 'second': mod.path, 'result': result})


def _apply_core(st, mod, core, locals_, track):
    c = st.core
    if not isinstance(core, dict):
        raise ModError('mod_broken', 'the mod\'s "core" section is not valid')
    clone_of = {}
    made = []
    news = core.get('new') or []
    if not isinstance(news, list):
        raise ModError('mod_broken', 'the mod\'s "core.new" section is not valid')
    for n in news:
        if not isinstance(n, dict) or not isinstance(n.get('as'), str):
            raise ModError('mod_broken', 'a new object in the mod is not valid')
        only_if = n.get('unless_exists')
        if only_if is not None:
            if not isinstance(only_if, str):
                raise ModError('mod_broken', 'a new object in the mod is not valid')
            if only_if in c.keys:
                locals_[n['as']] = c.keys[only_if]
                continue
        src = c.resolve(n.get('from'), locals_)
        so = c.sf.objects.get(src)
        if so is None:
            raise VersionError('v_mismatch', 'no object to copy')
        pid = _new_path_id(mod.id + ':' + n['as'], c.sf.objects)
        locals_[n['as']] = pid
        clone_of[src] = pid
        c.sf.add(pid, so.type_index, bytes(c.sf.data(so)))
        made.append((n, c.sf.read_tree(so, whole=True)))
        track['new'].append(pid)

    def r(spec):
        return pptr(0, c.resolve(spec, locals_))
    for n, t in made:
        edits = n.get('edits') or []
        ops_apply(t, edits, r)
        pid = locals_[n['as']]
        c.sf.write_tree(c.sf.objects[pid], t)
        track['edited'].setdefault(pid, []).extend(e.get('path') for e in edits if isinstance(e, dict))
        for x in edits:
            if isinstance(x, dict) and isinstance(x.get('path'), list):
                track['touch'].append((pid, x['path'], 'set' if 'set' in x else 'list'))
    edits_ = core.get('edit') or []
    if not isinstance(edits_, list):
        raise ModError('mod_broken', 'the mod\'s "core.edit" section is not valid')
    for e in edits_:
        if not isinstance(e, dict) or not isinstance(e.get('target'), dict):
            raise ModError('mod_broken', 'an edit target in the mod is not valid')
        target = e['target']
        targets = c.where(target['where']) if 'where' in target else [c.resolve(target, locals_)]
        for pid in targets:
            o = c.sf.objects.get(pid)
            if o is None:
                raise VersionError('v_mismatch', 'no object to edit')
            t = c.sf.read_tree(o, whole=True)
            ops_apply(t, e.get('edits'), r)
            c.sf.write_tree(o, t)
            track['edited'].setdefault(pid, []).extend(x.get('path') for x in e.get('edits') or [] if isinstance(x, dict))
            for x in e.get('edits') or []:
                if isinstance(x, dict) and isinstance(x.get('path'), list):
                    track['touch'].append((pid, x['path'], 'set' if 'set' in x else 'list'))
    cont = core.get('container') or []
    if not isinstance(cont, list):
        raise ModError('mod_broken', 'the mod\'s "core.container" section is not valid')
    for e in cont:
        if not isinstance(e, dict) or not isinstance(e.get('key'), str) or len(e['key']) > 1024:
            raise ModError('mod_broken', 'a container entry in the mod is not valid')
        key = e['key']
        if key in c.keys:
            st.meet('key', key, mod, 'shared' if e.get('shared') is True else 'refused')
            if e.get('shared') is True:
                continue
            raise ModError('item_exists', name=key)
        asset = c.resolve(e.get('asset'), locals_)
        start = len(c.preload)
        pre = e.get('preload')
        if isinstance(pre, dict) and 'like' in pre:
            like = pre['like']
            info = None
            for ce in c.container:
                if ce['first'] == like:
                    info = ce['second']
            if info is None:
                raise VersionError('v_missing', name=like)
            pi, ps = info['preloadIndex'], info['preloadSize']
            for i in range(pi, pi + ps):
                p = c.preload[i]
                fid, ppid = p['m_FileID'], p['m_PathID']
                if fid != 0:
                    c.preload.append(pptr(fid, ppid))
                elif ppid in clone_of:
                    c.preload.append(pptr(0, clone_of[ppid]))
                elif ppid in c.script_of:
                    c.preload.append(pptr(0, ppid))
        elif isinstance(pre, list):
            for ref in pre:
                c.preload.append(pptr(0, c.resolve(ref, locals_)))
        elif pre is not None:
            raise ModError('mod_broken', 'a preload list in the mod is not valid')
        c.container.append({'first': key, 'second': {'preloadIndex': start, 'preloadSize': len(c.preload) - start,
                                                     'asset': pptr(0, asset)}})
        c.keys[key] = asset
        st.owner[('key', key)] = mod.path
        track['keys'].append(key)


def _build_bundle(st, mod, b, donor_bytes, notes, dry, track):
    c = st.core
    ub = read_bundle(donor_bytes)
    node = ub.main()
    if node is None:
        raise VersionError('v_item_changed')
    sf = SFile.read(node.data)
    old_cab, new_cab = node.path, b.get('cab')
    if not isinstance(new_cab, str) or not CAB_RE.match(new_cab) or len(old_cab) != len(new_cab):
        raise ModError('mod_broken', 'a bundle of the mod has a bad bundle id')
    for n in ub.nodes:
        n.path = n.path.replace(old_cab, new_cab)
    sf.replace_bytes(old_cab.encode('utf-8'), new_cab.encode('utf-8'))
    for t in b.get('types') or []:
        if not isinstance(t, str):
            raise ModError('mod_broken', 'a type tree in the mod is not valid')
        try:
            sf.add_type(base64.b64decode(t, validate=True))
        except (ValueError, struct.error, IndexError, BadFile):
            raise ModError('mod_broken', 'a type tree in the mod is not valid')

    def r(s):
        if not isinstance(s, dict):
            raise ModError('mod_broken', 'a reference in the mod is not valid')
        if 'ext' in s:
            if not isinstance(s['ext'], str) or not _isnum(s.get('path')):
                raise ModError('mod_broken', 'a reference in the mod is not valid')
            return pptr(sf.external_id(s['ext']), int(s['path']))
        if 'path' in s:
            if not _isnum(s['path']):
                raise ModError('mod_broken', 'a reference in the mod is not valid')
            return pptr(0, int(s['path']))
        return pptr(0, c.resolve(s, {}))
    new_textures = []
    for n in b.get('new') or []:
        if not isinstance(n, dict) or not isinstance(n.get('class'), int) or not isinstance(n.get('path'), int) \
                or isinstance(n.get('path'), bool) or not -(1 << 63) <= n['path'] < (1 << 63):
            raise ModError('mod_broken', 'a new object of a bundle in the mod is not valid')
        if 'file' in n:
            data = bytearray(mod.entry(n['file']))
        else:
            if not isinstance(n.get('data'), str):
                raise ModError('mod_broken', 'a new object of a bundle in the mod is not valid')
            try:
                data = bytearray(base64.b64decode(n['data'], validate=True))
            except ValueError:
                raise ModError('mod_broken', 'a new object of a bundle in the mod is not valid')
        for x in n.get('ext') or []:
            if not isinstance(x, dict) or not isinstance(x.get('cab'), str) or not isinstance(x.get('off'), int) \
                    or not 0 <= x['off'] <= len(data) - 4:
                raise ModError('mod_broken', 'a reference of a new object in the mod is not valid')
            struct.pack_into('<i', data, x['off'], sf.external_id(x['cab']))
        ti = sf.find_type(n['class'])
        if ti < 0:
            raise ModError('mod_broken', f'the mod lacks the type of one of its objects (class {n["class"]})')
        data = bytes(data)
        if n['class'] == 28:
            o = Obj(n['path'], 0, len(data), ti, data)
            t = sf.read_tree(o, whole=True)
            _fix_new_texture(t, notes, dry)
            new_textures.append(n['path'])
            out = bytearray()
            _write_value(sf.types[ti].root, t, out, sf.E)
            data = bytes(out)
            track['textures'].append({'name': _clean(t.get('m_Name', ''), 200), 'width': int(t['m_Width']),
                                      'height': int(t['m_Height']), 'format': int(t['m_TextureFormat']),
                                      'mips': int(t.get('m_MipCount', 1) or 1)})
        elif n['class'] == 43:
            o = Obj(n['path'], 0, len(data), ti, data)
            try:
                t = sf.read_tree(o)
            except Exception:
                t = {}
            sd = t.get('m_StreamData') if isinstance(t, dict) else None
            if isinstance(sd, dict) and sd.get('path'):
                raise ModError('mesh_outside')
        sf.add(n['path'], ti, data)
    for e in b.get('edit') or []:
        if not isinstance(e, dict) or not isinstance(e.get('path'), int):
            raise ModError('mod_broken', 'a bundle edit in the mod is not valid')
        o = sf.objects.get(e['path'])
        if o is None:
            raise VersionError('v_item_changed')
        t = sf.read_tree(o, whole=True)
        cls = sf.types[o.type_index].class_id
        before = copy.deepcopy(t) if cls == 28 else None
        ops_apply(t, e.get('edits'), r)
        if cls == 28:
            _fix_edited_texture(before, t, notes, dry)
            track['textures'].append({'name': _clean(t.get('m_Name', ''), 200), 'width': int(t['m_Width']),
                                      'height': int(t['m_Height']), 'format': int(t['m_TextureFormat']),
                                      'mips': int(t.get('m_MipCount', 1) or 1)})
        sf.write_tree(o, t)
        if cls == 114:
            track['components'].append((sf, e['path'], [x.get('path') for x in e.get('edits') or [] if isinstance(x, dict)]))
    if new_textures and texture_options_built(st.content.dir):
        _world_textures_to_group(sf, new_textures, notes)
    abo = next((sf.objects[p] for p in sf.order if sf.types[sf.objects[p].type_index].class_id == 142), None)
    if abo is None:
        raise VersionError('v_item_changed')
    ab = sf.read_tree(abo, whole=True)
    name = b['name']
    ab['m_Name'] = name
    ab['m_AssetBundleName'] = name
    pre, cont = ab['m_PreloadTable'], ab['m_Container']
    for rn in b.get('rename') or []:
        if not isinstance(rn, dict) or not isinstance(rn.get('from'), dict) or not isinstance(rn.get('to'), str):
            raise ModError('mod_broken', 'a rename in the mod is not valid')
        fr = rn['from']
        v = ops_get(c.tree(c.resolve(fr.get('of'), {})), fr.get('path'))
        hit = False
        for ce in cont:
            if _java_equals(v, ce['first']):
                ce['first'] = rn['to']; hit = True
        if not hit:
            raise VersionError('v_item_changed')
    pa = b.get('preload_add') or {}
    if not isinstance(pa, dict):
        raise ModError('mod_broken', 'a preload list in the mod is not valid')
    for k, extra in pa.items():
        if not isinstance(extra, list) or not all(isinstance(x, int) and not isinstance(x, bool) for x in extra):
            raise ModError('mod_broken', 'a preload list in the mod is not valid')
        for ce in cont:
            if ce['first'] != k:
                continue
            info = ce['second']
            pi, ps = info['preloadIndex'], info['preloadSize']
            start = len(pre)
            for i in range(pi, pi + ps):
                pre.append(pre[i])
            for p in extra:
                pre.append(pptr(0, p))
            info['preloadIndex'] = start
            info['preloadSize'] = len(pre) - start
    cont.sort(key=lambda ce: ce['first'].encode('utf-8'))
    # what the game's sub-asset lookup will find under each name (LoadAssetWithSubAssets + name and type match)
    index = {}
    for ce in cont:
        ao = sf.objects.get(ce['second']['asset']['m_PathID']) if ce['second']['asset']['m_FileID'] == 0 else None
        if ao is None:
            continue
        cid = sf.types[ao.type_index].class_id
        try:
            nm = sf.read_tree(ao).get('m_Name') if cid in _NAMED else None
        except Exception:
            nm = None
        index.setdefault(ce['first'], []).append((cid, nm))
    track.setdefault('containers', {})[b['name']] = index
    sf.write_tree(abo, ab)
    node.data = sf.write()
    return write_bundle(ub)


MAX_PIXELS = 4 * 8192 * 8192          # texels one mod's ready-made bundles may have decoded (all mips, faces)


def _check_prebuilt(data, what, budget):
    """a ready-made bundle from a mod, before any native code sees it: its sizes (read here, in Python), and every
    texture the transcoder will decode (ASTC; pc_transcode.patch_bundle): a sane size, a known block size, and at
    least the data the format needs for all its mips and faces, inline or inside this bundle's own .resS. The
    decoders read as many bytes as the size says, whatever the buffer holds. budget: [texels left] for the mod."""
    try:
        bundle = read_bundle(data, ratio=64)
    except (BadFile, struct.error, ValueError, IndexError) as e:
        raise ModError('convert_damaged', str(e), what=what)
    sizes = {n.path: len(n.data) for n in bundle.nodes}
    for node in bundle.nodes:
        if node.path.endswith(('.resS', '.resource')):
            continue
        try:
            sf = SFile.read(node.data)
        except (BadFile, struct.error, ValueError, IndexError, UnicodeDecodeError) as e:
            raise ModError('convert_damaged', str(e), what=what)
        for pid in sf.order:
            o = sf.objects[pid]
            t = sf.types[o.type_index]
            if t.class_id not in (28, 89):
                continue
            tr = sf.read_tree(o)
            fmt = int(tr.get('m_TextureFormat', 0)) if _isnum(tr.get('m_TextureFormat')) else 0
            if fmt in ASTC_LDR and t.class_id == 28:
                blk, images = ASTC_LDR[fmt], 1
            elif fmt in ASTC_HDR:
                blk, images = ASTC_HDR[fmt], max(1, int(tr.get('m_ImageCount', 1) or 1))
            else:
                continue                  # left as it is by the transcoder: nothing decoded
            w, h, mips = int(tr.get('m_Width', 0)), int(tr.get('m_Height', 0)), max(1, int(tr.get('m_MipCount', 1) or 1))
            name = _clean(tr.get('m_Name', ''), 80)
            if not (0 < w <= MAX_TEX_SIDE and 0 < h <= MAX_TEX_SIDE) or mips > 16 or images > 6:
                raise ModError('tex_too_large', f'{w}x{h}, {mips} mips, {images} faces', what=what, name=name)
            need = _astc_size(w, h, mips, blk, images)
            inline = tr.get('image data') or b''
            if len(inline):
                have = len(inline)
            else:
                sd = tr.get('m_StreamData') or {}
                res = str(sd.get('path', '')).rsplit('/', 1)[-1]
                off, size = int(sd.get('offset', 0) or 0), int(sd.get('size', 0) or 0)
                have = size if res in sizes and off >= 0 and size >= 0 and off + size <= sizes[res] else -1
            if have < need:
                raise ModError('tex_short', f'{w}x{h} needs {need} bytes, has {max(have, 0)}', what=what, name=name)
            texels = 0
            ww, hh = w, h
            for _ in range(mips):
                texels += ww * hh
                ww, hh = max(1, ww // 2), max(1, hh // 2)
            budget[0] -= texels * images
            if budget[0] < 0:
                raise ModError('textures_too_large')
    return bundle


def _child_argv():
    """the transcoder runs in a child process: whatever a hostile bundle does to the native code in it (UnityPy's
    reader, the texture decoders) ends that process only"""
    return [sys.executable, '-I', os.path.abspath(__file__), '_transcode']


def _transcode_in_child(blobs, what):
    """[bundle bytes] -> [the same re-targeted to Windows], by pc_transcode.patch_bundle in a child process"""
    if not blobs:
        return []
    import subprocess
    import tempfile
    base = _CACHE['dir']
    if base:
        os.makedirs(base, exist_ok=True)
    work = tempfile.mkdtemp(prefix='convert_', dir=base or None)
    try:
        jobs = []
        for i, b in enumerate(blobs):
            src, dst = os.path.join(work, f'{i}.in'), os.path.join(work, f'{i}.out')
            with open(src, 'wb') as f:
                f.write(b)
            jobs.append([src, dst])
        lst = os.path.join(work, 'jobs.json')
        with open(lst, 'w', encoding='utf-8') as f:
            json.dump(jobs, f)
        try:
            p = subprocess.run(_child_argv() + [lst], capture_output=True, timeout=max(300, 60 * len(blobs)),
                               cwd=work, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
            rc = p.returncode
        except subprocess.TimeoutExpired:
            raise ModError('convert_slow', what=what)
        if rc != 0:
            code = f'0x{rc & 0xFFFFFFFF:08X}' if rc < 0 or rc > 255 else str(rc)
            raise ModError('convert_stopped', what=what, code=code)
        out = []
        for src, dst in jobs:
            if not os.path.isfile(dst):
                raise ModError('convert_failed', what=what)
            data = _read_bytes(dst)
            try:
                read_bundle(data, ratio=64)
            except BadFile:
                raise ModError('convert_failed', 'no read-back', what=what)
            out.append(data)
        return out
    finally:
        shutil.rmtree(work, ignore_errors=True)


def _transcode_main(job_list):
    """the child: each job's bundle through pc_transcode.patch_bundle"""
    if os.name == 'nt':
        try:                           # no "stopped working" window if a hostile bundle crashes this process
            import ctypes
            ctypes.windll.kernel32.SetErrorMode(0x0001 | 0x0002 | 0x8000)
        except (AttributeError, OSError):
            pass
    with open(job_list, encoding='utf-8') as f:
        jobs = json.load(f)
    P = _kit()
    for src, dst in jobs:
        out = P.patch_bundle(_read_bytes(src), {})
        with open(dst + '.part', 'wb') as f:
            f.write(out)
        os.replace(dst + '.part', dst)
    return 0


def _convert_prebuilt(data, what, budget=None):
    """a ready-made Quest bundle (UnityFS bytes): checked here, re-targeted to Windows by the converter's own
    transcoder in a child process"""
    _check_prebuilt(data, what, budget if budget is not None else [MAX_PIXELS])
    return _transcode_in_child([bytes(data)], what)[0]


def _apply_mod(st, mod, notes, dry):
    meta = mod.meta
    c = st.core
    ma = meta.get('min_app')
    if isinstance(ma, int) and not isinstance(ma, bool) and ma > FORMAT_LEVEL:
        raise ModError('newer_manager')
    track = {'new': [], 'edited': {}, 'keys': [], 'textures': [], 'components': [], 'bundles': [], 'touch': [],
             'options': [], 'warnings': []}
    core = meta.get('core') if meta.get('core') is not None else {}
    locals_ = {}
    _apply_core(st, mod, core, locals_, track)
    opts = meta.get('options') or []
    if not isinstance(opts, list):
        raise ModError('mod_broken', 'the mod\'s options are not valid')
    known = set()
    for o in opts:
        if not isinstance(o, dict):
            raise ModError('mod_broken', 'the mod\'s options are not valid')
        known.add(o.get('id'))
        if o.get('id') in mod.options:
            _apply_core(st, mod, o.get('core') or {}, locals_, track)
            if o.get('id') not in track['options']:
                track['options'].append(o.get('id'))
    for oid in mod.options:
        if oid not in known:
            track['warnings'].append(_t('option_missing', name=oid))
    bundles = meta.get('bundles') or []
    if not isinstance(bundles, list):
        raise ModError('mod_broken', 'the mod\'s bundles are not valid')
    for b in bundles:
        if not isinstance(b, dict) or not isinstance(b.get('name'), str) or not NAME_RE.match(b['name']) \
                or b['name'] in (CORE, 'manifest'):
            raise ModError('mod_broken', 'a bundle of the mod has no usable name')
        name = b['name']
        if name in st.bundles or name in st.content.entries:
            st.meet('bundle', name, mod, 'refused')
            raise ModError('part_exists', name=name)
        if 'file' in b:
            data = mod.entry(b['file'])
            if dry:
                _check_prebuilt(data, 'The mod', track.setdefault('texels', [MAX_PIXELS]))
                st.bundles[name] = data
            else:
                st.bundles[name] = _convert_prebuilt(data, 'The mod', track.setdefault('texels', [MAX_PIXELS]))
        else:
            donor = b.get('donor')
            if not isinstance(donor, dict):
                raise ModError('mod_broken', f'the bundle {name} of the mod is not valid')
            if 'item' in donor:
                dk = donor['item']
                pf = c.tree(c.key(dk)).get('_prefab')
                guid = pf.get('_assetGuid') if isinstance(pf, dict) else None
            else:
                dk = donor.get('key')
                guid = ops_get(c.tree(c.key(dk)), donor.get('path'))
            donor_bundle = st.a2b.get(guid) if isinstance(guid, str) else None
            if donor_bundle is None:
                raise VersionError('v_missing', name=dk)
            raw = st.content.read(donor_bundle)
            if raw is None:
                raise VersionError('v_missing', name=donor_bundle)
            st.bundles[name] = _build_bundle(st, mod, b, raw, notes, dry, track)
            if 'deps' not in b:
                st.deps[name] = list(st.deps.get(donor_bundle, []))
        st.bundle_order.append(name)
        track['bundles'].append(name)
        if 'deps' in b:
            if not isinstance(b['deps'], list) or not all(isinstance(x, str) for x in b['deps']):
                raise ModError('mod_broken', f'the dependencies of the bundle {name} are not valid')
            st.deps[name] = list(b['deps'])
        for d in st.deps.get(name, []):
            if d not in st.content.entries and d not in st.bundles:
                raise VersionError('v_missing', name=d)
        guids = b.get('guids') or []
        if not isinstance(guids, list) or not all(isinstance(g, str) and 0 < len(g) <= 128 for g in guids):
            raise ModError('mod_broken', f'the asset list of the bundle {name} is not valid')
        st.owner[('bundle', name)] = mod.path
        for g in guids:
            st.meet('guid', g, mod, 'replaced')
            st.owner[('guid', g)] = mod.path
            st.a2b[g] = name
    return track


def _ref_entry(prop, field, ref):
    return {'prop': prop, 'field': field, 'guid': ref.get('_assetGuid'),
            'sub': ref.get('_subAssetName') if isinstance(ref.get('_subAssetName'), str) else '',
            'type': ref.get('_subAssetType') if isinstance(ref.get('_subAssetType'), str) else '', 'missing': False}


def _check_value(ch, v):
    """the probe's expected value of a field (kind and value) into ch; False for a value it cannot compare"""
    for k in ('flag', 'num', 'text'):
        ch.pop(k, None)
    if isinstance(v, bool):
        ch.update(kind='bool', flag=v)
    elif _isnum(v):
        ch.update(kind='num', num=float(v))
    elif isinstance(v, str):
        ch.update(kind='str', text=v)
    elif isinstance(v, list):
        ch.update(kind='count', num=float(len(v)))
    else:
        return False
    return True


def _final_values(st, expect, conflicts, per_mod):
    """a field one mod set and a later mod set again holds the later mod's value in the game: each mod's checks get
    the value the compiled core has, and those another mod changed say by whom ("overridden_by")"""
    c = st.core
    for e in expect:
        mine = e.pop('_path', None)
        for ch in e.get('checks', []):
            pid, raw = ch.pop('_pid', None), ch.pop('_raw', None)
            if pid is None:
                continue
            before = {k: ch.get(k) for k in ('kind', 'flag', 'num', 'text')}
            try:
                v = ops_get(c.tree(pid), raw)
            except Exception:
                continue
            if not _check_value(ch, v):
                ch.update(before)
                continue
            if {k: ch.get(k) for k in ('kind', 'flag', 'num', 'text')} != before:
                ch['own'] = {k: x for k, x in before.items() if x is not None}
                win = next((x['winner'] for x in conflicts if x['first'] == mine and x.get('winner')
                            and x['winner'] != mine and x['kind'] in ('field', 'list')
                            and _overlap_text(x['field'], '.'.join(ch['path']).replace('.[', '['))), None)
                if win is None:          # changed by a later mod without a recorded field conflict (a list edit)
                    win = next((x['second'] for x in conflicts if x['first'] == mine and x['kind'] in ('field', 'list')), None)
                ch['overridden_by'] = _clean((per_mod.get(win) or {}).get('name') or os.path.basename(str(win or '')),
                                             MAX_NAME) or 'a later mod'


def _overlap_text(a, b):
    """field paths as _path_text writes them: the same field, or one inside the other"""
    return a == b or b.startswith(a + '.') or b.startswith(a + '[') or a.startswith(b + '.') or a.startswith(b + '[')


def _expectations(st, mod, track):
    """what the in-game probe checks for this mod: its new items, their references, field values, textures"""
    c = st.core
    exp = {'items': [], 'checks': [], 'textures': track['textures'][:200], 'bundles': track['bundles'], 'warnings': []}

    def ref_of(pid):
        try:
            t = c.tree(pid)
        except Exception:
            return None, None
        r = t.get('RefId') if isinstance(t, dict) else None
        r = r.get('_refId') if isinstance(r, dict) else None
        return (r if isinstance(r, str) and r.startswith('extref://') else None), t
    prop_owner = {}
    for key in track['keys']:
        pid = c.keys.get(key)
        ref, t = ref_of(pid)
        if ref is None:
            continue
        item = {'key': key, 'ref': ref, 'script': c.script_name(pid) or '', 'spawn': False, 'refs': []}
        if isinstance(t.get('_prefab'), dict) and t['_prefab'].get('_assetGuid'):
            item['spawn'] = True
            item['refs'].append(_ref_entry('', '_prefab', t['_prefab']))
        if isinstance(t.get('_icon'), dict) and t['_icon'].get('_assetGuid') in st.a2b and st.a2b[t['_icon']['_assetGuid']] in track['bundles']:
            item['refs'].append(_ref_entry('', '_icon', t['_icon']))
        for p in t.get('_propertiesList') or []:
            ppid = p.get('m_PathID') if isinstance(p, dict) else None
            if ppid in c.sf.objects:
                sn = c.script_name(ppid)
                prop_owner[ppid] = (ref, sn)
                pt = c.tree(ppid)
                for f in ('_spriteRef',):
                    v = pt.get(f) if isinstance(pt, dict) else None
                    if isinstance(v, dict) and v.get('_assetGuid') in st.a2b and st.a2b[v['_assetGuid']] in track['bundles']:
                        item['refs'].append(_ref_entry(sn or '', f, v))
        for r in item['refs']:
            # a reference into the mod's own bundles that names an asset its bundle does not have: the game finds
            # nothing (on the Quest too), so the probe expects it not to load and the player is told
            bundle = st.a2b.get(r['guid'])
            entries = track.get('containers', {}).get(bundle, {}).get(r['guid']) if bundle in track['bundles'] else None
            cid = _CLASS_OF.get(r['type'].split(',')[0].strip().split('.')[-1]) if r['type'] else None
            if entries is not None and cid is not None and not any(c_ == cid and n_ == r['sub'] for c_, n_ in entries):
                r['missing'] = True
                exp['warnings'].append(_t({'_icon': 'blank_icon', '_spriteRef': 'blank_spawner'}.get(r['field'], 'blank_item'),
                                          item=key))
        exp['items'].append(item)

    def check_of(pid, path, extra):
        try:
            v = ops_get(c.tree(pid), path)
        except Exception:
            return None
        if not all(isinstance(k, (str, int)) and not isinstance(k, bool) for k in path):
            return None
        if path and (path[0] == 'RefId' or any(isinstance(k, str) and k.startswith('m_') for k in path)):
            return None                     # the object's identity; Unity's own fields (serialized names differ)
        enc = [k if isinstance(k, str) else '[%d]' % k for k in path]
        ch = dict(extra, path=enc, _pid=pid, _raw=list(path))
        return ch if _check_value(ch, v) else None
    seen = set()
    for pid, paths in track['edited'].items():
        ref, _ = ref_of(pid)
        owner = prop_owner.get(pid)
        for path in paths:
            if not isinstance(path, list) or not path:
                continue
            if any(isinstance(k, dict) for k in path):
                continue
            key = (pid, json.dumps(path))
            if key in seen:
                continue
            seen.add(key)
            if ref is not None:
                ch = check_of(pid, path, {'ref': ref, 'prop': ''})
            elif owner is not None:
                ch = check_of(pid, path, {'ref': owner[0], 'prop': owner[1] or ''})
            else:
                ch = None
            if ch is not None:
                exp['checks'].append(ch)
    # components of the mod's item prefabs (MonoBehaviours edited in its bundles)
    for sf, opid, paths in track['components']:
        o = sf.objects.get(opid)
        try:
            t = sf.read_tree(o)
            ms = t['m_Script']
            ext = sf.externals[ms['m_FileID'] - 1][3] if ms['m_FileID'] > 0 else None
            script = c.script_of.get(ms['m_PathID']) if ext and st.core.base.node_path in ext else None
        except Exception:
            script = None
        if not script:
            continue
        items = [it['ref'] for it in exp['items'] if it['spawn']]
        if not items:
            continue
        for path in paths:
            if not isinstance(path, list) or not path or any(isinstance(k, dict) for k in path) \
                    or any(isinstance(k, str) and k.startswith('m_') for k in path):
                continue
            try:
                v = ops_get(t, path)
            except Exception:
                continue
            enc = [k if isinstance(k, str) else '[%d]' % k for k in path]
            ch = {'ref': items[0], 'prop': '', 'component': script, 'path': enc, 'items': items}
            if isinstance(v, bool):
                ch.update(kind='bool', flag=v)
            elif _isnum(v):
                ch.update(kind='num', num=float(v))
            elif isinstance(v, str):
                if path[-1] == '_refId':
                    continue
                ch.update(kind='str', text=v)
            else:
                continue
            exp['checks'].append(ch)
    exp['checks'] = exp['checks'][:500]
    return exp


def _path_text(path):
    out = ''
    for k in path:
        if isinstance(k, int) and not isinstance(k, bool):
            out += '[%d]' % k
        elif isinstance(k, dict):
            out += '[%s]' % _clean(str(k.get('first')), 60)
        else:
            out += ('.' if out else '') + _clean(str(k), 80)
    return out


def _overlap(a, b):
    """two field paths touch the same data when one is the other or lies inside it"""
    n = min(len(a), len(b))
    return all(json.dumps(a[i], sort_keys=True) == json.dumps(b[i], sort_keys=True) for i in range(n))


def _words(name):
    """a field or class name as words: _massGrams -> mass grams, RoomProfile -> room profile"""
    name = re.sub(r'^(m_|_)', '', name)
    words = [w.lower() for w in re.findall(r'[A-Z]?[a-z]+|[A-Z]+(?![a-z])|\d+', name)]
    if len(words) > 1 and words[-1] in ('grams', 'kg', 'meters', 'seconds', 'percent', 'degrees', 'mm', 'cm'):
        words = words[:-1]                         # the unit: "_massGrams" is the mass
    return ' '.join(words) or name


def _pretty_field(field):
    """the last field of a path as words: _roundContainers[0].Capacity -> capacity"""
    return _words(re.sub(r'\[[^\]]*\]', '', field).split('.')[-1])


def _pretty_class(script):
    w = _words(script.split('.')[-1]) if script else 'object'
    return w + ('es' if w.endswith(('s', 'x', 'ch', 'sh')) else 's')


def _conflicts(st, touches, per_mod, order):
    """where two compiled mods meet, in the order given (later mods are applied after earlier ones, as the Quest
    manager applies them): one entry per pair of mods and kind of thing, see the module notes ("conflicts")"""
    c = st.core
    pos = {p: i for i, p in enumerate(order)}
    mods_ok = [p for p in order if per_mod.get(p, {}).get('ok') and p in touches]
    label_cache = {}

    def label(pid):
        if pid not in label_cache:
            try:
                t = c.tree(pid)
                r = t.get('RefId', {}).get('_refId') if isinstance(t.get('RefId'), dict) else None
                name = r.split('/', 3)[-1] if isinstance(r, str) and r.startswith('extref://') else t.get('m_Name') or str(pid)
                label_cache[pid] = (_clean(str(name), 120), c.script_name(pid) or '')
            except Exception:
                label_cache[pid] = (str(pid), '')
        return label_cache[pid]
    groups = {}
    for i, a in enumerate(mods_ok):
        ta = {}
        for pid, path, op in touches[a]:
            ta.setdefault(pid, []).append((path, op))
        for b in mods_ok[i + 1:]:
            for pid, path_b, op_b in touches[b]:
                for path_a, op_a in ta.get(pid, []):
                    if not _overlap(path_a, path_b):
                        continue
                    kind = 'field' if op_b == 'set' else 'list'
                    name, script = label(pid)
                    key = (a, b, kind, script, _path_text(path_b if len(path_b) <= len(path_a) else path_a))
                    g = groups.setdefault(key, {'objects': []})
                    if name not in g['objects']:
                        g['objects'].append(name)
    out = []

    def who(p):
        m = per_mod.get(p, {})
        return m.get('name') or m.get('id') or os.path.basename(p)
    for (a, b, kind, script, field), g in groups.items():
        objs = g['objects']
        what = objs[0] if len(objs) == 1 else _t('c_many', count=len(objs), kind=_pretty_class(script),
                                                   examples=' and '.join(objs[:2]))
        if kind == 'field':
            text = _t('c_field', a=who(a), b=who(b), field=_pretty_field(field), what=what)
            winner = b
        else:
            text = _t('c_list', a=who(a), b=who(b), field=_pretty_field(field), what=what)
            winner = None
        out.append({'kind': kind, 'first': a, 'second': b, 'winner': winner, 'class': script, 'field': field,
                    'objects': objs[:50], 'count': len(objs), 'text': text})
    for ev in st.events:
        a, b = ev['first'], ev['second']
        if a not in pos or b not in pos:
            continue
        n = _clean(ev['name'], 120)
        if ev['kind'] == 'key' and ev['result'] == 'shared':
            text = _t('c_shared', a=who(a), b=who(b), name=n)
            kind, winner = 'shared', a
        elif ev['kind'] in ('key', 'bundle'):
            text = _t('c_taken', a=who(a), b=who(b), name=n)
            kind, winner = 'content_id' if ev['kind'] == 'key' else 'bundle', a
        else:
            text = _t('c_asset', a=who(a), b=who(b), name=n)
            kind, winner = 'asset', b
        out.append({'kind': kind, 'first': a, 'second': b, 'winner': winner, 'class': '', 'field': n, 'objects': [n],
                    'count': 1, 'text': text})
    out.sort(key=lambda x: (pos.get(x['first'], 0), pos.get(x['second'], 0), x['kind'], x['field']))
    return out[:300]


def _tool_hash():
    h = hashlib.sha256()
    h.update(_read_bytes(os.path.abspath(__file__)))
    p = os.path.join(KIT_TOOLS, 'pc_transcode.py')
    if os.path.isfile(p):
        h.update(_read_bytes(p))
    return h.hexdigest()


def _mod_spec(m):
    """a compile() item: a path, (path, [options]), {"path", "options"}, or "path::opt,opt" (the manager's CLI form)"""
    if isinstance(m, dict):
        return str(m.get('path')), [str(x) for x in (m.get('options') or [])]
    if isinstance(m, (tuple, list)):
        return str(m[0]), [str(x) for x in (m[1] if len(m) > 1 and m[1] else [])]
    s = str(m)
    if '::' in s and not os.path.exists(s):
        p, o = s.rsplit('::', 1)
        return p, [x for x in o.split(',') if x]
    return s, []


def _fits_message(e, build):
    """the sentences of a mod that is left out: made for another version (with the build and what is missing), or
    the mod's own problem"""
    if isinstance(e, VersionError):
        head = _t('other_version', build=build) if build else _t('other_version_unknown')
        return head if e.key == 'v_no_fit' else head + ' ' + str(e)
    if isinstance(e, ModError):
        return str(e)
    return _t('file_damaged')


def check(path, content_dir):
    """whether a mod fits this PC content: {"ok", "fits" (False: made for another game version), "problems",
    "game_build", "id", "name", "version", "kind"}. Applies the mod alone to a copy of the core in memory (no texture
    encoding, nothing written)."""
    path, options = _mod_spec(path)
    r = {'ok': False, 'fits': None, 'problems': [], 'game_build': None, 'id': None, 'name': None, 'version': None,
         'kind': None, 'file': os.path.basename(path)}
    info = inspect(path)
    for k in ('id', 'name', 'version', 'kind'):
        r[k] = info.get(k)
    if not info['ok']:
        r['problems'] = list(info['problems'])
        return r
    try:
        content = Content(content_dir)
        r['game_build'] = content.game_build()
    except (BadFile, OSError) as e:
        r['problems'].append(_t('content_unreadable'))
        return r
    if info['kind'] == 'hdog':
        r['problems'] += _hdog_problems(path, content)
        if not r['problems']:
            try:                       # what compile would refuse before converting: every bundle's sizes and textures
                toc = _hdog_toc(path)
                budget = [MAX_PIXELS]
                _budget(True)
                with open(path, 'rb') as f:
                    for name, off, size, cc in toc:
                        if cc in ('UABP', 'UABR'):
                            f.seek(off)
                            _check_prebuilt(f.read(size), 'The content pack', budget)
            except (ModError, BadFile) as e:
                r['problems'].append(_fits_message(e, r['game_build']))
            finally:
                _budget(False)
        r['problems'] = [_clean(x, 600) for x in r['problems']]
        r['ok'] = r['fits'] = not r['problems']
        return r
    try:
        base = _core_base(content)
    except Exception as e:
        r['problems'].append(_t('content_unreadable'))
        return r
    ok, fits, problems, _w = _dry(path, options, content, base, r['game_build'])
    r.update(ok=ok, fits=fits)
    r['problems'] += problems
    # each option on its own, with the mod (what the launcher may offer on this game build)
    r['options'] = []
    for o in info.get('options') or []:
        e = {'id': o['id'], 'ok': False, 'fits': None, 'problems': []}
        if not o['available']:
            e['problems'].append(o['reason'])
        elif ok:
            e['ok'], e['fits'], e['problems'], _w = _dry(path, [o['id']], content, base, r['game_build'])
            if e['problems']:
                e['problems'] = [_t('option_unfit')] + e['problems']
        else:
            e['problems'].append(_t('option_mod_unfit'))
        e['problems'] = [_clean(x, 600) for x in e['problems']]
        r['options'].append(e)
    r['problems'] = [_clean(x, 600) for x in r['problems']]
    return r


def _dry(path, options, content, base, build):
    """the mod (with these options) applied alone to a copy of the core in memory: (ok, fits, problems, warnings)"""
    mod = None
    try:
        mod = Mod(path, options)
        st = State(content, base)
        _budget(True)
        try:
            track = _apply_mod(st, mod, {}, dry=True)
        finally:
            _budget(False)
        return True, True, [], track['warnings']
    except VersionError as e:
        return False, False, [_fits_message(e, build)], []
    except (ModError, BadFile) as e:
        return False, None, [_fits_message(e, build)], []
    except Exception as e:
        return False, False, [_fits_message(VersionError('v_no_fit', e.__class__.__name__), build)], []
    finally:
        if mod is not None:
            mod.close()


# ------------------------------------------------------------------------------------------------- prebuilt modules
def _hdog_problems(path, content):
    out = []
    try:
        toc = _hdog_toc(path)
        cat, _ = _hdog_info(path, toc)
    except BadFile as e:
        return [_t('file_damaged')]
    ns = cat.get('ModuleNamespace')
    why = _ns_problem(ns)
    if why:
        return [_t(why)]
    clash = [e[0] for e in toc if e[3] in ('UABR', 'UABP') and e[0] in content.entries]
    if clash:
        out.append(_t('pack_clash'))
    if any(e[3] == 'FMBK' for e in toc) and _hdog_out_name(ns) is None:
        out.append(_t('pack_sounds'))
    return out


def _sorts_after_base(name):
    """listed after footlong.base.hdog both by plain name order (the launcher's sorted() looks for the game's sound
    banks in the first file that has one) and by the file system's case-insensitive order"""
    return name > 'footlong.base.hdog' and name.lower() > 'footlong.base.hdog'


def _hdog_out_name(ns):
    """the file name a converted module gets: <namespace>.hdog when that is listed after the base content, else (a
    namespace the game does not need in a file name, one not beginning with footlong) zzz.<namespace>.hdog; None for
    a footlong.* namespace listed before it (the launcher names those modules to the game by their file name)"""
    if _sorts_after_base(ns + '.hdog'):
        return ns + '.hdog'
    if ns.lower().startswith('footlong'):
        return None
    return 'zzz.' + ns + '.hdog'


def _convert_hdog(path, out_dir, content):
    """a ready-made Quest content module: every bundle re-targeted to Windows, written as <namespace>.hdog"""
    toc = _hdog_toc(path)
    cat, _ = _hdog_info(path, toc)
    ns = cat['ModuleNamespace']
    if _ns_problem(ns):
        raise ModError(_ns_problem(ns))
    name = _hdog_out_name(ns) or ns + '.hdog'
    if name.lower() in MODULES or _protected(name):
        raise ModError('pack_same_name')
    dst = os.path.join(out_dir, name)
    # only what the game reads (catalog, bundles, sound banks); every bundle checked, then all converted at once
    keep = [e for e in toc if e[3] in ('INFO', 'UABP', 'UABR', 'FMBK')]
    insize = os.path.getsize(path)
    limit = min((1 << 32) - (1 << 20), 16 * insize + (64 << 20))
    budget = [MAX_PIXELS]
    with open(path, 'rb') as src:
        datas = []
        for ename, off, size, cc in keep:
            src.seek(off); datas.append(src.read(size))
    idx = [i for i, e in enumerate(keep) if e[3] in ('UABP', 'UABR')]
    _budget(True)
    try:
        for i in idx:
            _check_prebuilt(datas[i], 'The content pack', budget)
    finally:
        _budget(False)
    for i, out in zip(idx, _transcode_in_child([datas[i] for i in idx], 'The content pack')):
        datas[i] = out
    if sum(len(d) for d in datas) > limit:
        raise ModError('pack_too_large')
    with open(dst + '.part', 'wb') as f:
        f.write(b'HDOG\0')
        done = []
        for (name, off, size, cc), data in zip(keep, datas):
            done.append((name, f.tell(), len(data), cc))
            f.write(data)
        moff = f.tell()
        for name, off, size, cc in done:
            nb = name.encode('utf-8')
            n, ln = bytearray(), len(nb)
            while True:
                x = ln & 0x7F; ln >>= 7
                n.append(x | (0x80 if ln else 0))
                if not ln:
                    break
            f.write(struct.pack('<II', off, size) + bytes(n) + nb + cc.encode('latin1'))
        f.write(struct.pack('<II', len(done), moff))
    os.replace(dst + '.part', dst)
    return os.path.basename(dst)


# ------------------------------------------------------------------------------------------------------------ compile
def _inputs(content, specs, infos):
    return {'tool': _tool_hash(), 'content': content.identity(),
            'mods': [{'file': os.path.basename(p), 'sha256': infos[i].get('sha256'), 'options': o}
                     for i, (p, o) in enumerate(specs)]}


def _record(out_dir):
    try:
        with open(os.path.join(out_dir, RECORD), encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def up_to_date(content_dir, mods, out_dir):
    """True when out_dir holds the modules compile() would make now (same mods, options, base content, compiler)"""
    try:
        rec = _record(out_dir)
        if not rec or rec.get('format') != RECORD_FORMAT:
            return False
        content = Content(content_dir)
        specs = [_mod_spec(m) for m in mods]
        infos = [inspect(p) for p, _ in specs]
        if rec.get('inputs') != _inputs(content, specs, infos):
            return False
        for name, meta in (rec.get('files') or {}).items():
            p = os.path.join(out_dir, name)
            if not os.path.isfile(p) or os.path.getsize(p) != meta['size']:
                return False
        return True
    except Exception:
        return False


def compile(content_dir, mods, out_dir, progress=None, force=False, cache_dir=None):
    """compile the enabled mods, in order, into PC content modules in out_dir (never into content_dir):
    {"modules": [file names], "per_mod": {path: {"ok", "problems", "id", "name", "version", "options", "warnings"}},
    "ok": bool,
    "seconds", "game_build", "skipped" (True: out_dir was already up to date, nothing done), "error" (only when
    nothing could be done)}. mods: paths ("path::opt,opt", (path, [option ids]) or {"path", "options"} choose options;
    options are off unless named). An empty list (or no mod that fits) removes the modules: "modules" is then [].
    progress(message, fraction) is called along the way. Re-encoded textures are kept in cache_dir (default
    <out_dir>/cache, at most 1 GB) so that turning a mod on or off again does not encode them again."""
    _CACHE['dir'] = os.path.abspath(cache_dir or os.path.join(out_dir, 'cache'))
    _CACHE['used'] = set()
    try:
        return _compile(content_dir, mods, out_dir, progress, force)
    finally:
        try:
            _prune_cache()
        except OSError:
            pass
        _CACHE['dir'] = None


def _compile(content_dir, mods, out_dir, progress, force):
    t0 = time.time()

    def say(msg, frac=None):
        if progress:
            try:
                progress(msg, frac)
            except TypeError:
                progress(msg)
    out_dir = os.path.abspath(out_dir)
    res = {'modules': [], 'per_mod': {}, 'ok': True, 'seconds': 0.0, 'game_build': None, 'skipped': False}
    try:
        content = Content(content_dir)
    except (BadFile, OSError) as e:
        res['ok'] = False
        res['error'] = _t('content_missing' if str(e) == 'content_missing' else 'content_unreadable')
        return res
    if os.path.normcase(content.dir) == os.path.normcase(out_dir):
        res['ok'] = False
        res['error'] = _t('out_is_content')
        return res
    os.makedirs(out_dir, exist_ok=True)
    res['game_build'] = content.game_build()
    specs = [_mod_spec(m) for m in mods]
    infos = [inspect(p) for p, _ in specs]
    inputs = _inputs(content, specs, infos)
    if not force and up_to_date(content_dir, mods, out_dir):
        rec = _record(out_dir)
        res.update(modules=rec.get('modules', []), per_mod=rec.get('per_mod', {}), ok=rec.get('ok', True), skipped=True,
                   conflicts=rec.get('conflicts', []), seconds=round(time.time() - t0, 2))
        return res
    say('Reading the game content ...', 0.0)
    base = None
    st = None
    expect = []
    hdogs = []
    touches = {}
    for i, ((path, opts), info) in enumerate(zip(specs, infos)):
        pm = res['per_mod'][path] = {'ok': False, 'problems': [], 'id': info.get('id'), 'name': info.get('name'),
                                     'version': info.get('version'), 'options': opts}
        if not info['ok']:
            pm['problems'] = list(info['problems'])
            continue
        if info['kind'] == 'hdog':
            pr = _hdog_problems(path, content)
            ns = info.get('module')
            out_name = (_hdog_out_name(ns) or f'{ns}.hdog').casefold() if isinstance(ns, str) else ''
            if not pr and any((_hdog_out_name(h[1]) or f'{h[1]}.hdog').casefold() == out_name or h[1].casefold() == ns.casefold()
                              for h in hdogs):
                pr = [_t('pack_same_name')]
            if pr:
                pm['problems'] = pr
            else:
                hdogs.append((path, ns))
            continue
        if base is None:
            base = _core_base(content)
            st = State(content, base)
        say(f'Adding {info.get("name") or os.path.basename(path)} ...', (i + 0.5) / max(1, len(specs)))
        snap = st.snapshot()
        mod = None
        try:
            mod = Mod(path, opts)
            if any(x.get('id') == _clean(mod.id, MAX_NAME) and x['ok'] for x in res['per_mod'].values() if x is not pm):
                raise ModError('same_id')
            notes = {}
            _budget(True)
            try:
                track = _apply_mod(st, mod, notes, dry=False)
                e = _expectations(st, mod, track)
            finally:
                _budget(False)
            e.update(id=mod.id, name=mod.name, file=os.path.basename(path), notes=notes, _path=path)
            expect.append(e)
            pm['ok'] = True
            pm['notes'] = notes
            pm['warnings'] = list(track['warnings']) + list(e['warnings'])
            pm['options_applied'] = list(track['options'])
            touches[path] = track['touch']
        except (ModError, BadFile) as e:
            st.restore(snap)
            pm['problems'].append(_fits_message(e, res['game_build']))
        except Exception as e:
            st.restore(snap)
            pm['problems'].append(_fits_message(VersionError('v_no_fit', f'{e.__class__.__name__}: {e}'), res['game_build']))
        finally:
            if mod is not None:
                mod.close()
    for pm in res['per_mod'].values():
        pm['problems'] = [_clean(x, 600) for x in pm['problems']]
        if 'warnings' in pm:
            pm['warnings'] = [_clean(x, 600) for x in pm['warnings']]
    res['conflicts'] = _conflicts(st, touches, res['per_mod'], [p for p, _ in specs]) if st is not None else []
    for c in res['conflicts']:
        c['text'] = _clean(c['text'], 600)
    if st is not None:
        _final_values(st, expect, res['conflicts'], res['per_mod'])
    try:
        return _write_out(res, st, base, content, out_dir, hdogs, expect, inputs, say, t0)
    except OSError as e:
        res['ok'] = False
        res['modules'] = []
        res['error'] = _t('write_failed')
        return res


def _write_out(res, st, base, content, out_dir, hdogs, expect, inputs, say, t0):
    extra_modules = []
    old = _record(out_dir) or {}
    rp = os.path.join(out_dir, RECORD)
    if os.path.exists(rp):
        os.remove(rp)          # no record while the modules change: place() then takes nothing over
    for name in MODULES:
        p = os.path.join(out_dir, name)
        if os.path.exists(p):
            os.remove(p)
    for name in old.get('modules', []):
        if name not in MODULES and name.endswith('.hdog') and os.path.isfile(os.path.join(out_dir, name)):
            os.remove(os.path.join(out_dir, name))
    files = {}
    if st is not None and any(pm['ok'] for p, pm in res['per_mod'].items() if p not in [h[0] for h in hdogs]):
        say('Writing the mod modules ...', 0.9)
        c = st.core
        container = sorted(c.container, key=lambda ce: ce['first'].encode('utf-8'))
        ab = dict(base.ab)
        ab['m_PreloadTable'] = c.preload
        ab['m_Container'] = container
        c.sf.write_tree(c.sf.objects[base.ab_pid], ab)
        bundle = Bundle(base.bundle.fmt, base.bundle.ver, base.bundle.rev,
                        [Node(n.path, n.flags, n.data) for n in base.bundle.nodes])
        bundle.main().data = c.sf.write()
        core_bytes = write_bundle(bundle)
        cat = dict(content.catalog)
        cat['AssetToBundleMap'] = st.a2b
        cat['BundleDependencyMap'] = st.deps
        text = json.dumps(cat, ensure_ascii=False, separators=(',', ':'))
        man = gzip.compress(('\ufeff' + text).encode('utf-8'), mtime=0)
        _write_hdog(os.path.join(out_dir, FIRST), [('manifest', 'INFO', man), (CORE, 'UABP', core_bytes)] +
                    [(n, 'UABR', st.bundles[n]) for n in st.bundle_order])
        _write_hdog(os.path.join(out_dir, LAST), [('manifest', 'INFO', man)])
        res['modules'] += [FIRST, LAST]
    for path, ns in hdogs:
        pm = res['per_mod'][path]
        say(f'Converting {ns} ...', 0.95)
        try:
            extra_modules.append(_convert_hdog(path, out_dir, content))
            pm['ok'] = True
            expect.append({'id': ns, 'name': ns, 'file': os.path.basename(path), 'items': [], 'checks': [], 'textures': [],
                           'bundles': [], 'module': ns})
        except (ModError, BadFile) as e:
            pm['problems'].append(_clean(_fits_message(e, res['game_build']), 600))
        except Exception as e:
            pm['problems'].append(_t('pack_not_converted'))
    res['modules'] += extra_modules
    for name in res['modules']:
        p = os.path.join(out_dir, name)
        files[name] = {'size': os.path.getsize(p), 'sha256': _sha256_file(p)}
    res['ok'] = all(pm['ok'] for pm in res['per_mod'].values())
    res['seconds'] = round(time.time() - t0, 2)
    rec = {'format': RECORD_FORMAT, 'about': 'RETUBED Quest mods: what recomp/h3mod.py compiled (not a game file)',
           'game_build': res['game_build'], 'inputs': inputs, 'modules': res['modules'], 'files': files,
           'per_mod': res['per_mod'], 'ok': res['ok'], 'conflicts': res.get('conflicts', []),
           'expect': {'mods': expect}}
    with open(os.path.join(out_dir, RECORD + '.part'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(rec, f, indent=1, ensure_ascii=False, sort_keys=False)
    os.replace(os.path.join(out_dir, RECORD + '.part'), os.path.join(out_dir, RECORD))
    say('Done.', 1.0)
    return res


def _write_hdog(path, entries):
    with open(path + '.part', 'wb') as f:
        f.write(b'HDOG\0')
        done = []
        for name, cc, data in entries:
            done.append((name, f.tell(), len(data), cc))
            f.write(data)
        if f.tell() >= 1 << 32:
            raise ModError('mods_too_large')
        moff = f.tell()
        for name, off, size, cc in done:
            nb = name.encode('utf-8')
            n, ln = bytearray(), len(nb)
            while True:
                x = ln & 0x7F; ln >>= 7
                n.append(x | (0x80 if ln else 0))
                if not ln:
                    break
            f.write(struct.pack('<II', off, size) + bytes(n) + nb + cc.encode('latin1'))
        f.write(struct.pack('<II', len(done), moff))
    os.replace(path + '.part', path)


# ---------------------------------------------------------------------------------------------- placing in the game
PLACED = 'h3mods_placed.json'      # in the game's content folder: the module files place() put there, with their hashes
MODULE_FILE_RE = re.compile(r'^[a-z0-9_][a-z0-9_.]*\.hdog$')


def _protected(name):
    """a name place() and unplace() never write or delete, in any letter case: the game's own content parts and
    modules, anything that is not a lower-case module file name, Windows device names"""
    low = name.casefold()
    return (low.startswith('footlong.base') or low in {m + '.hdog' for m in OFFICIAL_MODULES}
            or not MODULE_FILE_RE.match(name) or low.split('.')[0] in WIN_DEVICES or name != os.path.basename(name))


def _placed(game_content_dir):
    """{case-folded name: {"name", "size", "sha256"}} of the modules place() put into this folder"""
    try:
        with open(os.path.join(game_content_dir, PLACED), encoding='utf-8') as f:
            v = json.load(f).get('modules', {})
    except (OSError, ValueError, AttributeError):
        return {}
    out = {}
    if isinstance(v, dict):
        for name, meta in v.items():
            if isinstance(name, str) and not _protected(name) and isinstance(meta, dict) \
                    and isinstance(meta.get('size'), int) and isinstance(meta.get('sha256'), str):
                out[name.casefold()] = {'name': name, 'size': meta['size'], 'sha256': meta['sha256']}
    return out


def _write_placed(game_content_dir, placed):
    p = os.path.join(game_content_dir, PLACED)
    mods = {m['name']: {'size': m['size'], 'sha256': m['sha256']} for m in sorted(placed.values(), key=lambda x: x['name'])}
    with open(p + '.part', 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'about': 'RETUBED Quest mods placed here (recomp/h3mod.py); not a game file', 'modules': mods}, f)
    os.replace(p + '.part', p)


def _same_file(path, meta):
    try:
        return os.path.getsize(path) == meta.get('size') and _sha256_file(path) == meta.get('sha256')
    except OSError:
        return False


def _listing(game_content_dir):
    return {f.casefold(): f for f in os.listdir(game_content_dir)}


def place(out_dir, game_content_dir):
    """put the compiled modules into the game's content folder before a start (copies; old mod modules removed).
    Writes only module names that are not the game's own (in any letter case), and over an existing file only when
    it is one place() put there (h3mods_placed.json: name, size, SHA-256) or already the same bytes. Refuses (and
    takes its own modules out of the game) when they were compiled from other base content than the game's, or when
    the folder does not list them in the order the game needs. {"ok", "placed", "removed", "problems"}"""
    r = {'ok': False, 'placed': [], 'removed': [], 'problems': []}
    rec = _record(out_dir)
    if not rec:
        r['removed'] = unplace(game_content_dir)
        r['ok'] = True
        return r
    try:
        content = Content(game_content_dir)
        same = content.identity() == rec['inputs']['content']
    except Exception as e:
        same = False
        r['problems'].append(_t('content_unreadable'))
    if not same:
        r['removed'] = unplace(game_content_dir)
        if not r['problems']:
            r['problems'].append(_t('place_other_content'))
        return r
    want = list(rec.get('modules') or [])
    files = rec.get('files') or {}
    for name in want:
        meta = files.get(name) if isinstance(name, str) else None
        if not isinstance(name, str) or name != name.lower() or _protected(name) or not isinstance(meta, dict) \
                or not os.path.isfile(os.path.join(out_dir, name)):
            r['problems'].append(_t('place_incomplete'))
            return r
    placed = _placed(game_content_dir)
    listing = _listing(game_content_dir)
    # every name checked before anything is written
    for name in want:
        ex = listing.get(name.casefold())
        if ex is None or _same_file(os.path.join(game_content_dir, ex), files[name]):
            continue
        mine = placed.get(name.casefold())
        if mine is None or not _same_file(os.path.join(game_content_dir, ex), mine):
            r['problems'].append(_t('place_foreign', name=ex))
            return r
    wanted = {n.casefold() for n in want}
    for low, meta in list(placed.items()):
        if low in wanted:
            continue
        ex = listing.get(low)
        if ex and _same_file(os.path.join(game_content_dir, ex), meta):
            os.remove(os.path.join(game_content_dir, ex)); r['removed'].append(ex)
        if ex is None or not os.path.exists(os.path.join(game_content_dir, ex)):
            placed.pop(low)
    for name in want:
        dst = os.path.join(game_content_dir, listing.get(name.casefold(), name))
        if os.path.isfile(dst) and _same_file(dst, files[name]):
            placed[name.casefold()] = {'name': name, 'size': files[name]['size'], 'sha256': files[name]['sha256']}
            continue
        placed[name.casefold()] = {'name': name, 'size': files[name]['size'], 'sha256': files[name]['sha256']}
        _write_placed(game_content_dir, placed)         # noted before the copy: a stopped copy is still ours
        shutil.copyfile(os.path.join(out_dir, name), dst + '.part')
        os.replace(dst + '.part', dst)
        r['placed'].append(name)
    _write_placed(game_content_dir, {k: v for k, v in placed.items() if k in wanted})
    listed = [f.casefold() for f in os.listdir(game_content_dir) if f.lower().endswith('.hdog')]
    if FIRST in wanted:
        base = [i for i, f in enumerate(listed) if BASE_PART_RE.match(f)]
        i1, i2 = listed.index(FIRST), listed.index(LAST)
        main = listed.index('footlong.base.hdog')
        if not (i1 < min(base) and i2 > main):
            r['removed'] += unplace(game_content_dir)
            r['placed'] = []
            r['problems'].append(_t('place_order'))
            return r
    r['ok'] = True
    return r


def unplace(game_content_dir, rec=None):
    """take the mod modules out of the game's content folder (mods off): only files place() put there (listed in
    h3mods_placed.json and still the same bytes), never a name of the game's own; returns the names removed. (rec:
    no longer used, kept for callers)"""
    out = []
    if not os.path.isdir(game_content_dir):
        return out
    placed = _placed(game_content_dir)
    listing = _listing(game_content_dir)
    for low, meta in placed.items():
        ex = listing.get(low)
        if ex and not _protected(ex) and _same_file(os.path.join(game_content_dir, ex), meta):
            os.remove(os.path.join(game_content_dir, ex)); out.append(ex)
        part = listing.get(low + '.part')
        if part:
            os.remove(os.path.join(game_content_dir, part)); out.append(part)
    if os.path.exists(os.path.join(game_content_dir, PLACED)):
        os.remove(os.path.join(game_content_dir, PLACED))
    return out


def stage(game_dir, out_dir, to_dir):
    """a test copy of a game folder (hard links; nothing written into game_dir) with the compiled modules and
    h3mods.json in its Content, for: python recomp/player/selftest.py <to_dir> --only h3mods"""
    game_dir, to_dir = os.path.abspath(game_dir), os.path.abspath(to_dir)
    if os.path.normcase(to_dir).startswith(os.path.normcase(game_dir + os.sep)) or os.path.normcase(to_dir) == os.path.normcase(game_dir):
        raise BadFile('the test copy must be outside the game folder')
    placed_src = _placed(os.path.join(game_dir, 'Content'))
    for dp, _dns, fns in os.walk(game_dir):
        rel = os.path.relpath(dp, game_dir)
        if rel.split(os.sep)[0] == 'logs':
            continue
        os.makedirs(os.path.join(to_dir, rel), exist_ok=True)
        for f in fns:
            s, d = os.path.join(dp, f), os.path.join(to_dir, rel, f)
            if rel.split(os.sep)[0] == 'Content' and (f == PLACED or f.casefold() in placed_src):
                continue
            if os.path.exists(d):
                os.remove(d)
            try:
                os.link(s, d)
            except OSError:
                shutil.copy2(s, d)
    content = os.path.join(to_dir, 'Content')
    r = place(out_dir, content)
    shutil.copyfile(os.path.join(out_dir, RECORD), os.path.join(content, RECORD))
    r['copy'] = to_dir
    return r


# ================================================================================================================ CLI
def main(argv=None):
    import argparse
    argv = sys.argv[1:] if argv is None else argv
    if len(argv) == 2 and argv[0] == '_transcode':          # the child process of _transcode_in_child
        return _transcode_main(argv[1])
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    sub = ap.add_subparsers(dest='cmd', required=True)
    a1 = sub.add_parser('inspect'); a1.add_argument('files', nargs='+')
    a2 = sub.add_parser('check'); a2.add_argument('files', nargs='+'); a2.add_argument('--content', required=True)
    a3 = sub.add_parser('compile'); a3.add_argument('files', nargs='*'); a3.add_argument('--content', required=True)
    a3.add_argument('--out', required=True); a3.add_argument('--force', action='store_true')
    a4 = sub.add_parser('place'); a4.add_argument('--out', required=True); a4.add_argument('--game-content', required=True)
    a5 = sub.add_parser('unplace'); a5.add_argument('--game-content', required=True)
    a7 = sub.add_parser('text'); a7.add_argument('--out', required=True, help='write the list of player sentences here')
    a6 = sub.add_parser('stage'); a6.add_argument('--game', required=True); a6.add_argument('--out', required=True)
    a6.add_argument('--to', required=True)
    a = ap.parse_args(argv)
    if a.cmd == 'inspect':
        out = [inspect(f) for f in a.files]
    elif a.cmd == 'check':
        out = [check(f, a.content) for f in a.files]
    elif a.cmd == 'compile':
        out = compile(a.content, a.files, a.out, progress=lambda m, f=None: print(m, file=sys.stderr, flush=True),
                      force=a.force)
    elif a.cmd == 'place':
        out = place(a.out, a.game_content)
    elif a.cmd == 'text':
        with open(a.out, 'w', encoding='utf-8', newline='\n') as f:
            f.write('\n'.join(text_list()))
        out = {'ok': True, 'file': a.out, 'sentences': len(TEXT)}
    elif a.cmd == 'unplace':
        out = unplace(a.game_content)
    else:
        out = stage(a.game, a.out, a.to)
    sys.stdout.reconfigure(encoding='utf-8')
    print(json.dumps(out, indent=1, ensure_ascii=False))
    ok = out.get('ok', True) if isinstance(out, dict) else all(x.get('ok') for x in out) if isinstance(out, list) and out and isinstance(out[0], dict) else True
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
