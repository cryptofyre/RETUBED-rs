using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Footlong;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.XR;

namespace PortTest
{
    // PORT (port/REPAIRS.md #571) - NOT recovered code: the game's haptic clips on PC without the Quest's haptics runtime.
    //
    // On Quest every haptic clip the game plays (the shot, chambering, hammer, breach, grab, UI) is rendered by the
    // Quest's haptics runtime from the clip's .haptic JSON: an amplitude envelope (breakpoints, linear between them), a
    // frequency envelope (normalized 0 to 1, linear between its points), and "emphasis" transients. Without that runtime
    // (#192) the port sent one fixed impulse per clip (0.5 for 50 ms); the shot clip, wpn_Shot_Rifle308_N_1, is 0.562 s
    // at full strength from 2 ms to 0.317 s. This class plays the clips (Haptic.PortClipPlayer / PortStop, set by
    // reflection so an older Footlong without the hooks is left alone).
    //
    // What the runtime does (its native library in the APK, v83: the embedded renderer settings and the renderer's
    // machine code):
    //   - One source per controller at a time: its event mixer has one "active source". The newest at equal priority
    //     wins (the game never sets a priority). When it ends, an older one still playing takes over ("resuming") on its
    //     own timeline (ASSUMPTION: the older player's time ran on while it was not heard). Players run on the runtime's
    //     own thread in real time: time scale, a pause, and a scene change do not stop them; a clip keeps playing after
    //     its hand lets go. The game never calls StopHaptics.
    //   - Drivers: parametric (the OS renders amplitude points, frequency points, and transients), PCM (the runtime
    //     renders samples at the controller's rate), and simple (one amplitude at a time). On Touch Plus and Touch Pro
    //     (Quest 3, 3S, Pro) the PCM renderer, the Touch Pro and Touch Plus settings (v2.0.0):
    //       continuous: a sine whose phase runs on, at 55 + 145 x frequency Hz (55 to 200 Hz, linear), amplitude
    //         gain 1.0 x envelope; while a burst plays it is multiplied by 0.5 (emphasis ducking)
    //       emphasis: a burst of 36.4 ms (emphasis frequency 0) to 12.1 ms (1), linear; its own oscillator from phase 0
    //         at 55 to 165 Hz (linear); waveform (1 - f) x sine + f x square; amplitude gain 1 x the emphasis amplitude,
    //         held (fade out 0 %); a new burst replaces a running one
    //       output: continuous + emphasis
    //     Older Touch (Quest 2): gain 0.8, ducking 0.8, 160 to 186 Hz, bursts of 12 / 11 ms at 170 / 185 Hz.
    //     The shot clip's frequency envelope (0.10 to 0.28) is 69 to 96 Hz there: a low thump, not a buzz.
    // On PC an OpenXR impulse carries one amplitude, one frequency (Hz, 0 = the runtime's choice), and a duration. What
    // a runtime does with them differs: Virtual Desktop's runtime plays 160 Hz when none is given and passes on a given
    // one, holds each impulse at least 20 ms, and re-sends it every frame; SteamVR honors frequency on Index (0 to 320
    // Hz); the Quest's own PC runtime (Link) ignores it on a simple impulse but offers XR_FB_haptic_pcm, which carries
    // the waveform itself: on Touch Plus over Link that is the runtime's own rendering, sample for sample.
    //
    // Rendering here (-pcvr-haptic-render; without it each hand by its controller: frequency on Quest Touch
    // controllers, amplitude on all others, a PlayStation VR2 Sense presented as Touch included; see RenderFor):
    //   amplitude  the clip's amplitude at 1 kHz (with each emphasis: the envelope x 0.5 + the burst's
    //              amplitude for its burst); each frame one impulse per playing hand whose amplitude is the MEAN over the
    //              coming frame interval of what is heard (the newest clip still running, and where it ends inside the
    //              interval, the clip that takes over); no frequency: the runtime chooses
    //   frequency  the same impulses with the frequency the Touch Plus renderer plays over that interval (amplitude
    //              weighted; during a burst the continuous and burst frequencies weighted by their amplitudes)
    //   pcm        where the runtime offers XR_FB_haptic_pcm (requested at start only with this switch): the Touch Plus
    //              renderer itself, sample by sample at the controller's rate, streamed a few frames ahead (append);
    //              a new clip replaces the queued samples from now; elsewhere it falls back to frequency
    // and how often impulses are sent (-pcvr-haptic-update):
    //   frame      (the default) one impulse per frame; each is padded to 2.5 frame intervals (a dropped frame leaves no
    //              gap; at least 20 ms) but never past the clip's end
    //   hold       a new impulse only when a clip starts, the amplitude moves by 0.05 or the frequency by 5 Hz, or the
    //              last one is about to run out; each lasts up to 0.1 s (never past the clip's end): fewer restarts
    // A hand with nothing playing costs nothing; no allocations per frame.
    // Stopped (impulses cleared, the controllers' haptics stopped): StopHaptics, the application paused, quitting, and a
    // headset menu taking the input (RecompFocusPause holds the game: the runtime ignores haptics then anyway).
    //   -pcvr-haptic-clips off   the old fixed pulse per clip
    //   -pcvr-haptic-clips on    the clips played from their envelopes, also where the default is the fixed pulse
    // Under Wine or Proton (#579, RecompWine) a PlayStation VR2 Sense controller (the Touch profile on a PlayStation VR2
    // system, as RenderFor names it) gets the old fixed pulse by default. On a player's PSVR2 under Proton the held gun
    // and hands drifted after each shot's vibration (the shot clip: full strength for 0.32 s) and then came back. The
    // fixed pulse cured it, the same vibration with fewer impulses did not. Decided every half second from the hands'
    // controllers (DecideWine): while it holds the game's hooks are unset, exactly as with -pcvr-haptic-clips off.
    // Windows, and other controllers under Wine, are unchanged.
    public sealed class RecompHapticClips : MonoBehaviour
    {
        public const string Switch = "-pcvr-haptic-clips", RenderSwitch = "-pcvr-haptic-render", UpdateSwitch = "-pcvr-haptic-update";
        public const string PcmExtension = "XR_FB_haptic_pcm";
        public const float SampleRate = 1000f;
        // the runtime's Touch Plus / Touch Pro renderer settings
        public const float ContinuousGain = 1f, EmphasisGain = 1f;
        public const float EmphasisDucking = 0.5f;   // the continuous signal is multiplied by it while a burst plays
        public const float ContinuousMinHz = 55f, ContinuousMaxHz = 200f, EmphasisMinHz = 55f, EmphasisMaxHz = 165f;
        public const float EmphasisLongMs = 36.4f, EmphasisShortMs = 12.1f;
        public const float FramesPerImpulse = 2.5f, MinImpulse = 0.02f;
        public const float HoldAmplitudeStep = 0.05f, HoldHzStep = 5f, HoldMax = 0.1f;
        public const float PcmLeadMin = 0.03f, PcmLeadMax = 0.1f;
        public const int MaxPcmSamples = 4000;   // XR_MAX_HAPTIC_PCM_BUFFER_SIZE_FB
        const int MaxSources = 8;

        public enum RenderMode { Auto, Amplitude, Frequency, Pcm }
        public enum UpdateMode { Frame, Hold }

        public static readonly string[] RenderModeLabels = { "Auto", "Amp", "Freq", "PCM" };
        public static readonly string[] UpdateModeLabels = { "Frame", "Hold" };

        public static bool Enabled { get; private set; } = true;
        public static bool Hooked { get; private set; }

        /// <summary>Master gain multiplier (1.0 = 100%, 0..1.5) applied to clip playback and mechanical pulses.</summary>
        public static float Gain { get; set; } = 1f;

        static bool cliRenderOverride, cliUpdateOverride;

        /// <summary>True when a game haptic clip is currently active on hand h (0 left, 1 right).</summary>
        public static bool HasActiveClip(int h) => h >= 0 && h < 2 && count[h] > 0;

        /// <summary>Hand render/update mode control back to ConfiguR settings.</summary>
        public static void ReleaseCliSwitches()
        {
            cliRenderOverride = false;
            cliUpdateOverride = false;
        }

        /// <summary>Applies ConfiguR haptic gain and (unless overridden by CLI switches) render/update modes.</summary>
        public static void ApplySettings(RecompSettings s)
        {
            if (s == null) return;
            Gain = Mathf.Clamp(s.hapticGain, RecompSettings.HapticGainMin, RecompSettings.HapticGainMax) / 100f;
            if (!cliRenderOverride) Mode = (RenderMode)Mathf.Clamp(s.hapticRenderMode, 0, 3);
            if (!cliUpdateOverride) Updates = (UpdateMode)Mathf.Clamp(s.hapticUpdateMode, 0, 1);
        }

        /// <summary>What -pcvr-haptic-render asks for (the probe sets it); Auto: per controller (RenderFor).</summary>
        public static RenderMode Mode { get; set; } = RenderMode.Auto;

        // ---- the default per controller (no -pcvr-haptic-render): frequency on Quest Touch controllers (Touch, Touch
        // Plus, Touch Pro), where it is what the Quest plays (a runtime that ignores the frequency, such as Virtual
        // Desktop's, then plays exactly what amplitude did); amplitude on every other controller until a player with
        // it confirms. A PlayStation VR2 Sense controller that SteamVR presents as the Touch profile is not Touch (the
        // OpenXR system is a PlayStation VR2: RecompSenseThumb). Decided again only when a hand's profile or the Sense
        // decision changes.

        public static bool IsTouchFamily(ControllerProfiles.Profile p) =>
            p == ControllerProfiles.Profile.Oculus || p == ControllerProfiles.Profile.MetaPlus || p == ControllerProfiles.Profile.MetaPro;

        /// <summary>The default render for a controller profile; senseSystem: the headset is a PlayStation VR2.</summary>
        public static RenderMode DefaultFor(ControllerProfiles.Profile p, bool senseSystem) =>
            (IsTouchFamily(p) && !senseSystem) || p == ControllerProfiles.Profile.SteamFrame
                ? RenderMode.Frequency : RenderMode.Amplitude;

        /// <summary>True when hand h (0 left, 1 right) is a Valve Steam Frame / Roy controller.</summary>
        public static bool IsSteamFrameHand(int h)
        {
            var p = h == 0 ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile;
            return p == ControllerProfiles.Profile.SteamFrame || RecompSenseThumb.SteamFrameSystem;
        }

        static readonly RenderMode[] handDefault = { RenderMode.Amplitude, RenderMode.Amplitude };
        static readonly ControllerProfiles.Profile[] seenProfile = new ControllerProfiles.Profile[2];
        static readonly bool[] seenSense = new bool[2], decided = new bool[2];
        static readonly string[] choice = { "left controller: not seen yet, amplitude", "right controller: not seen yet, amplitude" };

        /// <summary>The last per-controller choice and why, for the log and the probe (h: 0 left, 1 right).</summary>
        public static string ChoiceReason(int h) => choice[h];

        /// <summary>What a hand renders now: the switch's value for every controller, or (Auto) its controller's default.</summary>
        public static RenderMode RenderFor(int h)
        {
            if (Mode != RenderMode.Auto) return Mode == RenderMode.Pcm && TestPcm == null && PcmDisabled ? RenderMode.Frequency : Mode;
            var p = h == 0 ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile;
            bool sense = RecompSenseThumb.SenseSystem || RecompSenseThumb.SwitchMode == RecompSenseThumb.Mode.On;
            if (decided[h] && p == seenProfile[h] && sense == seenSense[h]) return handDefault[h];
            decided[h] = true; seenProfile[h] = p; seenSense[h] = sense;
            handDefault[h] = DefaultFor(p, sense);
            string label = p == ControllerProfiles.Profile.Oculus ? "Oculus Touch" : p == ControllerProfiles.Profile.MetaPlus ? "Touch Plus"
                : p == ControllerProfiles.Profile.MetaPro ? "Touch Pro" : p == ControllerProfiles.Profile.Index ? "Valve Index"
                : p == ControllerProfiles.Profile.SteamFrame ? "Steam Frame" : ControllerProfiles.Key(p);
            if (sense && IsTouchFamily(p)) label = "PlayStation VR2 Sense (seen as " + label + ")";
            choice[h] = $"{(h == 0 ? "left" : "right")} controller: {label}, {handDefault[h].ToString().ToLowerInvariant()} by default";
            if (p != ControllerProfiles.Profile.Unknown) Debug.Log("[Recomp] haptic clips: " + choice[h]);
            return handDefault[h];
        }

        static float nextChoicePoll;

        /// <summary>What -pcvr-haptic-update asks for (the probe sets it).</summary>
        public static UpdateMode Updates { get; set; } = UpdateMode.Frame;

        /// <summary>What is rendered now: pcm falls back to frequency once the runtime has refused it.</summary>
        public static RenderMode Effective => Mode != RenderMode.Pcm || TestPcm != null || !PcmDisabled ? Mode : RenderMode.Frequency;

        /// <summary>Probe seam: receives every impulse instead of the controllers: hand (0 left, 1 right), the clip's time,
        /// amplitude, duration, and the window its amplitude is the heard mean over (a stop: time -1). The clip time is the
        /// one of the clip heard at the impulse's start.</summary>
        public static Action<int, float, float, float, float> TestSink;

        /// <summary>Probe seam: as TestSink, with the frequency sent (Hz; 0 = none): hand, clip time, amplitude, frequency,
        /// duration, window. A stop: time -1.</summary>
        public static Action<int, float, float, float, float, float> TestSinkHz;

        /// <summary>Probe seam: PCM chunks instead of the runtime (and PCM counts as offered): hand, samples, count, sample
        /// rate, append, the chunk's start on the clip clock. All samples count as consumed.</summary>
        public static Action<int, float[], int, float, bool, double> TestPcm;
        public static float TestPcmRate = 2000f;

        /// <summary>Probe seam: every clip started: its name, the hands, and its start on the clip clock (after its envelope
        /// is read: playback starts when Play is called, as the runtime's player starts after its clip is loaded).</summary>
        public static Action<string, Player.Handedness, double> TestStarted;

        /// <summary>The clip clock at the current Step (what each impulse's clip time is measured against).</summary>
        public static double StepNow { get; private set; }

        public static int Plays { get; private set; }
        public static int FramesSent { get; private set; }

        /// <summary>-pcvr-haptic-clips off (case-insensitive) turns it off; anything else or nothing: on.</summary>
        public static bool ParseSwitch(string[] args) => ParseClips(args) != ClipsChoice.Off;

        public enum ClipsChoice { Default, On, Off }

        /// <summary>What -pcvr-haptic-clips asks for (the probe sets it).</summary>
        public static ClipsChoice Requested { get; set; } = ClipsChoice.Default;

        /// <summary>-pcvr-haptic-clips off: Off, any other value: On (as ParseSwitch reads it), no value or no switch: Default.</summary>
        public static ClipsChoice ParseClips(string[] args)
        {
            string v = ArgValue(args, Switch);
            if (v == null) return ClipsChoice.Default;
            return string.Equals(v, "off", StringComparison.OrdinalIgnoreCase) ? ClipsChoice.Off : ClipsChoice.On;
        }

        // ---- under Wine or Proton (#579): a PlayStation VR2 Sense controller gets the fixed pulse unless a value is given

        /// <summary>Whether the fixed pulse is used: off asked for, or nothing asked for under Wine with a Sense controller.</summary>
        public static bool FixedPulseFor(ClipsChoice requested, bool wine, bool senseController) =>
            requested == ClipsChoice.Off || (requested == ClipsChoice.Default && wine && senseController);

        /// <summary>The Wine default holds now: the game's hooks are unset, the game sends its fixed pulse.</summary>
        public static bool WineFixedPulse { get; private set; }

        static bool hookable;
        static float nextWinePoll;

        /// <summary>A hand's controller is a PlayStation VR2 Sense (the Touch profile on a PlayStation VR2 system).</summary>
        public static bool SenseController(int h)
        {
            var p = h == 0 ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile;
            return IsTouchFamily(p) && (RecompSenseThumb.SenseSystem || RecompSenseThumb.SwitchMode == RecompSenseThumb.Mode.On);
        }

        /// <summary>Under Wine with no -pcvr-haptic-clips value: the hooks unset while a hand holds a Sense controller, set
        /// again when none does. Hands not seen yet change nothing. Elsewhere the hooks stay as Install set them. Public for
        /// the probe.</summary>
        public static void DecideWine()
        {
            if (!hookable) return;
            bool want = false;
            if (Enabled && Requested == ClipsChoice.Default && RecompWine.Running)
            {
                if (ControllerProfiles.LeftProfile == ControllerProfiles.Profile.Unknown && ControllerProfiles.RightProfile == ControllerProfiles.Profile.Unknown) return;
                want = FixedPulseFor(Requested, true, SenseController(0) || SenseController(1));
            }
            if (want == WineFixedPulse) return;
            WineFixedPulse = want;
            if (want && PlayingHands > 0) StopAll();
            Hook(!want);
            Debug.Log(want ? $"[Recomp] haptic clips: PlayStation VR2 Sense under Wine {RecompWine.Version}: a fixed pulse per clip ({Switch} on: from their envelopes)"
                : "[Recomp] haptic clips: played from their envelopes again (no PlayStation VR2 Sense controller under Wine)");
        }

        /// <summary>-pcvr-haptic-render amplitude|frequency|pcm; anything else or nothing: Auto (per controller).</summary>
        public static RenderMode ParseRender(string[] args)
        {
            string v = ArgValue(args, RenderSwitch);
            if (string.Equals(v, "amplitude", StringComparison.OrdinalIgnoreCase)) return RenderMode.Amplitude;
            if (string.Equals(v, "frequency", StringComparison.OrdinalIgnoreCase)) return RenderMode.Frequency;
            if (string.Equals(v, "pcm", StringComparison.OrdinalIgnoreCase)) return RenderMode.Pcm;
            return RenderMode.Auto;
        }

        /// <summary>-pcvr-haptic-update frame|hold; anything else or nothing: frame.</summary>
        public static UpdateMode ParseUpdate(string[] args) =>
            string.Equals(ArgValue(args, UpdateSwitch), "hold", StringComparison.OrdinalIgnoreCase) ? UpdateMode.Hold : UpdateMode.Frame;

        static string ArgValue(string[] args, string name)
        {
            if (args == null) return null;
            for (int i = 0; i < args.Length - 1; i++)
                if (string.Equals(args[i], name, StringComparison.OrdinalIgnoreCase)) return (args[i + 1] ?? "").Trim();
            return null;
        }

        static RecompHapticClips instance;
        static string pcmRequest = "not requested";

        // The PCM extension must be asked for before the OpenXR instance exists (XR starts after the assemblies load): it
        // is added to one of the player's enabled OpenXR features, as the plugin asks for a feature's extensions. Only with
        // -pcvr-haptic-render pcm; a runtime without it simply does not enable it.
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.SubsystemRegistration)]
        static void RequestExtensions()
        {
            try
            {
                var args = Environment.GetCommandLineArgs();
                if (!ParseSwitch(args)) return;
                bool wantPcm = ArgValue(args, RenderSwitch) != null
                    ? ParseRender(args) == RenderMode.Pcm
                    : RecompSettings.PeekSavedHapticRenderMode() == (int)RenderMode.Pcm;
                if (!wantPcm) return;
                var st = Type.GetType("UnityEngine.XR.OpenXR.OpenXRSettings, Unity.XR.OpenXR");
                object settings = st?.GetField("s_RuntimeInstance", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null);
                if (settings == null)
                {
                    // the settings asset not loaded yet: ask the plugin's native side directly, as its loader does
                    var req = Type.GetType("UnityEngine.XR.OpenXR.OpenXRLoaderBase, Unity.XR.OpenXR")?.GetMethod("Internal_RequestEnableExtensionString", BindingFlags.Static | BindingFlags.NonPublic, null, new[] { typeof(string) }, null);
                    if (req == null) { pcmRequest = "not requested: the OpenXR settings were not loaded yet"; return; }
                    req.Invoke(null, new object[] { PcmExtension });
                    pcmRequest = "requested through the plugin (the settings were not loaded yet)";
                    return;
                }
                var features = FindField(settings.GetType(), "features", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public)?.GetValue(settings) as Array;
                object pick = null;
                if (features != null)
                    foreach (object f in features)
                    {
                        if (f == null || !(FindField(f.GetType(), "m_enabled", BindingFlags.Instance | BindingFlags.NonPublic)?.GetValue(f) is bool on) || !on) continue;
                        if (pick == null || f.GetType().FullName == "PortTest.OpenXR.PortHandTracking") pick = f;
                    }
                if (pick == null) { pcmRequest = "not requested: no enabled OpenXR feature to carry it"; return; }
                var ext = FindField(pick.GetType(), "openxrExtensionStrings", BindingFlags.Instance | BindingFlags.NonPublic);
                if (ext == null) { pcmRequest = "not requested: this OpenXR plugin has no feature extension list"; return; }
                string cur = ext.GetValue(pick) as string ?? "";
                if (cur.IndexOf(PcmExtension, StringComparison.Ordinal) < 0) ext.SetValue(pick, (cur + " " + PcmExtension).Trim());
                pcmRequest = "requested";
            }
            catch (Exception ex)
            {
                pcmRequest = "not requested (" + ex.GetType().Name + ": " + ex.Message + ")";
            }
        }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var args = Environment.GetCommandLineArgs();
            Enabled = ParseSwitch(args);
            Requested = ParseClips(args);
            cliRenderOverride = ArgValue(args, RenderSwitch) != null;
            cliUpdateOverride = ArgValue(args, UpdateSwitch) != null;
            Mode = ParseRender(args);
            Updates = ParseUpdate(args);
            ApplySettings(RecompSettings.Current);
            var go = new GameObject("Recomp.HapticClips");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompHapticClips>();
            if (Enabled) Hook(true);
            hookable = Hooked;
            Debug.Log(!Enabled ? $"[Recomp] haptic clips: off ({Switch} off): a fixed pulse per clip"
                : Hooked ? $"[Recomp] haptic clips: played from their envelopes; render {(Mode == RenderMode.Auto ? "per controller (frequency on Quest Touch controllers, amplitude on others; each hand's choice logged when its controller is seen)" : Mode.ToString().ToLowerInvariant() + " (" + RenderSwitch + ")")}, updates {Updates.ToString().ToLowerInvariant()} ({Switch} off: a fixed pulse)"
                : "[Recomp] haptic clips: this game build has no clip hook (#571); a fixed pulse per clip");
            if (Enabled && Hooked && RecompWine.Running)
                Debug.Log(Requested == ClipsChoice.On ? $"[Recomp] haptic clips: under Wine {RecompWine.Version}: from their envelopes on every controller ({Switch} on)"
                    : $"[Recomp] haptic clips: under Wine {RecompWine.Version}: a fixed pulse per clip on PlayStation VR2 Sense controllers, from their envelopes on others ({Switch} on: on every controller)");
            Debug.Log("[Recomp] haptic clips: " + RuntimeReport());
        }

        /// <summary>The OpenXR runtime and its haptic extensions, for the log (a player's log then tells the path).</summary>
        public static string RuntimeReport()
        {
            try
            {
                var t = Type.GetType("UnityEngine.XR.OpenXR.OpenXRRuntime, Unity.XR.OpenXR");
                if (t == null) return "no OpenXR plugin";
                string name = t.GetProperty("name", BindingFlags.Public | BindingFlags.Static)?.GetValue(null) as string;
                string version = t.GetProperty("version", BindingFlags.Public | BindingFlags.Static)?.GetValue(null) as string;
                var all = t.GetMethod("GetAvailableExtensions", BindingFlags.Public | BindingFlags.Static, null, Type.EmptyTypes, null)?.Invoke(null, null) as string[];
                var haptic = new List<string>();
                if (all != null)
                    foreach (var e in all)
                        if (e != null && e.IndexOf("haptic", StringComparison.OrdinalIgnoreCase) >= 0)
                            haptic.Add(e + (ExtensionEnabled(e) ? " (enabled)" : ""));
                return $"OpenXR runtime '{(string.IsNullOrEmpty(name) ? "none yet" : name)}' {version}; haptic extensions offered: {(all == null ? "unknown" : haptic.Count == 0 ? "none" : string.Join(", ", haptic))}; {PcmExtension} {pcmRequest}";
            }
            catch (Exception ex)
            {
                return "runtime report failed (" + ex.GetType().Name + ": " + ex.Message + ")";
            }
        }

        static bool ExtensionEnabled(string ext)
        {
            try
            {
                var m = Type.GetType("UnityEngine.XR.OpenXR.OpenXRRuntime, Unity.XR.OpenXR")?.GetMethod("IsExtensionEnabled", BindingFlags.Public | BindingFlags.Static, null, new[] { typeof(string) }, null);
                return m != null && (bool)m.Invoke(null, new object[] { ext });
            }
            catch (Exception)
            {
                return false;
            }
        }

        /// <summary>Set or clear the game's hooks (probe: the control with them unset).</summary>
        public static void Hook(bool on)
        {
            var t = typeof(Haptic);
            var fp = t.GetField("PortClipPlayer", BindingFlags.Public | BindingFlags.Static);
            var fs = t.GetField("PortStop", BindingFlags.Public | BindingFlags.Static);
            var fi = t.GetField("PortImpulsePlayer", BindingFlags.Public | BindingFlags.Static);
            if (fp == null || fs == null) { Hooked = false; return; }
            fp.SetValue(null, on ? (Func<ScriptableObject, Player.Handedness, bool>)Play : null);
            fs.SetValue(null, on ? (Action)StopAll : null);
            if (fi != null) fi.SetValue(null, on ? (Func<int, float, float, bool>)PlayDirectImpulse : null);
            Hooked = on;
        }

        static FieldInfo FindField(Type t, string name, BindingFlags flags)
        {
            for (; t != null; t = t.BaseType)
            {
                var f = t.GetField(name, flags | BindingFlags.DeclaredOnly);
                if (f != null) return f;
            }
            return null;
        }

        // ------------------------------------------------------------------ the clip

        [Serializable] class HClip { public HSignals signals; }
        [Serializable] class HSignals { public HContinuous continuous; }
        [Serializable] class HContinuous { public HEnvelopes envelopes; }
        [Serializable] class HEnvelopes { public HAmp[] amplitude; public HFreq[] frequency; }
        [Serializable] class HAmp { public float time; public float amplitude; public HEmphasis emphasis; }
        [Serializable] class HFreq { public float time; public float frequency; }
        [Serializable] class HEmphasis { public float amplitude; public float frequency; }

        public sealed class Envelope
        {
            public string name;
            public float duration;      // seconds (the last amplitude point)
            public float[] samples;     // heard amplitude at SampleRate, samples[i] at i / SampleRate (bursts included)
            public float[] area;        // area[i]: the integral of samples from 0 to i / SampleRate (trapezoids)
            public float[] ampHz;       // samples[i] x the frequency heard then (Hz, the Touch Plus renderer's)
            public float[] ampHzArea;   // its integral
            public float[] ampT, ampV;  // the amplitude breakpoints
            public float[] freqT, freqV;   // the frequency breakpoints (normalized); none: 0.5 throughout
            public float[] empT, empA, empF;   // the emphasis points: time, amplitude, frequency (normalized)
        }

        public static float ContinuousHz(float f) => ContinuousMinHz + Mathf.Clamp01(f) * (ContinuousMaxHz - ContinuousMinHz);
        public static float EmphasisHz(float f) => EmphasisMinHz + Mathf.Clamp01(f) * (EmphasisMaxHz - EmphasisMinHz);
        public static float EmphasisSeconds(float f) => Mathf.Lerp(EmphasisLongMs, EmphasisShortMs, Mathf.Clamp01(f)) / 1000f;

        static readonly Dictionary<int, Envelope> cache = new Dictionary<int, Envelope>();

        /// <summary>The rendered envelope of a HapticClip (its json field), cached; null when it has none.</summary>
        public static Envelope EnvelopeOf(ScriptableObject clip)
        {
            if (clip == null) return null;
            int id = clip.GetInstanceID();
            if (cache.TryGetValue(id, out var e)) return e;
            e = null;
            try
            {
                var json = clip.GetType().GetField("json", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)?.GetValue(clip) as string;
                if (!string.IsNullOrEmpty(json)) e = Render(clip.name, json);
            }
            catch (Exception ex) { Debug.Log($"[Recomp] haptic clips: '{clip.name}' could not be read: {ex.Message}"); }
            cache[id] = e;
            return e;
        }

        /// <summary>Linear between breakpoints, held before the first and after the last.</summary>
        public static float Polyline(float[] t, float[] v, float x)
        {
            if (t == null || t.Length == 0) return 0f;
            if (x <= t[0]) return v[0];
            int n = t.Length;
            if (x >= t[n - 1]) return v[n - 1];
            int lo = 0, hi = n - 1;
            while (hi - lo > 1) { int mid = (lo + hi) >> 1; if (t[mid] <= x) lo = mid; else hi = mid; }
            return t[hi] > t[lo] ? v[lo] + (v[hi] - v[lo]) * (x - t[lo]) / (t[hi] - t[lo]) : v[hi];
        }

        /// <summary>The clip's continuous amplitude (no bursts) at t seconds.</summary>
        public static float AmpAt(Envelope e, float t) => Mathf.Clamp01(Polyline(e.ampT, e.ampV, t));

        /// <summary>The clip's frequency envelope (normalized) at t seconds; 0.5 when it has none (the renderer's start).</summary>
        public static float FreqAt(Envelope e, float t) => e.freqT == null || e.freqT.Length == 0 ? 0.5f : Mathf.Clamp01(Polyline(e.freqT, e.freqV, t));

        /// <summary>A .haptic clip's envelopes at 1 kHz (public for the probe).</summary>
        public static Envelope Render(string name, string json)
        {
            var c = JsonUtility.FromJson<HClip>(json);
            var env = c?.signals?.continuous?.envelopes;
            var pts = env?.amplitude;
            if (pts == null || pts.Length == 0) return null;
            var e = new Envelope { name = name };
            e.ampT = new float[pts.Length]; e.ampV = new float[pts.Length];
            var et = new List<float>(); var ea = new List<float>(); var ef = new List<float>();
            for (int i = 0; i < pts.Length; i++)
            {
                e.ampT[i] = pts[i].time; e.ampV[i] = pts[i].amplitude;
                if (pts[i].emphasis != null && pts[i].emphasis.amplitude > 0f) { et.Add(pts[i].time); ea.Add(Mathf.Clamp01(pts[i].emphasis.amplitude)); ef.Add(Mathf.Clamp01(pts[i].emphasis.frequency)); }
            }
            e.empT = et.ToArray(); e.empA = ea.ToArray(); e.empF = ef.ToArray();
            var fp = env.frequency;
            int nf = fp == null ? 0 : fp.Length;
            e.freqT = new float[nf]; e.freqV = new float[nf];
            for (int i = 0; i < nf; i++) { e.freqT[i] = fp[i].time; e.freqV[i] = fp[i].frequency; }

            float dur = Mathf.Max(pts[pts.Length - 1].time, 1f / SampleRate);
            e.duration = dur;
            int n = Mathf.CeilToInt(dur * SampleRate) + 1;
            var s = new float[n];
            var w = new float[n];
            var burst = new int[n];   // the burst heard at each sample (the latest started covering it), -1: none
            for (int i = 0; i < n; i++) burst[i] = -1;
            for (int k = 0; k < e.empT.Length; k++)
            {
                int from = Mathf.Clamp(Mathf.RoundToInt(e.empT[k] * SampleRate), 0, n - 1);
                int to = Mathf.Clamp(Mathf.RoundToInt((e.empT[k] + EmphasisSeconds(e.empF[k])) * SampleRate), 0, n);
                for (int i = from; i < to; i++) burst[i] = k;   // a new burst replaces a running one
            }
            for (int i = 0; i < n; i++)
            {
                float t = Mathf.Min(i / SampleRate, dur);
                float a = AmpAt(e, t), fc = ContinuousHz(FreqAt(e, t));
                int k = burst[i];
                if (k < 0) { s[i] = a; w[i] = a * fc; continue; }
                float ac = a * EmphasisDucking, ab = e.empA[k];
                s[i] = Mathf.Clamp01(ac + ab);
                float hz = ac + ab > 1e-6f ? (ac * fc + ab * EmphasisHz(e.empF[k])) / (ac + ab) : fc;
                w[i] = s[i] * hz;
            }
            e.samples = s; e.ampHz = w;
            e.area = Cumulative(s);
            e.ampHzArea = Cumulative(w);
            return e;
        }

        static float[] Cumulative(float[] s)
        {
            var a = new float[s.Length];
            for (int i = 1; i < s.Length; i++) a[i] = a[i - 1] + (s[i - 1] + s[i]) * 0.5f / SampleRate;
            return a;
        }

        /// <summary>The integral of the envelope from 0 to t seconds.</summary>
        public static float AreaTo(Envelope e, float t) => IntegralTo(e.samples, e.area, t);

        static float IntegralTo(float[] s, float[] cum, float t)
        {
            float x = Mathf.Clamp(t * SampleRate, 0f, cum.Length - 1);
            int i = Mathf.Min((int)x, cum.Length - 2);
            if (i < 0) return 0f;
            float f = x - i;
            // inside sample interval i: the trapezoid's partial area (linear between samples i and i + 1)
            float a = s[i], b = s[i + 1];
            return cum[i] + (a * f + (b - a) * f * f * 0.5f) / SampleRate;
        }

        /// <summary>The envelope's mean over [t0, t1] seconds (its value at t0 for an empty interval).</summary>
        public static float Mean(Envelope e, float t0, float t1)
        {
            t1 = Mathf.Min(t1, e.duration);
            if (t1 - t0 < 1e-5f) return e.samples[Mathf.Clamp(Mathf.RoundToInt(t0 * SampleRate), 0, e.samples.Length - 1)];
            return Mathf.Clamp01((AreaTo(e, t1) - AreaTo(e, t0)) / (t1 - t0));
        }

        /// <summary>The envelope's peak over [t0, t1] seconds.</summary>
        public static float Peak(Envelope e, float t0, float t1)
        {
            int a = Mathf.Clamp(Mathf.FloorToInt(t0 * SampleRate), 0, e.samples.Length - 1);
            int b = Mathf.Clamp(Mathf.CeilToInt(t1 * SampleRate), a, e.samples.Length - 1);
            float m = 0f;
            for (int i = a; i <= b; i++) if (e.samples[i] > m) m = e.samples[i];
            return m;
        }

        /// <summary>The frequency heard at t seconds (Hz).</summary>
        public static float HzAt(Envelope e, float t)
        {
            int i = Mathf.Clamp(Mathf.RoundToInt(t * SampleRate), 0, e.samples.Length - 1);
            return e.samples[i] > 1e-6f ? e.ampHz[i] / e.samples[i] : ContinuousHz(FreqAt(e, t));
        }

        // ------------------------------------------------------------------ playing

        struct Source { public Envelope clip; public double start; }

        static readonly Source[] sources = new Source[2 * MaxSources];   // per hand, oldest first
        static readonly int[] count = new int[2];
        static float frameDt = 1f / 90f;
        // per hand: a clip started since the last send; the last impulse sent (hold)
        static readonly bool[] fresh = new bool[2];
        static readonly float[] lastAmp = new float[2], lastHz = new float[2];
        static readonly double[] heldUntil = new double[2];
        static readonly float[] lastClipActiveAt = { -10f, -10f };
        static readonly float[] lastDirectTickAt = { -10f, -10f };
        const float MechanicalClipCooldown = 0.15f;

        /// <summary>Probe seam: the clock (seconds) instead of real time; while set, the probe drives Step itself.</summary>
        public static Func<double> TestClock;

        static double Now => TestClock != null ? TestClock() : Time.realtimeSinceStartupAsDouble;

        /// <summary>Haptic.PortClipPlayer: the clip on the hand(s), newest first.</summary>
        static bool Play(ScriptableObject clip, Player.Handedness hands)
        {
            if (!Enabled) return false;
            var e = EnvelopeOf(clip);
            if (e == null) return false;
            double now = Now;
            if (hands == Player.Handedness.Left || hands == Player.Handedness.Both) Add(0, e, now);
            if (hands == Player.Handedness.Right || hands == Player.Handedness.Both) Add(1, e, now);
            Plays++;
            TestStarted?.Invoke(e.name, hands, now);
            return hands == Player.Handedness.Left || hands == Player.Handedness.Right || hands == Player.Handedness.Both;
        }

        static void Add(int h, Envelope e, double now)
        {
            Purge(h, now);
            int b = h * MaxSources;
            if (count[h] == MaxSources)
            {
                for (int i = 1; i < MaxSources; i++) sources[b + i - 1] = sources[b + i];
                count[h]--;
            }
            sources[b + count[h]] = new Source { clip = e, start = now };
            count[h]++;
            fresh[h] = true;
            pcm[h].restart = true;
            if (TestClock == null) lastClipActiveAt[h] = Time.unscaledTime;
        }

        // sources whose clip has ended are dropped (keeping the order)
        static void Purge(int h, double now)
        {
            int b = h * MaxSources, w = 0;
            for (int i = 0; i < count[h]; i++)
            {
                var s = sources[b + i];
                if (now - s.start < s.clip.duration) sources[b + w++] = s;
            }
            for (int i = w; i < count[h]; i++) sources[b + i] = default;
            count[h] = w;
        }

        /// <summary>Haptic.PortStop, and pauses: nothing plays, the controllers' haptics stopped.</summary>
        public static void StopAll()
        {
            for (int h = 0; h < 2; h++)
            {
                for (int i = 0; i < MaxSources; i++) sources[h * MaxSources + i] = default;
                count[h] = 0;
                fresh[h] = false;
                heldUntil[h] = 0;
                pcm[h].active = false;
                pcm[h].restart = false;
                if (TestSink != null || TestSinkHz != null)
                {
                    TestSink?.Invoke(h, -1f, 0f, 0f, 0f);
                    TestSinkHz?.Invoke(h, -1f, 0f, 0f, 0f, 0f);
                    continue;
                }
                var d = InputDevices.GetDeviceAtXRNode(h == 0 ? XRNode.LeftHand : XRNode.RightHand);
                if (d.isValid) d.StopHaptics();   // the plugin's xrStopHapticFeedback: impulses and queued PCM alike
            }
        }

        /// <summary>Hands with a clip playing now.</summary>
        public static int PlayingHands => (count[0] > 0 ? 1 : 0) + (count[1] > 0 ? 1 : 0);

        void LateUpdate()
        {
            // each hand's default is logged when its controller is first seen (or changes), clip or not
            if (Enabled && Mode == RenderMode.Auto && Time.unscaledTime >= nextChoicePoll)
            {
                nextChoicePoll = Time.unscaledTime + 0.5f;
                RenderFor(0);
                RenderFor(1);
            }
            // under Wine only (#579): the fixed pulse while a hand holds a PlayStation VR2 Sense controller
            if (hookable && RecompWine.Running && Time.unscaledTime >= nextWinePoll)
            {
                nextWinePoll = Time.unscaledTime + 0.5f;
                DecideWine();
            }
            if (TestClock == null) Step(Now, Time.unscaledDeltaTime);
        }

        /// <summary>One frame of the sender: now on the clip clock, dt the frame time that just passed (the next one is
        /// expected to be like it). Public for the probe (frame rates pinned).</summary>
        public static void Step(double now, float dt)
        {
            StepNow = now;
            frameDt = Mathf.Lerp(frameDt, Mathf.Clamp(dt, 0.0005f, 1f / 20f), 0.25f);
            if (count[0] == 0 && count[1] == 0) return;
            if (RecompFocusPause.Holding) { StopAll(); return; }
            bool sent = false;
            for (int h = 0; h < 2; h++)
            {
                if (count[h] == 0) continue;
                Purge(h, now);
                if (count[h] == 0) continue;
                if (TestClock == null) lastClipActiveAt[h] = Time.unscaledTime;
                var mode = RenderFor(h);
                int b = h * MaxSources;
                var s = sources[b + count[h] - 1];   // the newest is heard now
                float t = (float)(now - s.start);
                double last = now;
                for (int i = 0; i < count[h]; i++) last = System.Math.Max(last, sources[b + i].start + sources[b + i].clip.duration);
                if (mode == RenderMode.Pcm && PcmStep(h, now, last)) { sent = true; fresh[h] = false; continue; }

                // what is heard over the coming interval: the newest clip still running at each instant (when it ends
                // inside the interval, the one that takes over from there), its envelope's area over that stretch
                double end = now + frameDt, tau = now;
                double area = 0, areaHz = 0;
                while (tau < end - 1e-7)
                {
                    int heard = -1;
                    for (int i = count[h] - 1; i >= 0; i--)
                    {
                        var c = sources[b + i];
                        if (c.start <= tau + 1e-7 && tau < c.start + c.clip.duration - 1e-7) { heard = i; break; }
                    }
                    if (heard < 0) break;   // nothing after this: the impulse covers up to here
                    var q = sources[b + heard];
                    double stop = System.Math.Min(end, q.start + q.clip.duration);
                    // a newer source cannot start inside the interval (all started at or before now)
                    float a0 = (float)(tau - q.start), a1 = (float)(stop - q.start);
                    area += AreaTo(q.clip, a1) - AreaTo(q.clip, a0);
                    areaHz += IntegralTo(q.clip.ampHz, q.clip.ampHzArea, a1) - IntegralTo(q.clip.ampHz, q.clip.ampHzArea, a0);
                    tau = stop;
                }
                float covered = (float)(tau - now);
                if (covered <= 1e-6f) continue;
                float amplitude = Mathf.Clamp01((float)(area / covered));
                if (Gain <= 0.001f) { fresh[h] = false; continue; }
                float scaledAmp = Mathf.Clamp01(amplitude * Gain);
                float hz = area > 1e-7 ? (float)(areaHz / area) : HzAt(s.clip, t);
                bool withHz = mode != RenderMode.Amplitude;
                float duration = Mathf.Min((float)(last - now), Mathf.Max(FramesPerImpulse * frameDt, MinImpulse));
                if (Updates == UpdateMode.Hold)
                {
                    if (!fresh[h] && Mathf.Abs(scaledAmp - lastAmp[h]) < HoldAmplitudeStep && (!withHz || Mathf.Abs(hz - lastHz[h]) < HoldHzStep)
                        && heldUntil[h] - now > 1.5 * frameDt) continue;
                    duration = Mathf.Min((float)(last - now), Mathf.Max(HoldMax, duration));
                }
                Send(h, t, scaledAmp, withHz ? hz : 0f, duration, covered);
                lastAmp[h] = scaledAmp; lastHz[h] = hz; heldUntil[h] = now + duration; fresh[h] = false;
                sent = true;
            }
            if (sent) FramesSent++;
        }

        /// <summary>Sends a short procedural mechanical haptic pulse if no game clip is active on that hand.</summary>
        public static void SendMechanicalImpulse(int h, float amplitude, float hz, float duration)
        {
            if (h < 0 || h > 1 || amplitude <= 0.001f || duration <= 0.001f || Gain <= 0.001f) return;
            if (RecompFocusPause.Holding || TestClock != null || TestSink != null || TestSinkHz != null || TestPcm != null) return;
            if (count[h] > 0) return;   // never interrupt an active game haptic clip (e.g. a gunshot)
            if (Time.unscaledTime - lastClipActiveAt[h] < MechanicalClipCooldown) return;   // never stack right after a clip
            float amp = Mathf.Clamp01(amplitude * Gain);
            if (IsSteamFrameHand(h))
            {
                amp *= 0.55f;
                duration = Mathf.Min(duration, 0.012f);
            }
            var d = InputDevices.GetDeviceAtXRNode(h == 0 ? XRNode.LeftHand : XRNode.RightHand);
            if (!d.isValid) return;
            bool withHz = hz > 0f && RenderFor(h) != RenderMode.Amplitude;
            if (withHz && SendWithHz(d, amp, hz, duration)) return;
            d.SendHapticImpulse(0u, amp, duration);
        }

        /// <summary>Haptic.PortImpulsePlayer: shapes direct game impulses (vest hover, holster, UI ticks)
        /// per controller and applies master haptic gain without altering probe sinks.</summary>
        static bool PlayDirectImpulse(int h, float amplitude, float duration)
        {
            if (h < 0 || h > 1) return false;
            if (RecompFocusPause.Holding || Gain <= 0.001f || amplitude <= 0.001f) return true;
            if (TestClock != null || TestSink != null || TestSinkHz != null || TestPcm != null) return false;

            var d = InputDevices.GetDeviceAtXRNode(h == 0 ? XRNode.LeftHand : XRNode.RightHand);
            if (!d.isValid) return true;

            float now = Time.unscaledTime;
            var p = h == 0 ? ControllerProfiles.LeftProfile : ControllerProfiles.RightProfile;
            if (IsSteamFrameHand(h))
            {
                if (duration <= 0.001f && now - lastDirectTickAt[h] < 0.045f) return true;
                lastDirectTickAt[h] = now;
                float shaped = Mathf.Clamp01(Mathf.Pow(Mathf.Clamp01(amplitude), 1.65f) * 0.28f * Gain);
                float effDur = duration <= 0.001f ? 0.005f : (duration < 0.04f ? Mathf.Clamp(duration, 0.005f, 0.020f) : duration);
                if (SendWithHz(d, shaped, 215f, effDur)) return true;
                d.SendHapticImpulse(0u, shaped, effDur);
                return true;
            }

            if (IsTouchFamily(p) && !RecompSenseThumb.Active)
            {
                d.SendHapticImpulse(0u, Mathf.Clamp01(amplitude * Gain), duration);
                return true;
            }

            if (duration <= 0.001f && now - lastDirectTickAt[h] < 0.030f) return true;
            if (duration <= 0.001f) lastDirectTickAt[h] = now;
            float otherAmp = Mathf.Clamp01((duration <= 0.001f ? Mathf.Pow(Mathf.Clamp01(amplitude), 1.35f) * 0.65f : amplitude) * Gain);
            float otherDur = (duration <= 0.001f && p == ControllerProfiles.Profile.Index) ? 0.006f : duration;
            if (duration <= 0.001f && p == ControllerProfiles.Profile.Index && SendWithHz(d, otherAmp, 200f, otherDur))
                return true;
            d.SendHapticImpulse(0u, otherAmp, otherDur);
            return true;
        }

        static void Send(int h, float t, float amplitude, float hz, float duration, float window)
        {
            if (TestSink != null || TestSinkHz != null)
            {
                TestSink?.Invoke(h, t, amplitude, duration, window);
                TestSinkHz?.Invoke(h, t, amplitude, hz, duration, window);
                return;
            }
            var d = InputDevices.GetDeviceAtXRNode(h == 0 ? XRNode.LeftHand : XRNode.RightHand);
            if (!d.isValid) return;
            if (IsSteamFrameHand(h))
            {
                amplitude = Mathf.Clamp01(Mathf.Pow(Mathf.Clamp01(amplitude), 1.65f) * 0.58f);
                if (Updates == UpdateMode.Frame)
                    duration = Mathf.Min(duration, Mathf.Max(0.010f, window * 1.5f));
            }
            if (hz > 0f && SendWithHz(d, amplitude, hz, duration)) return;
            d.SendHapticImpulse(0u, amplitude, duration);
        }

        // OpenXRInput.SendHapticImpulse(InputDevice, amplitude, frequency, duration): the plugin's impulse with a frequency
        // (this assembly does not reference the plugin: one delegate, made once)
        static Action<InputDevice, float, float, float> sendHz;
        static bool sendHzTried;

        static bool SendWithHz(InputDevice d, float amplitude, float hz, float duration)
        {
            if (!sendHzTried)
            {
                sendHzTried = true;
                try
                {
                    var m = Type.GetType("UnityEngine.XR.OpenXR.Input.OpenXRInput, Unity.XR.OpenXR")?.GetMethod("SendHapticImpulse", BindingFlags.Public | BindingFlags.Static, null,
                        new[] { typeof(InputDevice), typeof(float), typeof(float), typeof(float) }, null);
                    if (m != null) sendHz = (Action<InputDevice, float, float, float>)Delegate.CreateDelegate(typeof(Action<InputDevice, float, float, float>), m);
                }
                catch (Exception) { sendHz = null; }
                Debug.Log(sendHz != null ? "[Recomp] haptic clips: impulses carry the clip's frequency"
                    : "[Recomp] haptic clips: this OpenXR plugin has no impulse with a frequency; amplitude only");
            }
            if (sendHz == null) return false;
            sendHz(d, amplitude, hz, duration);
            return true;
        }

        // ------------------------------------------------------------------ PCM (XR_FB_haptic_pcm)

        sealed class PcmState
        {
            public bool active, restart;
            public double until;          // the clip clock time the queued samples reach
            public float phase;           // the continuous oscillator
            public int eCount;            // the burst: samples left, its phase, increment, amplitude, emphasis frequency
            public float ePhase, eInc, eAmp, eF;
            public Envelope heardClip;
            public double heardStart;
            public float prevT;           // the heard clip's time at the previous sample (bursts crossing it start)
            public void Reset() { phase = 0f; eCount = 0; ePhase = 0f; heardClip = null; heardStart = double.NaN; prevT = -1f; }
        }

        static readonly PcmState[] pcm = { new PcmState(), new PcmState() };
        static readonly float[] pcmBuf = new float[MaxPcmSamples];

        /// <summary>Why PCM is not used (null while it may be).</summary>
        public static string PcmProblem { get; private set; }
        public static bool PcmDisabled => PcmProblem != null;

        static void DisablePcm(string why)
        {
            if (PcmProblem != null) return;
            PcmProblem = why;
            Debug.Log("[Recomp] haptic clips: PCM not used: " + why + "; impulses with the clip's frequency instead");
        }

        /// <summary>One frame of PCM for a hand: samples from where the queue ends (or from now: a new clip, or nothing
        /// queued) to a few frames ahead, never past the last clip's end. False: PCM is not ready, send an impulse.</summary>
        static bool PcmStep(int h, double now, double last)
        {
            float rate;
            if (TestPcm != null) rate = TestPcmRate;
            else if (!PcmReady(h, out rate)) return false;
            var st = pcm[h];
            bool replace = st.restart || !st.active || st.until < now - 0.5 / rate;
            if (replace) { st.Reset(); st.restart = false; }
            double start = replace ? now : st.until;
            double lead = Mathf.Clamp(FramesPerImpulse * frameDt, PcmLeadMin, PcmLeadMax);
            double target = System.Math.Min(now + lead, last);
            int n = target >= last ? (int)System.Math.Ceiling((last - start) * rate - 1e-6) : (int)System.Math.Floor((target - start) * rate + 1e-6);
            if (n > MaxPcmSamples) n = MaxPcmSamples;
            if (n <= 0) return true;
            RenderPcm(h, st, start, n, rate);
            int consumed;
            if (TestPcm != null) { TestPcm(h, pcmBuf, n, rate, !replace, start); consumed = n; }
            else
            {
                consumed = SendPcm(h, n, rate, !replace);
                if (consumed < 0) return false;
            }
            st.until = start + consumed / (double)rate;
            st.active = true;
            if (consumed < n) st.restart = true;   // the oscillators ran past what was taken: start afresh next frame
            return true;
        }

        /// <summary>The Touch Plus renderer, sample by sample: n samples from clip clock time start at the given rate into
        /// pcmBuf, the hand's oscillators carried on.</summary>
        static void RenderPcm(int h, PcmState st, double start, int n, float rate)
        {
            int b = h * MaxSources;
            const float TwoPi = 2f * Mathf.PI;
            for (int k = 0; k < n; k++)
            {
                double tau = start + k / (double)rate;
                int heard = -1;
                for (int i = count[h] - 1; i >= 0; i--)
                {
                    var c = sources[b + i];
                    if (c.start <= tau + 1e-9 && tau < c.start + c.clip.duration - 1e-9) { heard = i; break; }
                }
                float v = 0f;
                if (heard >= 0)
                {
                    var q = sources[b + heard];
                    var e = q.clip;
                    float ct = (float)(tau - q.start);
                    if (!ReferenceEquals(e, st.heardClip) || q.start != st.heardStart)
                    {
                        // a clip from its start plays its bursts from 0; one taking over mid-way only those still ahead
                        st.prevT = ct < 1.5f / rate ? -1f : ct - 1f / rate;
                        st.heardClip = e; st.heardStart = q.start;
                    }
                    for (int j = 0; j < e.empT.Length; j++)
                        if (e.empT[j] > st.prevT && e.empT[j] <= ct)
                        {
                            float f = e.empF[j];
                            st.eCount = (int)(EmphasisSeconds(f) * rate);
                            st.ePhase = 0f;
                            st.eInc = EmphasisHz(f) / rate;
                            st.eAmp = EmphasisGain * e.empA[j];
                            st.eF = f;
                        }
                    st.prevT = ct;
                    float amp = ContinuousGain * AmpAt(e, ct) * (st.eCount > 0 ? EmphasisDucking : 1f);
                    st.phase += ContinuousHz(FreqAt(e, ct)) / rate;
                    if (st.phase >= 1f) st.phase -= 1f;
                    v = amp * Mathf.Sin(TwoPi * st.phase);
                }
                if (st.eCount > 0)
                {
                    st.eCount--;
                    st.ePhase += st.eInc;
                    if (st.ePhase >= 1f) st.ePhase -= 1f;
                    v += st.eAmp * ((1f - st.eF) * Mathf.Sin(TwoPi * st.ePhase) + st.eF * (st.ePhase < 0.5f ? 1f : -1f));
                }
                v *= Gain;
                pcmBuf[k] = Mathf.Clamp(v, -1f, 1f);
            }
        }

        // ---- the runtime's functions, found once
        const int TypeHapticActionInfo = 59;               // XR_TYPE_HAPTIC_ACTION_INFO
        const int TypePcmVibration = 1000209001;           // XR_TYPE_HAPTIC_PCM_VIBRATION_FB
        const int TypePcmSampleRateState = 1000209002;     // XR_TYPE_DEVICE_PCM_SAMPLE_RATE_STATE_FB
        // XrHapticActionInfo: type 0, next 8, action 16, subactionPath 24 (32 bytes)
        // XrHapticPcmVibrationFB: type 0, next 8, bufferSize 16, buffer 24, sampleRate 32, append 36, samplesConsumed 40 (48)
        // XrDevicePcmSampleRateStateFB: type 0, next 8, sampleRate 16 (24)

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int GetProcFn(ulong instance, [MarshalAs(UnmanagedType.LPStr)] string name, out IntPtr function);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int ApplyHapticFn(ulong session, IntPtr actionInfo, IntPtr feedback);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int SampleRateFn(ulong session, IntPtr actionInfo, IntPtr state);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int StringToPathFn(ulong instance, [MarshalAs(UnmanagedType.LPStr)] string path, out ulong xrPath);

        static ApplyHapticFn xrApply;
        static SampleRateFn xrSampleRate;
        static StringToPathFn xrStringToPath;
        static ulong xrSession, xrInstance;
        static IntPtr nInfo, nVib, nBuf, nConsumed, nRate;
        static readonly float[] pcmRate = new float[2];
        static readonly ulong[] pcmAction = new ulong[2], pcmPath = new ulong[2];
        static readonly float[] pcmRetryAt = new float[2];
        static Func<InputDevice, string, ulong> actionHandle;

        // the XrInstance and XrSession: the base player's PortHandTracking feature keeps them (as RecompEyeGaze reads them)
        static ulong HandTrackingHandle(string field)
        {
            try
            {
                var t = Type.GetType("PortTest.OpenXR.PortHandTracking, PortTest.OpenXR");
                object live = t?.GetField("live", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null);
                object v = live == null ? null : FindField(live.GetType(), field, BindingFlags.Instance | BindingFlags.NonPublic)?.GetValue(live);
                return v is ulong u ? u : 0UL;
            }
            catch (Exception)
            {
                return 0UL;
            }
        }

        static bool PcmReady(int h, out float rate)
        {
            rate = pcmRate[h];
            if (PcmDisabled) return false;
            if (rate > 0f) return true;
            if (Time.unscaledTime < pcmRetryAt[h]) return false;
            pcmRetryAt[h] = Time.unscaledTime + 1f;
            try
            {
                if (xrApply == null)
                {
                    if (!ExtensionEnabled(PcmExtension)) { DisablePcm($"the runtime does not offer {PcmExtension} ({pcmRequest})"); return false; }
                    xrInstance = HandTrackingHandle("instance");
                    xrSession = HandTrackingHandle("session");
                    if (xrInstance == 0 || xrSession == 0) return false;   // no session yet: try again later
                    object p = Type.GetType("UnityEngine.XR.OpenXR.Features.OpenXRFeature, Unity.XR.OpenXR")?.GetProperty("xrGetInstanceProcAddr", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null);
                    IntPtr gipa = p is IntPtr ip ? ip : IntPtr.Zero;
                    if (gipa == IntPtr.Zero) { DisablePcm("no xrGetInstanceProcAddr"); return false; }
                    var get = Marshal.GetDelegateForFunctionPointer<GetProcFn>(gipa);
                    if (get(xrInstance, "xrApplyHapticFeedback", out IntPtr fa) < 0 || fa == IntPtr.Zero
                        || get(xrInstance, "xrGetDeviceSampleRateFB", out IntPtr fr) < 0 || fr == IntPtr.Zero
                        || get(xrInstance, "xrStringToPath", out IntPtr fs) < 0 || fs == IntPtr.Zero) { DisablePcm("the runtime's PCM functions were not found"); return false; }
                    var m = Type.GetType("UnityEngine.XR.OpenXR.Input.OpenXRInput, Unity.XR.OpenXR")?.GetMethod("GetActionHandle", BindingFlags.Public | BindingFlags.Static, null, new[] { typeof(InputDevice), typeof(string) }, null);
                    if (m == null) { DisablePcm("this OpenXR plugin does not give its haptic action"); return false; }
                    actionHandle = (Func<InputDevice, string, ulong>)Delegate.CreateDelegate(typeof(Func<InputDevice, string, ulong>), m);
                    nInfo = Marshal.AllocHGlobal(32); nVib = Marshal.AllocHGlobal(48); nRate = Marshal.AllocHGlobal(24);
                    nBuf = Marshal.AllocHGlobal(MaxPcmSamples * 4); nConsumed = Marshal.AllocHGlobal(8);
                    xrSampleRate = Marshal.GetDelegateForFunctionPointer<SampleRateFn>(fr);
                    xrStringToPath = Marshal.GetDelegateForFunctionPointer<StringToPathFn>(fs);
                    xrApply = Marshal.GetDelegateForFunctionPointer<ApplyHapticFn>(fa);
                }
                var d = InputDevices.GetDeviceAtXRNode(h == 0 ? XRNode.LeftHand : XRNode.RightHand);
                if (!d.isValid) return false;
                ulong action = actionHandle(d, "Haptic");
                if (action == 0) action = actionHandle(d, "haptic");
                if (action == 0) return false;   // the actions are not attached yet
                int r = xrStringToPath(xrInstance, h == 0 ? "/user/hand/left" : "/user/hand/right", out ulong path);
                if (r < 0) { DisablePcm($"xrStringToPath gave {r}"); return false; }
                pcmAction[h] = action; pcmPath[h] = path;
                WriteActionInfo(h);
                Marshal.WriteInt32(nRate, 0, TypePcmSampleRateState);
                Marshal.WriteIntPtr(nRate, 8, IntPtr.Zero);
                Marshal.WriteInt32(nRate, 16, 0);
                r = xrSampleRate(xrSession, nInfo, nRate);
                if (r < 0) { DisablePcm($"xrGetDeviceSampleRateFB gave {r}"); return false; }
                float sr = BitConverter.Int32BitsToSingle(Marshal.ReadInt32(nRate, 16));
                if (!(sr > 2f * ContinuousMaxHz)) { DisablePcm($"the {(h == 0 ? "left" : "right")} controller reports a PCM sample rate of {sr} Hz"); return false; }
                pcmRate[h] = rate = sr;
                Debug.Log($"[Recomp] haptic clips: PCM on the {(h == 0 ? "left" : "right")} controller at {sr} Hz (the Touch Plus renderer)");
                return true;
            }
            catch (Exception ex)
            {
                DisablePcm(ex.GetType().Name + ": " + ex.Message);
                return false;
            }
        }

        static void WriteActionInfo(int h)
        {
            Marshal.WriteInt32(nInfo, 0, TypeHapticActionInfo);
            Marshal.WriteInt32(nInfo, 4, 0);
            Marshal.WriteIntPtr(nInfo, 8, IntPtr.Zero);
            Marshal.WriteInt64(nInfo, 16, (long)pcmAction[h]);
            Marshal.WriteInt64(nInfo, 24, (long)pcmPath[h]);
        }

        // the samples consumed, or -1 (PCM refused: it is not used again)
        static int SendPcm(int h, int n, float rate, bool append)
        {
            Marshal.Copy(pcmBuf, 0, nBuf, n);
            WriteActionInfo(h);
            Marshal.WriteInt32(nVib, 0, TypePcmVibration);
            Marshal.WriteInt32(nVib, 4, 0);
            Marshal.WriteIntPtr(nVib, 8, IntPtr.Zero);
            Marshal.WriteInt32(nVib, 16, n);
            Marshal.WriteInt32(nVib, 20, 0);
            Marshal.WriteIntPtr(nVib, 24, nBuf);
            Marshal.WriteInt32(nVib, 32, BitConverter.SingleToInt32Bits(rate));
            Marshal.WriteInt32(nVib, 36, append ? 1 : 0);
            Marshal.WriteIntPtr(nVib, 40, nConsumed);
            Marshal.WriteInt32(nConsumed, 0, 0);
            int r = xrApply(xrSession, nInfo, nVib);
            if (r < 0) { DisablePcm($"xrApplyHapticFeedback with PCM gave {r}"); return -1; }
            return r == 0 ? Marshal.ReadInt32(nConsumed) : 0;   // not focused (a success code): nothing queued
        }

        void OnApplicationPause(bool paused)
        {
            if (paused && (count[0] > 0 || count[1] > 0)) StopAll();
        }

        void OnApplicationQuit()
        {
            if (count[0] > 0 || count[1] > 0) StopAll();
        }
    }
}
