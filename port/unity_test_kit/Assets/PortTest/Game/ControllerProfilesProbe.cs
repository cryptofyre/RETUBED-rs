using System;
using System.Collections;
using System.Collections.Generic;
using Footlong;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.XR;

namespace PortTest
{
    // -porttest-controllers: every PC controller profile reaches every game action, and gets the right pose correction
    // (work package controllers, patches 353-355). Desktop run, no headset needed.
    //
    // For each interaction profile a fake legacy XR device per hand is fed to Footlong.Input through
    // ControllerProfiles.TestSource (#354's seam at the level the game reads: InputDevice usages by name). The fake carries
    // exactly the usages the Unity OpenXR plugin gives that profile's device (ControllerProfilesProbe.Tables.cs, GENERATED
    // from the package source - the ORACLE, independent of ControllerProfiles), at rest values; a usage the profile
    // does not have does not exist on the fake (TryGetFeatureValue false, as on hardware). For each game action the probe
    // performs the physical gesture the binding scheme documents for that controller (pressing the controls whose
    // usages the plugin produces) and checks Footlong.Input's answer to the query the game's component makes (listed in
    // the action name), and that nothing else fires (cross-talk: a Vive pad press must not move / jump).
    //   "[PortTest] controllers: vive mag release (MagazineRelease: Primary) PASS: pad press down -> Primary down"
    //   "[PortTest] controllers: simple grab (InteractionHand: Grip) GAP: no grip on the KHR simple controller"
    // Then the pose: Platform.Current.GetControllerTracking with no XR device (grip = identity at the origin) must be
    // correction(profile) x OVR constant (#350 constant rebuilt from the binary's raw bits as in VrInputProbe; the
    // correction table is restated here from NOTES.md / recomp_controller_offsets.default.json), right hand mirrored,
    // Touch = the OVR constant exactly (bit-identical path). And the override file parser on a sample text.
    // Eye trackers (RecompEyeGaze): per profile, a fake eye gaze device first must map to no profile and give no input,
    // with the controllers still found after it; then the rule that keeps the OpenXR eye gaze input out unless
    // foveation follows the eyes (defaults, every combination, the -pcvr-eye-gaze switch, this run's boot decision).
    // Summary: "[PortTest] controllers: SUMMARY n PASS, m FAIL, k GAP (expected gaps: ...)".
    public sealed partial class ControllerProfilesProbe : MonoBehaviour
    {
        static bool Has(string a) => Array.IndexOf(Environment.GetCommandLineArgs(), a) >= 0;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (!Has("-porttest-controllers")) return;
            var go = new GameObject("PortTest.ControllerProfilesProbe");
            DontDestroyOnLoad(go);
            go.AddComponent<ControllerProfilesProbe>();
        }

        int pass, fail, gap;
        readonly List<string> failures = new List<string>();

        void Log(string profile, string action, string verdict, string detail)
        {
            if (verdict == "PASS") pass++; else if (verdict == "FAIL") { fail++; failures.Add(profile + " " + action); } else gap++;
            Debug.Log($"[PortTest] controllers: {profile} {action} {verdict}: {detail}");
        }

        void Update()
        {
            try { Pause.BlockPauseUnpause = true; } catch (Exception) { }   // a desktop window without focus must not pause the game
        }

        // ------------------------------------------------------------------ fake devices
        ControllerProfiles.FakeSource left, right;
        DeviceSpec spec;

        ControllerProfiles.FakeSource Make(DeviceSpec d)
        {
            var f = new ControllerProfiles.FakeSource { name = d.name, manufacturer = d.manufacturer };
            foreach (var (u, t) in d.usages)
            {
                if (t == 'b') f.bools[u] = false;
                else if (t == 'f') f.floats[u] = 0f;
                else f.vectors[u] = Vector2.zero;
            }
            return f;
        }

        bool HasUsage(string u)
        {
            foreach (var (n, _) in spec.usages) if (n == u) return true;
            return false;
        }

        // set a usage on a hand's fake, only if the profile has it (a gesture never invents a control)
        bool Set(ControllerProfiles.FakeSource f, string usage, object value)
        {
            if (!HasUsage(usage)) return false;
            switch (value)
            {
            case bool b: f.bools[usage] = b; break;
            case float x: f.floats[usage] = x; break;
            case Vector2 v: f.vectors[usage] = v; break;
            }
            return true;
        }

        void Rest()
        {
            foreach (var f in new[] { left, right })
            {
                foreach (var k in new List<string>(f.bools.Keys)) f.bools[k] = false;
                foreach (var k in new List<string>(f.floats.Keys)) f.floats[k] = 0f;
                foreach (var k in new List<string>(f.vectors.Keys)) f.vectors[k] = Vector2.zero;
                f.vectors3.Clear();
            }
        }

        // ------------------------------------------------------------------ gestures (the documented binding scheme)
        // returns false when the controller has no control for the action (a GAP, reported, not a failure)
        delegate bool Gesture(ControllerProfiles.FakeSource f, int frame);

        Gesture GrabGesture(string k)
        {
            if (k == "index") return (f, i) => Set(f, "GripForce", 0.8f) & Set(f, "Grip", 1f);
            if (k == "simple") return null;
            return (f, i) => Set(f, "Grip", 1f) | Set(f, "GripButton", true);
        }

        Gesture FireGesture(string k)
        {
            if (k == "simple") return (f, i) => Set(f, "PrimaryButton", true);   // select = trigger
            return (f, i) => { bool ok = Set(f, "Trigger", 1f); Set(f, "TriggerButton", true); Set(f, "TriggerTouch", true); return ok; };
        }

        Gesture PrimaryGesture(string k)
        {
            switch (k)
            {
            case "vive": return (f, i) => Set(f, "Primary2DAxis", new Vector2(0f, -0.8f)) & Set(f, "Primary2DAxisTouch", true) & Set(f, "Primary2DAxisClick", true);
            case "wmr": return (f, i) => Set(f, "Secondary2DAxis", new Vector2(0f, -0.7f)) & Set(f, "Secondary2DAxisTouch", true) & Set(f, "Secondary2DAxisClick", true);
            case "simple": return null;
            default:
                return (f, i) => { bool ok = Set(f, "PrimaryButton", true); Set(f, "PrimaryTouch", true); return ok; };
            }
        }

        Gesture SecondaryGesture(string k)
        {
            switch (k)
            {
            case "vive": return (f, i) => Set(f, "Primary2DAxis", new Vector2(0.1f, 0.8f)) & Set(f, "Primary2DAxisTouch", true) & Set(f, "Primary2DAxisClick", true);
            case "wmr": return (f, i) => Set(f, "Secondary2DAxis", new Vector2(0f, 0.7f)) & Set(f, "Secondary2DAxisTouch", true) & Set(f, "Secondary2DAxisClick", true);
            case "simple": return null;
            default:
                return (f, i) => { bool ok = Set(f, "SecondaryButton", true); Set(f, "SecondaryTouch", true); return ok; };
            }
        }

        Gesture StickGesture(string k, Vector2 dir)
        {
            if (k == "simple") return null;
            if (k == "vive") return (f, i) => Set(f, "Primary2DAxis", dir) & Set(f, "Primary2DAxisTouch", true);   // touch, no press
            return (f, i) => { bool ok = Set(f, "Primary2DAxis", dir); Set(f, "Primary2DAxisTouch", true); return ok; };
        }

        Gesture StickClickGesture(string k)
        {
            if (k == "simple") return null;
            if (k == "vive") return (f, i) => Set(f, "Primary2DAxis", Vector2.zero) & Set(f, "Primary2DAxisTouch", true) & Set(f, "Primary2DAxisClick", true);
            return (f, i) => Set(f, "Primary2DAxisClick", true);
        }

        Gesture MenuGesture(string k)
        {
            if (k == "index") return (f, i) => Set(f, "Secondary2DAxisForce", 0.8f);   // squeeze the left trackpad (system = SteamVR dashboard)
            return (f, i) => Set(f, "MenuButton", true);
        }

        // ------------------------------------------------------------------ checks against the game's queries
        static Footlong.Input I => Singleton<Footlong.Input>.I;

        static readonly Footlong.Input.XRKeyCode[] Buttons =
        {
            Footlong.Input.XRKeyCode.Primary, Footlong.Input.XRKeyCode.Secondary, Footlong.Input.XRKeyCode.StickButton,
            Footlong.Input.XRKeyCode.Trigger, Footlong.Input.XRKeyCode.Grip, Footlong.Input.XRKeyCode.Menu
        };

        // keys pressed on either hand + stick magnitudes, for cross-talk reports
        static string Active()
        {
            var l = new List<string>();
            foreach (var h in new[] { Footlong.Input.XRHand.Left, Footlong.Input.XRHand.Right })
            {
                foreach (var k in Buttons) if (I.GetButton(k, h)) l.Add(h.ToString()[0] + ":" + k);
                var s = I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, h);
                if (s.magnitude > 0.3f) l.Add(h.ToString()[0] + ":Stick" + s.ToString("F1"));
            }
            return l.Count == 0 ? "none" : string.Join(" ", l);
        }

        static bool OnlyThese(Footlong.Input.XRHand hand, Footlong.Input.XRKeyCode key, bool stickAllowed)
        {
            foreach (var h in new[] { Footlong.Input.XRHand.Left, Footlong.Input.XRHand.Right })
            {
                foreach (var k in Buttons)
                {
                    bool expected;
                    if (k == Footlong.Input.XRKeyCode.Menu)
                    {
                        if (h == Footlong.Input.XRHand.Right) continue;   // the game's menu is one flag (menuButton), queried as Left
                        expected = key == Footlong.Input.XRKeyCode.Menu;
                    }
                    else expected = h == hand && k == key;
                    if (I.GetButton(k, h) != expected) return false;
                }
                if (!stickAllowed && I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, h).magnitude > 0.3f) return false;
            }
            return true;
        }

        // ControllerProfiles.IndexGripMode is read once from -pcvr-index-grip and cached in a private field: the probe pins
        // a mode for its cases by setting that field (null: read the command line again, this run's own mode). False when
        // the field is not there.
        static readonly System.Reflection.FieldInfo IndexGripModeField =
            typeof(ControllerProfiles).GetField("indexGripMode", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);

        static bool SetIndexGripMode(string mode)
        {
            if (IndexGripModeField == null || IndexGripModeField.FieldType != typeof(string)) return false;
            IndexGripModeField.SetValue(null, mode);
            return true;
        }

        // run a gesture on one hand: rest 2 frames, then hold `frames` frames; check(frameIndex) after each held frame
        IEnumerator Run(string k, string action, Footlong.Input.XRHand hand, Gesture g, int frames, Func<int, string> check, string gapWhy)
        {
            Rest();
            yield return null; yield return null;
            if (g == null) { Log(k, action, "GAP", gapWhy); yield break; }
            var f = hand == Footlong.Input.XRHand.Left ? left : right;
            if (!g(f, 0)) { Log(k, action, "GAP", gapWhy + " (profile lacks a control the gesture needs)"); yield break; }
            string err = null;
            for (int i = 0; i < frames; i++)
            {
                g(f, i);
                yield return null;   // Footlong.Input.Update reads the fake this frame
                string e = check(i);
                if (e != null) { err = $"frame {i}: {e}; active: {Active()}"; break; }
            }
            Rest();
            yield return null; yield return null;
            Log(k, action, err == null ? "PASS" : "FAIL", err ?? "game query answered as expected; no cross-talk");
        }

        IEnumerator Start()
        {
            float t0 = Time.realtimeSinceStartup;
            while (Singleton<Footlong.Input>.I == null || I.inputMappingDict == null || I.inputMappingDict.Count == 0)
            {
                if (Time.realtimeSinceStartup - t0 > 120f) { Debug.Log("[PortTest] controllers: FAIL - no Footlong.Input with a mapping after 120 s"); yield break; }
                yield return null;
            }
            for (int i = 0; i < 30; i++) yield return null;
            var probeDt = 0.05f;
            ControllerProfiles.DeltaTime = () => probeDt;
            bool devicePresent = InputDevices.GetDeviceAtXRNode(XRNode.LeftHand).isValid || InputDevices.GetDeviceAtXRNode(XRNode.RightHand).isValid;
            Debug.Log($"[PortTest] controllers: start; {Devices.Length} device specs; XR device present {devicePresent}; vive pad delay {ControllerProfiles.VivePadDelay} s, index grip {ControllerProfiles.IndexGripMode}; table {ControllerProfiles.TableSource}");

            var L = Footlong.Input.XRHand.Left;
            var R = Footlong.Input.XRHand.Right;
            var K = typeof(Footlong.Input.XRKeyCode);
            try
            {
                foreach (var d in Devices)
                {
                    spec = d; left = Make(d); right = Make(d);
                    ControllerProfiles.ResetState();
                    // an eye tracker's device first (the plugin's eye gaze device, RecompEyeGaze): it is never a
                    // controller, gives the game no input, and the controllers that follow are still found
                    var eye = EyeFake();
                    ControllerProfiles.TestSource = h => h == Footlong.Input.XRHand.Left ? eye : right;
                    yield return null; yield return null;
                    var eyeProfile = ControllerProfiles.LeftProfile;
                    string eyeInput = Active();
                    ControllerProfiles.TestSource = h => h == Footlong.Input.XRHand.Left ? left : right;
                    yield return null;
                    string k = d.key;
                    // detection
                    var detected = ControllerProfiles.LeftProfile;
                    Log(k, "detection", ControllerProfiles.Key(detected) == k ? "PASS" : "FAIL", $"device '{d.name}' ({d.profile}) -> profile {ControllerProfiles.Key(detected)}");
                    bool eyeOk = eyeProfile == ControllerProfiles.Profile.Unknown && eyeInput == "none"
                                 && ControllerProfiles.Key(ControllerProfiles.LeftProfile) == k && ControllerProfiles.Key(ControllerProfiles.RightProfile) == k;
                    Log(k, "eye tracker device before the controllers", eyeOk ? "PASS" : "FAIL",
                        $"'{eye.name}' -> profile {ControllerProfiles.Key(eyeProfile)}, game input {eyeInput}; then left {ControllerProfiles.Key(ControllerProfiles.LeftProfile)}, right {ControllerProfiles.Key(ControllerProfiles.RightProfile)}");

                    // grab: Grip down then held (InteractionHand.Update GetButtonDown / CheckIfShouldDrop GetButton)
                    foreach (var h in new[] { L, R })
                        yield return Run(k, $"grab {h} (InteractionHand: Grip)", h, GrabGesture(k), 3,
                            i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Grip, h)) ? "no Grip down"
                               : !I.GetButton(Footlong.Input.XRKeyCode.Grip, h) ? "Grip not held"
                               : !OnlyThese(h, Footlong.Input.XRKeyCode.Grip, false) ? "cross-talk" : null,
                            "no grip on this controller");
                    // fire: trigger axis (FireControlGroup.UpdateInput GetAxis1D) and button (InteractionHand / UI)
                    foreach (var h in new[] { L, R })
                        yield return Run(k, $"fire {h} (FireControlGroup: Trigger)", h, FireGesture(k), 2,
                            i => I.GetAxis1D(Footlong.Input.XRKeyCode.Trigger, h) < 0.95f ? $"trigger axis {I.GetAxis1D(Footlong.Input.XRKeyCode.Trigger, h):F2}"
                               : !I.GetButton(Footlong.Input.XRKeyCode.Trigger, h) ? "Trigger button off"
                               : !OnlyThese(h, Footlong.Input.XRKeyCode.Trigger, false) ? "cross-talk" : null,
                            "no trigger");
                    // Primary: mag release (MagazineRelease GetButton), wrist menu (WristMenuManager GetButtonDown), ...
                    foreach (var h in new[] { L, R })
                        yield return Run(k, $"mag release / wrist menu {h} (MagazineRelease, WristMenuManager: Primary)", h, PrimaryGesture(k), 3,
                            i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Primary, h)) ? "no Primary down"
                               : !I.GetButton(Footlong.Input.XRKeyCode.Primary, h) ? "Primary not held"
                               : !OnlyThese(h, Footlong.Input.XRKeyCode.Primary, false) ? "cross-talk" : null,
                            "no primary button");
                    // Secondary held: slide / bolt / dust cover / distance-grab modifier (InteractionHand.Update GetButton Secondary)
                    foreach (var h in new[] { L, R })
                        yield return Run(k, $"slide-bolt / distance-grab modifier {h} (BoltAction, InteractionHand: Secondary)", h, SecondaryGesture(k), 4,
                            i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Secondary, h)) ? "no Secondary down"
                               : !I.GetButton(Footlong.Input.XRKeyCode.Secondary, h) ? "Secondary not held"
                               : !I.GetTouch(Footlong.Input.XRKeyCode.Secondary, h) ? "Secondary touch off while pressed (StickyShoe reach)"
                               : !OnlyThese(h, Footlong.Input.XRKeyCode.Secondary, false) ? "cross-talk" : null,
                            "no secondary button");
                    // move: left stick forward (LocomotionController.Update GetAxis2D Stick, move hand = left)
                    int settle = Mathf.CeilToInt(ControllerProfiles.VivePadDelay / probeDt) + 1;
                    yield return Run(k, "move (LocomotionController: left Stick)", L, StickGesture(k, new Vector2(0f, 0.95f)), settle + 2,
                        i => i < settle - 1 ? null
                           : I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, L).y < 0.7f ? $"left stick {I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, L)}"
                           : !OnlyThese(L, (Footlong.Input.XRKeyCode)(-1), true) ? "cross-talk" : null,
                        "no stick or trackpad");
                    // turn / jump / crouch: right stick d-pad (JoystickDPad on GetAxis2D Stick; GetButtonDown StickHat*)
                    foreach (var (name, dir, hat) in new[] { ("turn right", new Vector2(0.95f, 0f), Footlong.Input.XRKeyCode.StickHatRight), ("turn left", new Vector2(-0.95f, 0f), Footlong.Input.XRKeyCode.StickHatLeft), ("jump", new Vector2(0f, 0.95f), Footlong.Input.XRKeyCode.StickHatUp), ("crouch", new Vector2(0f, -0.95f), Footlong.Input.XRKeyCode.StickHatDown) })
                    {
                        bool sawDown = false;
                        var hatKey = hat;
                        yield return Run(k, $"{name} (LocomotionController: right Stick d-pad)", R, StickGesture(k, dir), settle + 2,
                            i =>
                            {
                                sawDown |= I.GetButtonDown(hatKey, R);
                                if (i < settle - 1) return null;
                                if (!I.GetButton(hatKey, R)) return $"{hatKey} off, right stick {I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, R)}";
                                if (i == settle + 1 && !sawDown) return $"{hatKey} never went down";
                                return null;
                            },
                            "no stick or trackpad");
                    }
                    // sprint: left stick click (LocomotionController sprintButton = StickButton)
                    yield return Run(k, "sprint (LocomotionController: left StickButton)", L, StickClickGesture(k), 2,
                        i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.StickButton, L)) ? "no StickButton down"
                           : !OnlyThese(L, Footlong.Input.XRKeyCode.StickButton, false) ? "cross-talk" : null,
                        "no stick click");
                    // menu: MenuActivator / SettingsMenuController GetButtonDown(Menu) - the game reads the left controller
                    yield return Run(k, "menu (MenuActivator: Menu, left controller)", L, MenuGesture(k), 2,
                        i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Menu, L)) ? "no Menu down" : null,
                        "no menu button");

                    // controllers whose left menu may be missing / awkward: the right controller's menu opens the game menu too
                    if (k == "vive" || k == "wmr" || k == "simple" || k == "steamframe")
                        yield return Run(k, "menu from the right controller (MenuActivator: Menu)", R, (f, i) => Set(f, "MenuButton", true), 2,
                            i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Menu, L)) ? "no Menu down" : null, "no menu button");

                    // profile specifics
                    if (k == "index")
                    {
                        // the default grip mode (RETUBED 0.2.14: "value"; the switch absent from this run's command line)
                        bool argGiven = Has("-pcvr-index-grip");
                        SetIndexGripMode(null);
                        string mode = ControllerProfiles.IndexGripMode;
                        Log(k, "grip mode default is value (no -pcvr-index-grip)", argGiven ? "GAP" : mode == "value" ? "PASS" : "FAIL",
                            argGiven ? "-pcvr-index-grip is on this run's command line" : $"IndexGripMode {mode}");

                        // value (the default): the game's grip is the capacitive squeeze value as the runtime gives it
                        // (ControllerProfiles.IndexGrip returns at once). The game's own grip button rule then applies:
                        // held while the value is above Footlong.Input.triggerButtonDeadzone (0.5), the same threshold to
                        // grab and to let go. Force, -pcvr-index-release, -pcvr-index-grab-force, and the throw speed are
                        // hybrid's and play no part.
                        if (SetIndexGripMode("value"))
                        {
                            float dz = I.triggerButtonDeadzone;
                            yield return Run(k, "value (default): a relaxed hand resting closed on the handle grabs (squeeze value 1, no force), as chosen", L, (f, i) => Set(f, "Grip", 1f) & Set(f, "GripForce", 0f), 3,
                                i => (i == 0 && !I.GetButtonDown(Footlong.Input.XRKeyCode.Grip, L)) ? "no Grip down" : !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "Grip not held" : null, "-");
                            yield return Run(k, $"value (default): the grab comes when the value passes the game's grip threshold ({dz:F2}): {dz - 0.05f:F2} no, {dz + 0.05f:F2} yes", L, (f, i) => Set(f, "Grip", i < 2 ? dz - 0.05f : dz + 0.05f) & Set(f, "GripForce", 0f), 4,
                                i => i < 2 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "Grip on below the threshold" : i >= 2 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "no Grip above the threshold" : null, "-");
                            yield return Run(k, $"value (default): the hold ends when the value falls to the same threshold ({dz:F2}), not at -pcvr-index-release ({ControllerProfiles.IndexReleaseValue:F2}, hybrid only)", L, (f, i) => Set(f, "Grip", i < 2 ? 1f : i < 4 ? dz + 0.05f : (dz + ControllerProfiles.IndexReleaseValue) * 0.5f) & Set(f, "GripForce", 0f), 6,
                                i => i < 4 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped above the threshold" : i >= 4 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "still held below the threshold" : null, "-");
                            yield return Run(k, "value (default): force plays no part (value 0.1 with force 0.8 does not grab)", L, (f, i) => Set(f, "Grip", 0.1f) & Set(f, "GripForce", 0.8f), 3,
                                i => I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "Grip on from force" : null, "-");
                            yield return Run(k, "value (default): a fast swing changes nothing (2 m/s: held while the value stays 1 with the squeeze let go, released when the hand opens)", L, (f, i) => { f.vectors3["DeviceVelocity"] = new Vector3(0f, 0f, 2f); return Set(f, "Grip", i < 4 ? 1f : 0.2f) & Set(f, "GripForce", i < 2 ? 0.8f : 0f); }, 6,
                                i => i < 4 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped in the swing with the hand still closed" : i >= 4 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "still held after the hand opened" : null, "-");
                        }
                        else Log(k, "value (default) cases", "FAIL", "cannot pin the grip mode (ControllerProfiles.indexGripMode not found)");

                        // force (-pcvr-index-grip force): the game's grip is the force
                        if (SetIndexGripMode("force"))
                        {
                            yield return Run(k, "force (-pcvr-index-grip force): a closed hand without force does not grab (value 1, force 0)", L, (f, i) => Set(f, "Grip", 1f) & Set(f, "GripForce", 0f), 3,
                                i => I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "Grip on without force" : null, "-");
                            yield return Run(k, "force (-pcvr-index-grip force): a squeeze past the threshold grabs, easing off below it drops (0.8, then 0.3)", L, (f, i) => Set(f, "Grip", 1f) & Set(f, "GripForce", i < 2 ? 0.8f : 0.3f), 4,
                                i => i < 2 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "no Grip at force 0.8" : i >= 2 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "still held at force 0.3" : null, "-");
                        }

                        // hybrid (-pcvr-index-grip hybrid, the default before 0.2.14): the cases below, unchanged
                        if (!SetIndexGripMode("hybrid")) Log(k, "hybrid cases", "FAIL", "cannot pin the grip mode (ControllerProfiles.indexGripMode not found)");
                        // holding the Index naturally (curl -> squeeze value 1, no force) must not grab; opening the hand releases
                        yield return Run(k, "hybrid: rest grip does not grab (squeeze value 1, force 0)", L, (f, i) => Set(f, "Grip", 1f) & Set(f, "GripForce", 0f), 3,
                            i => I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "Grip on without force" : null, "-");
                        yield return Run(k, "hybrid: grab holds without force, opening releases", L, (f, i) => i == 0 ? Set(f, "Grip", 1f) & Set(f, "GripForce", 0.8f) : i < 4 ? Set(f, "Grip", 0.9f) & Set(f, "GripForce", 0f) : Set(f, "Grip", 0.1f) & Set(f, "GripForce", 0f), 6,
                            i => i < 4 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped while the hand stayed closed" : i >= 4 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "still held after opening" : null, "-");
                    }
                    if (k == "index")
                    {
                        // the rule follows SteamVR's own "Grab" input mode (ControllerProfiles.IndexGrip)
                        yield return Run(k, "hybrid: a light squeeze grabs (force 0.2)", L, (f, i) => Set(f, "Grip", 1f) & Set(f, "GripForce", 0.2f), 2,
                            i => !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "no Grip at force 0.2" : null, "-");
                        // lifting fingers lowers the capacitive value; how far one finger takes it on real hardware is not
                        // documented, so the hold is tested down to just above the release value
                        yield return Run(k, "hybrid: lifted fingers keep the hold (value 1 -> 0.7 -> 0.4, no force)", L, (f, i) => i == 0 ? Set(f, "Grip", 1f) & Set(f, "GripForce", 0.8f) : Set(f, "Grip", i < 3 ? 0.7f : 0.4f) & Set(f, "GripForce", 0f), 6,
                            i => !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped with the hand still on the handle" : null, "-");
                        yield return Run(k, "hybrid: a little force keeps the hold with the capacitive value gone (value 0.1, force 0.08)", L, (f, i) => i == 0 ? Set(f, "Grip", 1f) & Set(f, "GripForce", 0.8f) : Set(f, "Grip", 0.1f) & Set(f, "GripForce", 0.08f), 4,
                            i => !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped while still squeezed" : null, "-");
                        yield return Run(k, "hybrid: relaxing the squeeze with a slow hand keeps the hold (0.3 m/s)", L, (f, i) => { f.vectors3["DeviceVelocity"] = new Vector3(0f, 0f, 0.3f); return i == 0 ? Set(f, "Grip", 1f) & Set(f, "GripForce", 0.8f) : Set(f, "Grip", 1f) & Set(f, "GripForce", 0f); }, 4,
                            i => !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped" : null, "-");
                        yield return Run(k, "hybrid: letting go in a swing releases at once (2 m/s, value still 1)", L, (f, i) => { f.vectors3["DeviceVelocity"] = new Vector3(0f, 0f, 2f); return i < 2 ? Set(f, "Grip", 1f) & Set(f, "GripForce", 0.8f) : Set(f, "Grip", 1f) & Set(f, "GripForce", 0f); }, 4,
                            i => i < 2 && !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "not held while squeezed in the swing" : i >= 2 && I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "still held after letting go in the swing" : null, "-");
                        yield return Run(k, "hybrid: a fast hand with the squeeze kept does not drop (2 m/s, force 0.3)", L, (f, i) => { f.vectors3["DeviceVelocity"] = new Vector3(0f, 0f, 2f); return Set(f, "Grip", 1f) & Set(f, "GripForce", i == 0 ? 0.8f : 0.3f); }, 4,
                            i => !I.GetButton(Footlong.Input.XRKeyCode.Grip, L) ? "dropped while squeezed" : null, "-");
                        SetIndexGripMode(null);   // back to this run's own mode
                    }
                    if (k == "vive")
                    {
                        // a quick pad press (touch + click within the delay) must neither move nor turn nor jump
                        yield return Run(k, "quick pad press does not move", L, (f, i) => Set(f, "Primary2DAxis", new Vector2(0f, -0.8f)) & Set(f, "Primary2DAxisTouch", true) & Set(f, "Primary2DAxisClick", i >= 1), 3,
                            i => I.GetAxis2D(Footlong.Input.XRKeyCode.Stick, L).magnitude > 0.3f ? "stick moved" : null, "-");
                    }
                    if (k == "steamframe")
                    {
                        var valveDet = ControllerProfiles.Detect("Steam Frame Controller OpenXR", "Valve");
                        Log(k, "Valve profile name detection", valveDet == ControllerProfiles.Profile.SteamFrame ? "PASS" : "FAIL",
                            $"device 'Steam Frame Controller OpenXR' (Valve) -> profile {ControllerProfiles.Key(valveDet)}");

                        // Valve's SteamFrameControllerProfile exposes PrimaryButtonTouch / SecondaryButtonTouch instead of PrimaryTouch / SecondaryTouch.
                        var savedLeft = left;
                        var savedRight = right;
                        var valveLeft = new ControllerProfiles.FakeSource { name = "Steam Frame Controller OpenXR", manufacturer = "Valve" };
                        var valveRight = new ControllerProfiles.FakeSource { name = "Steam Frame Controller OpenXR", manufacturer = "Valve" };
                        valveLeft.bools["PrimaryButtonTouch"] = false;
                        valveLeft.bools["SecondaryButtonTouch"] = false;
                        valveRight.bools["PrimaryButtonTouch"] = false;
                        valveRight.bools["SecondaryButtonTouch"] = false;
                        left = valveLeft;
                        right = valveRight;
                        ControllerProfiles.ResetState();
                        try
                        {
                            valveLeft.bools["PrimaryButtonTouch"] = true;
                            valveRight.bools["SecondaryButtonTouch"] = true;
                            yield return null;
                            yield return null;
                            bool touchOk = I.GetTouch(Footlong.Input.XRKeyCode.Primary, L)
                                && !I.GetTouch(Footlong.Input.XRKeyCode.Secondary, L)
                                && !I.GetTouch(Footlong.Input.XRKeyCode.Primary, R)
                                && I.GetTouch(Footlong.Input.XRKeyCode.Secondary, R);
                            Log(k, "Valve PrimaryButtonTouch / SecondaryButtonTouch fallback", touchOk ? "PASS" : "FAIL",
                                $"L({I.GetTouch(Footlong.Input.XRKeyCode.Primary, L)},{I.GetTouch(Footlong.Input.XRKeyCode.Secondary, L)}) R({I.GetTouch(Footlong.Input.XRKeyCode.Primary, R)},{I.GetTouch(Footlong.Input.XRKeyCode.Secondary, R)})");
                        }
                        finally
                        {
                            left = savedLeft;
                            right = savedRight;
                            ControllerProfiles.ResetState();
                        }
                    }
                }
            }
            finally
            {
                ControllerProfiles.TestSource = null;
                ControllerProfiles.DeltaTime = null;
                ControllerProfiles.ResetState();
                SetIndexGripMode(null);
            }

            yield return SenseThumbChecks();
            PoseChecks(devicePresent);
            ParserCheck();
            EyeGazeChecks();
            Debug.Log($"[PortTest] controllers: SUMMARY {pass} PASS, {fail} FAIL, {gap} GAP{(failures.Count > 0 ? " - failed: " + string.Join("; ", failures) : "")} (expected gaps: KHR simple has select + menu only)");
        }

        // ------------------------------------------------------------------ PlayStation VR2 Sense thumb (RecompSenseThumb)
        // SteamVR presents the Sense controllers as the Touch profile (a player's log: 'Oculus Touch Controller OpenXR'
        // under the system "SteamVR/OpenXR : playstation_vr2"). On Quest the face buttons put the thumb down and the stick
        // does not (checked with the original game). With a made-up Touch device on a made-up PS VR2 system, the free
        // hand's thumb in the pose the game is given (Input.GetHandTracking: what HandAnimator copies to the glove) must
        // rest at the game's ClosedHand thumb while a face button is touched, or pressed without its touch from the
        // runtime, and open again when let go; the stick (touched, pressed, or tilted) must leave it open, on both hands,
        // with finger tracking on and off, and with the runtime's finger joints, also when the joints' own thumb is down
        // (the thumb on the stick). Unchanged: a Touch controller on any other headset and an Index controller on a PS VR2.
        // Before RecompSenseThumb (or with -pcvr-sense-thumb off) the press-without-touch and joints checks fail.
        const string SenseSystemName = "SteamVR/OpenXR : playstation_vr2";
        const float ThumbTolerance = 6f;

        static float ThumbFrom(Footlong.Input.XRHand hand, HandPose pose)
        {
            var given = I.GetHandTracking(hand);
            float worst = 0f;
            for (int i = 2; i < 26; i++)
                if (HandPose.GetFingerFromBone(i) == 0) worst = Mathf.Max(worst, Quaternion.Angle(given.boneRotations[i], pose.boneRotations[i]));
            return worst;
        }

        static IEnumerator Hold(float seconds)
        {
            float t0 = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - t0 < seconds) yield return null;
        }

        static DeviceSpec Spec(string key)
        {
            foreach (var d in Devices) if (d.key == key) return d;
            return null;
        }

        // the game's open pose with ClosedHand's thumb (the joints of a hand whose thumb is down on the stick)
        static HandPose ThumbDown(Footlong.Input.XRHand hand, HandPose open, HandPose fist)
        {
            var p = new HandPose(hand);
            for (int i = 0; i < 26; i++)
            {
                bool thumb = HandPose.GetFingerFromBone(i) == 0;
                p.bonePositions[i] = thumb ? fist.bonePositions[i] : open.bonePositions[i];
                p.boneRotations[i] = thumb ? fist.boneRotations[i] : open.boneRotations[i];
            }
            return p;
        }

        IEnumerator SenseThumbChecks()
        {
            const string k = "psvr2";
            var L = Footlong.Input.XRHand.Left;
            var R = Footlong.Input.XRHand.Right;

            // the rules, without the game
            bool names = RecompSenseThumb.IsSenseSystemName(SenseSystemName) && RecompSenseThumb.IsSenseSystemName("PlayStation VR2")
                         && !RecompSenseThumb.IsSenseSystemName("SteamVR/OpenXR : lighthouse") && !RecompSenseThumb.IsSenseSystemName("Oculus Quest 3")
                         && !RecompSenseThumb.IsSenseSystemName("") && !RecompSenseThumb.IsSenseSystemName(null);
            Log(k, "system name decides (playstation_vr2 yes; lighthouse, Quest, none no)", names ? "PASS" : "FAIL", $"'{SenseSystemName}' -> {RecompSenseThumb.IsSenseSystemName(SenseSystemName)}");
            var parse = new (string[] a, RecompSenseThumb.Mode m)[]
            {
                (new string[0], RecompSenseThumb.Mode.Auto), (new[] { "x.exe", "-pcvr-sense-thumb", "off" }, RecompSenseThumb.Mode.Off),
                (new[] { "-PCVR-SENSE-THUMB", "ON" }, RecompSenseThumb.Mode.On), (new[] { "-pcvr-sense-thumb", "maybe" }, RecompSenseThumb.Mode.Auto),
                (new[] { "-pcvr-sense-thumb" }, RecompSenseThumb.Mode.Auto),
            };
            var badParse = new List<string>();
            foreach (var (a, m) in parse) if (RecompSenseThumb.ParseSwitch(a) != m) badParse.Add($"[{string.Join(" ", a)}] -> {RecompSenseThumb.ParseSwitch(a)}");
            Log(k, "-pcvr-sense-thumb on|off|auto", badParse.Count == 0 ? "PASS" : "FAIL", badParse.Count == 0 ? $"{parse.Length} command lines read as expected" : string.Join("; ", badParse));

            var touchSpec = Spec("oculus");
            var indexSpec = Spec("index");
            if (touchSpec == null || indexSpec == null) { Log(k, "thumb", "FAIL", "no Touch or Index device spec"); yield break; }
            spec = touchSpec;
            var wrong = new List<string>();
            if (RecompSenseThumb.ThumbOn(Make(touchSpec), out int present, out _)) wrong.Add("rests at rest");
            foreach (var u in new[] { "PrimaryTouch", "SecondaryTouch", "ThumbrestTouch", "PrimaryButton", "SecondaryButton" })
            {
                var f = Make(touchSpec);
                f.bools[u] = true;
                if (!RecompSenseThumb.ThumbOn(f, out _, out _)) wrong.Add(u + " does not rest it");
            }
            foreach (var u in new[] { "Primary2DAxisTouch", "Primary2DAxisClick" })
            {
                var f = Make(touchSpec);
                f.bools[u] = true;
                if (RecompSenseThumb.ThumbOn(f, out _, out int seenOn)) wrong.Add(u + " rests it");
                if ((seenOn & (1 << Array.IndexOf(RecompSenseThumb.Inputs, u))) == 0) wrong.Add(u + " not seen for the log");
            }
            var tilted = Make(touchSpec); tilted.vectors["Primary2DAxis"] = new Vector2(0f, 0.9f);
            if (RecompSenseThumb.ThumbOn(tilted, out _, out int tiltOn)) wrong.Add("stick tilted rests it");
            if ((tiltOn & (1 << (RecompSenseThumb.Inputs.Length - 1))) == 0) wrong.Add("stick tilt not seen for the log");
            var trigger = Make(touchSpec); trigger.bools["TriggerTouch"] = true; trigger.floats["Trigger"] = 1f; trigger.floats["Grip"] = 1f;
            if (RecompSenseThumb.ThumbOn(trigger, out _, out _)) wrong.Add("trigger and grip rest it");
            if (RecompSenseThumb.ThumbOn(new ControllerProfiles.FakeSource(), out _, out _)) wrong.Add("a device without the inputs rests it");
            Log(k, "thumb rule on a Touch-profile device (face button touch or press and thumb rest: yes; stick touch, press, tilt, trigger, grip: no)", wrong.Count == 0 ? "PASS" : "FAIL",
                wrong.Count == 0 ? $"inputs read: {RecompSenseThumb.Describe(present)}" : "wrong: " + string.Join(", ", wrong));

            // in the running game
            if (Singleton<Footlong.Input>.I == null || Footlong.Platform.Current == null) { Log(k, "hand", "FAIL", "no Footlong.Input or Platform.Current"); yield break; }
            HandPose fistR = RecompFingers.FistPose(false), fistL = RecompFingers.FistPose(true);
            HandPose openR = HandPose.Default(R), openL = HandPose.Default(L);
            if (fistR == null || fistL == null) { Log(k, "hand", "FAIL", "the game's ClosedHand pose is not readable"); yield break; }
            HandPose thumbDownR = ThumbDown(R, openR, fistR), thumbDownL = ThumbDown(L, openL, fistL);
            if (RecompSenseThumb.SwitchMode != RecompSenseThumb.Mode.Auto)
                Debug.Log($"[PortTest] controllers: psvr2: this run has {RecompSenseThumb.Switch} {RecompSenseThumb.SwitchMode.ToString().ToLowerInvariant()} (checks below expect auto)");

            var settings = RecompSettings.Current;
            int before = settings.fingerTracking;
            left = Make(touchSpec); right = Make(touchSpec);
            ControllerProfiles.ResetState();
            ControllerProfiles.TestSource = h => h == L ? left : right;
            RecompSenseThumb.ResetLog();
            try
            {
                RecompSenseThumb.SetTestSystem(SenseSystemName);
                settings.fingerTracking = 1;   // automatic (the default); no joints on the desktop
                RecompSettings.NotifyChanged(saveNow: false);

                // curled: true = the thumb at ClosedHand's, false = at the open pose's
                IEnumerator Case(string name, Footlong.Input.XRHand hand, Action<ControllerProfiles.FakeSource> press, bool curled, string why)
                {
                    Rest();
                    press?.Invoke(hand == L ? left : right);
                    yield return Hold(0.7f);   // the hand's smoothing (rates 30 to 50 per second) has long settled
                    float toFist = ThumbFrom(hand, hand == L ? fistL : fistR), toOpen = ThumbFrom(hand, hand == L ? openL : openR);
                    bool ok = curled ? toFist < ThumbTolerance : toOpen < ThumbTolerance;
                    Log(k, $"{name} {hand}", ok ? "PASS" : "FAIL",
                        $"thumb {toFist:F1} deg from ClosedHand's, {toOpen:F1} deg from the open pose's (want {(curled ? "down" : "open")}: {why}); profile {ControllerProfiles.Key(hand == L ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile)}, sense {RecompSenseThumb.Applies(hand)}, joints {RecompFingers.Active(hand == L)}");
                }

                Action<ControllerProfiles.FakeSource> stickTouch = f => f.bools["Primary2DAxisTouch"] = true;
                Action<ControllerProfiles.FakeSource> stickPress = f => { f.bools["Primary2DAxisTouch"] = true; f.bools["Primary2DAxisClick"] = true; };
                Action<ControllerProfiles.FakeSource> stickTilt = f => { f.bools["Primary2DAxisTouch"] = true; f.vectors["Primary2DAxis"] = new Vector2(0.5f, 0f); };
                Action<ControllerProfiles.FakeSource> faceTouch = f => f.bools["PrimaryTouch"] = true;
                Action<ControllerProfiles.FakeSource> facePressNoTouch = f => f.bools["SecondaryButton"] = true;

                // the stick and the face buttons on each hand: finger tracking on (no joints), then off
                foreach (int tracking in new[] { 1, 0 })
                {
                    settings.fingerTracking = tracking;
                    RecompSettings.NotifyChanged(saveNow: false);
                    string t = tracking == 0 ? "finger tracking off" : "finger tracking on, no joints";
                    foreach (var h in new[] { R, L })
                    {
                        yield return Case($"PS VR2, {t}, nothing touched: thumb open", h, null, false, "as on Quest");
                        yield return Case($"PS VR2, {t}, stick touched: thumb open", h, stickTouch, false, "the stick does not put the thumb down on Quest");
                        yield return Case($"PS VR2, {t}, stick pressed: thumb open", h, stickPress, false, "as on Quest");
                        yield return Case($"PS VR2, {t}, stick tilted: thumb open", h, stickTilt, false, "as on Quest");
                        yield return Case($"PS VR2, {t}, face button touched: thumb down", h, faceTouch, true, "as on Quest");
                        yield return Case($"PS VR2, {t}, face button pressed, no touch from the runtime: thumb down", h, facePressNoTouch, true, "the same act as on Quest: the thumb on the button");
                        yield return Case($"PS VR2, {t}, let go: thumb open again", h, null, false, "as on Quest");
                    }
                }
                settings.fingerTracking = 1;
                RecompSettings.NotifyChanged(saveNow: false);

                // the runtime's finger joints with the thumb down (on the stick): the thumb still follows the face buttons only
                RecompFingers.TestJoints = (isLeft, pos) => { RecompFingers.PosePositions(isLeft ? thumbDownL : thumbDownR, pos); return true; };
                foreach (var h in new[] { R, L })
                {
                    yield return Case("PS VR2 with finger joints (their thumb down), stick touched: thumb open", h, stickTouch, false, "the joints' thumb would show the stick, which Quest never does");
                    bool joints = RecompFingers.Active(h == L);
                    Log(k, $"PS VR2 with finger joints: the joints are in use {h}", joints ? "PASS" : "FAIL", RecompFingers.Describe());
                    yield return Case("PS VR2 with finger joints (their thumb down), stick tilted: thumb open", h, stickTilt, false, "as on Quest");
                    yield return Case("PS VR2 with finger joints (their thumb down), face button touched: thumb down", h, faceTouch, true, "as on Quest");
                    yield return Case("PS VR2 with finger joints (their thumb down), let go: thumb open", h, null, false, "as on Quest");
                }
                RecompFingers.TestJoints = null;

                int seen = RecompSenseThumb.Seen(false);
                bool logged = (seen & (1 << Array.IndexOf(RecompSenseThumb.Inputs, "Primary2DAxisTouch"))) != 0
                              && (seen & (1 << Array.IndexOf(RecompSenseThumb.Inputs, "PrimaryTouch"))) != 0
                              && (seen & (1 << Array.IndexOf(RecompSenseThumb.Inputs, "SecondaryButton"))) != 0;
                Log(k, "the log names the inputs that arrived (stick touch too, for information)", logged ? "PASS" : "FAIL", $"right hand seen: {RecompSenseThumb.Describe(seen)}");

                // unchanged: a Touch controller on another headset
                RecompSenseThumb.SetTestSystem("SteamVR/OpenXR : lighthouse");
                yield return Case("Touch on another headset, stick touched: thumb open (unchanged)", R, stickTouch, false, "the game reads no stick touch");
                yield return Case("Touch on another headset, face button touched: thumb down (unchanged)", R, faceTouch, true, "as on Quest");

                // unchanged: an Index controller on a PS VR2
                RecompSenseThumb.SetTestSystem(SenseSystemName);
                spec = indexSpec; left = Make(indexSpec); right = Make(indexSpec);
                ControllerProfiles.ResetState();
                yield return Case("Index on a PS VR2, stick touched: thumb open (unchanged)", R, stickTouch, false, "only Touch-profile hands are Sense hands");
            }
            finally
            {
                RecompFingers.TestJoints = null;
                ControllerProfiles.TestSource = null;
                ControllerProfiles.ResetState();
                RecompSenseThumb.SetTestSystem(null);
                RecompSenseThumb.ResetLog();
                settings.fingerTracking = before;
                RecompSettings.NotifyChanged(saveNow: false);
            }
        }

        // ------------------------------------------------------------------ pose
        // #350's constant from the binary's raw bits (OpenXR axes) -> Unity, as VrInputProbe does
        static float Bits(uint u) => BitConverter.ToSingle(BitConverter.GetBytes(u), 0);
        static readonly Quaternion OvrRot = new Quaternion(-Bits(0xBF000000u), -Bits(0x80000000u), Bits(0x80000000u), Bits(0x3F5DB3D7u));
        static readonly Vector3 OvrPos = new Vector3(0f, Bits(0xBCA0E632u), -Bits(0xBD3C5653u));

        // the table restated (NOTES.md section 3 / recomp_controller_offsets.default.json): key -> (euler, position), left hand
        static readonly Dictionary<string, (Vector3 e, Vector3 p)> Expected = new Dictionary<string, (Vector3, Vector3)>
        {
            { "index", (new Vector3(-10f, 0f, 0f), new Vector3(0f, 0f, 0.020f)) },
            { "vive", (new Vector3(-9f, 0f, 0f), Vector3.zero) },
            { "steamframe", (new Vector3(-17.5f, 0f, 0f), new Vector3(0f, 0.010f, 0.028f)) },
        };

        void PoseChecks(bool devicePresent)
        {
            var platform = Footlong.Platform.Current;
            if (platform == null) { Log("pose", "all", "FAIL", "no Platform.Current"); return; }
            if (devicePresent) { Log("pose", "composition", "GAP", "an XR controller is connected: the fake profile cannot replace its grip - run without a headset"); return; }
            if (Footlong.Platforms.PCVRPlatform.ControllerPoseOverride != null) { Log("pose", "composition", "GAP", "PCVRPlatform.ControllerPoseOverride is set by another probe"); return; }
            string mode = null;
            var a = Environment.GetCommandLineArgs();
            for (int i = 0; i < a.Length - 1; i++) if (a[i] == "-pcvr-controller-pose") mode = a[i + 1];
            if (mode != null && mode != "ovr") { Log("pose", "composition", "GAP", "-pcvr-controller-pose " + mode); return; }
            foreach (var d in Devices)
            {
                spec = d; left = Make(d); right = Make(d);
                ControllerProfiles.ResetState();
                ControllerProfiles.TestSource = h => h == Footlong.Input.XRHand.Left ? left : right;
                try
                {
                    foreach (var h in new[] { Footlong.Input.XRHand.Left, Footlong.Input.XRHand.Right })
                    {
                        Pose game = platform.GetControllerTracking(h);
                        Vector3 cp = Vector3.zero; Quaternion cr = Quaternion.identity;
                        if (Expected.TryGetValue(d.key, out var c))
                        {
                            bool r = h == Footlong.Input.XRHand.Right;
                            cp = r ? new Vector3(-c.p.x, c.p.y, c.p.z) : c.p;
                            cr = Quaternion.Euler(c.e.x, r ? -c.e.y : c.e.y, r ? -c.e.z : c.e.z);
                        }
                        // grip = identity at the origin (no XR device): game = (cp, cr) x (OvrPos, OvrRot)
                        Vector3 expP = cp + cr * OvrPos;
                        Quaternion expQ = cr * OvrRot;
                        float mm = (game.position - expP).magnitude * 1000f, deg = Quaternion.Angle(game.rotation, expQ);
                        // exact float equality (Vector3 / Quaternion == are approximate)
                        bool exact = game.position.x.Equals(OvrPos.x) && game.position.y.Equals(OvrPos.y) && game.position.z.Equals(OvrPos.z)
                                     && game.rotation.x.Equals(OvrRot.x) && game.rotation.y.Equals(OvrRot.y) && game.rotation.z.Equals(OvrRot.z) && game.rotation.w.Equals(OvrRot.w);
                        bool identityProfile = !Expected.ContainsKey(d.key);
                        bool ok = identityProfile ? exact : (mm < 0.01f && deg < 0.01f);
                        Log(d.key, $"pose {h}", ok ? "PASS" : "FAIL", $"game pose = correction x OVR ({mm:F4} mm, {deg:F4} deg){(identityProfile ? (exact ? "; bit-identical to #350" : "; NOT bit-identical to #350") : $"; correction euler {cr.eulerAngles:F1} position {cp:F3}")}");
                    }
                }
                finally
                {
                    ControllerProfiles.TestSource = null;
                    ControllerProfiles.ResetState();
                }
            }
        }

        void ParserCheck()
        {
            var t = new ControllerProfiles.Correction[ControllerProfiles.Keys.Length];
            string json = "{ \"profiles\": { \"index\": { \"euler\": [-12.5, 1, 0], \"position\": [0, 0.002, 0.015] }, \"wmr\": { \"euler\": [3, 0, 0] }, \"nonsense\": { \"euler\": [9, 9, 9] } } }";
            int n = ControllerProfiles.ParseFile(json, t);
            var ix = t[(int)ControllerProfiles.Profile.Index];
            var wm = t[(int)ControllerProfiles.Profile.Wmr];
            bool ok = n == 2 && ix.euler == new Vector3(-12.5f, 1f, 0f) && ix.position == new Vector3(0f, 0.002f, 0.015f) && wm.euler == new Vector3(3f, 0f, 0f) && wm.position == Vector3.zero;
            Log("override", "recomp_controller_offsets.json parser", ok ? "PASS" : "FAIL", $"{n} profiles read; index {ix.euler} {ix.position:F3}; wmr {wm.euler}");
        }

        // ------------------------------------------------------------------ eye gaze (RecompEyeGaze)
        // the plugin's eye gaze device (EyeGazeInteraction's localized name; usages of its pose, none of a controller's)
        static ControllerProfiles.FakeSource EyeFake()
        {
            var f = new ControllerProfiles.FakeSource { name = "Eye Tracking OpenXR", manufacturer = "" };
            f.bools["IsTracked"] = true;
            f.vectors3["DevicePosition"] = Vector3.zero;
            f.vectors3["gazePosition"] = Vector3.zero;
            return f;
        }

        // A refused eye gaze action costs every controller (the plugin attaches no action at all), so the eye gaze input
        // is only used when foveation follows the eyes: the defaults, the decision for every combination, the switch,
        // and what the boot decided in this run (automated: foveation Off, so the feature must be left out).
        void EyeGazeChecks()
        {
            var def = new RecompSettings();
            bool w = RecompEyeGaze.Decide(def.foveation, def.foveationEyeTracking, RecompEyeGaze.Mode.Auto, out string why);
            Log("eyegaze", "default settings use no eye gaze input", !w ? "PASS" : "FAIL",
                $"foveation {def.foveation}, follows eyes {def.foveationEyeTracking} -> {(w ? "used" : "not used")} ({why})");

            int cases = 0;
            var wrong = new List<string>();
            foreach (var mode in new[] { RecompEyeGaze.Mode.Auto, RecompEyeGaze.Mode.On, RecompEyeGaze.Mode.Off })
                for (int fov = 0; fov <= 3; fov++)
                    foreach (bool eyes in new[] { false, true })
                    {
                        cases++;
                        bool expected = mode == RecompEyeGaze.Mode.Off ? false : mode == RecompEyeGaze.Mode.On ? true : fov > 0 && eyes;
                        if (RecompEyeGaze.Decide(fov, eyes, mode, out _) != expected) wrong.Add($"{mode}/{fov}/{eyes}");
                    }
            Log("eyegaze", "decision: only when foveation is on and follows the eyes", wrong.Count == 0 ? "PASS" : "FAIL",
                wrong.Count == 0 ? $"{cases} combinations as expected" : "wrong for " + string.Join(", ", wrong));

            var parse = new (string[] args, RecompEyeGaze.Mode mode)[]
            {
                (new string[0], RecompEyeGaze.Mode.Auto),
                (new[] { "game.exe", "-pcvr-eye-gaze", "off" }, RecompEyeGaze.Mode.Off),
                (new[] { "-PCVR-EYE-GAZE", "ON" }, RecompEyeGaze.Mode.On),
                (new[] { "-pcvr-eye-gaze", "auto" }, RecompEyeGaze.Mode.Auto),
                (new[] { "-pcvr-eye-gaze" }, RecompEyeGaze.Mode.Auto),
                (new[] { "-pcvr-eye-gaze", "maybe" }, RecompEyeGaze.Mode.Auto),
            };
            var badParse = new List<string>();
            foreach (var (a, m) in parse)
                if (RecompEyeGaze.ParseSwitch(a) != m) badParse.Add($"[{string.Join(" ", a)}] -> {RecompEyeGaze.ParseSwitch(a)}");
            Log("eyegaze", "-pcvr-eye-gaze on|off|auto", badParse.Count == 0 ? "PASS" : "FAIL",
                badParse.Count == 0 ? $"{parse.Length} command lines read as expected" : string.Join("; ", badParse));

            // this run's boot decision
            var cur = RecompSettings.Current;
            bool wantNow = RecompEyeGaze.Decide(cur.foveation, cur.foveationEyeTracking, RecompEyeGaze.SwitchMode, out string whyNow);
            object feature = RecompEyeGaze.FindFeature(out string note);
            string detail = $"status: {RecompEyeGaze.Status}; feature {note}";
            if (!RecompEyeGaze.Decided) Log("eyegaze", "boot decision", "FAIL", "RecompEyeGaze.Boot did not run");
            else if (wantNow) Log("eyegaze", "boot decision", "GAP", $"this run wants the eye gaze input ({whyNow}); {detail}");
            else if (feature == null || Application.isEditor) Log("eyegaze", "boot decision", "GAP", $"no eye gaze feature to leave out here; {detail}");
            else
            {
                bool ok = !RecompEyeGaze.Wanted && RecompEyeGaze.LeftOut && !RecompEyeGaze.InSession && !RecompEyeGaze.FeatureEnabled(feature);
                Log("eyegaze", "boot decision: the eye gaze feature is left out", ok ? "PASS" : "FAIL",
                    $"wanted {RecompEyeGaze.Wanted}, left out {RecompEyeGaze.LeftOut}, in session {RecompEyeGaze.InSession}, feature enabled now {RecompEyeGaze.FeatureEnabled(feature)}; {detail}");
            }

            // on a headset with an eye tracker: its device is never at a hand node (the game reads the hands by node)
            var eyeDevices = new List<InputDevice>();
            InputDevices.GetDevicesWithCharacteristics(InputDeviceCharacteristics.EyeTracking, eyeDevices);
            if (eyeDevices.Count > 0)
            {
                List<InputDevice> hands = new List<InputDevice>(), tmp = new List<InputDevice>();
                InputDevices.GetDevicesAtXRNode(XRNode.LeftHand, tmp); hands.AddRange(tmp);
                InputDevices.GetDevicesAtXRNode(XRNode.RightHand, tmp); hands.AddRange(tmp);
                bool clash = eyeDevices.Exists(e => hands.Contains(e));
                Log("eyegaze", "real eye tracker device not at a hand node", clash ? "FAIL" : "PASS",
                    $"{eyeDevices.Count} eye device(s) ('{eyeDevices[0].name}'), {hands.Count} hand device(s)");
            }
        }
    }
}
