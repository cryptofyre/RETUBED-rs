using System;
using System.Globalization;
using System.Text;
using UnityEngine.XR;

namespace PortTest
{
    // PORT (wp-recomp) - NOT recovered code, debug mode only (Play (Debug)): frames the game rendered against what the
    // VR runtime reports about them, once a second in the debug log's heartbeat, so that a picture that stops while the
    // game runs on shows up as frames rendered but not presented (or dropped).
    //
    // FROM THE RUNTIME, through the running XRDisplaySubsystem, read every frame (RecompDebugLog.OnUpdate):
    //   TryGetDroppedFrameCount     frames dropped since the last update        -> summed over the second
    //   TryGetFramePresentCount     times the current frame was presented       -> summed ("presented"), and the frames
    //                                                                               presented more than once ("repeated")
    //   TryGetAppGPUTimeLastFrame   the game's GPU time of the last frame (ms)  -> average / maximum in ms
    //   TryGetCompositorGPUTimeLastFrame   the compositor's GPU time            -> average / maximum, as given
    //   TryGetMotionToPhoton        motion to photon                            -> the last value, as given
    // The unit: Unity's documentation says seconds, and the OpenXR plug-in gives the app GPU time in milliseconds.
    // Checked against the runtime: a session whose heartbeats read 6 to 9 here had 6.4 ms as the application's GPU
    // time in SteamVR's own summary of it (vrcompositor.txt). Up to 0.2.20 this code multiplied by 1000 and the
    // heartbeat said "app gpu 9410.7 ms". The compositor time and motion to photon have not been given by any runtime
    // seen so far (SteamVR: "no"), so their unit is unproven; they are printed as given, by the same plug-in.
    //   TryGetDisplayRefreshRate    the display's refresh rate (Hz)             -> the last value
    // Which of them the plug-in fills depends on the runtime: the first heartbeat with a display says which answered
    // (one EV line per display start); a value never given is "-". When a runtime gives none of them, the heartbeat
    // keeps "rendered" only. A later option, not taken here: the OpenXR extensions XR_META_performance_metrics (the
    // compositor's own counters: dropped frames, frame times, GPU utilization) and XR_EXT_frame_composition_report
    // (per frame, whether the runtime used the game's frame), read through an OpenXR feature of our own.
    // No allocation per frame; every call guarded; no effect outside debug mode (RecompDebugLog calls Frame and
    // AppendHeartbeat only when its log is open).
    public static class RecompXrFrameStats
    {
        static XRDisplaySubsystem display;
        static bool reported;
        // the second being counted
        static int frames, dropped, presented, repeated, gpuN, compN;
        static double gpuSum, gpuMax, compSum, compMax;
        static float mtp = -1, refresh = -1;
        // which answered during this display's first second
        static bool hasDropped, hasPresent, hasGpu, hasComp, hasMtp, hasRefresh;

        static void Reset()
        {
            frames = dropped = presented = repeated = gpuN = compN = 0;
            gpuSum = gpuMax = compSum = compMax = 0;
        }

        // every frame (debug mode)
        public static void Frame()
        {
            var d = display;
            if (d == null) return;
            try
            {
                if (!d.running) return;
                frames++;
                if (d.TryGetDroppedFrameCount(out int dr)) { hasDropped = true; dropped += dr; }
                if (d.TryGetFramePresentCount(out int pc)) { hasPresent = true; presented += pc; if (pc > 1) repeated++; }
                if (d.TryGetAppGPUTimeLastFrame(out float g)) { hasGpu = true; gpuN++; gpuSum += g; if (g > gpuMax) gpuMax = g; }
                if (d.TryGetCompositorGPUTimeLastFrame(out float c)) { hasComp = true; compN++; compSum += c; if (c > compMax) compMax = c; }
                if (d.TryGetMotionToPhoton(out float m)) { hasMtp = true; mtp = m; }
                if (d.TryGetDisplayRefreshRate(out float r)) { hasRefresh = true; refresh = r; }
            }
            catch (Exception) { display = null; }
        }

        // once a second (debug mode): rendered = the game's frames of the second (the heartbeat's fps)
        public static void AppendHeartbeat(StringBuilder sb, int rendered)
        {
            var ci = CultureInfo.InvariantCulture;
            sb.Append("; xr frames: rendered ").Append(rendered);
            XRDisplaySubsystem now = null;
            try { now = RecompRuntime.ActiveDisplay(); } catch (Exception) { }
            if (now != display)
            {
                // a display started, stopped, or changed: its first second is counted from here
                display = now;
                reported = false;
                hasDropped = hasPresent = hasGpu = hasComp = hasMtp = hasRefresh = false;
                mtp = refresh = -1;
                Reset();
            }
            if (display == null)
            {
                sb.Append(", no XR display");
                Reset();
                return;
            }
            sb.Append(", sampled ").Append(frames);
            sb.Append(", presented ");
            if (hasPresent) sb.Append(presented).Append(" (repeated ").Append(repeated).Append(')'); else sb.Append('-');
            sb.Append(", dropped ");
            if (hasDropped) sb.Append(dropped); else sb.Append('-');
            sb.Append(", refresh ");
            if (hasRefresh) sb.Append(refresh.ToString("0.#", ci)).Append(" Hz"); else sb.Append('-');
            sb.Append(", app gpu ");
            if (gpuN > 0) sb.Append((gpuSum / gpuN).ToString("0.0", ci)).Append('/').Append(gpuMax.ToString("0.0", ci)).Append(" ms"); else sb.Append('-');
            sb.Append(", compositor gpu ");
            if (compN > 0) sb.Append((compSum / compN).ToString("0.0", ci)).Append('/').Append(compMax.ToString("0.0", ci)).Append(" ms"); else sb.Append('-');
            sb.Append(", motion-to-photon ");
            if (hasMtp) sb.Append(mtp.ToString("0.0", ci)).Append(" ms"); else sb.Append('-');
            if (!reported && frames > 0)
            {
                reported = true;
                if (RecompDebugLog.Active)
                    RecompDebugLog.Event("XR frame statistics from the runtime: " +
                                         $"dropped frames {Yes(hasDropped)}, present count {Yes(hasPresent)}, refresh rate {Yes(hasRefresh)}, " +
                                         $"app GPU time {Yes(hasGpu)}, compositor GPU time {Yes(hasComp)}, motion to photon {Yes(hasMtp)}." +
                                         (hasDropped || hasPresent || hasGpu || hasComp || hasMtp ? "" : " The heartbeat counts the game's own frames only."));
            }
            Reset();
        }

        static string Yes(bool b) => b ? "yes" : "no";
    }
}
