"""PCVRPlatform: per-interaction-profile controller pose correction. RUNTIME, PORT. After 074, 350 (edits #350's
GetControllerTracking). Adds the port file Footlong/Footlong/PortCompat/ControllerProfiles.cs (text in
353_ControllerProfiles.cs next to this patch; #354 uses it for the buttons).

Why: #350 makes the controller pose = OpenXR grip x Meta's OVR constant (the Quest build's pose), exact for Meta Touch.
The OpenXR grip pose is defined by the HAND (spec: palm centroid, -Z through the tube of the closed fingers), so a
runtime that follows the definition needs no change for another controller. Measured where the runtime does not
(_analysis/work/controllers/tools/handle_fit.py, pose_check.py, NOTES.md section 3):
  * SteamVR reports /input/grip/pose from the render model component 'openxr_grip' (vrclient_x64.dll), else 'grip',
    else 'handgrip' (vrserver.exe). The Index (valve_controller_knu_1_0) and Vive wand (vr_controller_vive_1_5) models
    have no openxr_grip: their grip is SteamVR's legacy 'grip' component.
  * Against each model's handle (PCA axis of the mesh around the grip, trigger finger level) and relative to Touch:
    Index pitch -12.1 deg and 21.6 mm down the handle; Vive wand pitch -8.8 deg. Method check: Touch's
    openxr_grip -> openxr_aim in SteamVR's model = (0, -67.27, -73.48) mm, 60 deg = what Virtual Desktop reported
    (boot_vr5.log, #350); the Steam Frame model measures pitch -17.6 deg, and the studio's own DeckardPlatform (Steam
    Frame) pitches the grip 45 instead of 60 deg (15 deg). Method noise floor (Touch family): 8.3 mm, pitch 4.6 deg.
  => built-in corrections (Unity axes, left hand, right mirrored): Index Euler(-10, 0, 0) + (0, 0, 0.020); Vive wand
     Euler(-9, 0, 0); Steam Frame Euler(-17.5, 0, 0) + (0, 0.010, 0.028); every other profile identity. Identity -> the #350 arithmetic is untouched (Touch bit-identical).
Overrides: <persistentDataPath>/recomp_controller_offsets.json or -pcvr-controller-offsets <file>,
-pcvr-controller-offset "<key>=ex,ey,ez,px,py,pz;...", -pcvr-controller-profile <key>.
"""
import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from _lib import read, write, path
from _lib import anchor as _anchor, resolve as _resolve  # anchors by hash (port/patches/ANCHORS.md)

TAG = '// PORT (port/REPAIRS.md #353)'
P = 'Footlong/Footlong/Platforms/PCVRPlatform.cs'
NEW = 'Footlong/Footlong/PortCompat/ControllerProfiles.cs'
CS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '353_ControllerProfiles.cs')
if not os.path.exists(path(P)):
    print('353: no PCVRPlatform in the tree - nothing to do'); sys.exit(0)
if not os.path.exists(CS):
    raise SystemExit('353: 353_ControllerProfiles.cs missing next to the patch')

shim = open(CS, encoding='utf-8').read().replace('\r\n', '\n')
os.makedirs(os.path.dirname(path(NEW)), exist_ok=True)
if not os.path.exists(path(NEW)) or open(path(NEW), encoding='utf-8').read() != shim:
    write(NEW, shim)

s = read(P)
if _resolve(s, TAG) in s:
    print('353: already applied (ControllerProfiles.cs refreshed)'); sys.exit(0)

OLD = _anchor('A1:199:3:0:251:05cbfa4ca370b104:e31281970c2ff97fa33e79f2:e31281970c2ff97fa33e79f2')  # anchor: 3 line(s)
NEWTXT = f'''			default:
				if (global::Footlong.PortCompat.ControllerProfiles.TryGetPoseCorrection(device, hand, out Vector3 profilePosition, out Quaternion profileRotation))
				{{
					{TAG}: this controller's grip differs from Touch's (ControllerProfiles table); identity (Touch) skips this
					position += rotation * profilePosition;
					rotation *= profileRotation;
				}}
				// REPAIRED (port/REPAIRS.md #350): the OVR controller pose, as on Quest: grip * (OvrPoseFromGripPosition, OvrPoseFromGripRotation)
				return new Pose(position + rotation * OvrPoseFromGripPosition, rotation * OvrPoseFromGripRotation);'''
if s.count(_resolve(s, OLD)) != 1:
    raise SystemExit(f'353: #350 default case: expected once, found {s.count(_resolve(s, OLD))} (is #350 applied?)')
s = s.replace(_resolve(s, OLD), NEWTXT)
write(P, s)
print('353: PCVRPlatform - per-profile grip correction (ControllerProfiles.cs added)')
