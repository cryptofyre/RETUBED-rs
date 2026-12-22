"""RETUBED mod manager: BepInEx plugins and Quest mods in one list (the window's Mods page; gui.py `mods ...`).

mods.py stays the BepInEx runtime (the master switch, the download, winhttp.dll beside the game program); this module
installs, lists, turns on and off, and uninstalls the mods themselves, and prepares the Quest mods before a start.

Where things are (all under <data>\\mods, outside the game folder: a rebuild deletes <data>\\game, never this):
  mods.json                          the one state file (mods.py's keys "on", "bepinex", "changed", and this module's
                                     "bepinex_mods" and "quest", below)
  BepInEx\\plugins\\<entry>            BepInEx plugins as BepInEx loads them (every *.dll below plugins, recursively).
                                     A package installed here goes into a folder of its own, plugins\\<key>; a file or
                                     folder put into plugins by hand is listed and managed as it is
  BepInEx\\patchers\\<entry>           preloader patchers, the same way
  BepInEx\\config\\                    settings; a package's config files are added when they are not there yet, and never
                                     removed (turning a mod off or uninstalling it keeps its settings), but for a
                                     plugin's own <GUID>.cfg when Uninstall's "Keep settings" is unticked
                                     (own_settings_file). A plugin's <GUID>.cfg is what the Settings view shows and
                                     changes in place (settings, save_settings; bepcfg.py)
  BepInEx\\disabled\\<key>\\plugins\\<entry>, ...\\patchers\\<entry>
                                     a mod that is off: its files are moved here, where BepInEx does not look, and back
                                     when it is turned on (BepInEx itself is not changed)
  quest\\<id>.h3mod | <id>.hdog       Quest mods as installed
  quest\\compiled\\                    what the importer (recomp/h3mod.py) made of the enabled Quest mods: module files,
                                     put into the game's Content folder before a start (prepare(): the importer's own
                                     place() when it has one, which checks they fit the game's content; else copied
                                     or hard-linked here)
  quest\\cache\\                       the importer's cache (re-encoded textures), when its compile() takes cache_dir

mods.json, this module's part:
  "bepinex_mods": {<key>: {"entries": [["plugins", <entry>], ["patchers", <entry>]], "name", "version",
                   "description", "author", "source", "installed", "origin": "install" | "hand", "deps": [...]}}
      the BepInEx packages it installed, and those put in by hand once they were turned off (so they are found in
      disabled\\). Whether a mod is on is where its files are (plugins or disabled), not a flag.
  "quest": {"mods": {<id>: {"file", "kind", "name", "version", "author", "description", "sha256", "size", "mtime",
                            "installed", "enabled"}},
            "order": [<id>, ...],                       the order they are compiled in (install order)
            "checks": {<id>: {"key", "ok", "problems"}},  h3mod.check() against the game's content, by content key
            "compiled": {"key", "modules", "per_mod", "ok", "when"},   what quest\\compiled holds and from what: the key
                        is the game build's stamp, the importer's version, and the enabled mods (ids and SHA-256) in
                        order, so an unchanged set is never compiled again
            "placed": {"game", "modules"}}              module files this module put into <game>\\Content

Versions of BepInEx plugins are read from the plugin itself: the [BepInPlugin(GUID, Name, Version)] attribute (and
[BepInDependency], [BepInProcess], [BepInIncompatibility]) out of the DLL's .NET metadata tables and the attribute's
value blob, with recomp/player/pe_meta.py (the release's own pure-Python ECMA-335 reader, already used to read the
game's assemblies). Nothing is loaded or run: the file is only read as bytes, and a damaged or hostile file only
gives "could not be read". A Thunderstore manifest.json beside the DLL gives the display name, description, and the
package version; the plugin's own version wins when the two differ.

Quest mods go through the importer (recomp/h3mod.py: inspect, check, compile). Without it (an import that fails),
Quest mods are listed as not available in this version, and everything else works.

Archives are untrusted: no path leaves its folder (no absolute names, drive letters, "..", alternate data streams,
or device names), no links, at most MAX_FILES files and MAX_TOTAL bytes (MAX_ONE per file), and nothing is ever run.
A zip may not replace BepInEx itself (its core folder, winhttp.dll, or doorstop files) or files of the game.
"""
import datetime
import hashlib
import importlib.util
import inspect as pyinspect
import json
import os
import re
import shutil
import stat
import struct
import sys
import time
import unicodedata
import uuid
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
RECOMP = os.path.normpath(os.path.join(HERE, '..'))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import mods as M  # noqa: E402
import bepcfg  # noqa: E402

SUBS = ('plugins', 'patchers')
QUEST_EXT = ('.h3mod', '.hdog')
MOD_EXT = ('.dll', '.zip') + QUEST_EXT
MAX_FILES = 5000                     # files in one zip
MAX_TOTAL = 1 << 30                  # bytes unpacked from one zip
MAX_ONE = 512 << 20                  # bytes of one file in a zip
MAX_QUEST = 1 << 30                  # one Quest mod file
MAX_READ = 64 << 20                  # a DLL larger than this is not read for its plugin attributes
MAX_PATH_IN_MOD = 180                # characters of one path inside a mod
MAX_LISTED = 2000                    # files of one mod looked at
MAX_ZIP = 2 << 30                    # a zip to install (bytes on disk)
MAX_CD = MAX_FILES * 512             # its central directory (bytes): read before Python's zipfile builds every entry
MAX_FILES_LOOK = 200000              # what(): a RETUBED release zip has many files; looking only reads names
MAX_CD_LOOK = 64 << 20
MAX_PLUGINS = 64                     # [BepInPlugin] classes read from one DLL (and listed from one mod)
MAX_SHOWN_FILES = 20                 # a row's files: a sample (file_count says how many)
MAX_SHOWN_SHARES = 10                # a row's shares: a sample (share_count says how many)
MAX_STRING = 1024                    # one name read from a DLL's #Strings heap (bytes)
DLL_CACHE = 'dll_cache.json'         # <data>\mods: what read_dll found, by path, size, and time (CACHE_FORMAT)
CACHE_FORMAT = 2                     # 2: empty minimum versions read as none, dependency flags as BepInEx reads them
# the game's own content modules and their parts: never overwritten or removed by the mod manager, in any letter case
GAME_PARTS = re.compile(r'^footlong\.(base|preorder_meta)(\.\d+)?\.hdog(\.part)?$', re.I)
MODULE_NAME = re.compile(r'^[A-Za-z0-9_.\-]{1,120}\.hdog$')
GAME_HDOG = re.compile(r'^footlong\.[a-z0-9_]+(\.\d+)?\.hdog$', re.I)
PACK_FILE = 'footlong.preorder_meta.hdog'
# BepInEx itself, as its release zip lays it out at the top (UnityDoorstop and its proxy names)
BEPINEX_OWN = {'winhttp.dll', 'version.dll', 'winmm.dll', 'doorstop_config.ini', '.doorstop_version'}
CORE_DLLS = {'bepinex.dll', 'bepinex.preloader.dll', 'bepinex.harmony.dll', '0harmony.dll', '0harmony20.dll',
             'harmonyxinterop.dll', 'mono.cecil.dll', 'mono.cecil.mdb.dll', 'mono.cecil.pdb.dll', 'mono.cecil.rocks.dll',
             'monomod.runtimedetour.dll', 'monomod.utils.dll'}
GAME_FILES = {'retubed.exe', 'unityplayer.dll', 'unitycrashhandler64.exe', 'baselib.dll', 'gameassembly.dll'}
META_FILES = {'manifest.json', 'icon.png', 'readme.md', 'changelog.md', 'license', 'license.md', 'license.txt'}
RESERVED = re.compile(r'^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\..*)?$', re.I)
THUNDERSTORE_NAME = re.compile(r'^(?P<author>[A-Za-z0-9_]+)-(?P<name>[A-Za-z0-9_]+)-(?P<version>\d+\.\d+\.\d+)$')

# what a row says when something stands in the way (short, for the list)
NEED_OFF = 'mods are off'
NEED_BEPINEX = 'needs BepInEx: turn mods off and on again'
NEED_PREPARE = 'will be prepared at the next start'
NEED_BUILD = 'will be prepared once the game is set up'
# (these four name a row's needs in gui.py's JSON; the window shows NEED_SHORT and NEED_NOTE, below, instead)
# ------------------------------------------------------------------------------------------------- what the player reads
# Every sentence of the mod manager that reaches the RETUBED window (the Mods page's list and status line, its
# messages, its progress pages) or the game's start message, in one table so it can be reworded without touching the
# code: TEXT[key] = (where it appears, and what its {placeholders} are; the text). T(key, **values) fills it in. The
# window's own labels and buttons are in recomp/release/launcher/ModsView.cs (class ModsText).
TEXT = {
    # ---- the list: the short state on a mod's row, and the sentence below the list for the selected mod
    'state_needs_bepinex': ('Mods page, a BepInEx row: mods are on but BepInEx is not complete', 'needs BepInEx'),
    'note_needs_bepinex': ('Mods page, below the list for that row', 'BepInEx is incomplete. Turn mods off and on again.'),
    'state_prepare': ('Mods page, a Quest row that is on: it is compiled the next time Play is pressed', 'applies at next Play'),
    'note_prepare': ('Mods page, below the list for that row', 'It applies the next time you press Play. That takes a few seconds.'),
    'state_after_setup': ('Mods page, a Quest row that is on while the game is not set up yet', 'applies after setup'),
    'note_after_setup': ('Mods page, below the list for that row', 'It applies once the game is set up.'),
    'state_not_plugin': ('Mods page, a BepInEx row whose DLL is not a .NET assembly', 'not a BepInEx plugin'),
    'problem_not_plugin': ('Mods page, below the list (amber)', 'It is not a BepInEx plugin.'),
    'state_first_game': ('Mods page, a BepInEx row of a plugin made for H3VR (the first game)', 'made for H3VR'),
    'problem_first_game': ('Mods page, below the list (amber)', 'It was made for the first game, H3VR. It does not work in H3VR2.'),
    'state_other_game': ('Mods page, a BepInEx row of a plugin that names another game program ([BepInProcess])', 'made for another game'),
    'problem_other_game': ('Mods page, below the list (amber); {programs}: the program names it is made for', 'It was made for another game, {programs}. BepInEx does not load it here.'),
    'state_needs_version': ('Mods page, a BepInEx row: it needs a newer version of another plugin; {name}: that plugin, {version}: the version it needs', 'needs {name} {version}'),
    'problem_needs_version': ('Mods page, below the list (amber); {name}, {version} as above, {have}: the version installed', 'Needs {name} {version} or newer. Version {have} is installed.'),
    'problem_needs_version_none': ('the same, when the installed plugin has no version; {name}, {version} as above', 'Needs {name} {version} or newer. The installed copy has no version.'),
    'state_needs_off': ('Mods page, a BepInEx row: a plugin it needs is installed but off; {name}: that plugin', 'needs {name} turned on'),
    'problem_needs_off': ('Mods page, below the list (amber); {name} as above', 'Needs {name}. It is turned off.'),
    'state_missing_dep': ("Mods page, a BepInEx row: a plugin it needs is not installed; {dep}: that plugin's id (GUID)", 'needs {dep}'),
    'problem_missing_dep': ('Mods page, below the list (amber); {dep} as above', 'Needs {dep}. It is not installed.'),
    'state_dep_fails': ('Mods page, a BepInEx row: a plugin it needs is on but will not load itself (its own row says why); {name}: that plugin', 'needs {name}'),
    'problem_dep_fails': ('Mods page, below the list (amber); {name} as above', 'Needs {name}, which will not load.'),
    'state_dep_loop': ('Mods page, a BepInEx row: it and another plugin that is on need each other (BepInEx then starts no plugin at all); {name}: that plugin', 'loops with {name}'),
    'problem_dep_loop': ('Mods page, below the list (amber); {name} as above', 'It and {name} need each other. BepInEx then loads no plugins.'),
    'problem_dep_self': ('Mods page, below the list (amber): a plugin that names itself as a dependency (the short state: state_dep_loop with its own name)', 'It needs itself. BepInEx then loads no plugins.'),
    'state_used_by_one': ('Mods page, a BepInEx row without a problem: one other installed mod needs it', 'used by 1 mod'),
    'state_used_by': ('the same, several; {count}: how many', 'used by {count} mods'),
    'used_by': ('Mods page, below the list for that row; {names}: up to three mods that need it ("Alpha, Beta, and Gamma")', 'Used by {names}.'),
    'used_by_many': ('the same, more than three; {count}: how many', 'Used by {count} mods.'),
    'list_two': ('between two names in a list (used_by)', ' and '),
    'list_comma': ('between names in a list of three (used_by)', ', '),
    'list_last': ('before the last name in a list of three (used_by)', ', and '),
    'state_conflict': ('Mods page, a BepInEx row: it does not work together with another plugin that is on; {name}: that plugin', 'conflicts with {name}'),
    'problem_conflict': ('Mods page, below the list (amber); {name} as above', 'It conflicts with {name}. BepInEx loads only one of them.'),
    'state_twice': ('Mods page, a BepInEx row: the same plugin is installed twice', 'installed twice'),
    'problem_twice': ('Mods page, below the list (amber)', 'It is installed twice. BepInEx loads only one copy. Uninstall the other.'),
    'state_missing_package': ('Mods page, a BepInEx row: its Thunderstore package needs a package that is not installed; {name}: that package', 'needs {name}'),
    'problem_missing_package': ('Mods page, below the list (amber); {name}: the package it needs', 'It needs {name}, which is not installed.'),
    'desc_patcher': ('Mods page, below the list: a BepInEx patcher that has no description of its own', 'A BepInEx preloader patcher.'),
    'desc_library': ('Mods page, below the list: a DLL without a plugin and without a description of its own', 'A library used by other plugins.'),
    'state_other_build': ('Mods page, a Quest row of a mod made for another build of the game (short: the row is narrow)', 'wrong game version'),
    'state_quest_unavailable': ('Mods page, a Quest row when this RETUBED has no Quest mod importer', 'not available in this version'),
    'problem_quest_unavailable': ('Mods page, below the list (amber)', 'Quest mods are not available in this version of RETUBED.'),
    'problem_does_not_fit': ('Mods page, below the list (amber): a Quest mod that does not fit this game build, when the importer gives no reason', 'It does not fit this game version.'),
    'problem_not_checked': ('Mods page, below the list (amber): the importer failed while checking a Quest mod', 'It could not be checked against the game.'),
    'problem_not_prepared': ('Mods page, below the list (amber): a Quest mod that failed to compile, when the importer gives no reason', 'It could not be set up.'),
    'problem_not_read': ('install refusal or row problem: the importer failed while reading a Quest mod', 'It could not be read.'),

    # ---- installing (the result lines: the status line under the buttons, and the "Not everything was installed" message)
    'installed': ('install result; {name}: the mod, with its version ("Alpha v1.2.3")', 'Installed {name}.'),
    'reinstalled': ('install result: the same version again; {name} as above', 'Reinstalled {name}.'),
    'updated_from_to': ('install result: a new version replaced an older one; {name}: the mod, {old} and {new}: "v1.0" and "v1.1"', 'Updated {name} from {old} to {new}.'),
    'updated': ('install result: a version replaced another, one of them without a version; {name}: the mod (with the new version)', 'Updated {name}.'),
    'stays_off': ('added after an update result when the replaced mod was off', ' It stays off like before.'),
    'in_zip': ('{name} in install results of a Quest mod that came in a zip; {name}: its file, {file}: the zip', '{name} in {file}'),
    'refuse_folder': ('install refusal: a folder was chosen or dropped; {file}: its name', "{file} is a folder. Choose the mod's .zip, .dll, .h3mod, or .hdog file."),
    'refuse_missing': ('install refusal; {path}: the file that is not there', 'There is no file at {path}.'),
    'refuse_not_a_mod': ('install refusal: a file of another kind; {file}: its name', '{file} is not a mod. RETUBED installs .dll, .zip, .h3mod, and .hdog files.'),
    'refuse_in_use': ("install refusal: a file could not be written; {file}: the mod, {why}: Windows' reason", 'Could not install {file}. {why}. Close the game and try again.'),
    'refuse_pack': ('install refusal: the pre-order pack file was given as a mod; {file}: its name', '{file} is the pre-order DLC, not a mod. Drop it on the main page instead.'),
    'refuse_game_part': ('install refusal: a content file of the game itself; {file}: its name', '{file} is part of the game, not a mod.'),
    'refuse_quest_unavailable': ('install refusal: a Quest mod when this RETUBED has no importer; {file}: its name', '{file} is a Quest mod. This version of RETUBED cannot install Quest mods.'),
    'refuse_quest_too_large': ('install refusal; {file}: the Quest mod, {gb}: the limit in GB', '{file} is too large. Quest mods can be up to {gb} GB.'),
    'refuse_sideloader': ('install refusal: a Sideloader mod of the first game; {file}: its name', '{file} is a Sideloader mod for the first game. It does not work in H3VR2.'),
    'refuse_not_quest': ('install refusal: an .h3mod or .hdog the importer cannot use; {file}: its name, {why}: the importer\'s reason (may be empty)', '{file} is not a Quest mod RETUBED can install. {why}'),
    'refuse_bepinex_dll': ('install refusal: a DLL of BepInEx itself; {file}: its name', '{file} is part of BepInEx. RETUBED already has BepInEx.'),
    'refuse_game_dll': ('install refusal: a program file of the game; {file}: its name', '{file} is a game file, not a mod.'),
    'refuse_dll_too_large': ('install refusal; {file}: the DLL', '{file} is too large to be a BepInEx plugin.'),
    'refuse_not_dotnet': ('install refusal: a DLL that is not a .NET assembly; {file}: its name', '{file} is not a BepInEx plugin.'),
    'refuse_zip_unreadable': ('install refusal; {file}: the zip', '{file} could not be opened as a zip.'),
    'refuse_zip_release': ('install refusal: a RETUBED release zip given as a mod; {file}: its name', '{file} is a RETUBED release, not a mod. Drop it on the main page to update.'),
    'refuse_zip_too_many': ('install refusal; {file}: the zip, {count}: the limit', '{file} has more than {count} files. That is too many for a mod.'),
    'refuse_zip_link': ('install refusal; {file}: the zip, {name}: the link inside it', '{file} contains a link, {name}. Links are not installed.'),
    'refuse_zip_password': ('install refusal; {file}: the zip', '{file} is password-protected. RETUBED cannot install it.'),
    'refuse_zip_bad_name': ('install refusal; {file}: the zip, {name}: the name inside it', '{file} contains a file name that is not allowed, {name}. Nothing was installed.'),
    'refuse_zip_twice': ('install refusal; {file}: the zip, {name}: the name it holds twice', '{file} contains {name} twice. Nothing was installed.'),
    'refuse_zip_file_too_large': ('install refusal; {file}: the zip, {mb}: the limit in MB, {name}: the file inside it', '{file} contains a file larger than {mb} MB, {name}. Nothing was installed.'),
    'refuse_zip_too_large': ('install refusal; {file}: the zip, {gb}: the limit in GB', '{file} unpacks to more than {gb} GB. Nothing was installed.'),
    'refuse_zip_game_files': ('install refusal; {file}: the zip, {name}: the game folder or file it would change', "{file} would change the game's own files, starting with {name}. Nothing was installed."),
    'refuse_zip_bepinex': ('install refusal: a zip with BepInEx itself in it; {file}: its name', '{file} contains BepInEx itself. RETUBED already has BepInEx. Use a zip of just the mod.'),
    'refuse_zip_bepinex_folder': ('install refusal; {file}: the zip, {folder}: the BepInEx folder it would add', '{file} would add BepInEx\\{folder}. RETUBED only installs plugins, patchers, and config files.'),
    'refuse_zip_no_mod': ('install refusal; {file}: the zip', '{file} has no BepInEx plugin and no Quest mod.'),
    'refuse_zip_grows': ('install refusal: a file in the zip is larger than the zip says', 'A file in the zip is larger than the zip says. Nothing was installed.'),
    'uninstall_in_use_file': ("status line: a Quest mod's file is locked; {name}: the mod", 'Could not uninstall {name}. Close the game and try again.'),
    'refuse_zip_size': ('install refusal: a zip file larger than the limit; {file}: its name, {gb}: the limit in GB', '{file} is larger than {gb} GB. That is too large for a mod.'),
    'refuse_damaged': ("install refusal: a file that could not be unpacked (a damaged zip, an unsupported compression, a bad checksum); {file}: its name, {error}: the error's name (shown in Details only)", '{file} could not be unpacked. It is damaged or uses an unsupported format.'),
    'refuse_same_id_kind': ('install refusal: a Quest mod with the ID of an installed one of the other kind (.h3mod and .hdog); {file}: the new file, {name}: the installed mod, {id}: the ID', '{file} has the same mod ID as {name}. Uninstall {name} first to replace it.'),
    'replaced_other': ('install result: a mod with the same ID as an installed one, under another name; {old} and {new}: the names with versions, {id}: the ID', 'Replaced {old} with {new}. They use the same mod ID, and only one can be installed.'),
    'refuse_zip_two_quest': ('install refusal; {file}: the zip, {name}: the Quest mod file name it holds twice', '{file} contains two Quest mods named {name}. Nothing was installed.'),

    # ---- Quest mods: order, options, and what the compile says (rows, below the list, the line under the buttons)
    'state_overridden': ('Mods page, a Quest row: another mod changes the same thing and wins (the sentences of it are below the list); {name}: that mod', 'overridden by {name}'),
    'state_warning': ('Mods page, a Quest row: the compile said one thing to know (below the list); never stops the mod', '1 warning'),
    'state_warnings': ('the same, several; {count}: how many', '{count} warnings'),
    'warning': ("below the list, each of a mod's warnings; {text}: the importer's sentence", '{text}'),
    'option_not_available': ('below the list: an option the mod offers that cannot be used, when the importer gives no reason', 'This option cannot be used.'),
    'option_does_not_fit': ('the same: an option that does not fit this game build, when the importer gives no reason', 'This option does not fit this game version.'),
    'options_dropped': ("added to an update's install line when options of the earlier version are gone; {names}: the options", ' {names} no longer exist in this version.'),
    'moved_up': ('Details only (the page shows the change itself): the line under the buttons after Up; {name}: the mod', '{name} moved up.'),
    'moved_down': ('Details only (the page shows the change itself): the line under the buttons after Down; {name}: the mod', '{name} moved down.'),
    'at_top': ('Details only (the page shows the change itself): the same, when it is first already; {name}: the mod', '{name} is first already.'),
    'at_bottom': ('Details only (the page shows the change itself): the same, when it is last already; {name}: the mod', '{name} is last already.'),
    'no_order': ('the same, for a BepInEx plugin (scripted tests: the window shows no Up and Down for them)', 'Only Quest mods have an order.'),
    'option_on': ('Details only (the page shows the change itself): the line under the buttons after an option was ticked; {option}: the option, {name}: the mod', '{option} is on for {name}.'),
    'option_on_mod_on': ('Details only (the page shows the change itself): the same, when ticking it turned the mod on too (as on the Quest)', '{option} is on. {name} was turned on too.'),
    'option_off': ('Details only (the page shows the change itself): the line under the buttons after an option was unticked; {option}, {name} as above', '{option} is off for {name}.'),
    'option_unknown': ('the same, an option the mod does not have (scripted tests); {option}: the id given, {name}: the mod', '{name} has no option {option}.'),
    'option_unavailable': ('the same, an option that cannot be used; {option}, {name} as above, {why}: the reason', '{option} cannot be used. {why}'),
    'no_options': ('the same, for a BepInEx plugin (scripted tests)', 'Only Quest mods have options.'),

    # ---- turning a mod on or off, uninstalling (the status line under the buttons)
    'mod_on': ("Details only (the page shows the change itself): status line after a mod's box was checked; {name}: the mod", '{name} is on.'),
    'mod_off': ("Details only (the page shows the change itself): status line after a mod's box was unchecked; {name}: the mod", '{name} is off.'),
    'shared_file_on': ('Details only (the page shows the change itself): status line: plugins in one DLL were turned on together; {names}: "Alpha and Beta"', '{names} share one file. They are all on now.'),
    'shared_file_off': ('Details only (the page shows the change itself): status line: the same, turned off', '{names} share one file. They are all off now.'),
    'shared_package_on': ('Details only (the page shows the change itself): status line: plugins in one package were turned on together; {names} as above', '{names} share one package. They are all on now.'),
    'shared_package_off': ('Details only (the page shows the change itself): status line: the same, turned off', '{names} share one package. They are all off now.'),
    'and': ('the word between names in shared_* and uninstalled', ' and '),
    'in_the_way': ('status line: a mod cannot be turned on because a file of the same name is where it goes; {name}: that file, {folder}: its folder', 'A file named {name} is already in {folder}. Move it, then try again.'),
    'in_use_on': ("status line: a mod's files are locked; {name}: the mod", 'Could not turn on {name}. Close the game and try again.'),
    'in_use_off': ('status line: the same, turning it off', 'Could not turn off {name}. Close the game and try again.'),
    'uninstalled': ('Details only (the page shows the change itself): status line after Uninstall; {names}: the mod, or "Alpha and Beta"', 'Uninstalled {names}.'),
    'uninstalled_settings': ('Details only: the same, "Keep settings" unticked and the settings file removed; {names}: the mod', 'Uninstalled {names} and its settings.'),
    'uninstalled_settings_many': ('Details only: the same, plugins that shared a file; {names}: "Alpha and Beta"', 'Uninstalled {names} and their settings.'),
    'settings_not_removed': ('status line: uninstalled, but a settings file could not be deleted; {names}: as above', 'Uninstalled {names}. Could not remove the settings.'),
    'uninstall_in_use': ("status line: a mod's files are locked; {name}: the mod", 'Could not uninstall {name}. Close the game and try again.'),
    'id_ambiguous': ('status line (scripted tests, or a mod listed twice); {id}: the id given, {choices}: the full ids', 'More than one mod has the ID {id}. Use {choices}.'),
    'id_unknown': ('status line; {id}: the id given', 'No installed mod has the ID {id}.'),
    'or': ('the word between the choices of id_ambiguous', ' or '),
    'mod_gone': ('status line: a mod was removed by hand meanwhile; {name}: the mod', '{name} is no longer in the mods folder.'),

    # ---- files dropped on the main page ("This is a mod, not a RETUBED update" and the like)
    'what_not_file': ('drop message; {file}: the name', '{file} is not a file.'),
    'what_pack': ('drop message; {file}: the name', '{file} is the pre-order pack.'),
    'what_game': ('drop message; {file}: the name', '{file} is part of the game itself, not a mod.'),
    'what_quest': ('drop message: an .h3mod or .hdog; {file}: the name', '{file} is a Quest mod.'),
    'what_plugin': ('drop message: a .dll; {file}: the name', '{file} is a BepInEx plugin.'),
    'what_bad_zip': ('drop message; {file}: the name', '{file} is not a zip file that can be read.'),
    'what_release': ('drop message (not shown: a release zip starts the update); {file}: the name', '{file} is a RETUBED release.'),
    'what_bepinex_zip': ('drop message: a zip with DLLs; {file}: the name', '{file} is a BepInEx mod.'),
    'what_quest_zip': ('drop message: a zip of Quest mods; {file}: the name', '{file} holds Quest mods.'),
    'what_other_zip': ('drop message: any other zip; {file}: the name', '{file} is neither a RETUBED release nor a mod.'),
    'what_other': ('drop message: any other file; {file}: the name', '{file} is not a mod or a RETUBED release.'),

    # ---- before Play: preparing the Quest mods (progress page, and the "Some Quest mods were not prepared" message)
    'progress_preparing': ('progress page "Preparing your Quest mods": the line under the bar', 'Setting up Quest mods...'),
    'progress_compiling': ('the same line while the importer says nothing of its own', 'Setting up Quest mods'),
    'prepare_mod_failed': ('"Some Quest mods will not load" message, a line per mod; {name}: the mod, {why}: the reason', '{name} will not load. {why}'),
    'prepare_mod_failed_why': ('the {why} of prepare_mod_failed when the importer gives none', 'No reason was given.'),
    'prepare_failed': ('the same message: the importer failed; {error}: its error', 'Quest mods could not be set up ({error}).'),
    'prepare_module_clash': ('the same message; {module}: the file name', 'Quest mods were not added. A game file has the same name, {module}.'),
    'prepare_missing_modules': ('the same message; {names}: file names', 'Quest mods could not be set up. Missing files are {names}.'),
    'prepare_place_failed': ('the same message; {error}: the error', 'Quest mods could not be added to the game ({error}).'),
    'prepare_place_refused': ('the same message, when the importer refuses without a reason', 'Quest mods could not be added to the game.'),
    'prepare_in_use': ("the same message: a file could not be written; {why}: Windows' reason", 'Quest mods could not be added to the game. {why}. Close the game and try again.'),

    # ---- turning mods on (the progress page and its message; mods.py downloads BepInEx)
    'progress_getting_bepinex': ('progress page "Turning mods on": the line under the bar at first; {version}: BepInEx\'s', 'Getting BepInEx {version}...'),
    'progress_downloading_bepinex': ('the same line while it downloads; {version} as above', 'Downloading BepInEx {version}'),
    'bepinex_no_download': ('"Mods were not turned on" message', 'BepInEx could not be downloaded. Check your internet connection and try again. Mods stay off.'),
    'bepinex_incomplete': ('"Mods were not turned on" message', 'The BepInEx download is incomplete. Try again to continue it. Mods stay off.'),
    'bepinex_wrong_file': ('"Mods were not turned on" message; {version}: BepInEx\'s', 'The download is not the expected BepInEx {version} file. It was deleted. Mods stay off.'),
    'bepinex_zip_lacks': ('"Mods were not turned on" message', 'The BepInEx zip is missing files RETUBED needs. Mods stay off.'),
    'bepinex_unpack_failed': ('"Mods were not turned on" message; {folder}: the mods folder', 'BepInEx could not be unpacked into {folder}. Close the game and try again. Mods stay off.'),
    'bepinex_not_writable': ('"Mods were not turned on" message; {folder}: the mods folder', 'Could not write to {folder}. Mods stay off.'),

    # ---- installing: the progress page's line under the bar
    'progress_installing': ('progress page "Installing a mod"; {file}: the file', 'Installing {file}'),
    'progress_installing_n': ('progress page "Installing N mods"; {file}: the file, {n} and {total}: "2 of 5"', 'Installing {file}, {n} of {total}'),

    # ---- a BepInEx plugin's settings (its file in BepInEx\config; the Mods page's Settings view)
    'settings_none': ("Settings view, a plugin that has not run yet (BepInEx writes its settings file at the plugin's first start)", "Start the game once to see this mod's settings."),
    'settings_empty': ('Settings view, a settings file without settings in it', 'This mod has no settings.'),
    'settings_running': ('Settings view, under the settings while the game runs (Save is off then: the game writes the same file)', 'Close the game to change settings.'),
    'settings_too_large': ('Settings view, a settings file over the size limit', "This mod's settings file is too large to show."),
    'settings_unreadable': ('Settings view, a settings file that could not be read', "This mod's settings file could not be read."),
    'settings_more': ('Settings view, under the settings when the file has more than are shown; {count}: how many are shown', 'Only the first {count} settings are shown.'),
    'settings_not_plugin': ('status line (scripted tests): settings asked for a mod that is not a BepInEx plugin', 'Only BepInEx plugins have settings.'),
    'settings_saved': ('Mods page, the line under the buttons after Save; {name}: the mod', 'Saved the settings of {name}.'),
    'settings_unchanged': ('the same, when nothing was changed', 'Nothing was changed.'),
    'settings_not_saved': ("Settings view, under the settings: the file could not be written; {why}: Windows' reason", 'Could not save the settings. {why}.'),
    'settings_bad_request': ('Settings view (scripted tests): what the window sent could not be read', 'The changes could not be read.'),
    'settings_whole': ('Settings view, under the settings: a value that must be a whole number; {setting}: its name', '{setting} must be a whole number.'),
    'settings_number': ('the same, a value that must be a number', '{setting} must be a number.'),
    'settings_range': ('the same, a number out of its range; {setting} as above, {low} and {high}: the range', '{setting} must be from {low} to {high}.'),
    'settings_choice': ('the same, a value that is not in its list', '{setting} must be one of its listed values.'),
    'settings_one_line': ('the same, a value with a line break', '{setting} must be on one line.'),
    'console_on': ('Details only (the box shows it): after the Console window box was checked', 'The console window is on.'),
    'console_off': ('Details only (the box shows it): after it was unchecked', 'The console window is off.'),

    # ---- updates from a mod's GitHub repository (modupdate.py): the row's short state, the sentence below the list,
    # the line under the buttons, the progress page
    'state_update': ('Mods page, a BepInEx row whose GitHub repository has a newer release; {version}: it ("4.3.1")', '{version} available'),
    'note_update': ('Mods page, below the list for that row; {version} as above, {repo}: owner/repo', 'Version {version} is available on github.com/{repo}.'),
    'state_update_unusable': ('Mods page, a row: a newer release is there but has nothing RETUBED can install (the sentence says why)', 'update not usable'),
    'note_update_no_file': ('below the list; {version}: the release', 'Version {version} is on GitHub, but its release has no zip for this mod.'),
    'note_update_two_files': ('below the list; {version}: the release', 'Version {version} is on GitHub, but its release has more than one zip for this mod.'),
    'note_update_no_checksum': ('below the list; {version}: the release', 'Version {version} is on GitHub, but GitHub has no checksum for its zip.'),
    'note_update_too_large': ('below the list; {version}: the release', 'Version {version} is on GitHub, but its zip is larger than 1 GB.'),
    'note_update_bad_address': ('below the list: the zip is not stored with the release, or its download leaves GitHub; {version}: the release', 'Version {version} is on GitHub, but its zip is not stored with the release.'),
    'state_update_refused': ('Mods page, a row: an update was downloaded and refused (the sentence says why)', 'update refused'),
    'note_update_damaged': ('below the list, and the line under the buttons after Update; {version}: the release', 'Version {version} was not installed. The download did not match its checksum.'),
    'note_update_other_repo': ('the same; {version} as above, {other}: the repository the new version names', 'Version {version} was not installed. It names another GitHub repository, {other}.'),
    'note_update_other_mod': ('the same: the new zip holds other plugin IDs; {version} as above', 'Version {version} was not installed. It holds other plugins than this mod.'),
    'note_update_other_version': ('the same: the version inside the zip is not the release\'s; {version} as above', 'Version {version} was not installed. The version inside it is another one.'),
    'note_update_unsafe': ('the same: the Mods page\'s install checks refused the zip; {version} as above, {why}: their sentence', 'Version {version} was not installed. {why}'),
    'state_update_needs': ('Mods page, a row: the update needs a newer version of another mod; {need}: that mod, {need_version}: the version', 'update needs {need} {need_version}'),
    'note_update_needs': ('below the list; {version}: the release, {need}, {need_version} as above', 'Version {version} needs {need} {need_version} or newer. Update {need} first.'),
    'state_update_needs_any': ('the same, a mod that is not installed at all; {need}: its ID', 'update needs {need}'),
    'note_update_needs_any': ('below the list; {version}: the release, {need}: the mod\'s ID', 'Version {version} needs {need}. It is not installed.'),
    'state_update_moved': ('Mods page, a row: the GitHub repository it names was renamed or moved', 'repository moved'),
    'note_update_moved': ('below the list', 'Its GitHub repository moved. Install the next version by hand to get updates again.'),
    'update_none': ('the line under the buttons: Update pressed for a mod without an update; {name}: the mod', '{name} has no update.'),
    'update_running': ('the line under the buttons: Update pressed while the game runs', 'Close the game to update mods.'),
    'update_offline': ('the line under the buttons: the download did not work; {name}: the mod', 'Could not download the update of {name}. Try again later.'),
    'undo_none': ('the line under the buttons; {name}: the mod', 'There is no update of {name} to undo.'),
    'undo_changed': ('the line under the buttons: the mod was changed after its update; {name}: the mod', '{name} changed after its update. It cannot be undone.'),
    'undone': ('the line under the buttons after Undo update; {name}: the mod, {version}: "v4.3.0"', '{name} is back to {version}.'),
    'progress_updating': ('progress page "Updating a mod"; {name}: the mod', 'Updating {name}'),
    'progress_updating_n': ('progress page "Updating N mods"; {name}: the mod, {n} and {total}: "2 of 5"', 'Updating {name}, {n} of {total}'),
    'install_needs_retubed': ('added to an install result when the mod\'s manifest asks for a newer RETUBED; {version}: that version', ' It needs RETUBED {version} or newer. Update RETUBED.'),
    'auto_on': ('Details only (the box shows it): after Update mods automatically was checked', 'Mods update automatically when RETUBED starts.'),
    'auto_off': ('Details only (the box shows it): after it was unchecked', 'Mods no longer update automatically.'),

    # ---- the mod list (modbrowse.py; the Mods page's Mod browser view): the list's own state, a mod's reason, its
    # tested game build, the line under the buttons after Install (the install's own lines are those above)
    'browse_offline': ('Mod list view, in the list and the line under the buttons: the list could not be read (offline, not found)', 'The mod list could not be reached. Check your internet connection and press Refresh.'),
    'browse_damaged': ('the same: what came back is not a list (too large, not JSON)', 'The mod list could not be read. Try again later.'),
    'browse_format': ('the same: the list is in a newer format', 'The mod list needs a newer RETUBED. Update RETUBED to see it.'),
    'browse_running': ('Mod list view, the line under the buttons while the game runs (Install is refused then)', 'Close the game to install mods.'),
    'browse_state_installed': ('Mod list view, a row: the mod is installed, and the list has no newer version', 'installed'),
    'browse_needs_retubed': ('Mod list view, below the list (amber; its row shows it shortened): every version needs a newer RETUBED; {version}: the lowest it needs', 'Needs RETUBED {version} or newer.'),
    'browse_dep_missing': ('the same: a mod it needs is not in the list; {id}: that mod\'s ID', 'Needs {id}, which is not in the mod list.'),
    'browse_dep_blocked': ('the same: a mod it needs cannot be installed (that mod\'s row says why); {name}: it', 'Needs {name}, which cannot be installed.'),
    'browse_dep_old': ('the same: it needs a newer version of a mod than the list has; {name}: that mod, {version}: the version it needs', 'Needs {name} {version} or newer, which is not in the mod list.'),
    'browse_tested': ('Mod list view, below the list; {build}: the game build ("v200599")', 'Tested on game build {build}.'),
    'browse_untested': ('the same (amber), not tested on this RETUBED\'s game build; {build}: the newest it was tested on, {here}: this one', 'Tested on game build {build}, not on {here}.'),
    'browse_damaged_file': ('the line under the buttons after Install: a download that is not the file the list pins; {name}: the mod', 'The download of {name} did not match the mod list. Nothing was installed.'),
    'browse_bad_address': ('the same: the download left GitHub; {name}: the mod', 'The download of {name} left GitHub. Nothing was installed.'),
    'browse_no_download': ('the same: the download did not work; {name}: the mod', 'Could not download {name}. Try again later.'),
    'browse_unknown': ('the same (scripted tests, or a list that changed): no mod with that ID; {id}: it', 'The mod list has no mod {id}.'),
    'browse_have': ('the same (scripted tests): Install for a mod that is installed and current; {name}: the mod', '{name} is installed already.'),

    # ---- after the game: the window's message when the game ended with an error while mods were on (rl_play.py)
    'play_hint': ('the "The game did not start" / "The game stopped" message, its last line, when mods are on', 'Mods are on. If the game will not start, turn mods off and try again.'),
}


def clean(s, cap=300):
    """text that came from a mod (a DLL, a manifest, a recipe, a file name, the importer's sentence about it), made safe
    to show: control and Unicode format characters (bidirectional overrides, zero-width ones) taken out, white space
    collapsed to single spaces (no line of its own), at most cap characters"""
    if s is None:
        return None
    out = []
    for c in str(s)[:cap * 4 + 64]:
        cat = unicodedata.category(c)
        if cat in ('Cc', 'Zl', 'Zp'):
            out.append(' ')
        elif cat not in ('Cf', 'Cs', 'Co', 'Cn'):
            out.append(c)
    s = re.sub(r'\s+', ' ', ''.join(out)).strip()
    return s if len(s) <= cap else s[:cap - 3].rstrip() + '...'


def _clean_tree(v, cap=1000):
    """every string in a row (lists and dicts too), cleaned"""
    if isinstance(v, str):
        return clean(v, cap)
    if isinstance(v, list):
        return [_clean_tree(x, cap) for x in v]
    if isinstance(v, dict):
        return {k: _clean_tree(x, cap) for k, x in v.items()}
    return v


def T(key, **values):
    """the player's text for key, with its {placeholders} filled in (the values cleaned: they often come from a mod)"""
    return TEXT[key][1].format(**{k: clean(v, 400) if isinstance(v, str) else v for k, v in values.items()})


# what the list's state column shows for a need (it is narrow), and the sentence below the list for the selected mod
NEED_SHORT = {NEED_BEPINEX: T('state_needs_bepinex'), NEED_PREPARE: T('state_prepare'), NEED_BUILD: T('state_after_setup')}
NEED_NOTE = {NEED_BEPINEX: T('note_needs_bepinex'), NEED_PREPARE: T('note_prepare'), NEED_BUILD: T('note_after_setup')}


def _need_state(needs):
    """(short state, note sentence) of the first need the row itself says (mods off is said by the switch)"""
    n = next((x for x in needs if x != NEED_OFF), None)
    return (NEED_SHORT.get(n, n), NEED_NOTE.get(n, '')) if n else ('', '')


class Refuse(Exception):
    """not done: the message is one or two sentences for the window"""


# ------------------------------------------------------------------------------------------------- where things are
def root(data):
    return M.folder(data)


def bep(data):
    return M.bepinex_dir(data)


def disabled_dir(data):
    return os.path.join(bep(data), 'disabled')


def quest_dir(data):
    return os.path.join(root(data), 'quest')


def compiled_dir(data):
    return os.path.join(quest_dir(data), 'compiled')


def cache_dir(data):
    """the importer's own cache (re-encoded textures), kept apart from compiled, which is replaced whole"""
    return os.path.join(quest_dir(data), 'cache')


def game_dir(data):
    return os.path.join(data, 'game')


def built(game):
    return os.path.isfile(os.path.join(game, 'rl_build_stamp.json')) and \
        os.path.isfile(os.path.join(game, 'recomp_player.json'))


def player_json(game):
    try:
        with open(os.path.join(game, 'recomp_player.json'), encoding='utf-8') as f:
            doc = json.load(f)
        return doc if isinstance(doc, dict) else {}
    except (OSError, ValueError):
        return {}


def content_dir(game):
    """the game's converted content (where the Quest mod modules are placed): recomp_player.json's "content" """
    rel = player_json(game).get('content') or 'Content'
    return os.path.join(os.path.abspath(game), rel)


def exe_name(game):
    return os.path.basename(player_json(game).get('exe') or 'RETUBED.exe')


def master_on(data):
    """the player's switch: mods on (BepInEx is used only when it is also complete: mods.is_on)"""
    return M.state(data).get('on') is True


def today():
    return datetime.date.today().isoformat()


def safe_part(name):
    """one file or folder name that stays where it is put (no separators, no "..", no device name, no stream)"""
    return (isinstance(name, str) and 0 < len(name) <= 120 and name not in ('.', '..') and
            not re.search(r'[\\/:*?"<>|\x00-\x1f]', name) and not RESERVED.match(name) and
            name == name.rstrip(' .'))


def key_from(text):
    """a folder name made from a mod's name"""
    k = re.sub(r'[^A-Za-z0-9._ -]+', '_', str(text or ''))[:60].strip(' ._-') or 'mod'
    if not safe_part(k):                               # a device name (CON, NUL ...)
        k = 'mod_' + re.sub(r'[^A-Za-z0-9_]+', '_', k)[:50]
    return k


def sha256_file(path, progress=None):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while True:
            b = f.read(1 << 20)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


# ------------------------------------------------------------------------------------------------- state
def _state(data):
    return M.state(data)


def _recs(data):
    r = _state(data).get('bepinex_mods')
    return r if isinstance(r, dict) else {}


def _quest(data):
    q = _state(data).get('quest')
    q = dict(q) if isinstance(q, dict) else {}
    for k, empty in (('mods', {}), ('order', []), ('checks', {}), ('compiled', {}), ('placed', {})):
        if not isinstance(q.get(k), type(empty)):
            q[k] = type(empty)()
    return q


def _save(data, **kw):
    return M.save_state(data, **kw)


# ------------------------------------------------------------------------------------------------- the importer
def importer():
    """recomp/h3mod.py (inspect, check, compile), or None when it is not in this release or does not import"""
    try:
        if RECOMP not in sys.path:
            sys.path.insert(0, RECOMP)
        import h3mod  # noqa: F401
        if all(callable(getattr(h3mod, n, None)) for n in ('inspect', 'check', 'compile')):
            return h3mod
    except Exception:  # noqa: BLE001  (missing, or broken: Quest mods are then not available)
        pass
    return None


def importer_version(imp):
    return str(getattr(imp, 'VERSION', None) or getattr(imp, '__version__', None) or '')


def _inspect(imp, path):
    try:
        info = imp.inspect(path)
        return info if isinstance(info, dict) else {'kind': 'unknown', 'ok': False, 'problems': []}
    except Exception as e:  # noqa: BLE001  (its contract says it never throws; a release must not stop on it)
        return {'kind': 'unknown', 'ok': False, 'problems': [T('problem_not_read', error=e.__class__.__name__)]}


def _problems(doc):
    p = doc.get('problems') if isinstance(doc, dict) else None
    return [str(x) for x in p if str(x).strip()] if isinstance(p, (list, tuple)) else []


# ---- the importer's options, order, conflicts, and warnings: the only code that knows those field names
# Its rules (recomp/h3mod.py's docstring): options are on/off, each starts off as on the Quest, and ticking one ticks its
# mod; the list order is the load order, and when two mods set the same field the LATER one wins (a content ID or bundle
# both add stays with the earlier one; list edits of both apply). "shared" and "list" conflicts are normal and not
# shown.
CONFLICTS_SHOWN = ('field', 'content_id', 'bundle', 'asset')


def adapt_options(info):
    """inspect()'s options -> [{'id', 'name', 'description', 'default', 'available', 'reason'}], on/off each"""
    out, seen = [], set()
    for o in (info.get('options') if isinstance(info, dict) else None) or []:
        if not isinstance(o, dict) or not isinstance(o.get('id'), str) or not o['id'] or o['id'] in seen:
            continue
        seen.add(o['id'])
        out.append({'id': o['id'][:80], 'name': str(o.get('name') or o['id'])[:120],
                    'description': str(o.get('description') or '')[:500], 'default': o.get('default') is True,
                    'available': o.get('available', True) is not False, 'reason': str(o.get('reason') or '')[:300]})
    return out[:50]


def adapt_check_options(res):
    """check()'s options -> {option id: why it does not fit this game build, or ''}"""
    out = {}
    for o in (res.get('options') if isinstance(res, dict) else None) or []:
        if isinstance(o, dict) and isinstance(o.get('id'), str):
            fits = o.get('fits', True) is not False and o.get('ok', True) is not False
            out[o['id']] = '' if fits else (' '.join(_problems(o)) or T('option_does_not_fit'))
    return out


def compile_item(path, options):
    """one entry of compile()'s list of mods (the list's order is the load order)"""
    return {'path': path, 'options': list(options)}


def adapt_per_mod(r):
    """compile()'s result for one mod -> {'ok', 'problems', 'warnings'} (warnings never stop a mod)"""
    r = r if isinstance(r, dict) else {}
    return {'ok': r.get('ok', True) is not False, 'problems': _problems(r),
            'warnings': [str(w) for w in r.get('warnings') or [] if str(w).strip()][:20]}


def adapt_conflicts(res, ids):
    """compile()'s conflicts -> [{'first', 'second', 'winner' (mod ids; winner None: both apply), 'kind', 'text'}]; ids
    maps the paths given to compile() to mod ids"""
    out = []
    for c in (res.get('conflicts') if isinstance(res, dict) else None) or []:
        if not isinstance(c, dict) or c.get('kind') not in CONFLICTS_SHOWN:
            continue
        a, b = ids.get(c.get('first')), ids.get(c.get('second'))
        if a and b:
            out.append({'first': a, 'second': b, 'winner': ids.get(c.get('winner')) if c.get('winner') else None,
                        'kind': c.get('kind'), 'text': str(c.get('text') or '')[:400]})
    return out[:200]


# ------------------------------------------------------------------------------------------------- reading a plugin
_PE = None


def _pe():
    """recomp/player/pe_meta.py, loaded by its path (its folder is not put on sys.path: it holds other modules whose
    names must not shadow the window's), with checks for files that are damaged or made to mislead"""
    global _PE
    if _PE is None:
        spec = importlib.util.spec_from_file_location('_retubed_pe_meta', os.path.join(RECOMP, 'player', 'pe_meta.py'))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)

        class Meta(mod.Assembly):
            def _parse(self):
                super()._parse()
                end = len(self.data)
                for name in ('#Strings', '#Blob'):
                    if name not in self.streams:
                        raise mod.NotManaged(f'no {name} stream')
                for off, size in self.streams.values():
                    if off < 0 or off + size > end:
                        raise mod.NotManaged('a metadata stream lies outside the file')
                for tid, (p, rs, _, _) in self.tables.items():
                    if p + rs * self.rows[tid] > end:
                        raise mod.NotManaged('a metadata table lies outside the file')

            def row(self, tid, i):
                if not 1 <= i <= self.count(tid):
                    raise IndexError(f'row {i} of table {tid:#x}')
                return super().row(tid, i)

            def string(self, i):
                # one name: inside the heap, at most MAX_STRING bytes, read once (a heap without NULs made every
                # row rescan megabytes)
                cache = self.__dict__.setdefault('_names', {})
                s = cache.get(i)
                if s is None:
                    base, size = self.streams['#Strings']
                    if not 0 <= i < size:
                        raise IndexError(f'string {i} outside the heap')
                    o, end = base + i, base + min(size, i + MAX_STRING)
                    j = self.data.find(b'\0', o, end)
                    s = cache[i] = self.data[o:j if j >= 0 else end].decode('utf-8', 'replace')
                return s

            def typedef_name(self, i):
                r = self.row(0x02, i)
                ns, nm = self.string(r[2]), self.string(r[1])
                enc, hops = self._enclosing(), 0
                while i in enc and hops < 16:            # nested types; a loop in a damaged table ends here
                    i = enc[i]
                    o = self.row(0x02, i)
                    nm, ns, hops = self.string(o[1]) + '/' + nm, self.string(o[2]), hops + 1
                return ns, nm

            def _attr_type(self, coded):
                # only attributes of other assemblies (BepInEx's, mscorlib's): a MemberRef on a TypeRef
                tid, idx = self.decode('CustomAttributeType', coded)
                if tid == 0x0A:
                    cls, _, sig = self.row(0x0A, idx)
                    ptid, pidx = self.decode('MemberRefParent', cls)
                    if ptid == 0x01:
                        return self.typeref_name(pidx), self.blob(sig)
                return ('', '?'), b''
        _PE = (mod, Meta)
    return _PE


def _cuint(b, p):
    """an ECMA-335 compressed unsigned integer at b[p] -> (value, length)"""
    x = b[p]
    if x & 0x80 == 0:
        return x, 1
    if x & 0xC0 == 0x80:
        return ((x & 0x3F) << 8) | b[p + 1], 2
    return ((x & 0x1F) << 24) | (b[p + 1] << 16) | (b[p + 2] << 8) | b[p + 3], 4


def _ser_string(b, p):
    if b[p] == 0xFF:
        return None, p + 1
    n, k = _cuint(b, p)
    p += k
    if p + n > len(b):
        raise ValueError('string past the end of the blob')
    return b[p:p + n].decode('utf-8', 'replace'), p + n


def fixed_args(sig, val):
    """the fixed arguments of a custom attribute: strings, enums (as int32), int32, bool; stops at any other kind"""
    if len(val) < 2 or val[:2] != b'\x01\x00' or len(sig) < 3:
        return []
    p = 1
    n, k = _cuint(sig, p)
    p += k + 1                                   # the count, then the return type (void)
    kinds = []
    for _ in range(min(n, 16)):
        t = sig[p]
        p += 1
        if t in (0x11, 0x12):                    # VALUETYPE / CLASS and its TypeDefOrRef token: an enum here
            _, k = _cuint(sig, p)
            p += k
            kinds.append('enum' if t == 0x11 else '?')
        else:
            kinds.append(t)
    out, p = [], 2
    for t in kinds:
        if t == 0x0E:
            s, p = _ser_string(val, p)
            out.append(s)
        elif t in ('enum', 0x08, 0x09):
            out.append(struct.unpack_from('<i', val, p)[0])
            p += 4
        elif t == 0x02:
            out.append(val[p] != 0)
            p += 1
        else:
            break
    return out


ASM_ATTRS = {'AssemblyCompanyAttribute': 'company', 'AssemblyDescriptionAttribute': 'description',
             'AssemblyTitleAttribute': 'title', 'AssemblyInformationalVersionAttribute': 'info_version'}
BEP_ATTRS = ('BepInPlugin', 'BepInDependency', 'BepInProcess', 'BepInIncompatibility')


def read_dll(path):
    """What a DLL says of itself, read from its metadata without loading it:
    {'managed': .NET assembly, 'plugins': [{'guid', 'name', 'version', 'deps': [[guid, min version or None]],
     'soft': [guid], 'processes': [name], 'incompatible': [guid]}], 'patcher': a preloader patcher (TargetDLLs and
     Patch), 'first_game': it uses the first game's code (namespace FistVR), 'assembly', 'asm_version', 'company',
     'description', 'title', 'error': why it could not be read, or None}"""
    info = {'managed': False, 'plugins': [], 'patcher': False, 'first_game': False, 'assembly': None,
            'asm_version': None, 'company': '', 'description': '', 'title': '', 'info_version': '', 'error': None}
    try:
        if os.path.getsize(path) > MAX_READ:
            info['error'] = 'too large to read'
            return info
        with open(path, 'rb') as f:
            data = f.read()
    except OSError:
        info['error'] = 'could not be read'
        return info
    mod, Meta = _pe()
    try:
        a = Meta(data, path)
    except Exception:  # noqa: BLE001  (NotManaged, or a damaged file)
        info['error'] = 'not a .NET assembly'
        return info
    info['managed'] = True
    try:
        info['assembly'] = clean(a.name or '', 200) or None
        info['asm_version'] = a.version
        by_type = {}
        for ptid, pidx, (ns, nm), sig, val in a.custom_attributes():
            try:
                if ptid == 0x20 and ns == 'System.Reflection' and nm in ASM_ATTRS:
                    args = fixed_args(sig, val)
                    if args and isinstance(args[0], str):
                        info[ASM_ATTRS[nm]] = clean(args[0], 500)
                elif ptid == 0x02 and ns == 'BepInEx' and nm in BEP_ATTRS:
                    by_type.setdefault(pidx, []).append((nm, fixed_args(sig, val)))
            except (IndexError, ValueError, struct.error):
                continue
        for t in sorted(by_type):
            attrs = by_type[t]
            args = next((x for n, x in attrs if n == 'BepInPlugin' and len(x) >= 3), None)
            if not args or not isinstance(args[0], str) or not args[0].strip():
                continue
            if len(info['plugins']) >= MAX_PLUGINS:
                break
            pl = {'guid': clean(args[0], 200), 'name': clean(args[1] or args[0], 120),
                  'version': clean(args[2] or '', 40) or None,
                  'deps': [], 'soft': [], 'processes': [], 'incompatible': []}
            for n, x in attrs:
                if not x or not isinstance(x[0], str) or not clean(x[0], 200):
                    continue                                 # no id, or one of white space and control characters only
                if len(pl['deps']) + len(pl['soft']) + len(pl['processes']) + len(pl['incompatible']) >= 64:
                    break
                if n == 'BepInDependency':
                    flags = x[1] if len(x) > 1 and isinstance(x[1], int) else 1
                    if len(x) > 1 and isinstance(x[1], str):
                        # (guid, minimum version): a hard dependency (BepInEx's second constructor); "" is no minimum
                        pl['deps'].append([clean(x[0], 200), clean(x[1], 40) or None])
                    elif not flags & 1:
                        # BepInEx checks a dependency only when its HardDependency bit (1) is set: anything else is soft
                        pl['soft'].append(clean(x[0], 200))
                    else:
                        pl['deps'].append([clean(x[0], 200), None])
                elif n == 'BepInProcess':
                    pl['processes'].append(clean(x[0], 120))
                elif n == 'BepInIncompatibility':
                    pl['incompatible'].append(clean(x[0], 200))
            info['plugins'].append(pl)
        info['first_game'] = any(a.string(a.row(0x01, i)[2]) == 'FistVR'
                                 for i in range(1, min(a.count(0x01), 100000) + 1))
        if not info['plugins']:
            props = {a.string(a.row(0x17, i)[1]) for i in range(1, min(a.count(0x17), 100000) + 1)}
            info['patcher'] = 'TargetDLLs' in props and any(
                a.string(a.row(0x06, i)[3]) == 'Patch' for i in range(1, min(a.count(0x06), 100000) + 1))
    except Exception:  # noqa: BLE001  (a damaged table: what was read so far stands)
        info['error'] = info['error'] or 'its plugin information could not be read'
    return info


_DLL_CACHE = {}         # this process: normcased path -> (size, mtime_ns, read_dll's result)
_DLL_CACHE_FROM = {}    # data folder -> the cache file was read into _DLL_CACHE (and whether it changed since)


def _cache_file(data):
    return os.path.join(root(data), DLL_CACHE)


def _load_dll_cache(data):
    """the cache file of earlier runs (gui.py runs once per command): unchanged DLLs are not parsed again"""
    if data in _DLL_CACHE_FROM:
        return
    _DLL_CACHE_FROM[data] = False
    try:
        with open(_cache_file(data), encoding='utf-8') as f:
            doc = json.load(f)
        if isinstance(doc, dict) and doc.get('format') == CACHE_FORMAT and isinstance(doc.get('dlls'), dict):
            top = root(data)
            for rel, v in doc['dlls'].items():
                if isinstance(v, list) and len(v) == 3 and isinstance(v[2], dict) and safe_rel(rel):
                    _DLL_CACHE.setdefault(os.path.normcase(os.path.join(top, rel)), tuple(v))
    except Exception:  # noqa: BLE001  (no cache, or a damaged one: read the DLLs)
        pass


def _save_dll_cache(data):
    if not _DLL_CACHE_FROM.get(data) or not os.path.isdir(root(data)):
        return
    top = os.path.normcase(os.path.abspath(root(data))) + os.sep
    dlls = {k[len(top):].replace(os.sep, '/'): list(v) for k, v in _DLL_CACHE.items()
            if k.startswith(top) and os.path.exists(k)}
    try:
        with open(_cache_file(data) + '.tmp', 'w', encoding='utf-8') as f:
            json.dump({'format': CACHE_FORMAT, 'dlls': dlls}, f)
        os.replace(_cache_file(data) + '.tmp', _cache_file(data))
        _DLL_CACHE_FROM[data] = False
    except OSError:
        pass


def safe_rel(rel):
    return isinstance(rel, str) and all(safe_part(p) for p in rel.split('/'))


def read_dll_cached(path, data=None):
    """read_dll, once per file as long as its size and time stay the same"""
    try:
        st = os.stat(path)
    except OSError:
        return read_dll(path)
    k = os.path.normcase(os.path.abspath(path))
    c = _DLL_CACHE.get(k)
    if c and c[0] == st.st_size and c[1] == st.st_mtime_ns:
        return c[2]
    info = read_dll(path)
    _DLL_CACHE[k] = (st.st_size, st.st_mtime_ns, info)
    if data is not None:
        _DLL_CACHE_FROM[data] = True
    return info


def short_version(v):
    """an assembly version as people write it: 3.4.0.0 -> 3.4, 1.2.3.0 -> 1.2.3"""
    parts = str(v).split('.')
    while len(parts) > 2 and parts[-1] == '0':
        parts.pop()
    return '.'.join(parts)


def version_tuple(v):
    parts = re.findall(r'\d+', str(v or ''))[:4]
    return tuple(int(x) for x in parts) + (0,) * (4 - len(parts))


# ------------------------------------------------------------------------------------------------- BepInEx mods
def _dlls(path, limit=MAX_LISTED):
    """the DLLs of one entry of plugins or patchers (a file, or every *.dll below a folder)"""
    if os.path.isfile(path):
        return [path] if path.lower().endswith('.dll') else []
    out = []
    for dp, dns, fns in os.walk(path):
        dns.sort()
        for fn in sorted(fns):
            if fn.lower().endswith('.dll'):
                out.append(os.path.join(dp, fn))
                if len(out) >= limit:
                    return out
    return out


def _files(path, limit=MAX_LISTED):
    if os.path.isfile(path):
        return [path]
    out = []
    for dp, dns, fns in os.walk(path):
        dns.sort()
        for fn in sorted(fns):
            out.append(os.path.join(dp, fn))
            if len(out) >= limit:
                return out
    return out


def _units(data):
    """The BepInEx mods there are, as units that are turned on and off and removed together:
    [{'key': state key or None (put in by hand, never touched), 'rec': its record, 'entries': [(sub, name, path,
    active)], 'hand': bool}]. Where the files are says whether a unit is on: plugins/patchers (on) or disabled (off)."""
    b = bep(data)
    recs = _recs(data)
    units, claimed, known = [], set(), set()
    for key in sorted(recs, key=str.lower):
        rec = recs[key] if isinstance(recs[key], dict) else {}
        if not safe_part(key):
            continue
        entries = []
        for e in rec.get('entries') or []:
            if not (isinstance(e, (list, tuple)) and len(e) == 2 and e[0] in SUBS and safe_part(e[1])):
                continue
            sub, name = e
            act, off = os.path.join(b, sub, name), os.path.join(b, 'disabled', key, sub, name)
            if os.path.lexists(off):                    # off (whatever has the same name in plugins is not this mod)
                entries.append((sub, name, off, False))
            elif os.path.lexists(act):
                entries.append((sub, name, act, True))
                claimed.add((sub, name.lower()))
        if entries:
            units.append({'key': key, 'rec': rec, 'entries': entries, 'hand': rec.get('origin') == 'hand'})
            known.add(key.lower())
    for sub in SUBS:
        top = os.path.join(b, sub)
        try:
            names = sorted(os.listdir(top), key=str.lower)
        except OSError:
            continue
        for name in names:
            p = os.path.join(top, name)
            if (sub, name.lower()) in claimed:
                continue
            if (os.path.isfile(p) and name.lower().endswith('.dll')) or (os.path.isdir(p) and _dlls(p, 1)):
                units.append({'key': None, 'rec': {}, 'entries': [(sub, name, p, True)], 'hand': True})
    try:
        names = sorted(os.listdir(disabled_dir(data)), key=str.lower)
    except OSError:
        names = []
    for key in names:                                  # turned off, and the state lost: still found
        if key.lower() in known or not safe_part(key):
            continue
        entries = []
        for sub in SUBS:
            try:
                for name in sorted(os.listdir(os.path.join(disabled_dir(data), key, sub)), key=str.lower):
                    entries.append((sub, name, os.path.join(disabled_dir(data), key, sub, name), False))
            except OSError:
                continue
        if entries:
            units.append({'key': key, 'rec': {'origin': 'hand'}, 'entries': entries, 'hand': True})
    return units


def unit_group(unit):
    """the unit's name in a row ("group"): its state key, or for one put in by hand, where it is"""
    if unit['key']:
        return unit['key']
    sub, name = unit['entries'][0][:2]
    return f'{sub}/{name}'


def read_manifest(p):
    """a Thunderstore manifest.json, or {} for anything else: too large, not JSON, nested too deep (RecursionError),
    not an object"""
    try:
        if os.path.isfile(p) and os.path.getsize(p) <= 65536:
            with open(p, encoding='utf-8-sig') as f:
                doc = json.load(f)
            if isinstance(doc, dict):
                return doc
    except Exception:  # noqa: BLE001
        pass
    return {}


def _manifest(unit):
    """a Thunderstore manifest.json in the unit's folder, or {}"""
    for _, _, path, _ in unit['entries']:
        doc = read_manifest(os.path.join(path, 'manifest.json'))
        if doc:
            return doc
    return {}


def _when(path):
    try:
        return datetime.date.fromtimestamp(os.path.getmtime(path)).isoformat()
    except (OSError, ValueError, OverflowError):
        return None


def _display(name):
    return str(name or '').replace('_', ' ').strip()


def _bep_rows(data, unit):
    """one row per plugin of the unit (a DLL with several plugins: one each), or one for the unit when it has none"""
    rec, b = unit['rec'], bep(data)
    files, size = [], 0
    for _, _, path, _ in unit['entries']:
        for f in _files(path):
            try:
                size += os.path.getsize(f)
            except OSError:
                pass
            files.append(os.path.relpath(f, root(data)).replace(os.sep, '/'))
    dlls = [p for _, _, path, _ in unit['entries'] for p in _dlls(path)]
    infos = [(p, read_dll_cached(p, data)) for p in dlls]
    plugins = [(p, i, pl) for p, i in infos for pl in i['plugins']][:MAX_PLUGINS]
    man = _manifest(unit)
    enabled = all(e[3] for e in unit['entries'])
    installed = rec.get('installed') or _when(unit['entries'][0][2])
    author = str(rec.get('author') or '')
    base = {'kind': 'bepinex', 'enabled': enabled, 'files': files[:MAX_SHOWN_FILES], 'file_count': len(files),
            'size': size, 'installed': installed,
            'group': unit_group(unit), 'hand': unit['hand'], 'deps': [], 'soft': [], 'processes': [],
            'incompatible': [], 'first_game': False, 'unreadable': False, 'options': [], 'warnings': [],
            'conflicts': [], 'position': None, 'can_up': False, 'can_down': False,
            'ts_deps': [d for d in (man.get('dependencies') or rec.get('deps') or []) if isinstance(d, str)][:50]}
    rows = []
    for p, i, pl in plugins:
        r = dict(base, id='bepinex:' + pl['guid'], guid=pl['guid'], type='plugin',
                 name=pl['name'], version=pl['version'], author=i['company'] or author,
                 description=i['description'], deps=pl['deps'], soft=pl['soft'], processes=pl['processes'],
                 incompatible=pl['incompatible'], first_game=i['first_game'])
        rows.append(r)
    if len(rows) == 1 and man:
        r = rows[0]
        r['name'] = clean(_display(man.get('name')), 120) or r['name']
        r['description'] = clean(man.get('description') or '', 500) or r['description']
        if not r['version']:
            r['version'] = clean(man.get('version_number') or '', 40) or None
    if not rows:
        first = next((i for _, i in infos if i['managed']), None)
        sub, name = unit['entries'][0][:2]
        stem = os.path.splitext(name)[0] if name.lower().endswith('.dll') else name
        patcher = any(i['patcher'] for _, i in infos) or all(e[0] == 'patchers' for e in unit['entries'])
        kind = 'patcher' if patcher else 'library'
        version = str(man.get('version_number') or rec.get('version') or '') or None
        if not version and first and first['asm_version'] not in (None, '0.0.0.0'):
            version = short_version(first['asm_version'])
        desc = str(man.get('description') or rec.get('description') or (first or {}).get('description') or '').strip()
        if not desc:
            desc = T('desc_patcher') if kind == 'patcher' else T('desc_library')
        r = dict(base, id='bepinex:' + (unit['key'] or stem), guid=None, type=kind,
                 name=_display(man.get('name')) or str(rec.get('name') or '') or (first or {}).get('title') or stem,
                 version=version, author=(first or {}).get('company', '') or author, description=desc[:500],
                 first_game=any(i['first_game'] for _, i in infos),
                 unreadable=bool(dlls) and not any(i['managed'] for _, i in infos))
        rows.append(r)
    names = [r['name'] for r in rows]
    # has_settings: a plugin of the unit has its own settings file, which Uninstall can take along ("Keep settings")
    has = any(own_settings_file(data, r['guid']) for r in rows if r['guid'])
    for r in rows:
        others = [n for n in names if n != r['name']]
        r['shares'], r['share_count'] = others[:MAX_SHOWN_SHARES], len(others)
        r['has_settings'] = has
    return rows


def _broken_rows(data, unit, error):
    """a mod whose files could not be read at all: listed all the same, so it can be turned off and uninstalled"""
    sub, name, path, _ = unit['entries'][0]
    stem = os.path.splitext(name)[0] if name.lower().endswith('.dll') else name
    return [{'kind': 'bepinex', 'id': 'bepinex:' + (unit['key'] or stem), 'guid': None, 'type': 'library',
             'name': clean(stem, 120), 'version': None, 'author': '', 'description': '',
             'enabled': all(e[3] for e in unit['entries']), 'files': [], 'file_count': 0, 'size': 0,
             'installed': unit['rec'].get('installed') or _when(path), 'group': unit_group(unit), 'hand': unit['hand'],
             'deps': [], 'soft': [], 'processes': [], 'incompatible': [], 'first_game': False, 'unreadable': True,
             'ts_deps': [], 'options': [], 'warnings': [], 'conflicts': [], 'position': None, 'can_up': False, 'has_settings': False,
             'can_down': False, 'shares': [], 'share_count': 0, 'error': f'{error.__class__.__name__}'}]


MAX_NAMED = 10                       # names of the mods that need one (a row's needed_by, used_by): a sample
MAX_GRAPH = 2000                     # plugins that are on: more than this and dependency loops are not looked for


def names_text(names, count=None):
    """"A", "A and B", "A, B, and C" (count: how many there are in all, when names is a sample)"""
    names = [str(n) for n in names]
    if len(names) <= 1:
        return names[0] if names else ''
    if len(names) == 2:
        return T('list_two').join(names)
    return T('list_comma').join(names[:-1]) + T('list_last') + names[-1]


def _dep_state(guid, least, on, every, skipped):
    """what BepInEx finds for one hard dependency -> (state, the row it found or None, its version):
    ok | old (older than asked) | off (installed, turned off) | missing | fails (on, but BepInEx skips it)"""
    have = on.get(guid)
    if have:
        best = max(have, key=lambda x: version_tuple(x['version']))   # two copies: BepInEx keeps the newer one
        if least and version_tuple(best['version']) < version_tuple(least):
            return 'old', best, best['version']
        if guid in skipped:
            return 'fails', best, best['version']
        return 'ok', best, best['version']
    if guid in every:
        return 'off', every[guid], every[guid]['version']
    return 'missing', None, None


def _other_game(r, exe):
    return bool(r['processes']) and not any(
        p.lower() in (exe, os.path.splitext(exe)[0]) or os.path.splitext(p.lower())[0] == os.path.splitext(exe)[0]
        for p in r['processes'])


def _skipped(rows, on, every, exe):
    """the GUIDs of plugins that are on but that BepInEx skips at the start: another game's process filter, an
    incompatible plugin that is on, a hard dependency that is missing, off, too old, or skipped itself (so a chain of
    them is followed to its end)"""
    skipped, todo, users = set(), [], {}
    for r in rows:
        if not (r['enabled'] and r.get('guid')):
            continue
        for g, _ in r['deps']:
            users.setdefault(g, []).append(r)
        if (_other_game(r, exe) or any(g in on for g in r['incompatible']) or
                any(_dep_state(g, least, on, every, ())[0] != 'ok' for g, least in r['deps'])):
            if r['guid'] not in skipped:
                skipped.add(r['guid'])
                todo.append(r['guid'])
    while todo:                                        # what needs a skipped plugin is skipped too, to the chain's end
        for r in users.get(todo.pop(), []):
            if r['guid'] not in skipped:
                skipped.add(r['guid'])
                todo.append(r['guid'])
    return skipped


def _loops(rows, on):
    """{guid: the GUID of the next plugin on its loop} for every plugin that is on and needs itself through others (hard
    or soft dependencies among plugins that are on): BepInEx's sort then stops, and it starts no plugin at all"""
    edges = {}
    for r in rows:
        if r['enabled'] and r.get('guid'):
            edges.setdefault(r['guid'], [])
            for g in [g for g, _ in r['deps']] + list(r['soft']):
                if g in on and g not in edges[r['guid']]:
                    edges[r['guid']].append(g)
    if len(edges) > MAX_GRAPH:
        return {}
    # Tarjan's strongly connected components, without recursion: a component of two or more, or one with an edge to
    # itself, is a loop
    index, low, comp, stack, on_stack, n = {}, {}, {}, [], set(), 0
    for root_ in edges:
        if root_ in index:
            continue
        work = [(root_, 0)]
        while work:
            v, i = work.pop()
            if i == 0:
                index[v] = low[v] = n
                n += 1
                stack.append(v)
                on_stack.add(v)
            succ = edges[v]
            if i < len(succ):
                work.append((v, i + 1))
                w = succ[i]
                if w not in index:
                    work.append((w, 0))
                elif w in on_stack:
                    low[v] = min(low[v], index[w])
                continue
            if low[v] == index[v]:
                members = []
                while True:
                    w = stack.pop()
                    on_stack.discard(w)
                    members.append(w)
                    if w == v:
                        break
                for w in members:
                    comp[w] = v
            if work:
                parent = work[-1][0]
                low[parent] = min(low[parent], low[v])
    sizes = {}
    for v, c in comp.items():
        sizes[c] = sizes.get(c, 0) + 1
    out = {}
    for v, succ in edges.items():
        if v in succ:
            out[v] = v
        elif sizes[comp[v]] > 1:
            out[v] = next(w for w in succ if comp.get(w) == comp[v])
    return out


def _check_bepinex(rows, data, game):
    """problems and needs of the BepInEx rows, all at once (dependencies are between them). Each row gets 'requires'
    (its dependencies and what BepInEx would find: [{'guid', 'name', 'version' (the least it asks for), 'soft', 'state',
    'have'}]; a soft one is only listed), 'used_by' and 'used_by_count' (the other installed mods with a hard dependency
    on a plugin of its row), and 'needed_by' and 'needed_by_count' (the mods that are on, outside its file or package,
    with a hard dependency on a plugin in it: what turning it off or uninstalling it would stop; the window asks first)"""
    exe = exe_name(game).lower()
    on = {}
    for r in rows:
        if r['enabled'] and r.get('guid'):
            on.setdefault(r['guid'], []).append(r)
    every = {}
    for r in rows:
        if r.get('guid'):
            every.setdefault(r['guid'], r)
    names = {re.sub(r'[\s_]+', '', str(n).lower()) for r in rows if r['enabled']
             for n in (r['name'], r['group'], r['group'].split('-', 1)[-1])}
    switch, complete = master_on(data), M.installed(data)
    skipped = _skipped(rows, on, every, exe)
    loops = _loops(rows, on)
    group_guids, dependents = {}, {}
    for i, r in enumerate(rows):
        if r.get('guid'):
            group_guids.setdefault(r['group'], set()).add(r['guid'])
        for g in dict.fromkeys(g for g, _ in r['deps']):
            dependents.setdefault(g, []).append(i)
    needed_of = {}                                     # by group: the same for every row of one file or package
    for r in rows:
        users = sorted({i for i in dependents.get(r.get('guid'), []) if rows[i]['group'] != r['group']})
        used = list(dict.fromkeys(rows[i]['name'] for i in users))
        if r['group'] not in needed_of:
            needers = sorted({i for g in group_guids.get(r['group'], ()) for i in dependents.get(g, [])
                              if rows[i]['enabled'] and rows[i]['group'] != r['group']})
            needed_of[r['group']] = list(dict.fromkeys(rows[i]['name'] for i in needers))
        needed = needed_of[r['group']]
        r['used_by'], r['used_by_count'] = used[:MAX_NAMED], len(used)
        r['needed_by'], r['needed_by_count'] = needed[:MAX_NAMED], len(needed)
        r['requires'] = []
        for guid, least in r['deps']:
            state, found, have = _dep_state(guid, least, on, every, skipped)
            r['requires'].append({'guid': guid, 'name': found['name'] if found else guid, 'version': least, 'soft': False,
                                  'state': state, 'have': have})
        for guid in r['soft']:
            state, found, have = _dep_state(guid, None, on, every, skipped)
            r['requires'].append({'guid': guid, 'name': found['name'] if found else guid, 'version': None, 'soft': True,
                                  'state': state, 'have': have})
    for r in rows:
        probs = []
        if r['unreadable']:
            probs.append((T('state_not_plugin'), T('problem_not_plugin')))
        if r['first_game']:
            probs.append((T('state_first_game'), T('problem_first_game')))
        elif _other_game(r, exe):
            probs.append((T('state_other_game'), T('problem_other_game', programs=', '.join(r['processes'][:3]))))
        if r['enabled']:
            if r.get('guid') in loops:
                nxt = loops[r['guid']]
                name = on[nxt][0]['name']
                probs.append((T('state_dep_loop', name=name),
                              T('problem_dep_self') if nxt == r['guid'] else T('problem_dep_loop', name=name)))
            for d in r['requires']:
                if d['soft'] or d['state'] == 'ok':
                    continue
                name, least = d['name'], d['version']
                if d['state'] == 'old':
                    probs.append((T('state_needs_version', name=name, version=least),
                                  T('problem_needs_version', name=name, version=least, have=d['have']) if d['have']
                                  else T('problem_needs_version_none', name=name, version=least)))
                elif d['state'] == 'fails':
                    if not (r.get('guid') in loops and d['guid'] in loops):    # a loop is said once, above
                        probs.append((T('state_dep_fails', name=name), T('problem_dep_fails', name=name)))
                elif d['state'] == 'off':
                    probs.append((T('state_needs_off', name=name), T('problem_needs_off', name=name)))
                else:
                    probs.append((T('state_missing_dep', dep=d['guid']), T('problem_missing_dep', dep=d['guid'])))
            for guid in r['incompatible']:
                if guid in on:
                    probs.append((T('state_conflict', name=on[guid][0]['name']), T('problem_conflict', name=on[guid][0]['name'])))
            if r.get('guid') and len(on.get(r['guid'], [])) > 1:
                probs.append((T('state_twice'), T('problem_twice')))
            for dep in r['ts_deps']:
                parts = dep.split('-')
                if len(parts) < 2 or parts[0].lower() == 'bepinex' or parts[1].lower().startswith('bepinex'):
                    continue
                if re.sub(r'[\s_]+', '', parts[1].lower()) not in names and not r['deps']:
                    probs.append((T('state_missing_package', name=_display(parts[1])),
                                  T('problem_missing_package', name=_display(parts[1]), dep=dep)))
        needs = []
        if not switch:
            needs.append(NEED_OFF)
        elif not complete:
            needs.append(NEED_BEPINEX)
        r['problems'] = [s for _, s in probs]
        short, note = _need_state(needs)
        n = r['used_by_count']
        used_state = T('state_used_by_one') if n == 1 else T('state_used_by', count=n) if n else ''
        r['state'] = probs[0][0] if probs else short or used_state
        r['note'] = note
        r['needs'] = needs
        r['used_by_text'] = (T('used_by', names=names_text(r['used_by'])) if 0 < n <= 3 else
                             T('used_by_many', count=n) if n else '')
    return rows


# ------------------------------------------------------------------------------------------------- Quest mods
def content_key(game, imp):
    """the game build's stamp and the importer's version: when either changes, checks and compiles are redone"""
    try:
        with open(os.path.join(game, 'rl_build_stamp.json'), 'rb') as f:
            stamp = hashlib.sha256(f.read(1 << 20)).hexdigest()[:16]
    except OSError:
        stamp = 'not-built'
    return f'{stamp}/{importer_version(imp) if imp else "-"}'


def _quest_sha(data, rec):
    """a Quest mod file's SHA-256, taken from the state while the file is as it was installed (size and time)"""
    path = os.path.join(quest_dir(data), rec.get('file', ''))
    st = os.stat(path)
    if rec.get('sha256') and rec.get('size') == st.st_size and rec.get('mtime') == st.st_mtime_ns:
        return rec['sha256']
    return sha256_file(path)


def _quest_rows(data, game, imp, q, write_checks=True):
    rows, changed = [], False
    ck = content_key(game, imp)
    is_built, switch = built(game), master_on(data)
    comp = q['compiled']
    current = comp.get('key') == quest_set_key(data, game, imp, q) if imp and is_built else False
    listed = [mid for mid in q['order'] if isinstance(q['mods'].get(mid), dict) and safe_part(q['mods'][mid].get('file', ''))
              and os.path.isfile(os.path.join(quest_dir(data), q['mods'][mid]['file']))]
    names = {mid: str(q['mods'][mid].get('name') or mid) for mid in listed}
    for pos, mid in enumerate(listed):
        rec = q['mods'][mid]
        path = os.path.join(quest_dir(data), rec['file'])
        if imp is not None and 'option_defs' not in rec:       # installed before options were read: read them now
            rec['option_defs'] = adapt_options(_inspect(imp, path))
            rec.setdefault('options', [o['id'] for o in rec['option_defs'] if o['default']])
            changed = True
        probs, short, chk = [], '', None
        if imp is None:
            probs.append(T('problem_quest_unavailable'))
            short = T('state_quest_unavailable')
        else:
            chk = q['checks'].get(mid) if isinstance(q['checks'].get(mid), dict) else None
            if is_built and (not chk or chk.get('key') != ck + '/' + str(rec.get('sha256'))):
                chk = _check(imp, path, game)
                chk['key'] = ck + '/' + str(rec.get('sha256'))
                q['checks'][mid] = chk
                changed = True
            if chk and not chk.get('ok', True):
                probs += chk.get('problems') or [T('problem_does_not_fit')]
            per = (comp.get('per_mod') or {}).get(mid) if current else None
            if rec.get('enabled') and isinstance(per, dict) and not per.get('ok', True):
                probs += [p for p in per.get('problems') or [T('problem_not_prepared')] if p not in probs]
            if probs:
                other = imp._t('other_version_unknown').rstrip('.') if hasattr(imp, '_t') else None
                short = T('state_other_build') if other and str(probs[0]).startswith(other) else shorten(probs[0])
        warnings, conflicts, beaten = [], [], None
        if current and rec.get('enabled'):
            per = (comp.get('per_mod') or {}).get(mid) or {}
            warnings = [T('warning', text=w) for w in per.get('warnings') or []]
            for c in comp.get('conflicts') or []:
                if mid in (c.get('first'), c.get('second')):
                    conflicts.append(c.get('text') or '')
                    if c.get('winner') and c['winner'] != mid and beaten is None:
                        beaten = names.get(c['winner'], c['winner'])
        fit = (chk or {}).get('options') or {}
        options = [dict(o, on=o['id'] in chosen_options(rec),
                        why=(o['reason'] or T('option_not_available')) if not o['available'] else fit.get(o['id'], ''))
                   for o in rec.get('option_defs') or []]
        needs = []
        if not switch:
            needs.append(NEED_OFF)
        elif imp is not None and rec.get('enabled'):
            if not is_built:
                needs.append(NEED_BUILD)
            elif not current:
                needs.append(NEED_PREPARE)
        rows.append({
            'id': 'quest:' + mid, 'kind': 'quest', 'type': rec.get('kind') or 'h3mod', 'guid': None,
            'name': str(rec.get('name') or mid), 'version': rec.get('version'), 'author': str(rec.get('author') or ''),
            'description': str(rec.get('description') or ''), 'enabled': bool(rec.get('enabled')),
            'files': ['quest/' + rec['file']], 'file_count': 1, 'size': rec.get('size') or 0,
            'installed': rec.get('installed'), 'group': 'quest:' + mid, 'hand': False, 'shares': [], 'share_count': 0,
            'has_settings': False, 'problems': probs, 'needs': needs,
            'state': short or _need_state(needs)[0] or (T('state_overridden', name=beaten) if beaten else '')
            or (T('state_warning') if len(warnings) == 1 else T('state_warnings', count=len(warnings)) if warnings else ''),
            'note': _need_state(needs)[1], 'options': options, 'warnings': warnings, 'conflicts': conflicts,
            'position': pos, 'can_up': pos > 0, 'can_down': pos < len(listed) - 1})
    if changed and write_checks and os.path.isdir(root(data)):
        try:
            _save(data, quest=q)
        except OSError:
            pass
    return rows


def shorten(sentence):
    """a problem's sentence as a short state for the list: its first clause, without the full stop"""
    s = str(sentence).strip()
    s = re.split(r'(?<=[a-z0-9)])\. |[:;]| \(', s)[0].rstrip('.').strip()
    if len(s) > 1 and s[0].isupper() and not s[1].isupper():
        s = s[0].lower() + s[1:]
    return s[:80]


def _check(imp, path, game):
    try:
        r = imp.check(path, content_dir(game))
        return {'ok': bool(r.get('ok', True)) if isinstance(r, dict) else True, 'problems': _problems(r),
                'options': adapt_check_options(r)}
    except Exception as e:  # noqa: BLE001
        return {'ok': False, 'problems': [T('problem_not_checked', error=e.__class__.__name__)]}


def chosen_options(rec):
    """the options of a Quest mod that are on (ids), as the player left them (default: as on the Quest, all off)"""
    have = rec.get('options')
    if not isinstance(have, list):
        have = [o['id'] for o in rec.get('option_defs') or [] if o.get('default')]
    return [x for x in have if isinstance(x, str)]


def enabled_quest(q):
    return [mid for mid in q['order'] if isinstance(q['mods'].get(mid), dict) and q['mods'][mid].get('enabled')]


def quest_set_key(data, game, imp, q):
    """what quest\\compiled must have been made from now: the content key, and the enabled mods in their order with
    their SHA-256 and the options chosen (so a new order or option compiles again)"""
    parts = [content_key(game, imp)]
    for mid in enabled_quest(q):
        try:
            sha = _quest_sha(data, q['mods'][mid])
        except OSError:
            sha = None
        parts.append([mid, sha, sorted(chosen_options(q['mods'][mid]))])
    return hashlib.sha256(json.dumps(parts).encode()).hexdigest()


# ------------------------------------------------------------------------------------------------- the list
def list_mods(data, game=None):
    """Every mod of both kinds (this is the list(data) of the design; Python's own name is left alone):
    [{id, kind ("bepinex" | "quest"), name, version (string or None), author, description, enabled, files, size,
      installed (date), problems [sentences], needs [short], state (what the list shows: short, or ""), note (the
      sentence for a need, shown below the list), group (the
      unit it is turned on and off with), shares [other rows of that unit], type (plugin | patcher | library | h3mod |
      hdog), guid, has_settings (a plugin of its unit has its own settings file: Uninstall offers "Keep settings")};
      a BepInEx row also: requires, used_by, used_by_count, used_by_text, needed_by, needed_by_count (_check_bepinex),
      packages (its manifest.json's dependency strings, as information)].
    Reads only (a Quest mod's check against the game is kept in the state)."""
    game = game or game_dir(data)
    rows = []
    _load_dll_cache(data)
    for unit in _units(data):
        try:
            rows += _bep_rows(data, unit)
        except Exception as e:  # noqa: BLE001  (one broken mod never breaks the list: it shows, and can be removed)
            rows += _broken_rows(data, unit, e)
    _save_dll_cache(data)
    _check_bepinex(rows, data, game)
    seen = {}
    for r in rows:                                     # one GUID in two places: the ids stay apart
        n = seen.get(r['id'].lower(), 0) + 1
        seen[r['id'].lower()] = n
        if n > 1:
            r['id'] += f'#{n}'
    for r in rows:
        # the package dependencies its manifest.json names ("Author-Name-1.2.3"), BepInEx itself left out: information
        r['packages'] = [d for d in r.get('ts_deps') or [] if not d.lower().startswith('bepinex-')][:50]
        for k in ('deps', 'soft', 'processes', 'incompatible', 'first_game', 'unreadable', 'ts_deps'):
            r.pop(k, None)
    q = _quest(data)
    if q['order']:
        rows += _quest_rows(data, game, importer(), q)
    rows = [_clean_tree(r) for r in rows]
    # a mod that updates from its GitHub repository: "update" (modupdate.py; the release notes keep their lines)
    try:
        import modupdate
        modupdate.annotate(data, rows)
    except Exception:  # noqa: BLE001  (the list shows without it)
        pass
    return rows


def find(data, ident, rows=None):
    """the row an id names: "bepinex:<guid>", "quest:<id>", or the part after the colon when only one row has it"""
    rows = list_mods(data) if rows is None else rows
    ident = str(ident or '').strip()
    for r in rows:
        if r['id'] == ident:
            return r
    low = ident.lower()
    hits = [r for r in rows if r['id'].lower() == low or r['id'].split(':', 1)[1].lower() == low]
    if len(hits) == 1:
        return hits[0]
    if len(hits) > 1:
        raise Refuse(T('id_ambiguous', id=ident, choices=T('or').join(h['id'] for h in hits)))
    raise Refuse(T('id_unknown', id=ident))


def _unit_of(data, row):
    for u in _units(data):
        if unit_group(u) == row['group']:
            return u
    raise Refuse(T('mod_gone', name=row['name']))


def counts(rows):
    return {'count': len(rows), 'enabled': sum(1 for r in rows if r['enabled']),
            'bepinex': sum(1 for r in rows if r['kind'] == 'bepinex'),
            'quest': sum(1 for r in rows if r['kind'] == 'quest'),
            'problems': sum(1 for r in rows if r['problems'])}


def view(data, rows=None):
    """the "mods" block of gui.py status (and of every mods command): mods.view's on, folder, version, and the mods
    folder, the counts, whether Quest mods are available, and pending: the enabled Quest mods must be compiled before
    the next start (the window does that before Play, with a progress page)"""
    v = M.view(data)
    v['root'] = root(data)
    try:
        rows = list_mods(data) if rows is None else rows
        v.update(counts(rows))
        import modupdate
        v['updates'] = modupdate.summary(data, rows)
    except Exception:  # noqa: BLE001  (the window still opens)
        v.update(count=None)
    v['quest_available'] = importer() is not None
    try:
        v['pending'] = pending(data)
    except Exception:  # noqa: BLE001
        v['pending'] = False
    return v


def pending(data, game=None):
    """the enabled Quest mods must be compiled before the next start (not only placed: that is quick)"""
    game = game or game_dir(data)
    q = _quest(data)
    if not enabled_quest(q) or not master_on(data) or not built(game):
        return False
    imp = importer()
    if imp is None:
        return False
    comp = q['compiled']
    if comp.get('key') != quest_set_key(data, game, imp, q):
        return True
    return not all(os.path.isfile(os.path.join(compiled_dir(data), m)) for m in comp.get('modules') or [])


# ------------------------------------------------------------------------------------------------- what a file is
def what(path):
    """what a dropped file is, for the window: {'path', 'kind': release | bepinex | quest | pack | game | other | missing,
    'text': a sentence}. Reads only names (a zip's list of files)."""
    base = os.path.basename(path.rstrip('\\/'))
    if not os.path.isfile(path):
        return {'path': path, 'kind': 'missing' if not os.path.isdir(path) else 'other',
                'text': T('what_not_file', file=base)}
    low = base.lower()
    if low == PACK_FILE:
        return {'path': path, 'kind': 'pack', 'text': T('what_pack', file=base)}
    if GAME_HDOG.match(base):
        return {'path': path, 'kind': 'game', 'text': T('what_game', file=base)}
    if low.endswith(QUEST_EXT):
        return {'path': path, 'kind': 'quest', 'text': T('what_quest', file=base)}
    if low.endswith('.dll'):
        return {'path': path, 'kind': 'bepinex', 'text': T('what_plugin', file=base)}
    if low.endswith('.zip'):
        try:
            with _open_zip(path, base, MAX_FILES_LOOK, MAX_CD_LOOK) as z:
                names = [n.replace('\\', '/') for n in z.namelist()]
        except (Refuse, OSError):
            return {'path': path, 'kind': 'other', 'text': T('what_bad_zip', file=base)}
        tails = {n.lower().split('/', 1)[-1] if n.count('/') else n.lower() for n in names}
        flat = {n.lower() for n in names}
        if ('retubed.exe' in flat or 'retubed.exe' in tails) and ('app/release.json' in flat or 'app/release.json' in tails):
            return {'path': path, 'kind': 'release', 'text': T('what_release', file=base)}
        if any(n.lower().endswith('.dll') for n in names):
            return {'path': path, 'kind': 'bepinex', 'text': T('what_bepinex_zip', file=base)}
        if any(n.lower().endswith(QUEST_EXT) for n in names):
            return {'path': path, 'kind': 'quest', 'text': T('what_quest_zip', file=base)}
        return {'path': path, 'kind': 'other', 'text': T('what_other_zip', file=base)}
    return {'path': path, 'kind': 'other', 'text': T('what_other', file=base)}


# ------------------------------------------------------------------------------------------------- installing
def _vtext(v):
    return f'v{v}' if v else ''


def _named(name, v):
    return f'{name} {_vtext(v)}'.strip()


def install(data, path, progress=None):
    """Install one file: a .dll (a BepInEx plugin or patcher), a .zip (a Thunderstore package, a plain zip of DLLs, a
    BepInEx folder layout, or Quest mods), an .h3mod or a .hdog (Quest mods). An installed mod with the same id (a
    plugin GUID, or a Quest mod id) is replaced, and that is said.
    -> {'ok': bool, 'ids': [row ids installed], 'lines': [sentences]}; never raises for a file it refuses."""
    base = os.path.basename(str(path).rstrip('\\/'))
    try:
        if os.path.isdir(path):
            raise Refuse(T('refuse_folder', file=base))
        if not os.path.isfile(path):
            raise Refuse(T('refuse_missing', path=path))
        low = base.lower()
        if low.endswith(QUEST_EXT):
            got = [_install_quest(data, path, base, progress)]
        elif low.endswith('.dll'):
            got = [_install_dll(data, path, base)]
        elif low.endswith('.zip'):
            got = _install_zip(data, path, base, progress)
        else:
            raise Refuse(T('refuse_not_a_mod', file=base))
    except Refuse as e:
        return {'ok': False, 'ids': [], 'lines': [clean(str(e), 1000)]}
    except OSError as e:
        return {'ok': False, 'ids': [], 'lines': [T('refuse_in_use', file=base, why=e.strerror or str(e))]}
    except Exception as e:  # noqa: BLE001  (a damaged zip, an odd compression, a bad CRC ...: this file only)
        return {'ok': False, 'ids': [], 'lines': [T('refuse_damaged', file=base, error=e.__class__.__name__)]}
    finally:
        shutil.rmtree(os.path.join(root(data), '.install'), ignore_errors=True)
    return {'ok': True, 'ids': [i for i, _ in got], 'lines': [clean(s, 1000) for _, s in got]}


# ---- Quest
def _install_quest(data, path, base, progress=None, shown=None):
    shown = shown or base
    imp = importer()
    if base.lower() == PACK_FILE:
        raise Refuse(T('refuse_pack', file=shown))
    if GAME_HDOG.match(base):
        raise Refuse(T('refuse_game_part', file=shown))
    if imp is None:
        raise Refuse(T('refuse_quest_unavailable', file=shown))
    size = os.path.getsize(path)
    if size > MAX_QUEST:
        raise Refuse(T('refuse_quest_too_large', file=shown, gb=MAX_QUEST >> 30))
    info = _inspect(imp, path)
    kind = info.get('kind')
    if kind == 'h3vr1-sideloader':
        raise Refuse(T('refuse_sideloader', file=shown))
    if kind not in ('h3mod', 'hdog') or not info.get('ok'):
        why = ' '.join(_problems(info)[:2])
        raise Refuse(T('refuse_not_quest', file=shown, why=why).strip())
    ext = '.hdog' if kind == 'hdog' else '.h3mod'
    mid = clean(info.get('id') or os.path.splitext(base)[0], 100) or clean(os.path.splitext(base)[0], 100) or 'mod'
    q = _quest(data)
    old = q['mods'].get(mid) if isinstance(q['mods'].get(mid), dict) else None
    if old and (old.get('kind') or 'h3mod') != kind:
        raise Refuse(T('refuse_same_id_kind', file=shown, name=old.get('name') or mid, id=mid))
    taken = {str(r.get('file', '')).lower() for k, r in q['mods'].items() if k != mid and isinstance(r, dict)}
    fname = key_from(mid) + ext
    n = 2
    while fname.lower() in taken:
        fname = f'{key_from(mid)}_{n}{ext}'
        n += 1
    os.makedirs(quest_dir(data), exist_ok=True)
    dst = os.path.join(quest_dir(data), fname)
    part = dst + '.part'
    h = hashlib.sha256()
    done = 0
    with open(path, 'rb') as src, open(part, 'wb') as out:
        while True:
            b = src.read(1 << 20)
            if not b:
                break
            out.write(b)
            h.update(b)
            done += len(b)
            if progress:
                progress(done, size)
    os.replace(part, dst)
    if old and old.get('file') and old['file'] != fname and safe_part(old['file']):
        try:
            os.remove(os.path.join(quest_dir(data), old['file']))
        except OSError:
            pass
    st = os.stat(dst)
    version = info.get('version')
    version = str(version) if version not in (None, '') else None
    defs = adapt_options(info)
    have = {o['id'] for o in defs}
    kept = chosen_options(old) if old else [o['id'] for o in defs if o['default']]
    dropped = [o['name'] for o in (old or {}).get('option_defs') or [] if o['id'] in kept and o['id'] not in have]
    rec = {'file': fname, 'kind': kind, 'name': clean(info.get('name') or mid, 120), 'version': clean(version, 40),
           'option_defs': defs, 'options': [x for x in kept if x in have],
           'author': clean(info.get('author') or '', 120), 'description': clean(info.get('description') or '', 1000),
           'format': info.get('format'), 'game_build': info.get('game_build'), 'source': base,
           'sha256': h.hexdigest(), 'size': st.st_size, 'mtime': st.st_mtime_ns, 'installed': today(),
           'enabled': old.get('enabled', True) if old else True}
    q['mods'][mid] = rec
    if mid not in q['order']:
        q['order'].append(mid)
    q['checks'].pop(mid, None)
    game = game_dir(data)
    if built(game):
        chk = _check(imp, dst, game)
        chk['key'] = content_key(game, imp) + '/' + rec['sha256']
        q['checks'][mid] = chk
    _save(data, quest=q)
    if old and clean(old.get('name') or mid, 120) != rec['name']:
        # another mod's name with the same id: the Quest manager keeps one copy per id too, so it replaces it; said in full
        text = T('replaced_other', old=_named(old.get('name') or mid, old.get('version')), new=_named(rec['name'], version),
                 id=mid)
        if not rec['enabled']:
            text += T('stays_off')
    elif old:
        same = old.get('version') == version
        if same and old.get('sha256') == rec['sha256']:
            text = T('reinstalled', name=_named(rec['name'], version))
        elif old.get('version') and version and not same:
            text = T('updated_from_to', name=rec['name'], old=_vtext(old.get('version')), new=_vtext(version))
        else:
            text = T('updated', name=rec['name'])
        if not rec['enabled']:
            text += T('stays_off')
        if dropped:
            text += T('options_dropped', names=T('and').join(dropped))
    else:
        text = T('installed', name=_named(rec['name'], version))
    return 'quest:' + mid, text


# ---- BepInEx
def _incoming(stage):
    """the plugins of what is staged: [(guid, name, version)] and the first plugin's info"""
    out = []
    for sub in SUBS:
        for p in _dlls(os.path.join(stage, sub)):
            for pl in read_dll(p)['plugins']:
                out.append(pl)
    return out


def _replaced(data, guids, key):
    """the installed units the new one replaces: the same plugin GUID, or the same package key"""
    hit = []
    for u in _units(data):
        if u['key'] and key and u['key'].lower() == key.lower() and not u['hand']:
            hit.append(u)
            continue
        for _, _, path, _ in u['entries']:
            if any(pl['guid'] in guids for p in _dlls(path) for pl in read_dll_cached(p)['plugins']):
                hit.append(u)
                break
    return hit


def _free_key(data, want, ignore=(), active=True):
    """a key no other unit uses, and whose folders are free in disabled (and, active: in plugins and patchers)"""
    recs = {k.lower() for k in _recs(data)} - {k.lower() for k in ignore}
    k, n = want, 2
    while (k.lower() in recs or (active and any(os.path.lexists(os.path.join(bep(data), s, k)) for s in SUBS)) or
           os.path.lexists(os.path.join(disabled_dir(data), k))):
        k = f'{want}_{n}'
        n += 1
    return k


def _remove_unit(data, unit):
    for _, _, path, _ in unit['entries']:
        if os.path.isdir(path) and not os.path.islink(path):
            shutil.rmtree(path)
        elif os.path.lexists(path):
            os.remove(path)
    if unit['key']:
        shutil.rmtree(os.path.join(disabled_dir(data), unit['key']), ignore_errors=True)


def _commit(data, stage, key, rec, enabled, replace):
    """the staged package into place (into disabled when it is to be off), the units it replaces removed first"""
    recs = _recs(data)
    for u in replace:
        _remove_unit(data, u)
        if u['key']:
            recs.pop(u['key'], None)
    key = _free_key(data, key, ignore=[u['key'] for u in replace if u['key']])
    entries = []
    for sub in SUBS:
        src = os.path.join(stage, sub)
        if not os.path.isdir(src) or not os.listdir(src):
            continue
        dst = os.path.join(bep(data), sub, key) if enabled else os.path.join(disabled_dir(data), key, sub, key)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        os.replace(src, dst)
        entries.append([sub, key])
    added = []
    cfg = os.path.join(stage, 'config')
    if os.path.isdir(cfg):
        for f in _files(cfg):
            rel = os.path.relpath(f, cfg)
            if rel.replace(os.sep, '/').lower() == 'bepinex.cfg':
                continue                               # BepInEx's own settings are the player's
            dst = os.path.join(bep(data), 'config', rel)
            if not os.path.exists(dst):
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(f, dst)
                added.append(rel.replace(os.sep, '/'))
    for sub in SUBS + ('config',):
        os.makedirs(os.path.join(bep(data), sub), exist_ok=True)
    recs[key] = dict(rec, entries=entries, installed=today(), origin='install', configs=added)
    _save(data, bepinex_mods=recs)
    return key


def _say_install(name, version, replace_rows, enabled):
    if replace_rows:
        old = replace_rows[0]
        if old['version'] == version:
            text = T('reinstalled', name=_named(name, version))
        elif old['version'] and version:
            text = T('updated_from_to', name=name, old=_vtext(old['version']), new=_vtext(version))
        else:
            text = T('updated', name=_named(name, version))
        if not enabled:
            text += T('stays_off')
        return text
    return T('installed', name=_named(name, version))


def _install_staged(data, stage, key, rec, source):
    """what is staged in stage\\plugins, stage\\patchers, stage\\config -> (row id, sentence)"""
    plugins = _incoming(stage)
    guids = {p['guid'] for p in plugins}
    if not any(_dlls(os.path.join(stage, s), 1) for s in SUBS):
        raise Refuse(T('refuse_zip_no_mod', file=source))
    replace = _replaced(data, guids, key)
    rows_before = [r for r in list_mods(data) if r['kind'] == 'bepinex' and
                   any(r['group'] == unit_group(u) for u in replace)]
    enabled = all(r['enabled'] for r in rows_before) if rows_before else True
    first = plugins[0] if plugins else None
    name = rec.get('name') or (first['name'] if first else key)
    version = (first['version'] if first and len(plugins) == 1 else None) or rec.get('version')
    old = next((r for r in rows_before if first and r.get('guid') == first['guid']), rows_before[0] if rows_before else None)
    key = _commit(data, stage, key, dict(rec, name=name, version=version), enabled, replace)
    rid = 'bepinex:' + (first['guid'] if first else key)
    shown = name if len(plugins) <= 1 else ', '.join(p['name'] for p in plugins[:3])
    if old and clean(old['name'], 120) not in (clean(name, 120), clean(shown, 120)):
        # a plugin with the same id (GUID) under another name: it replaces it, as BepInEx would load only one; said in full
        text = T('replaced_other', old=_named(old['name'], old['version']), new=_named(shown, version),
                 id=first['guid'] if first else key)
        return rid, text + (T('stays_off') if not enabled else '')
    return rid, _say_install(shown, version, [old] if old else [], enabled)


def _stage(data):
    s = os.path.join(root(data), '.install', uuid.uuid4().hex[:12])
    os.makedirs(s)
    return s


def _install_dll(data, path, base):
    low = base.lower()
    if low in CORE_DLLS or low in BEPINEX_OWN:
        raise Refuse(T('refuse_bepinex_dll', file=base))
    if low in GAME_FILES:
        raise Refuse(T('refuse_game_dll', file=base))
    if os.path.getsize(path) > MAX_ONE:
        raise Refuse(T('refuse_dll_too_large', file=base))
    info = read_dll(path)
    if not info['managed']:
        raise Refuse(T('refuse_not_dotnet', file=base))
    stage = _stage(data)
    sub = 'patchers' if info['patcher'] and not info['plugins'] else 'plugins'
    os.makedirs(os.path.join(stage, sub))
    shutil.copyfile(path, os.path.join(stage, sub, base))
    first = info['plugins'][0] if info['plugins'] else None
    stem = os.path.splitext(base)[0]
    rec = {'name': first['name'] if first and len(info['plugins']) == 1 else _display(info['title'] or stem),
           'version': None, 'description': info['description'], 'author': info['company'], 'source': base}
    return _install_staged(data, stage, key_from(stem), rec, base)


def zip_directory(path):
    """(entries, central directory size) from a zip's end record (zip64 too), read before zipfile builds an entry
    for every one; None when there is no end record"""
    size = os.path.getsize(path)
    with open(path, 'rb') as f:
        n = min(size, 65536 + 22)
        f.seek(size - n)
        tail = f.read(n)
        i = tail.rfind(b'PK\x05\x06')
        if i < 0 or i + 22 > len(tail):
            return None
        entries, cd = struct.unpack_from('<H', tail, i + 10)[0], struct.unpack_from('<I', tail, i + 12)[0]
        if (entries == 0xFFFF or cd == 0xFFFFFFFF) and i >= 20 and tail[i - 20:i - 16] == b'PK\x06\x07':
            at = struct.unpack_from('<Q', tail, i - 20 + 8)[0]
            if at + 56 <= size:
                f.seek(at)
                rec = f.read(56)
                if rec[:4] == b'PK\x06\x06':
                    entries, cd = struct.unpack_from('<QQ', rec, 32)
    return entries, cd


def _open_zip(path, base, max_files=MAX_FILES, max_cd=MAX_CD):
    """an untrusted zip, opened only when its size and directory are within the limits; Refuse otherwise"""
    if os.path.getsize(path) > MAX_ZIP:
        raise Refuse(T('refuse_zip_size', file=base, gb=MAX_ZIP >> 30))
    d = zip_directory(path)
    if d is None:
        raise Refuse(T('refuse_zip_unreadable', file=base))
    if d[0] > max_files or d[1] > max_cd:
        raise Refuse(T('refuse_zip_too_many', file=base, count=f'{max_files:,}'))
    try:
        return zipfile.ZipFile(path)
    except (zipfile.BadZipFile, ValueError, OSError, EOFError, struct.error):
        raise Refuse(T('refuse_zip_unreadable', file=base))


def _zip_entries(z, base):
    """the files of an untrusted zip, checked: [(parts, info)]; Refuse when anything is not as it must be"""
    infos = z.infolist()
    if len(infos) > MAX_FILES:
        raise Refuse(T('refuse_zip_too_many', file=base, count=f'{MAX_FILES:,}'))
    out, total, seen = [], 0, set()
    for info in infos:
        name = info.filename.replace('\\', '/')
        if info.is_dir() or name.endswith('/'):
            continue
        mode = (info.external_attr >> 16) & 0o170000
        if mode == stat.S_IFLNK:
            raise Refuse(T('refuse_zip_link', file=base, name=name))
        if info.flag_bits & 0x1:
            raise Refuse(T('refuse_zip_password', file=base))
        parts = [p for p in name.split('/') if p not in ('', '.')]
        if name.startswith('/') or not parts or not all(safe_part(p) for p in parts) or len(name) > MAX_PATH_IN_MOD:
            raise Refuse(T('refuse_zip_bad_name', file=base, name=name[:80]))
        low = '/'.join(parts).lower()
        if low in seen:
            raise Refuse(T('refuse_zip_twice', file=base, name=name[:80]))
        seen.add(low)
        if info.file_size > MAX_ONE:
            raise Refuse(T('refuse_zip_file_too_large', file=base, mb=MAX_ONE >> 20, name=name[:80]))
        total += info.file_size
        if total > MAX_TOTAL:
            raise Refuse(T('refuse_zip_too_large', file=base, gb=MAX_TOTAL >> 30))
        out.append((parts, info))
    return out


def _strip_top(entries):
    """a zip whose files are all in one folder (as zips often are): that folder taken away, unless it is a folder of
    BepInEx's own layout"""
    for _ in range(2):
        tops = {p[0].lower() for p, _ in entries}
        if len(tops) != 1 or any(len(p) < 2 for p, _ in entries):
            break
        if next(iter(tops)) in ('bepinex', 'plugins', 'patchers', 'config'):
            break
        entries = [(p[1:], i) for p, i in entries]
    return entries


def _not_game(entries, base):
    """a zip that would put files beside the game program, or into its own folders: refused"""
    for p, _ in entries:
        first = p[0].lower()
        if first in GAME_FILES or first.endswith('_data') or first == 'monobleedingedge':
            raise Refuse(T('refuse_zip_game_files', file=base, name=p[0]))


def _plan(entries, base):
    """where each file of a BepInEx zip goes: [(sub, parts, info)] with sub plugins | patchers | config | meta"""
    roots = {p[0].lower() for p, _ in entries if len(p) > 1}
    tops = {p[0].lower() for p, _ in entries if len(p) == 1}
    if 'bepinex' in roots and any(p[0].lower() == 'bepinex' and len(p) > 1 and p[1].lower() == 'core' for p, _ in entries) \
            or tops & BEPINEX_OWN:
        raise Refuse(T('refuse_zip_bepinex', file=base))
    _not_game(entries, base)
    plan = []
    layout = 'bepinex' in roots or roots & {'plugins', 'patchers', 'config'}
    for parts, info in entries:
        first = parts[0].lower()
        if layout and first == 'bepinex' and len(parts) > 1:
            sub, rest = parts[1].lower(), parts[2:]
            if sub not in ('plugins', 'patchers', 'config') or not rest:
                raise Refuse(T('refuse_zip_bepinex_folder', file=base, folder=parts[1]))
            plan.append((sub, rest, info))
        elif layout and first in ('plugins', 'patchers', 'config') and len(parts) > 1:
            plan.append((first, parts[1:], info))
        elif len(parts) == 1 and first in META_FILES:
            plan.append(('meta', parts, info))
        else:
            plan.append(('plugins', parts, info))
    return plan


def _extract(z, info, dst):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    left = info.file_size
    with z.open(info) as src, open(dst, 'wb') as out:
        while True:
            b = src.read(min(1 << 20, left + 1))
            if not b:
                break
            left -= len(b)
            if left < 0:
                raise Refuse(T('refuse_zip_grows'))
            out.write(b)


def _install_zip(data, path, base, progress=None):
    got = stage_zip(data, path, base, progress)
    if got[0] == 'quest':
        return got[1]
    _, stage, key, rec = got
    rid, text = _install_staged(data, stage, key, rec, base)
    # a manifest's "retubed": the oldest RETUBED the mod is made for. A hand install says so and goes ahead: the
    # player chose this file, and it may work in part (an update from GitHub waits instead, modupdate.py)
    if needs_retubed(rec):
        text += T('install_needs_retubed', version=rec['retubed'])
    return [(rid, text)]


RETUBED_VERSION_RX = re.compile(r'^\d{1,9}\.\d{1,9}\.\d{1,9}$')


def retubed_version():
    """the version of the RETUBED release this runs in (app\\release.json), or None in a source tree"""
    try:
        with open(os.path.join(HERE, '..', '..', '..', 'release.json'), encoding='utf-8') as f:
            v = json.load(f).get('version')
        return v if isinstance(v, str) and v.strip() else None
    except (OSError, ValueError, AttributeError):
        return None


def needs_retubed(man):
    """the manifest's "retubed" (x.y.z) when it is newer than this RETUBED, else None (none given, not x.y.z, or this
    RETUBED's version unknown)"""
    want = man.get('retubed') if isinstance(man, dict) else None
    have = retubed_version()
    if not isinstance(want, str) or not RETUBED_VERSION_RX.match(want) or not have:
        return None
    return want if version_tuple(want) > version_tuple(have) else None


def stage_zip(data, path, base, progress=None, quest=True):
    """An untrusted zip through every check of an install, unpacked into a staging folder under <data>\\mods\\.install
    -> ('bepinex', stage, key, rec), or ('quest', [(row id, sentence)]) when it held Quest mods (installed then; with
    quest=False, as modupdate.py asks, a zip without a BepInEx mod is refused instead). Raises Refuse."""
    z = _open_zip(path, base)
    with z:
        entries = _zip_entries(z, base)
        kinds = what(path)['kind']
        if kinds == 'release':
            raise Refuse(T('refuse_zip_release', file=base))
        _not_game(entries, base)
        entries = _strip_top(entries)
        dlls = [p for p, _ in entries if p[-1].lower().endswith('.dll')]
        quest_files = [(p, i) for p, i in entries if p[-1].lower().endswith(QUEST_EXT)]
        if quest_files and not dlls and quest:
            return 'quest', _install_quest_zip(data, z, quest_files, base, progress)
        if not dlls:
            raise Refuse(T('refuse_zip_no_mod', file=base))
        plan = _plan(entries, base)
        stage = _stage(data)
        total = sum(i.file_size for _, _, i in plan) or 1
        done = 0
        for sub, parts, info in plan:
            _extract(z, info, os.path.join(stage, 'plugins' if sub == 'meta' else sub, *parts))
            done += info.file_size
            if progress:
                progress(done, total)
    man = read_manifest(os.path.join(stage, 'plugins', 'manifest.json'))
    # a loose zip of DLLs: patchers go where BepInEx's preloader looks for them
    if not any(sub in ('patchers', 'config') for sub, _, _ in plan) and not man:
        for p in _dlls(os.path.join(stage, 'plugins')):
            info = read_dll(p)
            if info['patcher'] and not info['plugins']:
                dst = os.path.join(stage, 'patchers', os.path.relpath(p, os.path.join(stage, 'plugins')))
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                os.replace(p, dst)
    stem = os.path.splitext(base)[0]
    stem = re.sub(r' \(\d+\)$', '', stem)                 # "Mod (1).zip": a second download of the same file
    m = THUNDERSTORE_NAME.match(stem)
    author = m.group('author') if m else ''
    tname = str(man.get('name') or (m.group('name') if m else '') or '')
    key = key_from(f'{author}-{tname}' if author and tname else tname or re.sub(r'[-_ ]v?\d+(\.\d+)+$', '', stem))
    rec = {'name': clean(_display(tname), 120) or None,
           'version': clean(man.get('version_number') or (m.group('version') if m else ''), 40) or None,
           'description': clean(man.get('description') or '', 500), 'author': clean(_display(author), 120),
           'source': clean(base, 200), 'deps': [clean(d, 200) for d in man.get('dependencies') or [] if isinstance(d, str)][:50]
           if isinstance(man.get('dependencies'), list) else []}
    if needs_retubed(man):
        rec['retubed'] = man['retubed']
    return 'bepinex', stage, key, rec


def _install_quest_zip(data, z, quest, base, progress):
    stage = _stage(data)
    out = []
    for parts, info in quest:
        dst = os.path.join(stage, parts[-1])
        if os.path.exists(dst):
            raise Refuse(T('refuse_zip_two_quest', file=base, name=parts[-1]))
        _extract(z, info, dst)
    for parts, _ in quest:
        out.append(_install_quest(data, os.path.join(stage, parts[-1]), parts[-1], progress,
                                  shown=T('in_zip', name=parts[-1], file=base)))
    return out


# ------------------------------------------------------------------------------------------------- on, off, removed
def _move(src, dst):
    if os.path.lexists(dst):
        raise Refuse(T('in_the_way', name=os.path.basename(dst), folder=os.path.dirname(dst)))
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    os.replace(src, dst)


def set_enabled(data, ident, on):
    """turn one mod on or off -> {'ok', 'id', 'line'}. A BepInEx mod's files are moved between plugins/patchers and
    disabled\\<key> (the mods in one file or package go together, and the line says so); a Quest mod's flag changes
    (it is compiled with the others before the next start). Raises Refuse."""
    row = find(data, ident)
    if row['kind'] == 'quest':
        mid = row['id'].split(':', 1)[1]
        q = _quest(data)
        q['mods'][mid]['enabled'] = bool(on)
        _save(data, quest=q)
        return {'ok': True, 'id': row['id'], 'line': T('mod_on' if on else 'mod_off', name=row['name'])}
    unit = _unit_of(data, row)
    key = unit['key']
    recs = _recs(data)
    where = [p for _, _, path, _ in unit['entries'] for p in _dlls(path) if row['shares'] and read_dll_cached(p)['plugins']]
    try:
        if not key:                                   # put in by hand: kept in the state from now on
            sub, name = unit['entries'][0][:2]
            key = _free_key(data, key_from(os.path.splitext(name)[0] if name.lower().endswith('.dll') else name),
                            active=False)
            recs[key] = {'entries': [[sub, name]], 'origin': 'hand', 'installed': row['installed'], 'name': row['name']}
        moved = []
        for sub, name, path, active in unit['entries']:
            if active == bool(on):
                continue
            dst = (os.path.join(bep(data), sub, name) if on else os.path.join(disabled_dir(data), key, sub, name))
            _move(path, dst)
            moved.append(dst)
        if on:
            try:
                os.rmdir(os.path.join(disabled_dir(data), key, 'plugins'))
            except OSError:
                pass
            for d in (os.path.join(disabled_dir(data), key, 'patchers'), os.path.join(disabled_dir(data), key)):
                try:
                    os.rmdir(d)
                except OSError:
                    pass
    except PermissionError:
        raise Refuse(T('in_use_on' if on else 'in_use_off', name=row['name']))
    _save(data, bepinex_mods=recs)
    line = T('mod_on' if on else 'mod_off', name=row['name'])
    if row['shares']:
        line = T(('shared_file_' if len(where) == 1 else 'shared_package_') + ('on' if on else 'off'),
                 names=T('and').join([row['name']] + row['shares'][:3]))
    return {'ok': True, 'id': row['id'], 'line': line}


def move(data, ident, direction):
    """a Quest mod one place up or down in the load order (later mods win when two change the same thing)
    -> {'ok', 'id', 'line'}. Raises Refuse."""
    row = find(data, ident)
    if row['kind'] != 'quest':
        raise Refuse(T('no_order'))
    mid = row['id'].split(':', 1)[1]
    q = _quest(data)
    order = [x for x in q['order'] if x in q['mods']]
    listed = [r['id'].split(':', 1)[1] for r in list_mods(data) if r['kind'] == 'quest']
    i = listed.index(mid)
    j = i - 1 if direction == 'up' else i + 1
    if j < 0 or j >= len(listed):
        return {'ok': True, 'id': row['id'], 'line': T('at_top' if direction == 'up' else 'at_bottom', name=row['name'])}
    a, b = order.index(listed[i]), order.index(listed[j])
    order[a], order[b] = order[b], order[a]
    q['order'] = order
    _save(data, quest=q)
    return {'ok': True, 'id': row['id'], 'line': T('moved_up' if direction == 'up' else 'moved_down', name=row['name'])}


def set_option(data, ident, option, on):
    """turn one option of a Quest mod on or off (kept per mod, across turning it off and on and across updates);
    turning one on turns the mod on too, as on the Quest -> {'ok', 'id', 'line'}. Raises Refuse."""
    row = find(data, ident)
    if row['kind'] != 'quest':
        raise Refuse(T('no_options'))
    mid = row['id'].split(':', 1)[1]
    q = _quest(data)
    rec = q['mods'][mid]
    o = next((x for x in row['options'] if x['id'] == option), None) or \
        next((x for x in row['options'] if x['name'].lower() == str(option).lower()), None)
    if o is None:
        raise Refuse(T('option_unknown', option=option, name=row['name']))
    if on and not o['available']:
        raise Refuse(T('option_unavailable', option=o['name'], name=row['name'], why=o['why']))
    have = chosen_options(rec)
    rec['options'] = (have + [o['id']] if o['id'] not in have else have) if on else [x for x in have if x != o['id']]
    turned = bool(on) and not rec.get('enabled')
    if turned:
        rec['enabled'] = True
    _save(data, quest=q)
    key = 'option_on_mod_on' if turned else 'option_on' if on else 'option_off'
    return {'ok': True, 'id': row['id'], 'line': T(key, option=o['name'], name=row['name'])}


# ------------------------------------------------------------------------------------------------- a plugin's settings
# BepInEx\config\<GUID>.cfg, as BepInEx writes it at the plugin's first start (bepcfg.py reads and writes it). The file
# is the mod's text: what is shown is cleaned and capped, and nothing in it can stop the page.
MAX_SETTINGS_BYTES = 1 << 20         # a settings file larger than this is not shown
MAX_SETTINGS = 200                   # entries shown from one file
MAX_SETTING_VALUE = 2000             # characters: a longer value is shown cut short and cannot be edited here
MAX_DESC_LINES = 12                  # lines of one description
MAX_CHOICES = 100                    # values of one drop-down


def settings_path(data, guid):
    """BepInEx\\config\\<GUID>.cfg, or None for a GUID that cannot be a file name"""
    g = str(guid or '')
    if not g or len(g) > 200 or g != g.strip() or g.endswith('.') or g in ('.', '..') or RESERVED.match(g) or \
            any(c in '<>:"/\\|?*' or ord(c) < 32 for c in g):
        return None
    return os.path.join(bep(data), 'config', g + '.cfg')


def _reparse(st):
    """a link, a junction, or another reparse point"""
    return stat.S_ISLNK(st.st_mode) or bool(getattr(st, 'st_file_attributes', 0) & 0x400)   # FILE_ATTRIBUTE_REPARSE_POINT


def own_settings_file(data, guid):
    """the plugin's settings file, the one file an uninstall may delete with it ("Keep settings" unticked), or None.
    Only one regular file directly inside BepInEx\\config: settings_path refuses a GUID that cannot be a file name,
    and a link (or a config folder that is one), a folder, BepInEx.cfg (by any name: letter case, a short name, a hard
    link), or a file whose real place is not that folder is never named here"""
    path = settings_path(data, guid)
    if not path:
        return None
    cfg = os.path.dirname(path)
    own = os.path.join(cfg, 'BepInEx.cfg')
    try:
        if _reparse(os.lstat(cfg)):
            return None
        st = os.lstat(path)
        if not stat.S_ISREG(st.st_mode) or _reparse(st):
            return None
        real = os.path.realpath(path)
        if os.path.normcase(os.path.dirname(real)) != os.path.normcase(os.path.realpath(cfg)):
            return None
        if 'bepinex.cfg' in (os.path.basename(path).lower(), os.path.basename(real).lower()):
            return None
        if os.path.lexists(own) and os.path.samefile(path, own):
            return None
    except (OSError, ValueError):
        return None
    return path


def _drop_settings(data, rows):
    """the settings files of the plugins just uninstalled deleted -> how many; one that is not there is no error.
    Raises OSError when one could not be deleted."""
    gone = 0
    for r in rows:
        path = own_settings_file(data, r.get('guid'))
        if not path:
            continue
        try:
            os.remove(path)
            gone += 1
        except FileNotFoundError:
            pass
    return gone


def _plugin_row(data, ident):
    row = find(data, ident)
    if row['kind'] != 'bepinex' or row.get('type') != 'plugin' or not row.get('guid'):
        raise Refuse(T('settings_not_plugin'))
    return row


def _read_settings(path):
    """(bom, text) of a settings file; None when there is none; raises Refuse when it is too large or unreadable"""
    try:
        if not os.path.isfile(path):
            return None
        with open(path, 'rb') as f:
            blob = f.read(MAX_SETTINGS_BYTES + 1)
    except OSError:
        raise Refuse(T('settings_unreadable'))
    if len(blob) > MAX_SETTINGS_BYTES:
        raise Refuse(T('settings_too_large'))
    return bepcfg.decode(blob)


def _clean_value(s, cap=MAX_SETTING_VALUE):
    """a value for an edit box: control and format characters out, spaces kept, at most cap characters"""
    out = ''.join(c for c in str(s)[:cap * 2] if unicodedata.category(c) not in ('Cc', 'Cf', 'Cs', 'Co', 'Cn', 'Zl', 'Zp'))
    return out[:cap]


def _setting(e):
    """one entry as the window shows it"""
    value = bepcfg.value_of(e)
    default = bepcfg.default_of(e)
    desc = [clean(x, 300) for x in e['description'] if clean(x, 300)][:MAX_DESC_LINES]
    low, high = e['range'] or (None, None)
    choices = []
    if e['kind'] == 'choice':
        choices = [clean(c, 120) for c in e['choices'][:MAX_CHOICES] if clean(c, 120)]
        if not any(c.lower() == value.lower() for c in choices):
            choices.append(_clean_value(value, 120))        # a value written by hand: shown, and kept unless changed
    return {'ref': e['ref'], 'section': clean(e['section'], 120), 'key': clean(e['key'], 120) or '?', 'kind': e['kind'],
            'type': clean(e['type'], 60), 'value': _clean_value(value), 'readonly': len(value) > MAX_SETTING_VALUE,
            'default': None if default is None else _clean_value(default), 'description': '\n'.join(desc)[:1500],
            'choices': choices, 'low': clean(low, 40), 'high': clean(high, 40)}


def settings(data, ident, running=False):
    """the Settings view of a BepInEx plugin -> {'id', 'name', 'version', 'file', 'exists', 'entries' [_setting],
    'message' (instead of the list: no file yet, none in it, cannot be read), 'more' (under the list: not all shown),
    'note' (under the buttons: the game runs), 'can_save'}. Raises Refuse for a row that is not a plugin."""
    row = _plugin_row(data, ident)
    out = {'id': row['id'], 'name': row['name'], 'version': row.get('version'), 'file': '', 'exists': False,
           'entries': [], 'message': '', 'more': '', 'note': T('settings_running') if running else '', 'can_save': False}
    path = settings_path(data, row['guid'])
    if path:
        out['file'] = os.path.relpath(path, root(data))
    try:
        got = _read_settings(path) if path else None
    except Refuse as e:
        out.update(exists=True, message=str(e))
        return out
    if got is None:
        out['message'] = T('settings_none')
        return out
    _, entries = bepcfg.parse(got[1])
    out['exists'] = True
    out['entries'] = [_setting(e) for e in entries[:MAX_SETTINGS]]
    if not entries:
        out['message'] = T('settings_empty')
    if len(entries) > MAX_SETTINGS:
        out['more'] = T('settings_more', count=MAX_SETTINGS)
    out['can_save'] = bool(entries) and not running
    return out


def _invalid_text(e):
    entry, name = e.entry, clean(e.entry['key'], 120)
    if e.reason == 'range':
        low, high = entry['range'] or bepcfg.INT_RANGE.get(entry['type'], ('', ''))
        return T('settings_range', setting=name, low=clean(str(low), 40), high=clean(str(high), 40))
    return T('settings_' + e.reason, setting=name)


def read_changes(blob):
    """what the window sends to save: base64 of UTF-8 JSON, [[ref, value], ...] -> {ref: value}. Raises Refuse."""
    import base64
    try:
        doc = json.loads(base64.b64decode(str(blob).strip(), validate=True).decode('utf-8'))
        if not isinstance(doc, list) or len(doc) > 1000:
            raise ValueError
        out = {}
        for pair in doc:
            ref, value = pair
            if not isinstance(ref, str) or not isinstance(value, str) or len(ref) > 64 or len(value) > 100000:
                raise ValueError
            out[ref] = value
        return out
    except (ValueError, TypeError, UnicodeDecodeError):
        raise Refuse(T('settings_bad_request'))


def save_settings(data, ident, changes, running=False):
    """the changed values written into the plugin's settings file in place (bepcfg.apply: every other byte stays) ->
    {'ok', 'id', 'line', 'written', 'missing'}. Refused while the game runs: BepInEx writes the same file whenever a
    setting changes in the game, and would write over these. Raises Refuse."""
    row = _plugin_row(data, ident)
    if running:
        raise Refuse(T('settings_running'))
    path = settings_path(data, row['guid'])
    got = _read_settings(path) if path else None
    if got is None:
        raise Refuse(T('settings_none'))
    bom, text = got
    try:
        new, written, missing = bepcfg.apply(text, changes)
    except bepcfg.Invalid as e:
        raise Refuse(_invalid_text(e))
    if not written:
        return {'ok': True, 'id': row['id'], 'line': T('settings_unchanged'), 'written': 0, 'missing': len(missing)}
    tmp = path + '.retubed.tmp'
    try:
        with open(tmp, 'wb') as f:
            f.write(bepcfg.encode(bom, new))
        os.replace(tmp, path)
    except OSError as e:
        try:
            os.remove(tmp)
        except OSError:
            pass
        raise Refuse(T('settings_not_saved', why=e.strerror or e.__class__.__name__))
    return {'ok': True, 'id': row['id'], 'line': T('settings_saved', name=row['name']), 'written': len(written),
            'missing': len(missing)}


def uninstall(data, ident, drop_settings=False):
    """delete one mod's files (a BepInEx package or file with every plugin in it; a Quest mod) -> {'ok', 'id', 'line'}.
    BepInEx config files stay (they are the player's settings), unless drop_settings ("Keep settings" unticked): then
    the own settings file of every plugin uninstalled goes too (own_settings_file, nothing else). A Quest mod's options
    always go with it. Raises Refuse (settings_not_removed: the mod is gone, a settings file could not be deleted)."""
    rows = list_mods(data)
    row = find(data, ident, rows)
    if row['kind'] == 'quest':
        mid = row['id'].split(':', 1)[1]
        q = _quest(data)
        rec = q['mods'].pop(mid, None) or {}
        q['order'] = [x for x in q['order'] if x != mid]
        q['checks'].pop(mid, None)
        try:
            if safe_part(rec.get('file', '')):
                os.remove(os.path.join(quest_dir(data), rec['file']))
        except FileNotFoundError:
            pass
        except PermissionError:
            raise Refuse(T('uninstall_in_use_file', name=row['name']))
        _save(data, quest=q)
        return {'ok': True, 'id': row['id'], 'line': T('uninstalled', names=row['name'])}
    unit = _unit_of(data, row)
    try:
        _remove_unit(data, unit)
    except PermissionError:
        raise Refuse(T('uninstall_in_use', name=row['name']))
    if unit['key']:
        recs = _recs(data)
        recs.pop(unit['key'], None)
        _save(data, bepinex_mods=recs)
    names = T('and').join([row['name']] + row['shares'][:3])
    gone = 0
    if drop_settings:
        try:
            gone = _drop_settings(data, [r for r in rows if r['kind'] == 'bepinex' and r['group'] == row['group']])
        except OSError:
            raise Refuse(T('settings_not_removed', names=names))
    key = 'uninstalled' if not gone else 'uninstalled_settings_many' if row['shares'] else 'uninstalled_settings'
    return {'ok': True, 'id': row['id'], 'line': T(key, names=names)}


# ------------------------------------------------------------------------------------------------- before a start
def _same(a, b):
    try:
        if os.path.samefile(a, b):
            return True
        sa, sb = os.stat(a), os.stat(b)
        return sa.st_size == sb.st_size and sa.st_mtime_ns == sb.st_mtime_ns
    except OSError:
        return False


def _place(src, dst):
    tmp = dst + '.retubed-tmp'
    if os.path.lexists(tmp):
        os.remove(tmp)
    try:
        os.link(src, tmp)                    # the same drive: no copy
    except OSError:
        shutil.copy2(src, tmp)
    os.replace(tmp, dst)


def _listdir(p):
    try:
        return os.listdir(p)
    except OSError:
        return []


def module_ok(name):
    """a module name the mod manager may put into the game's content and take out again: a plain .hdog name that is
    not one of the game's own modules or parts, in any letter case"""
    return isinstance(name, str) and bool(MODULE_NAME.match(name)) and safe_part(name) and not GAME_PARTS.match(name)


def _produced(q):
    """the module names a compile of this mod manager made (lower case): the only ones it ever removes"""
    return {str(n).lower() for n in q.get('produced') or [] if module_ok(n)}


def remove_placed(data, game=None, say=None, imp=None):
    """the Quest mod modules this module put into the game's Content are taken out (mods off, or none enabled), with
    the importer's unplace() too when it has one -> how many were removed"""
    say = say or (lambda msg: None)
    st = _state(data)
    q = st.get('quest') if isinstance(st.get('quest'), dict) else None
    placed = (q or {}).get('placed') or {}
    made = _produced(q or {})
    names = []
    for n in placed.get('modules') or []:
        if module_ok(n) and str(n).lower() in made:
            names.append(n)
        else:                                          # never a file of the game's, never one this did not make
            say(f'Quest mods: the record names {str(n)[:80]!r}, which is not a module this made: left alone')
    game = os.path.abspath(game or game_dir(data))
    gone = 0
    if imp is not None and callable(getattr(imp, 'unplace', None)) and os.path.isdir(content_dir(game)):
        try:
            gone = len(imp.unplace(content_dir(game)) or [])
        except Exception as e:  # noqa: BLE001
            say(f'Quest mods: the importer could not take its modules out ({e.__class__.__name__}: {e})')
    if not names:
        if gone:
            say(f'Quest mods: {gone} module file(s) taken out of the game\'s content')
        return gone
    removed, left = gone, []
    if os.path.normcase(placed.get('game') or '') == os.path.normcase(game):
        folder = content_dir(game)
        for n in names:
            p = os.path.join(folder, n)
            try:
                if os.path.lexists(p):
                    os.remove(p)
                    removed += 1
            except OSError as e:
                left.append(n)
                say(f'Quest mods: {n} could not be removed from the game\'s content ({e.__class__.__name__})')
    q = _quest(data)
    q['placed'] = {'game': game, 'modules': left} if left else {}
    _save(data, quest=q)
    if removed:
        say(f'Quest mods: {removed} module file(s) taken out of the game\'s content')
    return removed


def _progress_adapter(progress):
    """h3mod.compile's progress (it calls progress(message, fraction); a percentage or a text alone are taken too)
    -> progress(pct or None, text)"""
    if not progress:
        return None

    def cb(*args, **kw):
        pct, text = None, ''
        for x in list(args) + list(kw.values()):
            if isinstance(x, bool):
                continue
            if isinstance(x, (int, float)):
                pct = x * 100 if 0 <= x <= 1 else x
            elif isinstance(x, str):
                text = x
        try:
            progress(None if pct is None else max(0, min(100, int(pct))), text or T('progress_compiling'))
        except Exception:  # noqa: BLE001
            pass
    return cb


def _compile(imp, data, game, items, out, progress):
    """the importer's compile(), with its cache kept in quest\\cache when it takes cache_dir; never raises"""
    kw = {'progress': _progress_adapter(progress)}
    try:
        if 'cache_dir' in pyinspect.signature(imp.compile).parameters:
            kw['cache_dir'] = cache_dir(data)
    except (TypeError, ValueError):
        pass
    try:
        res = imp.compile(content_dir(game), items, out, **kw)
    except Exception as e:  # noqa: BLE001
        res = {'ok': False, 'modules': [], 'per_mod': {},
               'problems': [T('prepare_failed', error=f'{e.__class__.__name__}: {e}')]}
    return res if isinstance(res, dict) else {}


def _place_own(cdir, folder, modules, before, out):
    """the modules into the game's content by this module (an importer without place()): copied or hard-linked, never
    over a file of the game's own -> the names placed"""
    placed = []
    for m in modules:
        dst = os.path.join(folder, m)
        if not module_ok(m):
            out['problems'].append(T('prepare_module_clash', module=m))
            continue
        if os.path.lexists(dst) and m not in before and not _same(os.path.join(cdir, m), dst):
            out['problems'].append(T('prepare_module_clash', module=m))
            continue
        if not _same(os.path.join(cdir, m), dst):
            os.makedirs(folder, exist_ok=True)
            _place(os.path.join(cdir, m), dst)
            out['placed'] += 1
        placed.append(m)
    for m in before - set(placed):
        p = os.path.join(folder, m)
        if module_ok(m) and os.path.lexists(p):
            os.remove(p)
            out['removed'] += 1
    return placed


def _compile_set(imp, data, game, q, want, key, progress, say):
    """compile the enabled mods into a new quest\\compiled (replacing the old one whole) -> the "compiled" record"""
    cdir = compiled_dir(data)
    new = cdir + '.new'
    shutil.rmtree(new, ignore_errors=True)
    os.makedirs(new)
    paths = [os.path.join(quest_dir(data), q['mods'][mid]['file']) for mid in want]
    say(f'Quest mods: compiling {len(paths)} mod(s) for this game build')
    res = _compile(imp, data, game, [compile_item(p, chosen_options(q['mods'][mid])) for mid, p in zip(want, paths)],
                   new, progress)
    mods = [str(m) for m in res.get('modules') or []]
    bad = [m for m in mods if not os.path.isfile(os.path.join(new, m)) if module_ok(m)]
    # a module named as one of the game's own files (any letter case), or as a file already in the game's content that
    # this did not make: the whole set is not placed (the importer's place() would write over it)
    have = {f.lower() for f in _listdir(content_dir(game))} - _produced(q)
    clash = [m for m in mods if not module_ok(m) or m.lower() in have]
    mods = [m for m in mods if m not in bad and m not in clash]
    per = {}
    per_path = res.get('per_mod') if isinstance(res.get('per_mod'), dict) else {}
    for mid, p in zip(want, paths):
        per[mid] = adapt_per_mod(per_path.get(p) or per_path.get(os.path.abspath(p)))
    shutil.rmtree(cdir, ignore_errors=True)
    os.replace(new, cdir)
    problems = _problems(res) or ([str(res['error'])] if res.get('error') else [])
    if bad:
        problems.append(T('prepare_missing_modules', names=', '.join(bad[:3])))
    problems += [T('prepare_module_clash', module=m) for m in clash[:5]]
    if mods:
        q['produced'] = sorted(set(q.get('produced') or []) | set(mods))[-200:]
    ids = {p: mid for mid, p in zip(want, paths)}
    ids.update({os.path.abspath(p): mid for mid, p in zip(want, paths)})
    comp = {'key': key, 'modules': [] if clash else mods, 'per_mod': per, 'clash': bool(clash),
            'ok': bool(res.get('ok', True)) and not bad and not clash,
            'problems': problems, 'conflicts': adapt_conflicts(res, ids), 'when': time.time()}
    q['compiled'] = comp
    _save(data, quest=q)
    say(f'Quest mods: compiled into {len(mods)} module file(s)' +
        (f'; problems: {" ".join(problems[:3])}' if problems else ''))
    return comp


def prepare_quest(data, game, say=None, progress=None):
    """The enabled Quest mods as module files in the game's Content: compiled again only when the set (or the game
    build, or the importer) changed, then placed (the importer's place() when it has one: it also refuses modules made
    from other content, and then they are compiled again once); modules of an earlier set taken out. Never raises.
    -> {'ok', 'compiled': bool, 'modules': [names], 'placed': n, 'removed': n, 'problems': [sentences]}"""
    say = say or (lambda msg: None)
    out = {'ok': True, 'compiled': False, 'modules': [], 'placed': 0, 'removed': 0, 'problems': []}
    if not os.path.isfile(os.path.join(root(data), M.STATE)):
        return out                                    # never used: nothing to do, nothing made
    game = os.path.abspath(game)
    q = _quest(data)
    imp = importer() if q['order'] else None
    want = enabled_quest(q) if master_on(data) and imp and built(game) else []
    try:
        if not want:
            out['removed'] = remove_placed(data, game, say, imp)
            return out
        key = quest_set_key(data, game, imp, q)
        comp, cdir, folder = q['compiled'], compiled_dir(data), content_dir(game)
        if comp.get('key') != key or not all(os.path.isfile(os.path.join(cdir, m)) for m in comp.get('modules') or []):
            comp = _compile_set(imp, data, game, q, want, key, progress, say)
            out['compiled'] = True
        before = q['placed'] if os.path.normcase(q['placed'].get('game') or '') == os.path.normcase(game) else {}
        before = dict(before, modules=[m for m in before.get('modules') or [] if module_ok(m) and m.lower() in _produced(q)])
        if comp.get('clash') or not comp.get('modules'):
            placed = []                               # nothing safe to place: the earlier set is taken out
            out['removed'] += remove_placed(data, game, say, imp)
        elif not callable(getattr(imp, 'place', None)):
            placed = _place_own(cdir, folder, comp.get('modules') or [], set(before.get('modules') or []), out)
        else:
            while True:
                try:
                    r = imp.place(cdir, folder)
                    r = r if isinstance(r, dict) else {}
                except Exception as e:  # noqa: BLE001
                    r = {'ok': False, 'problems': [T('prepare_place_failed', error=f'{e.__class__.__name__}: {e}')]}
                out['placed'] += len(r.get('placed') or [])
                out['removed'] += len(r.get('removed') or [])
                if r.get('ok', False):
                    placed = [m for m in comp.get('modules') or [] if os.path.isfile(os.path.join(folder, m))]
                    break
                if out['compiled']:                   # made just now and still refused: said, and nothing placed
                    placed = []
                    out['problems'] += _problems(r) or [T('prepare_place_refused')]
                    break
                say('Quest mods: the importer refused the compiled modules (' + ' '.join(_problems(r)) + '); compiling again')
                comp = _compile_set(imp, data, game, q, want, key, progress, say)
                out['compiled'] = True
        q = _quest(data)
        q['placed'] = {'game': game, 'modules': placed}
        _save(data, quest=q)
        out['modules'] = placed
        for mid in want:
            r = (comp.get('per_mod') or {}).get(mid) or {}
            if not r.get('ok', True):
                name = q['mods'][mid].get('name') or mid
                out['problems'].append(T('prepare_mod_failed', name=name,
                                         why=' '.join(r.get('problems') or []) or T('prepare_mod_failed_why')))
        out['problems'] = [clean(p, 1000) for p in list(comp.get('problems') or []) + out['problems']]
        out['ok'] = not out['problems']
        if out['placed'] or out['removed']:
            say(f'Quest mods: {len(placed)} module file(s) in the game\'s content ({out["placed"]} placed, '
                f'{out["removed"]} taken out)')
    except OSError as e:
        out['ok'] = False
        out['problems'].append(T('prepare_in_use', why=e.strerror or e))
        say(f'Quest mods: not prepared ({e.__class__.__name__}: {e})')
    return out


def prepare(data, game=None, progress=None, log=None):
    """What must happen before the game starts: the enabled Quest mods compiled (when the set changed) and placed in
    the game's Content, or taken out; winhttp.dll beside the game program to match (mods.start). Safe and quick when
    nothing changed; makes nothing when mods were never used. -> {'ok', 'args': the game's extra arguments, 'quest':
    prepare_quest's result}"""
    game = os.path.abspath(game or game_dir(data))
    say = log or (lambda msg: None)
    try:
        quest = prepare_quest(data, game, say, progress)
    except Exception as e:  # noqa: BLE001  (never the reason the game does not start)
        quest = {'ok': False, 'problems': [T('prepare_failed', error=e.__class__.__name__)]}
        say(f'Quest mods: not prepared ({e.__class__.__name__}: {e})')
    args = M.start(data, game, log)
    return {'ok': quest.get('ok', True), 'args': args, 'quest': quest}


def start(data, game, log=None):
    """for rl_play.py, right before the game starts: prepare(), and the arguments to add for mods ([] with mods off)"""
    return prepare(data, game, log=log)['args']


def switch_off(data, game=None):
    """mods off: mods.disable (winhttp.dll taken from beside the game program) and the Quest modules out of the game"""
    removed = M.disable(data, game)
    try:
        remove_placed(data, game, imp=importer() if _quest(data)['order'] else None)
    except OSError:
        pass
    return removed


# ------------------------------------------------------------------------------------------------- the logs zip
def about_lines(data):
    """about.txt in the logs zip: mods.py's lines (on or off, the plugin files), then every mod with its kind, version,
    and whether it is on"""
    lines = M.about_lines(data)
    if not os.path.isdir(root(data)):
        return lines
    try:
        rows = list_mods(data)
    except Exception as e:  # noqa: BLE001
        return lines + [f'Mods installed: not read ({e.__class__.__name__})']
    c = counts(rows)
    lines.append(f'Mods installed: {c["count"]} ({c["enabled"]} on; {c["bepinex"]} BepInEx, {c["quest"]} Quest; '
                 f'Quest mods {"available" if importer() else "not available"} in this version)')
    for r in rows:
        kind = 'BepInEx' if r['kind'] == 'bepinex' else 'Quest'
        lines.append(f'    [{"on" if r["enabled"] else "off"}] {kind}: {r["name"]} {_vtext(r["version"]) or "-"} ({r["id"]})'
                     + (f' - {"; ".join(r["problems"])}' if r['problems'] else ''))
    comp = _quest(data)['compiled']
    if comp:
        lines.append(f'Quest mods last prepared: {len(comp.get("modules") or [])} module file(s)'
                     + (f'; {" ".join(comp.get("problems") or [])}' if comp.get('problems') else ''))
    return lines
