"""Pause: ignore desktop OnApplicationFocus/OnApplicationPause by default on PC (see port/REPAIRS.md #583).
PORT. Manual in-game PauseMenu.TogglePause() and Pause.PauseGame()/UnpauseGame() stay intact; pass
-pcvr-focus-pause to restore automatic out-of-focus pausing (kit sets Pause.PortIgnoreFocusPause = false).

What this patch does:
  * adds `public static bool PortIgnoreFocusPause = true;` to Footlong.Pause;
  * returns early from OnApplicationFocus when PortIgnoreFocusPause is true;
  * returns early from OnApplicationPause when PortIgnoreFocusPause is true (still flushing logs on pauseStatus).

Nothing of the recovered code is quoted: both insertion points are found by regex signature.
"""
import os, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from _lib import read, write, path

N = 583
P = os.path.join('Footlong', 'Footlong', 'Pause.cs')
TAG = f'// PORT (port/REPAIRS.md #{N})'

if not os.path.exists(path(P)):
    print(f'{N}: Pause not in this tree - skipped'); sys.exit(0)

s = read(P)
if TAG in s:
    print(f'{N}: already applied'); sys.exit(0)

NL = '\r\n' if '\r\n' in s else '\n'

focus_matches = list(re.finditer(r'^([ \t]*)private void OnApplicationFocus\(bool (\w+)\)\s*\r?\n([ \t]*)\{', s, re.M))
if len(focus_matches) != 1:
    raise SystemExit(f'{N}: expected one OnApplicationFocus declaration, found {len(focus_matches)}')

pause_matches = list(re.finditer(r'^([ \t]*)private void OnApplicationPause\(bool (\w+)\)\s*\r?\n([ \t]*)\{', s, re.M))
if len(pause_matches) != 1:
    raise SystemExit(f'{N}: expected one OnApplicationPause declaration, found {len(pause_matches)}')

fm = focus_matches[0]
pm = pause_matches[0]

# Collect edits and apply from bottom to top so earlier offsets stay valid.
edits = [
    (
        pm.end(),
        f'{NL}{pm.group(1)}\tif (PortIgnoreFocusPause) {{ if ({pm.group(2)}) LogWatcher.ForceFlushLog(); return; }} {TAG}',
    ),
    (
        fm.end(),
        f'{NL}{fm.group(1)}\tif (PortIgnoreFocusPause) return; {TAG}',
    ),
    (
        fm.start(),
        f'{fm.group(1)}{TAG}: keep running when the desktop window loses focus (pass -pcvr-focus-pause to opt back in){NL}'
        f'{fm.group(1)}public static bool PortIgnoreFocusPause = true;{NL}{NL}',
    ),
]
edits.sort(key=lambda e: e[0], reverse=True)
for pos, text in edits:
    s = s[:pos] + text + s[pos:]

write(P, s)
print(f'{N}: Pause - ignore desktop OnApplicationFocus/OnApplicationPause by default (PortIgnoreFocusPause = true)')
