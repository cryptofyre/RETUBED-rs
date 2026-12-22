"""Haptic: on PC without Meta's haptics runtime, a clip goes to a port clip player when one is set (see
port/REPAIRS.md #571). RUNTIME, PORT. After 069 / 192 / 351.

On Quest every clip request (PlayHaptic(string, Controller), (HapticClip, Controller), (FootlongHapticClip,
Handedness), (HapticClip, Handedness)) reaches Meta's haptics runtime, which renders the clip's amplitude envelope
(and its frequency envelope and emphasis transients) on the controller: the shot clip wpn_Shot_Rifle308_N_1 is 0.562 s,
at full strength from 2 ms to 0.317 s. Without that runtime (#192: PC without haptics_sdk.dll) #069 sent one fixed
impulse per clip instead (0.5 for 50 ms, 0.6 for 60 ms): about 6 % of the shot clip's strength over time.

Two static hooks in Footlong.Haptic, both null unless the kit sets them (RecompHapticClips):
  PortClipPlayer(HapticClip, Handedness) -> bool   plays the clip's envelope; false = not played (the pulse follows);
                                                    typed Func<ScriptableObject, ...> (a HapticClip is one): the kit
                                                    does not reference Oculus.Haptics and reads the clip's json itself
  PortStop()                                        StopHaptics: stop what it plays
The three clip fallbacks call it before their fixed pulse, under the same conditions as the Quest path:
  - (string, Controller): the clip of that name in clipDictionary (the Quest path indexes it), on the controller's hands
  - (FootlongHapticClip, Handedness): through PlayHaptic(clip.hapticClip, handedness), as on Quest, so the checks
    below apply
  - (HapticClip, Handedness): inside its checks (a hand, a clip, a supported platform)
  - (HapticClip, Controller) already goes to (HapticClip, Handedness)
With the hooks null everything is as before. The Quest path (UseMetaRuntime) is untouched. The edited lines are the
port's own (#069 / #192 text), found by method; nothing of the recovered code is quoted.
"""
import os, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from _lib import read, write, path, _block_end

N = 571
P = 'Footlong/Footlong/Haptic.cs'
TAG = f'// REPAIRED (port/REPAIRS.md #{N})'
if not os.path.exists(path(P)):
    print(f'{N}: Haptic not in this tree - skipped'); sys.exit(0)
s = read(P)
if TAG in s:
    print(f'{N}: already applied'); sys.exit(0)


def method(signature_rx):
    ms = list(re.finditer(signature_rx + r'\s*\{', s))
    if len(ms) != 1:
        raise SystemExit(f'{N}: {signature_rx}: x{len(ms)}')
    a = ms[0].end() - 1
    return a, _block_end(s, a)


def edit(signature_rx, line_rx, new_before, what, after=False):
    """Insert new_before (indented as the matched line) before (or after) the one line in the method that matches."""
    global s
    a, b = method(signature_rx)
    body = s[a:b]
    ls = list(re.finditer(r'^(?P<i>[ \t]*)' + line_rx + r'[^\n]*\n', body, re.M))
    if len(ls) != 1:
        raise SystemExit(f'{N}: {what}: x{len(ls)}')
    m = ls[0]
    ins = ''.join(m['i'] + ln + '\n' for ln in new_before)
    body = body[:m.end()] + ins + body[m.end():] if after else body[:m.start()] + ins + body[m.start():]
    s = s[:a] + body + s[b:]


# the hooks, after the kit trace field (#192)
ms = list(re.finditer(r'^(?P<i>[ \t]*)public static Action<string> PortTrace;[ \t]*\n', s, re.M))
if len(ms) != 1:
    raise SystemExit(f'{N}: PortTrace field x{len(ms)}')
i = ms[0]['i']
s = s[:ms[0].end()] + (
    f'{i}{TAG}: the port clip player (PC without Meta\'s haptics runtime): plays a clip\'s envelope, false = not played\n'
    f'{i}public static Func<ScriptableObject, Player.Handedness, bool> PortClipPlayer;\n\n'
    f'{i}{TAG}: StopHaptics for the port clip player\n'
    f'{i}public static Action PortStop;\n\n'
    f'{i}{TAG}: the port direct-impulse player (hand 0/1, amplitude, duration -> handled) for per-controller shaping and gain\n'
    f'{i}public static Func<int, float, float, bool> PortImpulsePlayer;\n') + s[ms[0].end():]

W = r'[A-Za-z_]\w*'
edit(r'public void PlayHaptic\(string (?P<n>\w+), Controller (?P<c>\w+)\)', r'PlayHaptic\(0\.5f, 0\.05f, ControllerHands\(',
     ['if (PortClipPlayer != null && clipDictionary != null && clipDictionary.TryGetValue(clipName, out HapticClip namedClip) && '
      f'PortClipPlayer(namedClip, ControllerHands(controller))) {TAG}: the clip\'s envelope', '{', '\treturn;', '}'],
     'PlayHaptic(string, Controller) fallback pulse')
edit(r'public void PlayHaptic\(FootlongHapticClip (?P<n>\w+), Player\.Handedness (?P<h>\w+)\)', r'PlayHaptic\(0\.5f, 0\.05f, handedness\);',
     [f'if (PortClipPlayer != null) {TAG}: as on Quest, through the HapticClip overload (its checks, then the envelope)',
      '{', '\tPlayHaptic(clip.hapticClip, handedness);', '\treturn;', '}'],
     'PlayHaptic(FootlongHapticClip, Handedness) fallback pulse')
edit(r'public void PlayHaptic\(HapticClip (?P<n>\w+), Player\.Handedness (?P<h>\w+)\)', r'PlayHaptic\(0\.6f, 0\.06f, handedness\);',
     [f'if (PortClipPlayer != null && PortClipPlayer(clip, handedness)) {TAG}: the clip\'s envelope', '{', '\treturn;', '}'],
     'PlayHaptic(HapticClip, Handedness) fallback pulse')
edit(r'public void StopHaptics\(\)', r'PortTrace\?\.Invoke\("stop"\);', [f'PortStop?.Invoke(); {TAG}: the port clip player stops too'],
     'StopHaptics trace line', after=True)
edit(r'public void PlayHaptic\(float (?P<a>\w+), float (?P<d>\w+), Player\.Handedness (?P<h>\w+)\)',
     r'bool sent = xrDevice\.SendHapticImpulse\(0u, num, duration\);',
     [f'if (PortImpulsePlayer != null && PortImpulsePlayer((handedness != Player.Handedness.Left) ? 1 : 0, num, duration)) {TAG}: per-controller scaling & gain',
      '{',
      '\tPortTrace?.Invoke($"impulse sent True amplitude {num} duration {duration} hand {handedness}");',
      '\treturn;',
      '}'],
     'PlayHaptic(float, float, Handedness) PC impulse line')
# the names the inserted lines use must be the method's own
for sig, names in ((r'public void PlayHaptic\(string (\w+), Controller (\w+)\)', ('clipName', 'controller')),
                   (r'public void PlayHaptic\(FootlongHapticClip (\w+), Player\.Handedness (\w+)\)', ('clip', 'handedness')),
                   (r'public void PlayHaptic\(HapticClip (\w+), Player\.Handedness (\w+)\)', ('clip', 'handedness'))):
    m = re.search(sig, s)
    if (m[1], m[2]) != names:
        raise SystemExit(f'{N}: parameter names {m[1]}, {m[2]} (expected {names})')
write(P, s)
print(f'{N}: Haptic - clips go to the port clip player when set (string / FootlongHapticClip / HapticClip fallbacks), StopHaptics stops it')
