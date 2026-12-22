using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Footlong;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.XR;

namespace PortTest
{
    // PORT (wp-recomp) - NOT recovered code: the free hand's thumb on PlayStation VR2 Sense controllers.
    //
    // On Quest the free hand's thumb rests (curls toward the game's ClosedHand pose) while the thumb touches a face
    // button or the thumb rest (PCVRPlatform / MetaPlatform DoFallbackHandAnim: Input.GetTouch Primary, Secondary,
    // Stick, and Thumbrest; the game's Input has no stick touch, so GetTouch(Stick) is always false). Checked on a
    // Quest with the original game (project owner, 2026-12-14): the face buttons put the thumb down, the stick does not.
    //
    // A player's report (RETUBED 0.2.10, PS VR2 on SteamVR): "thumb is always fully out no matter if I'm touching the
    // joysticks or face buttons". SteamVR 2.19.7 offers no interaction profile of its own for the Sense controllers (no
    // Sony extension among the 44 it lists), so it presents them as the profile it emulates for them: the player's log
    // has "controller 'Oculus Touch Controller OpenXR' (Oculus) -> profile oculus" under the system
    // "SteamVR/OpenXR : playstation_vr2". The game then reads them as Touch controllers, unchanged, and:
    //   - which Touch touch paths SteamVR fills from the Sense's touch sensors is up to SteamVR's emulation (the logs
    //     cannot show it); a face-button press may arrive without its touch;
    //   - with finger tracking on "automatic" (the default) the free hand takes its fingers from the hand joints the
    //     runtime gives for the controller, and then the thumb is the joints' thumb only, face button or not.
    // So, for a hand whose controller is a Sense controller (an OpenXR system named PlayStation VR2, or the PSVR2
    // toolkit connected, and the hand's controller seen as the Touch profile), the thumb follows the Quest rule: it
    // rests while a face button is touched, or pressed when the runtime passes the press without its touch (the same
    // physical act: a thumb on the button), or the thumb rest is touched (the game's own input; the Sense has no thumb
    // rest, so it never fires). The stick (touched, pressed, or tilted) does nothing to the thumb, as on Quest.
    // With the runtime's finger joints the other four fingers still come from the joints, but the thumb is the face-button
    // rule alone: the joints' thumb would follow the real thumb onto the stick too, which Quest never shows. Without
    // joints the hand is the Quest hand's own three values (PCVRPlatform's targets) with that thumb. Any other
    // controller, and Touch controllers on any other headset, are not touched. This goes through
    // PCVRPlatform.FingerCurlSource (RecompFingers), also with finger tracking off.
    //   -pcvr-sense-thumb on|off|auto   on: every controller seen as the Touch profile is treated as a Sense controller;
    //                                   off: never; auto (default): as above
    // Logged: the OpenXR system's name and the decision (once per OpenXR instance); per hand, the thumb-area inputs the
    // controller has (face buttons, thumb rest, and stick, the stick for information only), and the first time each one
    // is seen on (so a player's log shows which touches SteamVR passes); whether the runtime's finger joints were in
    // use, and how far their own thumb went (not shown on the hand).
    public sealed class RecompSenseThumb : MonoBehaviour
    {
        public const string Switch = "-pcvr-sense-thumb";
        public const float PollSeconds = 0.5f;
        public const float StickTilt = 0.2f;

        public enum Mode { Auto, On, Off }

        public static Mode SwitchMode { get; private set; } = Mode.Auto;

        /// <summary>The OpenXR system's name (xrGetSystemProperties), null until read.</summary>
        public static string SystemName { get; private set; }

        /// <summary>The headset is a PlayStation VR2 (by the system's name or the PSVR2 toolkit).</summary>
        public static bool SenseSystem { get; private set; }

        /// <summary>The headset is a Valve Steam Frame / Deckard / Roy (by the OpenXR system name).</summary>
        public static bool SteamFrameSystem { get; private set; }

        /// <summary>The Sense thumb is in use for hands seen as the Touch profile.</summary>
        public static bool Active => SwitchMode == Mode.On || (SwitchMode == Mode.Auto && SenseSystem);

        /// <summary>The thumb-area inputs, as the Unity OpenXR plugin names the Touch profile's usages; bit i of a mask is
        /// Inputs[i], the last bit is the stick tilted past StickTilt. Only RestMask's inputs rest the thumb; the stick's
        /// are read for the log only.</summary>
        public static readonly string[] Inputs = { "PrimaryTouch", "SecondaryTouch", "ThumbrestTouch", "PrimaryButton", "SecondaryButton", "Primary2DAxisTouch", "Primary2DAxisClick", "Primary2DAxis" };

        static readonly string[] InputNames = { "face button 1 touch", "face button 2 touch", "thumb rest touch", "face button 1 press", "face button 2 press", "stick touch, log only", "stick press, log only", "stick tilted, log only" };

        /// <summary>The inputs that rest the thumb (Quest: face buttons and thumb rest): Inputs[0..4].</summary>
        public const int RestMask = (1 << 5) - 1;

        static RecompSenseThumb instance;
        static string testSystem;
        static bool testing;
        static ulong lastInstance;
        static float nextPoll;

        // ------------------------------------------------------------------ the switch and the system

        public static Mode ParseSwitch(string[] args)
        {
            if (args == null) return Mode.Auto;
            for (int i = 0; i < args.Length; i++)
            {
                if (!string.Equals(args[i], Switch, StringComparison.OrdinalIgnoreCase)) continue;
                string v = i + 1 < args.Length ? (args[i + 1] ?? "").Trim().ToLowerInvariant() : "";
                if (v == "on" || v == "1" || v == "true") return Mode.On;
                if (v == "off" || v == "0" || v == "false") return Mode.Off;
                return Mode.Auto;
            }
            return Mode.Auto;
        }

        /// <summary>Whether an OpenXR system name is a PlayStation VR2 (SteamVR: "SteamVR/OpenXR : playstation_vr2").</summary>
        public static bool IsSenseSystemName(string name)
        {
            string n = (name ?? "").ToLowerInvariant();
            return n.Contains("playstation_vr2") || n.Contains("playstation vr2") || n.Contains("psvr2") || n.Contains("ps vr2");
        }

        /// <summary>Whether an OpenXR system name is a Valve Steam Frame / Deckard / Roy headset.</summary>
        public static bool IsSteamFrameSystemName(string name)
        {
            string n = (name ?? "").ToLowerInvariant();
            return n.Contains("steam_frame") || n.Contains("steam frame") || n.Contains("steamframe") || n.Contains("deckard") || n.Contains("roy");
        }

        /// <summary>Probe seam: decide by this system name instead of the runtime's (null: the runtime's again).</summary>
        public static void SetTestSystem(string name)
        {
            testing = name != null;
            testSystem = name;
            Decide();
        }

        static void Decide()
        {
            bool was = Active;
            bool wasSf = SteamFrameSystem;
            SenseSystem = testing ? IsSenseSystemName(testSystem) : (IsSenseSystemName(SystemName) || ToolkitConnected());
            SteamFrameSystem = testing ? IsSteamFrameSystemName(testSystem) : IsSteamFrameSystemName(SystemName);
            ControllerProfiles.AutoSteamFrame = SteamFrameSystem;
            if (SteamFrameSystem != wasSf) ControllerProfiles.ResetState();
            if (Active != was) RecompFingers.Refresh();
        }

        static bool ToolkitConnected()
        {
            try { return RecompPsvr2.Available && RecompPsvr2.TestBackend == null; }   // not the psvr2 probe's made-up toolkit
            catch (Exception) { return false; }
        }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            SwitchMode = ParseSwitch(Environment.GetCommandLineArgs());
            var go = new GameObject("Recomp.SenseThumb");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompSenseThumb>();
            if (SwitchMode != Mode.Auto) Debug.Log($"[Recomp] sense thumb: {Switch} {SwitchMode.ToString().ToLowerInvariant()}");
        }

        void Update()
        {
            if (Time.realtimeSinceStartup < nextPoll) return;
            nextPoll = Time.realtimeSinceStartup + PollSeconds;
            if (testing) return;
            ulong inst = XrInstance();
            if (inst != lastInstance)
            {
                lastInstance = inst;
                if (inst != 0)
                {
                    SystemName = ReadSystemName(inst, out string error);
                    Decide();
                    Debug.Log("[Recomp] sense thumb: OpenXR system " + (SystemName != null ? "'" + SystemName + "'" : "name not read (" + error + ")")
                              + (ToolkitConnected() ? ", PSVR2 toolkit connected" : "")
                              + (Active ? " -> PlayStation VR2 Sense controllers: a hand seen as the Touch profile rests its thumb on a face button (touch, or a press without its touch), not on the stick, as on Quest"
                                        : SwitchMode == Mode.Off ? " -> off (" + Switch + " off)" : " -> not a PlayStation VR2: controllers as they are"));
                }
            }
            else if (!SenseSystem && SwitchMode == Mode.Auto && ToolkitConnected())
            {
                Decide();   // the toolkit connects on its own time
                if (Active) Debug.Log("[Recomp] sense thumb: PSVR2 toolkit connected -> PlayStation VR2 Sense controllers: a hand seen as the Touch profile rests its thumb on a face button, not on the stick, as on Quest");
            }
        }

        // ------------------------------------------------------------------ the thumb

        /// <summary>Whether this hand's thumb follows the Sense controller's thumb inputs now.</summary>
        public static bool Applies(Footlong.Input.XRHand hand)
        {
            if (!Active) return false;
            var p = hand == Footlong.Input.XRHand.Left ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile;
            return p == ControllerProfiles.Profile.Oculus;
        }

        /// <summary>Reads the thumb-area inputs of a controller: present = the inputs it has, on = those on now (both
        /// with the stick's, for the log). True when one of RestMask's is on: a face button touched or pressed, or the
        /// thumb rest touched; never for the stick.</summary>
        public static bool ThumbOn(ControllerProfiles.Source s, out int present, out int on)
        {
            present = 0;
            on = 0;
            if (s == null) return false;
            for (int i = 0; i < Inputs.Length - 1; i++)
            {
                if (!s.TryGetBool(Inputs[i], out bool b)) continue;
                present |= 1 << i;
                if (b) on |= 1 << i;
            }
            int last = Inputs.Length - 1;
            if (s.TryGetVector2(Inputs[last], out Vector2 stick))
            {
                present |= 1 << last;
                if (stick.magnitude > StickTilt) on |= 1 << last;
            }
            return (on & RestMask) != 0;
        }

        sealed class DeviceReader : ControllerProfiles.Source
        {
            public InputDevice device;
            public override string Name => device.name;
            public override string Manufacturer => device.manufacturer;
            public override bool TryGetBool(string usage, out bool value) => device.TryGetFeatureValue(new InputFeatureUsage<bool>(usage), out value);
            public override bool TryGetFloat(string usage, out float value) => device.TryGetFeatureValue(new InputFeatureUsage<float>(usage), out value);
            public override bool TryGetVector2(string usage, out Vector2 value) => device.TryGetFeatureValue(new InputFeatureUsage<Vector2>(usage), out value);
        }

        static readonly DeviceReader readerLeft = new DeviceReader(), readerRight = new DeviceReader();

        // the hand's controller as Footlong.Input reads it: the probe's made-up device, or the XR device at the hand node
        static ControllerProfiles.Source SourceFor(Footlong.Input.XRHand hand)
        {
            var test = ControllerProfiles.TestSource?.Invoke(hand);
            if (test != null) return test;
            bool left = hand == Footlong.Input.XRHand.Left;
            var d = InputDevices.GetDeviceAtXRNode(left ? XRNode.LeftHand : XRNode.RightHand);
            if (!d.isValid) return null;
            var r = left ? readerLeft : readerRight;
            r.device = d;
            return r;
        }

        /// <summary>RecompFingers' finger values for a Sense hand (0 = the open pose, 1 = ClosedHand; thumb, index,
        /// middle, ring, little). The thumb is the Quest rule (RestMask) in every case. tracked: curl holds the runtime's
        /// finger joints, kept for the other four fingers; the joints' thumb is not used (it would also go down on the
        /// stick, which Quest never shows). Otherwise: the Quest hand's own targets. False only without the game's Input.</summary>
        public static bool Fill(Footlong.Input.XRHand hand, float[] curl, bool tracked)
        {
            bool thumb = ThumbOn(SourceFor(hand), out int present, out int on);
            Note(hand, present, on, tracked, tracked ? curl[0] : 0f);
            if (tracked)
            {
                curl[0] = thumb ? 1f : 0f;
                return true;
            }
            var input = Singleton<Footlong.Input>.I;
            if (!(bool)input) return false;
            curl[0] = thumb ? 1f : 0f;
            // as PCVRPlatform.DoFallbackHandAnim: a touched trigger or grip rests the finger at 0.3, its value closes it
            float trigger = input.GetAxis1D(Footlong.Input.XRKeyCode.Trigger, hand);
            float triggerRest = (input.GetTouch(Footlong.Input.XRKeyCode.Trigger, hand) || 0.01f < trigger) ? 0.3f : 0f;
            curl[1] = triggerRest + Mathf.Clamp01(trigger) * (1f - triggerRest);
            float grip = input.GetAxis1D(Footlong.Input.XRKeyCode.Grip, hand);
            float gripRest = (input.GetTouch(Footlong.Input.XRKeyCode.Grip, hand) || 0.01f < grip) ? 0.3f : 0f;
            curl[2] = curl[3] = curl[4] = gripRest + Mathf.Clamp01(grip) * (1f - gripRest);
            return true;
        }

        // ------------------------------------------------------------------ what arrives (for the log)

        struct HandLog
        {
            public bool described;
            public int seen;
            public bool trackedSeen;
            public float trackedMax;
            public int trackedStep;
        }

        static HandLog logLeft, logRight;

        /// <summary>The thumb inputs seen on so far (mask over Inputs), per hand (probe and log).</summary>
        public static int Seen(bool left) => left ? logLeft.seen : logRight.seen;

        public static string Describe(int mask)
        {
            if (mask == 0) return "none";
            var sb = new StringBuilder();
            for (int i = 0; i < Inputs.Length; i++)
            {
                if ((mask & (1 << i)) == 0) continue;
                if (sb.Length > 0) sb.Append(", ");
                sb.Append(Inputs[i]).Append(" (").Append(InputNames[i]).Append(')');
            }
            return sb.ToString();
        }

        /// <summary>Probe seam: forget what was logged.</summary>
        public static void ResetLog()
        {
            logLeft = default;
            logRight = default;
        }

        static void Note(Footlong.Input.XRHand hand, int present, int on, bool tracked, float trackedThumb)
        {
            bool left = hand == Footlong.Input.XRHand.Left;
            string side = left ? "left" : "right";
            ref HandLog l = ref (left ? ref logLeft : ref logRight);
            if (!l.described && present != 0)
            {
                l.described = true;
                int all = (1 << Inputs.Length) - 1;
                Debug.Log($"[Recomp] sense thumb: {side} hand: the controller has {Describe(present)}; missing {Describe(all & ~present)}");
            }
            int fresh = on & ~l.seen;
            if (fresh != 0)
            {
                l.seen |= on;
                Debug.Log($"[Recomp] sense thumb: {side} hand: {Describe(fresh)} arrived (first at {Time.realtimeSinceStartup:F1} s); seen so far: {Describe(l.seen)}");
            }
            if (tracked)
            {
                if (!l.trackedSeen)
                {
                    l.trackedSeen = true;
                    Debug.Log($"[Recomp] sense thumb: {side} hand: the runtime gives finger joints; they pose the other four fingers, the thumb stays on the face-button rule (joints' own thumb now {trackedThumb:F2}, not shown)");
                }
                if (trackedThumb > l.trackedMax) l.trackedMax = trackedThumb;
                int step = Mathf.Min(3, Mathf.FloorToInt(l.trackedMax / 0.3f));
                if (step > l.trackedStep)
                {
                    l.trackedStep = step;
                    Debug.Log($"[Recomp] sense thumb: {side} hand: the joints' own thumb (not shown) has reached {l.trackedMax:F2} of the game's closed thumb");
                }
            }
        }

        // ------------------------------------------------------------------ the OpenXR system's name

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int GetProcFn(ulong instance, [MarshalAs(UnmanagedType.LPStr)] string name, out IntPtr function);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int GetSystemFn(ulong instance, IntPtr getInfo, out ulong systemId);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int GetSystemPropertiesFn(ulong instance, ulong systemId, IntPtr properties);

        const int TypeSystemGetInfo = 4;        // XR_TYPE_SYSTEM_GET_INFO
        const int TypeSystemProperties = 5;     // XR_TYPE_SYSTEM_PROPERTIES
        const int FormFactorHmd = 1;            // XR_FORM_FACTOR_HEAD_MOUNTED_DISPLAY
        // XrSystemGetInfo: type 0, next 8, formFactor 16; 24 bytes
        // XrSystemProperties: type 0, next 8, systemId 16, vendorId 24, systemName[256] 28, graphicsProperties 284
        //                     (3 x uint32), trackingProperties 296 (2 x XrBool32); 304 bytes
        const int GetInfoSize = 24, PropertiesSize = 304, NameOffset = 28, NameSize = 256;

        static Type OxrType(string name) => Type.GetType(name + ", Unity.XR.OpenXR");

        static FieldInfo FindField(Type t, string name, BindingFlags flags)
        {
            for (; t != null; t = t.BaseType)
            {
                var f = t.GetField(name, flags | BindingFlags.DeclaredOnly);
                if (f != null) return f;
            }
            return null;
        }

        // the XrInstance: the base player's PortHandTracking feature keeps it (OnInstanceCreate), as RecompEyeGaze reads it
        static ulong XrInstance()
        {
            try
            {
                var t = Type.GetType("PortTest.OpenXR.PortHandTracking, PortTest.OpenXR");
                object live = t?.GetField("live", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null);
                object v = live == null ? null : FindField(live.GetType(), "instance", BindingFlags.Instance | BindingFlags.NonPublic)?.GetValue(live);
                return v is ulong u ? u : 0UL;
            }
            catch (Exception)
            {
                return 0UL;
            }
        }

        static string ReadSystemName(ulong instance, out string error)
        {
            error = null;
            IntPtr info = IntPtr.Zero, props = IntPtr.Zero;
            try
            {
                object p = OxrType("UnityEngine.XR.OpenXR.Features.OpenXRFeature")?.GetProperty("xrGetInstanceProcAddr", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null);
                IntPtr gipa = p is IntPtr ip ? ip : IntPtr.Zero;
                if (gipa == IntPtr.Zero) { error = "no xrGetInstanceProcAddr"; return null; }
                var get = Marshal.GetDelegateForFunctionPointer<GetProcFn>(gipa);
                int r = get(instance, "xrGetSystem", out IntPtr fGetSystem);
                if (r < 0 || fGetSystem == IntPtr.Zero) { error = $"xrGetSystem: {r}"; return null; }
                r = get(instance, "xrGetSystemProperties", out IntPtr fProps);
                if (r < 0 || fProps == IntPtr.Zero) { error = $"xrGetSystemProperties: {r}"; return null; }
                info = Marshal.AllocHGlobal(GetInfoSize);
                for (int i = 0; i < GetInfoSize; i++) Marshal.WriteByte(info, i, 0);
                Marshal.WriteInt32(info, 0, TypeSystemGetInfo);
                Marshal.WriteInt32(info, 16, FormFactorHmd);
                r = Marshal.GetDelegateForFunctionPointer<GetSystemFn>(fGetSystem)(instance, info, out ulong system);
                if (r < 0) { error = $"xrGetSystem gave {r}"; return null; }
                props = Marshal.AllocHGlobal(PropertiesSize);
                for (int i = 0; i < PropertiesSize; i++) Marshal.WriteByte(props, i, 0);
                Marshal.WriteInt32(props, 0, TypeSystemProperties);
                r = Marshal.GetDelegateForFunctionPointer<GetSystemPropertiesFn>(fProps)(instance, system, props);
                if (r < 0) { error = $"xrGetSystemProperties gave {r}"; return null; }
                Marshal.WriteByte(props, NameOffset + NameSize - 1, 0);
                return Marshal.PtrToStringAnsi(props + NameOffset) ?? "";
            }
            catch (Exception ex)
            {
                error = ex.GetType().Name + ": " + ex.Message;
                return null;
            }
            finally
            {
                if (info != IntPtr.Zero) Marshal.FreeHGlobal(info);
                if (props != IntPtr.Zero) Marshal.FreeHGlobal(props);
            }
        }
    }
}
