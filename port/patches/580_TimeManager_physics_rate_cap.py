"""TimeManager: optional upper bound on the physics step rate in Hz (see port/REPAIRS.md #580).
PORT. Opt-in setting (default 0 = Display Hz, uncapped; no change unless the player picks a cap in ConfiguR).

Why: TimeManager.Update sets FixedUnscaledDeltaTime = 1 / displayRefreshRate (doubled below 71 Hz). On high-refresh
PC VR headsets (e.g. 120-144 Hz), running physics at full display rate adds CPU work without changing visuals.
An optional cap (72 / 90 / 120 Hz) caps FixedUnscaledDeltaTime while keeping headset display refresh rate unchanged.

What this patch does:
  * adds `public static float PortPhysicsRateCap;` to Footlong.TimeManager (default 0f = Display Hz, uncapped);
  * right before `FixedUnscaledDeltaTime = 1f / <var>;`, clamps `<var>` to `PortPhysicsRateCap` when
    `PortPhysicsRateCap >= 71f && <var> > PortPhysicsRateCap`.

Nothing of the recovered code is quoted: both insertion points are found by regex signature.
"""
import os, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from _lib import read, write, path

N = 580
P = os.path.join('Footlong', 'Footlong', 'TimeManager.cs')
TAG = f'// PORT (port/REPAIRS.md #{N})'

if not os.path.exists(path(P)):
    print(f'{N}: TimeManager not in this tree - skipped'); sys.exit(0)

s = read(P)
if TAG in s:
    print(f'{N}: already applied'); sys.exit(0)

NL = '\r\n' if '\r\n' in s else '\n'

assign_matches = list(re.finditer(r'^([ \t]*)FixedUnscaledDeltaTime\s*=\s*1f\s*/\s*(\w+);', s, re.M))
if len(assign_matches) != 1:
    raise SystemExit(f'{N}: expected one FixedUnscaledDeltaTime assignment, found {len(assign_matches)}')

pause_matches = list(re.finditer(r'^([ \t]*)public void Pause\(\)', s, re.M))
if len(pause_matches) != 1:
    raise SystemExit(f'{N}: expected one public void Pause() declaration, found {len(pause_matches)}')

# Insert from bottom to top so earlier offsets stay valid.
am = assign_matches[0]
pm = pause_matches[0]
clamp_line = (
    f'{am.group(1)}if (PortPhysicsRateCap >= 71f && {am.group(2)} > PortPhysicsRateCap) '
    f'{am.group(2)} = PortPhysicsRateCap; {TAG}: optional physics rate cap (0 = Display Hz){NL}'
)
field_lines = (
    f'{pm.group(1)}{TAG}: optional upper bound on the physics step rate in Hz (0 = Display Hz, uncapped; '
    f'values >= 71 cap FixedUnscaledDeltaTime without changing display refresh rate){NL}'
    f'{pm.group(1)}public static float PortPhysicsRateCap;{NL}{NL}'
)

if pm.start() > am.start():
    s = s[:pm.start()] + field_lines + s[pm.start():]
    s = s[:am.start()] + clamp_line + s[am.start():]
else:
    s = s[:am.start()] + clamp_line + s[am.start():]
    s = s[:pm.start()] + field_lines + s[pm.start():]

write(P, s)
print(f'{N}: TimeManager optional physics rate cap (PortPhysicsRateCap)')
