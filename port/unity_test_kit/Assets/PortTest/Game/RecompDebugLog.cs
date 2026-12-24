using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using Footlong;
using Unity.Profiling;
using Unity.Profiling.LowLevel.Unsafe;     // ProfilerRecorderHandle (no unsafe code)
using UnityEngine;
using UnityEngine.LowLevel;
using UnityEngine.Profiling;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using UnityEngine.SceneManagement;
using UnityEngine.XR;
using Debug = UnityEngine.Debug;

namespace PortTest
{
    // PORT - NOT recovered code: the detailed log of a "Play (Debug)" start (the launcher's Play button with Shift held).
    // Active only with -recomp-debug on the command line; without it nothing here runs (no object, no hook, no thread).
    // The launcher (rl_play.py) passes -recomp-debug-log <data>\logs\debug\debug_<stamp>.log (the stamp of the session's
    // play_ / player_ logs); without that path the file is the engine log's path with ".debug.log".
    //
    // Why: players report the game freezing for seconds in the Facility, then the OpenXR runtime failing
    // (xrEndFrame: XR_ERROR_RUNTIME_FAILURE), with nothing in the logs about the last seconds. This file says, from
    // outside the frozen thread, when the main thread stopped and where in the frame it was, and what the game was doing.
    //
    // Every line: "<local time> f<frame> <kind> <text>"; continuation lines begin with "    | ". Kinds:
    //   HB     once a second (main thread): frame times, the average time of each part of the frame (the SLOW line's
    //          parts, over every frame of the second), CPU / GPU times when the player measures them, memory, scene,
    //          game mode, Facility run, player position, the head's up vector in the tracking space (RecompTrackingGuard),
    //          counts (Sosigs, projectiles, particles, lights, sound channels), XR session state, pause, spectator camera,
    //          shots in the last second, each controller's state and where it is from the head, what each hand points
    //          at in a menu, the trigger, grip, and menu presses of the last second, and in a menu scene where the menu
    //          is from the view (RecompDebugInput), and what this log's own heartbeat and counts cost
    //   STALL  the watchdog thread: the main thread has not moved for 250 ms (where it stopped, what happened last,
    //          memory), then once a second while it lasts, then "STALL over after N ms"
    //   SLOW   a frame over 50 ms, with the time spent in each part of the frame
    //   EV     events the moment they happen: scenes, game mode, Facility run and level, security alerts, pause, focus,
    //          XR session and display, low memory, quality and resolution changes, explosions, the tracking space
    //          (RecompTrackingGuard: XR start, first valid head pose, tracking origin events, an upside-down space turned
    //          upright, a head tilted over 60 degrees from the tracking space's up for over a second; the full state is
    //          its "[Recomp] tracking:" LOG line, which the game's own log has too); the controllers and the menus
    //          (RecompDebugInput: a controller connected, tracked, lost, gone; a trigger press and what it pointed at;
    //          a press and a click on a menu item, with the item's name and text; a head far too high or low);
    //          a picture of the game's view saved beside this log (RecompDebugView: debug_<stamp>_view<n>.jpg)
    //   SHOT   a shot from a player's firearm (at most 20 lines a second; the rest are counted in HB), and under it the
    //          muzzle light that shot asked for (port/REPAIRS.md #573): made, held off by -no-muzzle-flash, or none
    //          (intensity 0 or below), with its intensity, range, and duration
    //   ESHOT  a shot by anyone else, from the same places the game's own records see it: a Sosig's gun
    //          (PortGameEvents.Shot from SosigGun.TryToFire, #401: the Sosig holding it, the gun and its item, the muzzle)
    //          and every other shooter the game counts with EventTracker.Track(Shoot) (TurretBase.Fire: the turret,
    //          its current muzzle); with the distance to the player's head and, under it, the muzzle light that shot
    //          asked for, as for SHOT. At most 20 lines a second; the rest are counted in HB and said in one line.
    //          Observers only: a port event (#401) and a listener on the game's own EventTracker.OnEventTracked
    //          (UnityEvent), added only here; no game code changes for it, and a normal start has neither listener.
    //   XR     a VR runtime or graphics device line of the engine log (the OpenXR plug-in's native "[XR]" errors,
    //          session state changes, "Unrecoverable", XR_ERROR_, device removed or lost, VK_ERROR_), mirrored by the
    //          watchdog thread with this log's own time (read every 100 ms: also during a stall). The plug-in writes
    //          those lines straight to the engine log, never through Unity's log callback (see RecompXrLossGuard),
    //          so the file is read; a line Unity's callback already gave (an ERR / WRN line here) is not repeated.
    //          Lines already in the engine log when this log opened say "(before this log)". At most 20 a second.
    //   LOG / WRN / ERR / EXC / AST   every Unity message, from any thread, with stack traces for the last four (one
    //          stack trace is written once; later ones that are the same name its number)
    // The file is written line by line and handed to Windows after every line (a killed or frozen game loses nothing);
    // the watchdog also forces it to disk when a stall begins. Never written: environment variables (the FMOD bank key is
    // passed there) and the FMOD settings. Every probe of the game is in a try/catch: the log never throws into the game.
    // The game's singletons are read through their stored instance (never Singleton<T>.I, whose first use searches
    // the scene and would change when the game finds them); SceneSettings through its stored field (its Current
    // property warns when there is none).
    // Self-test: -porttest-debug-stall (RecompDebugLogCheck below; selftest.py's "debuglog" probe).
    [DefaultExecutionOrder(32000)]
    public sealed class RecompDebugLog : MonoBehaviour
    {
        public const string Switch = "-recomp-debug", PathSwitch = "-recomp-debug-log";
        public const string HeaderEnd = "=== end of header ===";
        const double StallMs = 250, SlowMs = 50;
        const long SizeCap = 1L << 30;      // past 1 GiB only stalls, events, warnings, and errors are written

        public static bool Active { get; private set; }
        public static string FilePath { get; private set; }

        static readonly object gate = new object();
        static FileStream stream;
        static StreamWriter writer;
        static long written;
        static bool capped;
        static int mainThreadId;
        static volatile bool running;
        static Thread watchdog;
        static RecompDebugLog instance;

        // ---- the main thread's snapshot, for the watchdog (written only by the main thread)
        internal const int PhStart = 0, PhFixed = 1, PhUpdate = 2, PhLate = 3, PhBeforeRender = 4, PhRender = 5, PhAfterRender = 6, PhLoopStart = 7;
        // PhAfterRender ends and PhLoopStart begins where the engine starts its next turn of the player loop (HookLoopStart).
        // The wait for the next XR frame is in one of the two; which one has not been established. Without the hook
        // PhAfterRender lasts until the next FixedUpdate or Update, as it did up to 0.2.20 (its name here; with the hook
        // it is AfterRenderSplit).
        const string AfterRenderSplit = "the end of the frame after rendering: GPU submit, present, XR frame end (the wait for the next XR frame is here or at the start of the next frame)";
        static readonly string[] PhaseNames =
        {
            "start-up (before the first frame)",
            "FixedUpdate and physics",
            "Update, coroutines, animation, and LateUpdate (game scripts)",
            "after LateUpdate (UI, particles, preparing the frame)",
            "XR pose update before rendering",
            "rendering (URP)",
            "after rendering: GPU submit, present, XR frame end, and waiting for the next XR frame",
            "the start of the next frame, before FixedUpdate and Update: the engine's time, XR, and input updates (the wait for the next XR frame is here or at the end of the frame before)",
        };
        static long progressTicks;          // Stopwatch time of the last phase change (Interlocked)
        static volatile int phase, frame;
        static volatile string sceneName = "-", modeName = "-", facilityText = "-", lastProblem = "-";
        static volatile bool loading, focused = true, inBackground = true;
        static long lastShotTicks;
        static volatile string lastShotText = "";
        static readonly string[] recentEvents = new string[8];
        static int recentNext;

        // ---- frame statistics (main thread)
        static readonly long[] mark = new long[8];        // when each phase began in the frame being measured
        static long frameStart, fixedFirst, renderFirst, renderLast;
        // the parts of the frame summed over the second, for the heartbeat's averages (the SLOW line's parts)
        const int PScripts = 0, PAfterLate = 1, PPose = 2, PRender = 3, PEnd = 4, PNextStart = 5, PPhysics = 6;
        static readonly long[] partTicks = new long[7];
        static int partFrames, splitFrames, fixedSteps, loopTurns;
        static bool loopHooked;
        static int framesInSecond, slow20, slow50, worstFrame;
        static double minMs = double.MaxValue, maxMs, sumMs;
        static long secondStart;
        static readonly FrameTiming[] timing = new FrameTiming[1];
        static bool frameTimingOn;
        static double cpuSum, cpuMax, gpuSum, gpuMax, presentSum, renderThreadSum;
        static int timingFrames;
        // the engine's own "Main Thread" and "PlayerLoop" times (release players have them): busy, not waiting
        static ProfilerRecorder recMain, recLoop;
        static double mainSum, mainMax, loopSum, loopMax;
        static int busyFrames;
        static volatile bool quitting;
        static int playerShots, sosigShots, explosions, shotLines, lightLines;
        static int gcBase;

        // ---- counts, one probe per frame after a heartbeat
        static int countStep;
        // what the last Sosig, particle system, and light count cost, and when each may be made again (CountDue)
        const int CSosigs = 0, CParticles = 1, CLights = 2;
        static readonly double[] countMs = new double[3];
        static readonly long[] countNext = new long[3];
        static double heartbeatMs;
        static FieldInfo aiManagerField;
        static bool aiManagerTried, sosigListChecked, sosigListWrong;
        static int sosigListTries;
        static int sosigs = -1, lastSosigs = -1, particlesPlaying = -1, particleCount = -1, lights = -1, shadowLights = -1;
        static int projectiles = -1, entities = -1, fmodChannels = -1, fmodReal = -1;
        static object ecsWorldOwner;
        static Unity.Entities.EntityQuery projectileQuery;

        // ---- polled state (main thread, every 100 ms)
        static float nextPoll;
        static Func<int> sessionState;
        static int lastSessionState = -1;
        static bool lastDisplay, lastLoading, lastAlert, lastGenDone, lastPaused;
        static object lastRun, lastFacility;
        static string lastLevel = "", lastMode = "", lastFacilityState = "";
        static int lastScreenW, lastScreenH, lastEyeW, lastEyeH;
        static readonly List<XRDisplaySubsystem> displays = new List<XRDisplaySubsystem>();
        static readonly StringBuilder hb = new StringBuilder(1024);
        static readonly List<(string label, ProfilerRecorder rec)> recorders = new List<(string, ProfilerRecorder)>();

        const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance;
        static FieldInfo facilityField, playerField, securityField, alertField, sceneSettingsField, cellField;

        // ============================================================================================ start
        static string Arg(string name)
        {
            var a = Environment.GetCommandLineArgs();
            int i = Array.IndexOf(a, name);
            return i >= 0 && i + 1 < a.Length ? a[i + 1] : null;
        }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Install()
        {
            if (Active || Array.IndexOf(Environment.GetCommandLineArgs(), Switch) < 0) return;
            try
            {
                string path = Arg(PathSwitch);
                if (string.IsNullOrEmpty(path))
                {
                    string engine = Application.consoleLogPath;
                    path = !string.IsNullOrEmpty(engine) ? Path.ChangeExtension(engine, ".debug.log")
                        : Path.Combine(RecompPaths.PersistentDataPath, "Logs", "debug_" + DateTime.Now.ToString("yyyyMMdd_HHmmss", CultureInfo.InvariantCulture) + ".log");
                }
                path = Path.GetFullPath(path);
                Directory.CreateDirectory(Path.GetDirectoryName(path));
                stream = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.ReadWrite | FileShare.Delete, 1 << 16);
                writer = new StreamWriter(stream, new UTF8Encoding(false), 1 << 16) { AutoFlush = false, NewLine = "\n" };
                FilePath = path;
                Active = true;
                running = true;
                mainThreadId = Thread.CurrentThread.ManagedThreadId;
                Interlocked.Exchange(ref progressTicks, Stopwatch.GetTimestamp());
            }
            catch (Exception e)
            {
                Debug.LogWarning("[Recomp] debug log: could not be opened: " + e.Message);
                return;
            }
            Safe(Header, "header");
            Safe(Hook, "hooks");
            Safe(() => engineTail = new Tail(Application.consoleLogPath, "engine log"), "engine log reader");
            Raw(HeaderEnd);
            Raw("lines: <local time> f<frame> <kind> <text>; kinds: HB heartbeat (1/s), STALL watchdog, SLOW frame over 50 ms, EV event, SHOT player shot (and its muzzle light), ESHOT a shot by anyone else (a Sosig, a turret; and its muzzle light), HIT / DMG / DIE the player hit, damaged, killed, XR a VR runtime or graphics device line of the engine log, LOG/WRN/ERR/EXC/AST Unity messages");
            Raw("HB parts avg ms: the frame from one Update to the next, averaged over the second's frames: scripts (Update to the end of LateUpdate), after LateUpdate (UI, particles, preparing the frame), XR pose, rendering (URP on the main thread, every camera), frame end (after rendering: GPU submit, present, XR frame end), next frame start (the engine's time, XR, and input updates before FixedUpdate and Update), physics (the fixed steps before the next Update, with their number in the second). The wait for the next XR frame is in frame end or in next frame start. Without the mark between the two they are one part, submit / present / XR wait. SLOW has the same parts for one frame.");
            Raw("HB log cost ms: what this log's own work cost on the main thread: the heartbeat before this one, and the last count of Sosigs (the game's own list), particle systems, and lights (a search of the scene each). A count is made again only after 1000 times what it cost, 30 s at most, so the counts take a thousandth of the time: a count that costs over 1 ms is older than a second.");
            watchdog = new Thread(Watch) { IsBackground = true, Name = "RETUBED debug watchdog", Priority = System.Threading.ThreadPriority.AboveNormal };
            watchdog.Start();
            var go = new GameObject("Recomp.DebugLog");
            DontDestroyOnLoad(go);
            go.AddComponent<RecompDebugLogEarly>();
            instance = go.AddComponent<RecompDebugLog>();
            Safe(() => go.AddComponent<RecompDebugView>(), "view pictures");
            Debug.Log("[Recomp] debug log: writing to " + FilePath);
        }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void AfterFirstScene()
        {
            if (!Active) return;
            // after PostLoadHold's Quest setting (None): warnings with their script stack trace while this log runs
            // (ScriptOnly: a native stack walk per warning costs milliseconds, and the physics warnings come in bursts)
            Safe(() => Application.SetStackTraceLogType(LogType.Warning, StackTraceLogType.ScriptOnly), "stack traces");
            Safe(StartTimeRecorders, "time recorders");
            Event("first scene loaded: '" + SceneManager.GetActiveScene().name + "'; stack traces now Log " + Application.GetStackTraceLogType(LogType.Log)
                  + ", Warning " + Application.GetStackTraceLogType(LogType.Warning) + ", Error " + Application.GetStackTraceLogType(LogType.Error)
                  + ", Exception " + Application.GetStackTraceLogType(LogType.Exception));
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-debug-stall") >= 0)
            {
                var go = new GameObject("PortTest.DebugLogCheck");
                DontDestroyOnLoad(go);
                go.AddComponent<RecompDebugLogCheck>();
            }
        }

        static void Safe(Action a, string what)
        {
            try { a(); }
            catch (Exception e) { Line("EV", "(debug log: " + what + " failed: " + e.GetType().Name + ": " + e.Message + ")"); }
        }

        static T Try<T>(Func<T> f, T fallback)
        {
            try { return f(); } catch (Exception) { return fallback; }
        }

        // ============================================================================================ writing
        static string Now() => DateTime.Now.ToString("HH:mm:ss.fff", CultureInfo.InvariantCulture);

        internal static void Line(string kind, string text)
        {
            if (!Active) return;
            if (text == null) text = "";
            if (text.IndexOf('\n') >= 0) text = text.TrimEnd('\n', '\r').Replace("\r", "").Replace("\n", "\n    | ");
            string line = Now() + " f" + frame.ToString(CultureInfo.InvariantCulture) + " " + kind + " " + text;
            lock (gate)
            {
                if (writer == null) return;
                if (capped && (kind == "HB" || kind == "LOG" || kind == "SHOT" || kind == "ESHOT")) return;
                try
                {
                    writer.Write(line);
                    writer.Write('\n');
                    writer.Flush();
                    written += line.Length + 1;
                    if (!capped && written > SizeCap)
                    {
                        capped = true;
                        writer.Write(Now() + " f" + frame + " CAP the log is over 1 GiB: from here only stalls, events, slow frames, warnings, and errors\n");
                        writer.Flush();
                    }
                }
                catch (Exception)
                {
                    // the disk is full or gone: stop writing, never disturb the game
                    try { writer.Dispose(); } catch (Exception) { }
                    writer = null;
                }
            }
        }

        static void Raw(string text)
        {
            lock (gate)
            {
                if (writer == null) return;
                try { writer.Write(text.Replace("\r", "")); writer.Write('\n'); writer.Flush(); written += text.Length + 1; }
                catch (Exception) { }
            }
        }

        static void ToDisk()
        {
            lock (gate)
            {
                try { writer?.Flush(); stream?.Flush(true); } catch (Exception) { }
            }
        }

        /// <summary>The game mode line of the heartbeat ("none / scene def StartScreen"), for RecompDebugInput.</summary>
        internal static string Mode => modeName;

        /// <summary>The game's player through its stored instance (never Singleton&lt;T&gt;.I), or null.</summary>
        internal static Player PlayerNow => Try(() => playerField?.GetValue(null) as Player, null);

        internal static void Event(string text)
        {
            Line("EV", text);
            string s = Now() + " " + (text.Length > 160 ? text.Substring(0, 160) + "..." : text);
            lock (recentEvents)
            {
                recentEvents[recentNext] = s;
                recentNext = (recentNext + 1) % recentEvents.Length;
            }
        }

        static string RecentEvents()
        {
            var sb = new StringBuilder();
            lock (recentEvents)
            {
                for (int i = 0; i < recentEvents.Length; i++)
                {
                    string s = recentEvents[(recentNext + i) % recentEvents.Length];
                    if (s != null) sb.Append("\n  ").Append(s);
                }
            }
            return sb.Length > 0 ? sb.ToString() : " none";
        }

        // ============================================================================================ Unity messages
        static readonly Dictionary<string, int> stacks = new Dictionary<string, int>();
        [ThreadStatic] static bool inLog;

        static void OnLog(string condition, string stackTrace, LogType type)
        {
            if (inLog) return;
            inLog = true;
            try
            {
                string kind = type == LogType.Error ? "ERR" : type == LogType.Exception ? "EXC" : type == LogType.Assert ? "AST" : type == LogType.Warning ? "WRN" : "LOG";
                var sb = new StringBuilder();
                if (Thread.CurrentThread.ManagedThreadId != mainThreadId) sb.Append("[thread ").Append(Thread.CurrentThread.ManagedThreadId).Append("] ");
                sb.Append(condition);
                if (type != LogType.Log && !string.IsNullOrEmpty(stackTrace))
                {
                    int id;
                    bool seen;
                    lock (stacks)
                    {
                        seen = stacks.TryGetValue(stackTrace, out id);
                        if (!seen)
                        {
                            id = stacks.Count + 1;
                            if (stacks.Count < 8192) stacks[stackTrace] = id;
                        }
                    }
                    if (seen) sb.Append("\n(stack trace #").Append(id).Append(", as above)");
                    else sb.Append("\nstack trace #").Append(id).Append(":\n").Append(stackTrace.TrimEnd());
                }
                Line(kind, sb.ToString());
                if (condition != null && IsXrOrDeviceLine(condition)) NoteManaged(condition);
                if (type != LogType.Log) lastProblem = Now() + " " + kind + " " + (condition != null && condition.Length > 200 ? condition.Substring(0, 200) + "..." : condition);
            }
            catch (Exception) { }
            finally { inLog = false; }
        }

        // ============================================================================================ hooks
        static void Hook()
        {
            Application.SetStackTraceLogType(LogType.Error, StackTraceLogType.Full);
            Application.SetStackTraceLogType(LogType.Assert, StackTraceLogType.Full);
            Application.SetStackTraceLogType(LogType.Exception, StackTraceLogType.Full);
            Application.logMessageReceivedThreaded += OnLog;
            SceneManager.sceneLoaded += (s, m) => Guard(() =>
            {
                sceneName = SceneManager.GetActiveScene().name;
                Event($"scene loaded: '{s.name}' ({m}), {s.rootCount} roots; active scene '{sceneName}'");
            });
            SceneManager.sceneUnloaded += s => Guard(() => Event($"scene unloaded: '{s.name}'"));
            SceneManager.activeSceneChanged += (a, b) => Guard(() => { sceneName = b.name; Event($"active scene: '{a.name}' -> '{b.name}'"); });
            FLSceneManager.BeforeSceneExit += () => Guard(() => Event("the game is leaving the scene (FLSceneManager.BeforeSceneExit)"));
            Pause.GamePaused += () => Guard(() => Event("game paused (Pause.GamePaused)"));
            Pause.GameUnpaused += () => Guard(() => Event("game unpaused (Pause.GameUnpaused)"));
            Application.focusChanged += f => Guard(() => { focused = f; Event("window focus " + (f ? "gained" : "lost")); });
            Application.lowMemory += () => Guard(() => { Event("LOW MEMORY (Application.lowMemory): " + MemoryText()); ToDisk(); });
            Application.quitting += () => Guard(Quit);
            QualitySettings.activeQualityLevelChanged += (a, b) => Guard(() => Event($"quality level {a} -> {b} ({Try(() => QualitySettings.names[b], "?")})"));
            Footlong.PortCompat.PortGameEvents.Shot += OnShot;
            Footlong.PortCompat.PortMuzzleLight.Requested += OnLightFlash;
            Footlong.PortCompat.PortGameEvents.Explosion += (p, src) => Guard(() =>
            {
                explosions++;
                Event($"explosion: {(src != null ? src.GetType().Name + " '" + src.name + "'" : "?")} at {V(p)}");
            });
            RenderPipelineManager.beginContextRendering += (ctx, cams) => { long t = Mark(PhRender); if (renderFirst == 0) renderFirst = t; };
            RenderPipelineManager.endContextRendering += (ctx, cams) => { renderLast = Mark(PhAfterRender); };
            Application.onBeforeRender += () => Mark(PhBeforeRender);
            HookLoopStart();
            try
            {
                var t = Type.GetType("PortTest.OpenXR.PortHandTracking, PortTest.OpenXR");
                var p = t?.GetProperty("SessionState", BindingFlags.Public | BindingFlags.Static);
                if (p != null && p.PropertyType == typeof(int)) sessionState = (Func<int>)Delegate.CreateDelegate(typeof(Func<int>), p.GetGetMethod());
            }
            catch (Exception) { }
            facilityField = typeof(Singleton<Facility>).GetField("_instance", Any);
            playerField = typeof(Singleton<Player>).GetField("_instance", Any);
            securityField = typeof(Singleton<SecuritySystem>).GetField("_instance", Any);
            alertField = typeof(SecuritySystem).GetField("alertActive", Any);
            sceneSettingsField = typeof(SceneSettings).GetField("_current", Any);
            cellField = typeof(Facility).GetField("oldPlayerCell", Any);
            foreach (var (cat, name, label) in new[]
            {
                (ProfilerCategory.Memory, "System Used Memory", "system"), (ProfilerCategory.Memory, "Total Used Memory", "unityUsed"),
                (ProfilerCategory.Memory, "Total Reserved Memory", "unityReserved"), (ProfilerCategory.Memory, "GC Used Memory", "gcUsed"),
                (ProfilerCategory.Memory, "GC Reserved Memory", "gcReserved"), (ProfilerCategory.Memory, "Gfx Used Memory", "gfxUsed"),
                (ProfilerCategory.Memory, "Gfx Reserved Memory", "gfxReserved"), (ProfilerCategory.Memory, "Texture Memory", "textures"),
                (ProfilerCategory.Memory, "Mesh Memory", "meshes"), (ProfilerCategory.Render, "Render Textures Bytes", "renderTextures"),
                (ProfilerCategory.Render, "Draw Calls Count", "drawCalls"),
                (ProfilerCategory.Render, "Batches Count", "batches"), (ProfilerCategory.Render, "Triangles Count", "triangles"),
            })
            {
                try
                {
                    var r = ProfilerRecorder.StartNew(cat, name, 1);
                    if (r.Valid) recorders.Add((label, r)); else r.Dispose();
                }
                catch (Exception) { }
            }
            StartTimeRecorders();
            frameTimingOn = Try(() => FrameTimingManager.IsFeatureEnabled(), false);
            inBackground = Application.runInBackground;
            Raw("counters: " + (recorders.Count > 0 ? string.Join(", ", recorders.ConvertAll(r => r.label).ToArray()) : "none") +
                $"; main thread / player loop times: {(recMain.Valid ? "yes" : "not yet")} / {(recLoop.Valid ? "yes" : "not yet")}" +
                " (a 0 in HB = not counted in this kind of player); FrameTimingManager (CPU / GPU frame times): " +
                (frameTimingOn ? "on" : "off in this build (Frame Timing Stats is not enabled): HB has no CPU main / render thread / GPU times then"));
        }

        // by name, as HitchSampler finds them (their category is the engine's business); markers that have not run yet
        // are looked for again after the first scene
        static void StartTimeRecorders()
        {
            if (recMain.Valid && recLoop.Valid) return;
            var handles = new List<ProfilerRecorderHandle>();
            ProfilerRecorderHandle.GetAvailable(handles);
            foreach (var h in handles)
            {
                var d = ProfilerRecorderHandle.GetDescription(h);
                if (d.UnitType != ProfilerMarkerDataUnit.TimeNanoseconds) continue;
                if (d.Name == "Main Thread" && !recMain.Valid) recMain = ProfilerRecorder.StartNew(d.Category, d.Name, 1);
                else if (d.Name == "PlayerLoop" && !recLoop.Valid) recLoop = ProfilerRecorder.StartNew(d.Category, d.Name, 1);
            }
        }

        static void Guard(Action a)
        {
            try { a(); } catch (Exception) { }
        }

        static void OnShot(Vector3 p, UnityEngine.Object src)
        {
            try
            {
                if (src is FirearmBase gun)
                {
                    playerShots++;
                    bool held = Try(() => gun.IsHeld(), false);
                    string text = $"'{gun.name}' ({gun.GetType().Name}, {(held ? "held" : "not held")}) at {V(p)}";
                    lastShotText = text;
                    Interlocked.Exchange(ref lastShotTicks, Stopwatch.GetTimestamp());
                    bool write = shotLines++ < 20;
                    if (write) Line("SHOT", text);
                    PendingShot("SHOT", write);
                }
                else
                {
                    // anyone else's shot (a Sosig's gun; a test raising the event with no source): written at once, not
                    // only counted, so the last moment before a freeze is on disk
                    sosigShots++;
                    EnemyShot(src is SosigGun sg ? SosigGunText(sg) : src != null ? src.GetType().Name + " '" + src.name + "'" : "? (no source)", p);
                }
            }
            catch (Exception) { }
        }

        // ---- shots by anyone else (ESHOT)
        static int enemyLightLines, otherShots;
        static object lastTracked;
        static int lastTrackedFrame = -1;
        static object hookedTracker;
        static FieldInfo trackerField, turretMuzzles, turretCounter, muzzleTransform;

        static void EnemyShot(string who, Vector3 p)
        {
            bool write = enemyShotLines++ < 20;
            if (write)
            {
                Vector3 head = PlayerHead();
                Line("ESHOT", $"{who} at {V(p)}, {Vector3.Distance(p, head):0.0} m from the player's head");
            }
            PendingShot("ESHOT", write);
        }

        // "Sosig 'name' with SosigGun 'gun' (item 'def')", or the gun alone when no Sosig holds it (the player can)
        static string SosigGunText(SosigGun g)
        {
            string gun = $"SosigGun '{g.name}'";
            string item = Try(() => g.Holdable != null && g.Holdable.Def != null ? " (item '" + g.Holdable.Def.name + "')" : "", "");
            Sosig sosig = Try(() =>
            {
                var hand = g.Holdable != null ? g.Holdable.heldBy : null;
                return hand != null && hand.hands != null ? hand.hands.sosig : null;
            }, (Sosig)null);
            return sosig != null ? $"Sosig '{sosig.name}' with {gun}{item}" : $"{gun}{item} (not held by a Sosig)";
        }

        // the game's EventTracker: subscribed again when a new one appears (read through its stored instance)
        static void HookTracker()
        {
            if (trackerField == null) trackerField = typeof(Singleton<EventTracker>).GetField("_instance", Any);
            var t = trackerField?.GetValue(null) as EventTracker;
            if (t == null || ReferenceEquals(t, hookedTracker)) return;
            hookedTracker = t;
            try { t.OnEventTracked.AddListener(OnTracked); }
            catch (Exception e) { Event("EventTracker not hooked: " + e.GetType().Name); }
        }

        // EventTracker.Track(Shoot, source): every shooter the game counts. The player's guns (FirearmBase) and the Sosigs'
        // (SosigGun) come through PortGameEvents.Shot already; a turret calls it once per projectile, so one line per
        // shooter and frame. WorkOrderManager counts a "Shoot" event that is no shot.
        static void OnTracked(EventTracker.EventType type, object source, object[] args)
        {
            try
            {
                if (type != EventTracker.EventType.Shoot || source is FirearmBase || source is SosigGun) return;
                var c = source as Component;
                if (c == null || c.GetType().Name == "WorkOrderManager") return;
                if (ReferenceEquals(source, lastTracked) && lastTrackedFrame == Time.frameCount) return;
                lastTracked = source;
                lastTrackedFrame = Time.frameCount;
                otherShots++;
                if (c is TurretBase turret) EnemyShot($"turret {turret.GetType().Name} '{turret.name}' with its own gun", TurretMuzzle(turret));
                else EnemyShot($"{c.GetType().Name} '{c.name}'", c.transform.position);
            }
            catch (Exception) { }
        }

        // the muzzle the turret fires from now (TurretBase.Fire has just advanced muzzleCounter), else the turret
        static Vector3 TurretMuzzle(TurretBase t)
        {
            try
            {
                if (turretMuzzles == null)
                {
                    turretMuzzles = typeof(TurretBase).GetField("muzzles", Any);
                    turretCounter = typeof(TurretBase).GetField("muzzleCounter", Any);
                }
                var arr = turretMuzzles?.GetValue(t) as Array;
                int i = turretCounter != null ? (int)turretCounter.GetValue(t) : 0;
                if (arr != null && i >= 0 && i < arr.Length && arr.GetValue(i) is object m)
                {
                    if (muzzleTransform == null) muzzleTransform = m.GetType().GetField("transform", Any);
                    if (muzzleTransform?.GetValue(m) is Transform tr && tr != null) return tr.position;
                }
            }
            catch (Exception) { }
            return t.transform.position;
        }

        // the shot whose muzzle light comes next: a shot asks MuzzleFlashManager for its light flash in the same call,
        // after the shot is raised (FirearmBase.Fire and SosigGun.TryToFire raise it with the sound, TurretBase.Fire's
        // EventTracker call comes before its sound; each then makes the muzzle flash), so the next light flash of the
        // same frame, before another shot, is this shot's
        static int pendingFrame = -1;
        static string pendingKind;
        static bool pendingWritten;

        static void PendingShot(string kind, bool written)
        {
            pendingFrame = Time.frameCount;
            pendingKind = kind;
            pendingWritten = written;
        }

        // written under that shot's SHOT or ESHOT line, once per shot (a shot whose line was not written: not either)
        static void OnLightFlash(Vector3 p, float intensity, float radius, float duration)
        {
            try
            {
                if (pendingFrame != Time.frameCount) return;
                pendingFrame = -1;
                string kind = pendingKind;
                if (!pendingWritten) return;
                if (kind == "SHOT" ? lightLines++ >= 20 : enemyLightLines++ >= 20) return;
                string values = $"intensity {intensity.ToString("0.###", CultureInfo.InvariantCulture)}, range {radius.ToString("0.##", CultureInfo.InvariantCulture)} m, " +
                                $"{duration.ToString("0.###", CultureInfo.InvariantCulture)} s";
                string what = !(intensity > 0f && radius > 0f && duration > 0f) ? "none (the game makes no light at 0 or below): " + values
                    : Footlong.PortCompat.PortMuzzleLight.Off ? "held off by -no-muzzle-flash; it would have had " + values
                    : "made: " + values;
                Line(kind, "muzzle light of the shot above: " + what);
            }
            catch (Exception) { }
        }

        // ---- hits on the player: the game's own events of the Player (subscribed when a new Player appears)
        static Player hookedPlayer;
        static int enemyShotLines, hitLines;

        static Vector3 PlayerHead()
        {
            try
            {
                var pl = Singleton<Player>.I;
                if (pl != null && pl.Head != null) return pl.Head.position;
            }
            catch (Exception) { }
            return Vector3.zero;
        }

        static void HookPlayer()
        {
            Player pl = null;
            try { pl = Singleton<Player>.I; } catch (Exception) { }
            if (pl == null || ReferenceEquals(pl, hookedPlayer)) return;
            hookedPlayer = pl;
            // by name: the events' data types live in game assemblies this code does not reference
            foreach (var e in new[] { ("OnProjectileHit", nameof(OnPlayerProjectile)), ("OnMeleeHit", nameof(OnPlayerMelee)),
                                      ("OnTakeDamage", nameof(OnPlayerDamage)), ("OnDie", nameof(OnPlayerDie)) })
            {
                try
                {
                    EventInfo ev = typeof(Player).GetEvent(e.Item1, BindingFlags.Public | BindingFlags.Instance);
                    Type data = ev.EventHandlerType.GetGenericArguments()[0];
                    MethodInfo m = typeof(RecompDebugLog).GetMethod(e.Item2, BindingFlags.NonPublic | BindingFlags.Static).MakeGenericMethod(data);
                    ev.AddEventHandler(pl, Delegate.CreateDelegate(ev.EventHandlerType, m));
                }
                catch (Exception ex) { Event("player event " + e.Item1 + " not hooked: " + ex.GetType().Name); }
            }
        }

        static void OnPlayerProjectile<T>(T data) { PlayerEvent("HIT", "projectile", data); }
        static void OnPlayerMelee<T>(T data) { PlayerEvent("HIT", "melee", data); }
        static void OnPlayerDamage<T>(T data) { PlayerEvent("DMG", "damage", data); }
        static void OnPlayerDie<T>(T data) { PlayerEvent("DIE", "the player died", data); }

        static void PlayerEvent(string kind, string what, object data)
        {
            try
            {
                if (kind != "DIE" && hitLines++ >= 40) return;
                float health = Try(() => hookedPlayer != null ? hookedPlayer.CurrentHealth : -1f, -1f);
                Line(kind, $"{what}: health now {health:0.#}; {Describe(data)}");
            }
            catch (Exception) { }
        }

        // the simple public fields and properties of a game value (numbers, flags, enums, vectors, object names)
        static string Describe(object o)
        {
            if (o == null) return "(no data)";
            var sb = new StringBuilder();
            int n = 0;
            void Add(string name, object v)
            {
                if (n >= 14) return;
                string text;
                if (v == null) return;
                if (v is float f) text = f.ToString("0.###", CultureInfo.InvariantCulture);
                else if (v is double d) text = d.ToString("0.###", CultureInfo.InvariantCulture);
                else if (v is bool || v is int || v is uint || v is long || v is Enum) text = v.ToString();
                else if (v is Vector3 v3) text = V(v3);
                else if (v is UnityEngine.Object uo) text = uo != null ? uo.GetType().Name + " '" + uo.name + "'" : null;
                else if (v is string str) text = str.Length > 40 ? str.Substring(0, 40) + "..." : str;
                else return;
                if (text == null) return;
                if (n++ > 0) sb.Append(", ");
                sb.Append(name).Append(' ').Append(text);
            }
            try
            {
                Type t = o.GetType();
                foreach (FieldInfo fi in t.GetFields(BindingFlags.Public | BindingFlags.Instance))
                    try { Add(fi.Name, fi.GetValue(o)); } catch (Exception) { }
                foreach (PropertyInfo pi in t.GetProperties(BindingFlags.Public | BindingFlags.Instance))
                    if (pi.CanRead && pi.GetIndexParameters().Length == 0)
                        try { Add(pi.Name, pi.GetValue(o, null)); } catch (Exception) { }
            }
            catch (Exception) { }
            return n > 0 ? sb.ToString() : o.GetType().Name;
        }

        // the watchdog keeps watching: a shutdown that hangs is worth seeing too (its lines say the game is quitting)
        static void Quit()
        {
            if (quitting) return;
            quitting = true;
            Event("the game is quitting (Application.quitting); frame " + frame);
            ToDisk();
        }

        // ============================================================================================ the header
        static void Header()
        {
            var now = DateTime.Now;
            var sb = new StringBuilder();
            sb.Append("=== RETUBED debug log (Play (Debug)) ===\n");
            var off = TimeZoneInfo.Local.GetUtcOffset(now);
            sb.Append($"started {now:yyyy-MM-dd HH:mm:ss} local time (UTC{(off < TimeSpan.Zero ? "-" : "+")}{off.Duration():hh\\:mm}), {now.ToUniversalTime():yyyy-MM-dd HH:mm:ss} UTC\n");
            sb.Append("file: ").Append(FilePath).Append('\n');
            sb.Append("engine log: ").Append(Try(() => Application.consoleLogPath, "?")).Append('\n');
            sb.Append("command line: ").Append(string.Join(" ", Environment.GetCommandLineArgs())).Append('\n');
            sb.Append($"game build {Application.version}, Unity {Application.unityVersion}, product {Application.companyName}/{Application.productName}\n");
            string gameDir = Try(() => Path.GetDirectoryName(Path.GetFullPath(Application.dataPath)), "");
            sb.Append("RETUBED: ").Append(Try(() => BuildStamp(gameDir), "?")).Append('\n');
            sb.Append($"OS: {SystemInfo.operatingSystem}; CPU: {SystemInfo.processorType}, {SystemInfo.processorCount} threads, {SystemInfo.processorFrequency} MHz; RAM {SystemInfo.systemMemorySize} MB\n");
            sb.Append($"GPU: {SystemInfo.graphicsDeviceName} (vendor {SystemInfo.graphicsDeviceVendor}, id {SystemInfo.graphicsDeviceVendorID:X4}:{SystemInfo.graphicsDeviceID:X4}); " +
                      $"VRAM {SystemInfo.graphicsMemorySize} MB; API {SystemInfo.graphicsDeviceType}, {SystemInfo.graphicsDeviceVersion}; " +
                      $"threading {Try(() => SystemInfo.renderingThreadingMode.ToString(), "?")}, shader level {SystemInfo.graphicsShaderLevel}\n");
            sb.Append("memory now: ").Append(MemoryText()).Append('\n');
            sb.Append($"display: {Screen.currentResolution.width}x{Screen.currentResolution.height} @ {Screen.currentResolution.refreshRateRatio.value:0.##} Hz; window {Screen.width}x{Screen.height} {Screen.fullScreenMode}; " +
                      $"displays {Display.displays.Length}; dpi {Screen.dpi:0}\n");
            sb.Append($"XR at start: device active {XRSettings.isDeviceActive}, loaded '{XRSettings.loadedDeviceName}', display running {RecompRuntime.ActiveDisplay() != null}; runtime {XrRuntime()}\n");
            sb.Append("quality: ").Append(Try(QualityText, "?")).Append('\n');
            sb.Append($"run in background {Application.runInBackground}; target frame rate {Application.targetFrameRate}\n");
            sb.Append("Recomp settings: ").Append(Try(() => JsonUtility.ToJson(RecompSettings.Current), "?")).Append('\n');
            sb.Append("mods: ").Append(Try(() => Mods(gameDir), "?")).Append('\n');
            sb.Append("muzzle flash light: ").Append(Try(() => Footlong.PortCompat.PortMuzzleLight.Off ? "OFF for this start (-no-muzzle-flash)" : "on, as in the game", "?")).Append('\n');
            sb.Append("light limits: ").Append(Try(() => RecompLightLimits.HeaderText(), "?")).Append('\n');
            sb.Append("XR visibility mesh: ").Append(Try(() => RecompVisibilityMesh.HeaderText(), "?")).Append('\n');
            Raw(sb.ToString().TrimEnd('\n'));
        }

        static string BuildStamp(string gameDir)
        {
            string p = Path.Combine(gameDir, "rl_build_stamp.json");
            if (!File.Exists(p)) return "no rl_build_stamp.json beside the game";
            string text = File.ReadAllText(p);
            var parts = new List<string>();
            foreach (string key in new[] { "release", "release_id", "finished" })
            {
                int i = text.IndexOf("\"" + key + "\"", StringComparison.Ordinal);
                if (i < 0) continue;
                int c = text.IndexOf(':', i), end = text.IndexOfAny(new[] { ',', '}' }, c + 1);
                if (c > 0 && end > c) parts.Add(key + " " + text.Substring(c + 1, end - c - 1).Trim().Trim('"'));
            }
            int a = text.IndexOf("\"addons\"", StringComparison.Ordinal);
            if (a >= 0) { int e = text.IndexOf(']', a); if (e > a) parts.Add("add-ons " + text.Substring(text.IndexOf(':', a) + 1, e - text.IndexOf(':', a)).Replace("\n", "").Replace(" ", "")); }
            return string.Join(", ", parts.ToArray());
        }

        static string Mods(string gameDir)
        {
            bool proxy = File.Exists(Path.Combine(gameDir, "winhttp.dll"));
            var args = Environment.GetCommandLineArgs();
            int i = Array.IndexOf(args, "--doorstop-enabled");
            bool doorstop = i >= 0 && i + 1 < args.Length && args[i + 1].Equals("true", StringComparison.OrdinalIgnoreCase);
            var loaded = new List<string>();
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
            {
                string n = asm.GetName().Name;
                if (n.StartsWith("BepInEx", StringComparison.OrdinalIgnoreCase) || n.IndexOf("Harmony", StringComparison.OrdinalIgnoreCase) >= 0) loaded.Add(n);
            }
            bool on = proxy || doorstop || loaded.Count > 0;
            return (on ? "ON" : "off") + $" (winhttp.dll beside the game: {proxy}; --doorstop-enabled true: {doorstop}; loaded: {(loaded.Count > 0 ? string.Join(", ", loaded.ToArray()) : "none")})";
        }

        static string QualityText()
        {
            var urp = GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;
            int lvl = QualitySettings.GetQualityLevel();
            return $"level {lvl} '{QualitySettings.names[lvl]}', vSync {QualitySettings.vSyncCount}, lodBias {QualitySettings.lodBias}, maxLOD {QualitySettings.maximumLODLevel}, " +
                   $"mip limit {QualitySettings.globalTextureMipmapLimit}, aniso {QualitySettings.anisotropicFiltering}, AA {QualitySettings.antiAliasing}, " +
                   $"pixel lights {QualitySettings.pixelLightCount}, shadows {QualitySettings.shadows} {QualitySettings.shadowResolution}; " +
                   (urp != null ? $"URP renderScale {urp.renderScale:0.##}, MSAA {urp.msaaSampleCount}, HDR {urp.supportsHDR}, shadow distance {urp.shadowDistance}" : "no URP asset");
        }

        static string XrRuntime()
        {
            var t = Type.GetType("UnityEngine.XR.OpenXR.OpenXRRuntime, Unity.XR.OpenXR");
            if (t == null) return "(no OpenXR plug-in)";
            string P(string n) => Try(() => t.GetProperty(n, BindingFlags.Public | BindingFlags.Static)?.GetValue(null)?.ToString() ?? "", "?");
            return $"'{P("name")}' {P("version")} (OpenXR API {P("apiVersion")}, plug-in {P("pluginVersion")})";
        }

        static string XrDetails()
        {
            var head = InputDevices.GetDeviceAtXRNode(XRNode.Head);
            var urp = GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;
            return $"runtime {XrRuntime()}; headset '{(head.isValid ? head.name : "?")}' by '{(head.isValid ? head.manufacturer : "?")}'; " +
                   $"refresh {Try(() => { var d = RecompRuntime.ActiveDisplay(); return d != null && d.TryGetDisplayRefreshRate(out float r) ? r : 0f; }, 0f):0.##} Hz; eye texture {XRSettings.eyeTextureWidth}x{XRSettings.eyeTextureHeight} " +
                   $"(resolution scale {XRSettings.eyeTextureResolutionScale:0.##}, viewport scale {XRSettings.renderViewportScale:0.##}), stereo {XRSettings.stereoRenderingMode}; " +
                   $"URP renderScale {(urp != null ? urp.renderScale.ToString("0.##", CultureInfo.InvariantCulture) : "?")}, MSAA {(urp != null ? urp.msaaSampleCount : 0)}, " +
                   $"eyes {RecompVisibilityMesh.EyesText() ?? "no passes yet (an \"XR eyes\" line follows)"}, lens mesh in post-processing {(RecompVisibilityMesh.Applied ? "off" : "on")}";
        }

        // ============================================================================================ memory (any thread)
        [StructLayout(LayoutKind.Sequential)]
        struct MemoryStatus
        {
            public uint length, load;
            public ulong totalPhys, availPhys, totalPageFile, availPageFile, totalVirtual, availVirtual, availExtended;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct ProcessMemory
        {
            public uint cb, pageFaults;
            public UIntPtr peakWorkingSet, workingSet, quotaPeakPaged, quotaPaged, quotaPeakNonPaged, quotaNonPaged, pagefileUsage, peakPagefileUsage, privateUsage;
        }

        [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx(ref MemoryStatus m);
        [DllImport("kernel32.dll", EntryPoint = "K32GetProcessMemoryInfo")] static extern bool GetProcessMemoryInfo(IntPtr process, ref ProcessMemory c, uint cb);
        [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();

        static string MB(ulong b) => (b / (1024 * 1024)).ToString(CultureInfo.InvariantCulture);

        // the process (working set, private / committed) and the PC (free RAM, free commit, load): Windows calls only
        static string MemoryText()
        {
            try
            {
                var p = new ProcessMemory { cb = (uint)Marshal.SizeOf(typeof(ProcessMemory)) };
                var m = new MemoryStatus { length = (uint)Marshal.SizeOf(typeof(MemoryStatus)) };
                bool okP = GetProcessMemoryInfo(GetCurrentProcess(), ref p, p.cb), okM = GlobalMemoryStatusEx(ref m);
                return (okP ? $"process working set {MB(p.workingSet.ToUInt64())} MB (peak {MB(p.peakWorkingSet.ToUInt64())}), private {MB(p.privateUsage.ToUInt64())} MB; " : "") +
                       (okM ? $"PC RAM free {MB(m.availPhys)} of {MB(m.totalPhys)} MB (load {m.load}%), commit free {MB(m.availPageFile)} of {MB(m.totalPageFile)} MB" : "");
            }
            catch (Exception e)
            {
                return "(not available: " + e.GetType().Name + ")";
            }
        }

        // ============================================================================================ the watchdog
        static void Watch()
        {
            bool stalled = false;
            long stallFrom = 0, nextReport = 0;
            int stallFrame = 0, stallPhase = 0;
            long second = Stopwatch.Frequency;
            while (running)
            {
                try
                {
                    Thread.Sleep(50);
                    try { MirrorEngineLog(); } catch (Exception) { }
                    long now = Stopwatch.GetTimestamp();
                    long last = Interlocked.Read(ref progressTicks);
                    if (!stalled)
                    {
                        double ms = (now - last) * 1000.0 / second;
                        if (ms < StallMs) continue;
                        stalled = true;
                        stallFrom = last;
                        stallFrame = frame;
                        stallPhase = phase;
                        nextReport = last + second;
                        while (nextReport <= now) nextReport += second;
                        var since = DateTime.Now.AddMilliseconds(-ms);
                        long shot = Interlocked.Read(ref lastShotTicks);
                        string shotText = shot != 0 ? $"{(last - shot) * 1000.0 / second:0} ms before the stop: {lastShotText}" : "none yet";
                        bool idle = !focused && !inBackground;
                        Line("STALL", $"main thread stopped since {since:HH:mm:ss.fff} ({ms:0} ms ago), frame {stallFrame}, in: {PhaseNames[stallPhase]}" +
                                      (idle ? " (the window has no focus and the game does not run in the background: not a freeze)" : "") +
                                      (quitting ? " (the game is quitting)" : "") +
                                      $"\nscene '{sceneName}', game mode {modeName}, loading {(loading ? "yes" : "no")}; Facility: {facilityText}" +
                                      $"\nlast player shot: {shotText}\nlast warning or error: {lastProblem}" +
                                      $"\nGC collections {GC.CollectionCount(0)}/{GC.CollectionCount(1)}/{GC.CollectionCount(2)}; memory: {MemoryText()}" +
                                      $"\nlast events:{RecentEvents()}");
                        ToDisk();
                        continue;
                    }
                    if (last != stallFrom)
                    {
                        stalled = false;
                        double total = (last - stallFrom) * 1000.0 / second;
                        Line("STALL", $"over after {total:0} ms (stopped at frame {stallFrame} in: {PhaseNames[stallPhase]}; moving again at frame {frame}, in: {PhaseNames[phase]})");
                        continue;
                    }
                    if (now >= nextReport)
                    {
                        Line("STALL", $"still stopped: {(now - stallFrom) * 1.0 / second:0.0} s (frame {stallFrame}, in: {PhaseNames[stallPhase]}); memory: {MemoryText()}");
                        nextReport += second;
                        ToDisk();
                    }
                }
                catch (Exception) { }
            }
        }

        // ============================================================================================ the engine log's XR lines
        // (the watchdog thread) The OpenXR plug-in writes its "[XR]" lines straight into the engine log; they never reach
        // Application.logMessageReceivedThreaded (RecompXrLossGuard's notes). So the engine log is read as it grows, every
        // 100 ms, and its VR runtime and graphics device lines are written here as "XR". A line is held until the next
        // read, so that Unity's callback (which runs right after the engine writes a managed message) has had its turn:
        // a line it gave already (an ERR / WRN / LOG line here) is not written twice.
        const int MirrorEveryMs = 100, MirrorPerSecond = 20, MirrorReadMost = 4 << 20;
        static Tail engineTail;
        internal static string TestExtraTailPath;            // the self-test: a made-up engine log read beside the real one
        static Tail extraTail;
        static long mirrorNext, mirrorSecond;
        static int mirrorLines, mirrorDropped;
        static readonly Dictionary<string, long> managedXr = new Dictionary<string, long>();
        static readonly System.Text.RegularExpressions.Regex EngineStamp =
            new System.Text.RegularExpressions.Regex(@"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}[:][0-9]{2}[:][0-9]{2}[.][0-9]{3}Z[|](0x[0-9A-Fa-f]+[|])?");

        sealed class Tail
        {
            public readonly string Path, Label;
            public long Pos;
            public bool First = true;
            public readonly List<byte> Rest = new List<byte>();
            public readonly List<(string text, string key)> Held = new List<(string, string)>();
            public Tail(string path, string label) { Path = path; Label = label; }
        }

        static bool Has(string s, string what) => s.IndexOf(what, StringComparison.OrdinalIgnoreCase) >= 0;

        // VR runtime and graphics device lines only (not the whole engine log)
        internal static bool IsXrOrDeviceLine(string s)
        {
            if (string.IsNullOrEmpty(s)) return false;
            if (s.IndexOf("[XR]", StringComparison.Ordinal) >= 0)
                return Has(s, "error") || Has(s, "warn") || Has(s, "fail") || Has(s, "unrecoverable") || Has(s, "lost") ||
                       Has(s, "LOSS_PENDING") || Has(s, "STOPPING") || Has(s, "EXITING") || Has(s, "SESSION_STATE") || Has(s, "session state");
            return Has(s, "XR_ERROR_") || Has(s, "Unrecoverable runtime") || Has(s, "DXGI_ERROR") || Has(s, "DEVICE_REMOVED") ||
                   Has(s, "DEVICE_HUNG") || Has(s, "DEVICE_RESET") || Has(s, "device removed") || Has(s, "device lost") ||
                   Has(s, "device hung") || Has(s, "VK_ERROR_") || Has(s, "out of video memory") || Has(s, "GPU crash");
        }

        static string FirstLine(string s)
        {
            int nl = s.IndexOf('\n');
            return (nl >= 0 ? s.Substring(0, nl) : s).TrimEnd('\r', ' ');
        }

        // a managed message of that kind (any thread): its engine log copy is not written again
        static void NoteManaged(string condition)
        {
            lock (managedXr)
            {
                if (managedXr.Count > 512) managedXr.Clear();
                managedXr[FirstLine(condition)] = Stopwatch.GetTimestamp();
            }
        }

        static bool WasManaged(string key)
        {
            lock (managedXr)
            {
                if (!managedXr.TryGetValue(key, out long t)) return false;
                managedXr.Remove(key);              // once: a later line of the same text from the plug-in is its own
                return Stopwatch.GetTimestamp() - t < 60 * Stopwatch.Frequency;
            }
        }

        static void MirrorEngineLog()
        {
            long now = Stopwatch.GetTimestamp();
            if (now < mirrorNext) return;
            mirrorNext = now + MirrorEveryMs * Stopwatch.Frequency / 1000;
            if (now - mirrorSecond >= Stopwatch.Frequency)
            {
                if (mirrorDropped > 0)
                    Line("XR", $"({mirrorDropped} more VR runtime and graphics device lines of the engine log in the last second, not listed)");
                mirrorSecond = now;
                mirrorLines = mirrorDropped = 0;
            }
            string extra = TestExtraTailPath;
            if (extra == null) extraTail = null;
            else if (extraTail == null || extraTail.Path != extra) extraTail = new Tail(extra, "test file");
            try { if (engineTail != null) ReadTail(engineTail); } catch (Exception) { }
            try { if (extraTail != null) ReadTail(extraTail); } catch (Exception) { }
        }

        static void ReadTail(Tail t)
        {
            // the lines held at the last read, unless Unity's callback has given them since
            foreach (var (text, key) in t.Held)
            {
                if (WasManaged(key)) continue;
                if (mirrorLines++ < MirrorPerSecond) Line("XR", text);
                else mirrorDropped++;
            }
            t.Held.Clear();
            if (string.IsNullOrEmpty(t.Path)) return;
            byte[] buf;
            bool before = t.First;
            t.First = false;
            using (var s = new FileStream(t.Path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
            {
                long len = s.Length;
                if (len < t.Pos) { t.Pos = 0; t.Rest.Clear(); }          // a new file of the same name
                if (len == t.Pos) return;
                if (len - t.Pos > MirrorReadMost)
                {
                    Line("XR", $"({(len - t.Pos - MirrorReadMost) >> 10} KB of the {t.Label} not read for VR lines: it grew too fast)");
                    t.Pos = len - MirrorReadMost;
                    t.Rest.Clear();
                }
                s.Seek(t.Pos, SeekOrigin.Begin);
                buf = new byte[len - t.Pos];
                int got = 0;
                while (got < buf.Length)
                {
                    int n = s.Read(buf, got, buf.Length - got);
                    if (n <= 0) break;
                    got += n;
                }
                t.Pos += got;
                if (got < buf.Length) Array.Resize(ref buf, got);
            }
            int start = 0;
            for (int i = 0; i < buf.Length; i++)
            {
                if (buf[i] != (byte)'\n') continue;
                string line;
                if (t.Rest.Count > 0)
                {
                    for (int k = start; k < i; k++) t.Rest.Add(buf[k]);
                    line = Encoding.UTF8.GetString(t.Rest.ToArray());
                    t.Rest.Clear();
                }
                else line = Encoding.UTF8.GetString(buf, start, i - start);
                start = i + 1;
                line = line.TrimEnd('\r');
                if (line.Length > 2000) line = line.Substring(0, 2000) + "...";
                if (!IsXrOrDeviceLine(line)) continue;
                string key = EngineStamp.Replace(line, "").TrimEnd(' ');
                t.Held.Add(((before ? "(before this log) " : "") + t.Label + ": " + line, key));
            }
            if (t.Rest.Count < (1 << 16))
                for (int k = start; k < buf.Length; k++) t.Rest.Add(buf[k]);
        }

        // ============================================================================================ the frame (main thread)
        internal static long Mark(int ph)
        {
            long t = Stopwatch.GetTimestamp();
            phase = ph;
            mark[ph] = t;
            Interlocked.Exchange(ref progressTicks, t);
            return t;
        }

        internal static void OnFixed()
        {
            long t = Mark(PhFixed);
            if (fixedFirst == 0) fixedFirst = t;
            fixedSteps++;
        }

        // ---- the start of every turn of the engine's player loop: one system put first in the loop (debug mode only).
        // It splits the time after rendering into the end of one frame and the start of the next, for the watchdog's
        // "in:" phase, SLOW, and the heartbeat's parts. The game changes the loop the same way (UpdateManager,
        // LaserRaycasts: get the current loop, add, set), so each keeps the other's entries; if the entry is ever
        // gone, the heartbeat puts it back (no turns counted in a second).
        struct RecompDebugLoopStart { }

        static void HookLoopStart()
        {
            try
            {
                var loop = PlayerLoop.GetCurrentPlayerLoop();
                var subs = loop.subSystemList;
                if (subs == null || subs.Length == 0) return;
                foreach (var sys in subs) if (sys.type == typeof(RecompDebugLoopStart)) { loopHooked = true; return; }
                if (loopHooked) Event("the player loop no longer had this log's mark at its start: put back");
                var with = new PlayerLoopSystem[subs.Length + 1];
                with[0] = new PlayerLoopSystem { type = typeof(RecompDebugLoopStart), updateDelegate = OnLoopStart };
                Array.Copy(subs, 0, with, 1, subs.Length);
                loop.subSystemList = with;
                PlayerLoop.SetPlayerLoop(loop);
                loopHooked = true;
                PhaseNames[PhAfterRender] = AfterRenderSplit;
            }
            catch (Exception) { loopHooked = false; }
        }

        static void OnLoopStart()
        {
            if (!Active || quitting) return;
            // the first turn has no frame before it: the phase stays "start-up" until the first FixedUpdate or Update
            if (frameStart != 0) Mark(PhLoopStart);
            loopTurns++;
        }

        static long Span(long a, long b) => a != 0 && b > a ? b - a : 0;

        // the start of a frame's Update: the frame before is complete
        internal static void OnUpdate()
        {
            long now = Stopwatch.GetTimestamp();
            frame = Time.frameCount;
            if ((frame & 15) == 0) { HookPlayer(); HookTracker(); }
            if (frameStart != 0)
            {
                double f = Stopwatch.Frequency / 1000.0;
                double ms = (now - frameStart) / f;
                framesInSecond++;
                sumMs += ms;
                if (ms < minMs) minMs = ms;
                if (ms > maxMs) { maxMs = ms; worstFrame = frame - 1; }
                if (ms > 20) slow20++;
                long late = mark[PhLate] > frameStart ? mark[PhLate] : 0;
                long before = mark[PhBeforeRender] > frameStart ? mark[PhBeforeRender] : 0;
                long next = fixedFirst != 0 ? fixedFirst : now;
                // the next turn of the player loop began after this frame's rendering: the mark between the two
                long loop = renderLast != 0 && mark[PhLoopStart] > renderLast && mark[PhLoopStart] <= next ? mark[PhLoopStart] : 0;
                if (late != 0 && renderFirst != 0 && renderLast != 0)
                {
                    // a frame that rendered: its parts for the second's averages (a part whose marks are out of
                    // order counts 0, as SLOW says "-")
                    long rb = before != 0 ? before : renderFirst;
                    partFrames++;
                    partTicks[PScripts] += Span(frameStart, late);
                    partTicks[PAfterLate] += Span(late, rb);
                    partTicks[PPose] += Span(before, renderFirst);
                    partTicks[PRender] += Span(renderFirst, renderLast);
                    if (loop != 0)
                    {
                        splitFrames++;
                        partTicks[PEnd] += Span(renderLast, loop);
                        partTicks[PNextStart] += Span(loop, next);
                    }
                    else partTicks[PEnd] += Span(renderLast, next);
                    partTicks[PPhysics] += Span(fixedFirst, now);
                }
                if (ms > SlowMs)
                {
                    slow50++;
                    string Seg(long a, long b) => a != 0 && b != 0 && b >= a ? ((b - a) / f).ToString("0.0", CultureInfo.InvariantCulture) : "-";
                    Line("SLOW", $"frame {frame - 1}: {ms:0.0} ms = scripts {Seg(frameStart, late)}, after LateUpdate {Seg(late, before != 0 ? before : renderFirst)}, " +
                                 $"XR pose {Seg(before, renderFirst)}, rendering {Seg(renderFirst, renderLast)}, " +
                                 (loop != 0 ? $"frame end {Seg(renderLast, loop)}, next frame start {Seg(loop, next)}, " : $"submit / present / XR wait {Seg(renderLast, next)}, ") +
                                 $"physics {Seg(fixedFirst, now)}");
                }
            }
            if (recMain.Valid && recMain.Count > 0)
            {
                double m = recMain.LastValue / 1e6, l = recLoop.Valid && recLoop.Count > 0 ? recLoop.LastValue / 1e6 : 0;
                busyFrames++;
                mainSum += m; if (m > mainMax) mainMax = m;
                loopSum += l; if (l > loopMax) loopMax = l;
            }
            if (frameTimingOn)
            {
                try
                {
                    FrameTimingManager.CaptureFrameTimings();
                    if (FrameTimingManager.GetLatestTimings(1, timing) > 0)
                    {
                        var t = timing[0];
                        timingFrames++;
                        cpuSum += t.cpuMainThreadFrameTime; if (t.cpuMainThreadFrameTime > cpuMax) cpuMax = t.cpuMainThreadFrameTime;
                        gpuSum += t.gpuFrameTime; if (t.gpuFrameTime > gpuMax) gpuMax = t.gpuFrameTime;
                        presentSum += t.cpuMainThreadPresentWaitTime;
                        renderThreadSum += t.cpuRenderThreadFrameTime;
                    }
                }
                catch (Exception) { frameTimingOn = false; }
            }
            frameStart = now;
            fixedFirst = renderFirst = renderLast = 0;
            RecompXrFrameStats.Frame();
            Mark(PhUpdate);
        }

        void LateUpdate()
        {
            try
            {
                loading = FLSceneManager.IsLoadingNewScene;
                try { RecompDebugInput.Tick(); } catch (Exception) { }
                if (Time.unscaledTime >= nextPoll)
                {
                    nextPoll = Time.unscaledTime + 0.1f;
                    Poll();
                }
                if (secondStart == 0) secondStart = Stopwatch.GetTimestamp();
                if (Stopwatch.GetTimestamp() - secondStart >= Stopwatch.Frequency)
                {
                    long h0 = Stopwatch.GetTimestamp();
                    Heartbeat();
                    secondStart = Stopwatch.GetTimestamp();
                    heartbeatMs = (secondStart - h0) * 1000.0 / Stopwatch.Frequency;
                    countStep = 1;
                }
                else if (countStep > 0) Count();
            }
            catch (Exception) { }
            Mark(PhLate);
        }

        void OnApplicationQuit() => Guard(Quit);

        // ---- state that changes: every 100 ms
        static void Poll()
        {
            if (sessionState != null)
            {
                int s = Try(sessionState, -1);
                if (s != lastSessionState)
                {
                    Event($"XR session state {SessionName(lastSessionState)} -> {SessionName(s)}");
                    lastSessionState = s;
                    if (s >= 6) ToDisk();      // stopping, loss pending, exiting
                }
            }
            displays.Clear();
            SubsystemManager.GetSubsystems(displays);
            bool display = false;
            foreach (var d in displays) if (d != null && d.running) display = true;
            if (display != lastDisplay)
            {
                lastDisplay = display;
                Event(display ? "XR display running: " + Try(XrDetails, "?") : "XR display STOPPED (no running XR display): the headset picture has ended");
                if (!display) ToDisk();
            }
            if (loading != lastLoading) { lastLoading = loading; Event(loading ? "scene transition begins (FLSceneManager is loading a scene)" : "scene transition finished"); }
            bool paused = Pause.IsPaused;
            if (paused != lastPaused) { lastPaused = paused; Event($"Pause.IsPaused {paused} (focus pause held by Recomp: {RecompFocusPause.Holding})"); }

            // the game mode
            var ss = sceneSettingsField?.GetValue(null) as SceneSettings;
            string mode = ss != null ? (ss.GameModeDef != null ? ss.GameModeDef.name : "none") + " / scene def " + (ss.SceneDef != null ? ss.SceneDef.name : "none") : "no SceneSettings";
            if (mode != lastMode) { lastMode = mode; modeName = mode; Event("game mode: " + mode); }

            // the Facility
            var fac = facilityField?.GetValue(null) as Facility;
            var run = Facility.Run;
            if (!ReferenceEquals(run, lastRun))
            {
                lastRun = run;
                if (run != null)
                    Event(run.config == null ? $"Facility run: seed {run.seed}, no config" :
                          $"Facility run: seed {run.seed}, mode {run.config.mode.RefId}, multi-level {run.config.isMultiLevelRun}, " +
                          $"campaign {run.config.campaign.RefId}, single level {run.config.singleLevel.RefId}, loadout {run.config.loadout.RefId}");
                else Event("Facility run: none");
            }
            if (!ReferenceEquals(fac, lastFacility))
            {
                lastFacility = fac;
                Event(fac != null ? "Facility scene object is up" : "Facility scene object is gone");
                lastFacilityState = ""; lastGenDone = false; lastLevel = "";
            }
            if (fac != null)
            {
                string st = fac.State.ToString();
                if (st != lastFacilityState) { lastFacilityState = st; Event("Facility state: " + st); }
                bool done = fac.levelGen != null && fac.levelGen.DoneGenerating;
                if (done != lastGenDone)
                {
                    lastGenDone = done;
                    Event(done ? $"Facility level generation done (seed {Try(() => fac.levelGen.seed, 0)})" : $"Facility level generation: {Try(() => fac.levelGen.status.ToString(), "?")}");
                }
                string level = run != null ? Try(() => { var l = run.GetCurrentLevel(); return l != null ? l.level.RefId + " seed " + l.seed : "-"; }, "?") : "-";
                if (level != lastLevel) { lastLevel = level; Event("Facility level: " + level); }
            }
            var sec = securityField?.GetValue(null);
            bool alert = sec is UnityEngine.Object live && live != null && alertField != null && (bool)alertField.GetValue(sec);
            if (alert != lastAlert) { lastAlert = alert; Event("security alert " + (alert ? "ON" : "off")); }
        }

        static string SessionName(int s)
        {
            switch (s)
            {
                case -1: return "(none yet)";
                case 0: return "UNKNOWN";
                case 1: return "IDLE";
                case 2: return "READY";
                case 3: return "SYNCHRONIZED";
                case 4: return "VISIBLE";
                case 5: return "FOCUSED";
                case 6: return "STOPPING";
                case 7: return "LOSS_PENDING";
                case 8: return "EXITING";
            }
            return s.ToString(CultureInfo.InvariantCulture);
        }

        // ---- the counts: one each frame after a heartbeat (no frame pays for all of them). Each is timed, and a count
        // that cost T is not made again before 1000 x T has passed (30 s at most): together they take a thousandth of
        // the game's time, whatever the scene holds. Up to 0.2.20 all were made every second, and the Sosig count was a
        // search of the scene for a script type: in a Facility level it was the second's longest frame in a third of the
        // seconds of a player's log, and every second there had frames over 20 ms that the Hub's seconds did not.
        static bool CountDue(int which) => Stopwatch.GetTimestamp() >= countNext[which];

        static void CountTook(int which, long from)
        {
            long now = Stopwatch.GetTimestamp();
            double ms = (now - from) * 1000.0 / Stopwatch.Frequency;
            countMs[which] = ms;
            countNext[which] = now + (long)(System.Math.Min(ms, 30.0) * Stopwatch.Frequency);      // ms x 1000 = that many seconds
        }

        // the Sosigs of the scene from the game's own list (AIManager.sosigs: Sosig.Start adds itself), read without
        // Singleton<T>.I (its first call searches the scene and remembers the answer). A destroyed Sosig the game left
        // in the list and one on an inactive object are not counted, as the search did not count them.
        internal static int CountSosigs()
        {
            if (!aiManagerTried)
            {
                aiManagerTried = true;
                aiManagerField = typeof(Singleton<AIManager>).GetField("_instance", Any);
            }
            if (aiManagerField == null) return FindObjectsByType<Sosig>(FindObjectsSortMode.None).Length;
            var manager = aiManagerField.GetValue(null) as AIManager;
            if (manager == null || manager.sosigs == null) return 0;
            var list = manager.sosigs;
            int n = 0;
            for (int i = 0; i < list.Count; i++)
            {
                var s = list[i];
                if (s != null && s.gameObject.activeInHierarchy) n++;
            }
            return n;
        }

        // once a session, the first time the game's list has Sosigs: the same number as a search of the scene finds?
        // A Sosig made in this frame is in the scene before its Start has put it in the list, so a difference must
        // hold for three counts in a row before the search is used instead (with its cost, and its pacing).
        static void CheckSosigList()
        {
            int found = Try(() => FindObjectsByType<Sosig>(FindObjectsSortMode.None).Length, -1);
            if (found < 0) return;
            if (found == sosigs)
            {
                sosigListChecked = true;
                Event($"Sosig count: the game's own list has {sosigs}, and a search of the scene finds the same (the list is used from here on)");
            }
            else if (++sosigListTries >= 3)
            {
                sosigListWrong = true;
                Event($"Sosig count: the game's own list has {sosigs}, a search of the scene finds {found}, three counts in a row: the search is used from here on");
                sosigs = found;
            }
        }

        static void Count()
        {
            long t0 = Stopwatch.GetTimestamp();
            switch (countStep++)
            {
                case 1:
                    if (!CountDue(CSosigs)) break;
                    sosigs = Try(() => sosigListWrong ? FindObjectsByType<Sosig>(FindObjectsSortMode.None).Length : CountSosigs(), -1);
                    CountTook(CSosigs, t0);
                    // the one check of the list is not in the count's cost: its line says when it was made
                    if (!sosigListChecked && !sosigListWrong && sosigs > 0) CheckSosigList();
                    if (sosigs != lastSosigs && lastSosigs >= 0 && sosigs >= 0) Event($"Sosigs {lastSosigs} -> {sosigs}");
                    lastSosigs = sosigs;
                    break;
                case 2:
                    if (!CountDue(CParticles)) break;
                    try
                    {
                        var all = FindObjectsByType<ParticleSystem>(FindObjectsInactive.Exclude, FindObjectsSortMode.None);
                        int playing = 0, count = 0;
                        foreach (var ps in all) if (ps.isPlaying) { playing++; count += ps.particleCount; }
                        particlesPlaying = playing; particleCount = count;
                    }
                    catch (Exception) { particlesPlaying = -1; }
                    CountTook(CParticles, t0);
                    break;
                case 3:
                    if (!CountDue(CLights)) break;
                    try
                    {
                        var all = FindObjectsByType<Light>(FindObjectsInactive.Exclude, FindObjectsSortMode.None);
                        int on = 0, shadows = 0;
                        foreach (var l in all) if (l.enabled) { on++; if (l.shadows != LightShadows.None) shadows++; }
                        lights = on; shadowLights = shadows;
                    }
                    catch (Exception) { lights = -1; }
                    CountTook(CLights, t0);
                    break;
                case 4:
                    try
                    {
                        var b = Footlong.Ballistics.Ballistics.Instance;
                        if (b == null) { projectiles = entities = -1; break; }
                        var em = b.EntityManager;
                        if (!ReferenceEquals(ecsWorldOwner, b))
                        {
                            ecsWorldOwner = b;
                            projectileQuery = em.CreateEntityQuery(Unity.Entities.ComponentType.ReadOnly<Footlong.Ballistics.Velocity>(),
                                                                   Unity.Entities.ComponentType.ReadOnly<Footlong.Ballistics.ProjectileShape>());
                        }
                        projectiles = projectileQuery.CalculateEntityCount();
                        entities = em.UniversalQuery.CalculateEntityCount();
                    }
                    catch (Exception) { projectiles = entities = -1; ecsWorldOwner = null; }
                    break;
                case 5:
                    try
                    {
                        if (FMODUnity.RuntimeManager.IsInitialized)
                        {
                            FMODUnity.RuntimeManager.CoreSystem.getChannelsPlaying(out int ch, out int real);
                            fmodChannels = ch; fmodReal = real;
                        }
                    }
                    catch (Exception) { fmodChannels = -1; }
                    countStep = 0;
                    break;
                default:
                    countStep = 0;
                    break;
            }
        }

        // ---- once a second
        static void Heartbeat()
        {
            var sb = hb;
            sb.Length = 0;
            var ci = CultureInfo.InvariantCulture;
            double avg = framesInSecond > 0 ? sumMs / framesInSecond : 0;
            sb.Append("fps ").Append(framesInSecond).Append(" frame ms min/avg/max ")
              .Append((framesInSecond > 0 ? minMs : 0).ToString("0.0", ci)).Append('/').Append(avg.ToString("0.0", ci)).Append('/').Append(maxMs.ToString("0.0", ci))
              .Append(" worst f").Append(worstFrame).Append(", over 20 ms ").Append(slow20).Append(", over 50 ms ").Append(slow50);
            if (partFrames > 0)
            {
                double per = 1000.0 / Stopwatch.Frequency / partFrames;
                string P(int i) => (partTicks[i] * per).ToString("0.0", ci);
                sb.Append("; parts avg ms: scripts ").Append(P(PScripts)).Append(", after LateUpdate ").Append(P(PAfterLate))
                  .Append(", XR pose ").Append(P(PPose)).Append(", rendering ").Append(P(PRender));
                // the mark between the two in every frame of the second, or the two as one part
                if (splitFrames == partFrames) sb.Append(", frame end ").Append(P(PEnd)).Append(", next frame start ").Append(P(PNextStart));
                else sb.Append(", submit / present / XR wait ").Append(((partTicks[PEnd] + partTicks[PNextStart]) * per).ToString("0.0", ci));
                sb.Append(", physics ").Append(P(PPhysics)).Append(" in ").Append(fixedSteps).Append(" steps");
            }
            if (timingFrames > 0)
                sb.Append("; cpu main avg/max ").Append((cpuSum / timingFrames).ToString("0.0", ci)).Append('/').Append(cpuMax.ToString("0.0", ci))
                  .Append(" render thread avg ").Append((renderThreadSum / timingFrames).ToString("0.0", ci))
                  .Append(" present wait avg ").Append((presentSum / timingFrames).ToString("0.0", ci))
                  .Append(" gpu avg/max ").Append((gpuSum / timingFrames).ToString("0.0", ci)).Append('/').Append(gpuMax.ToString("0.0", ci));
            if (busyFrames > 0)
                sb.Append("; main thread busy avg/max ").Append((mainSum / busyFrames).ToString("0.0", ci)).Append('/').Append(mainMax.ToString("0.0", ci))
                  .Append(" player loop avg/max ").Append((loopSum / busyFrames).ToString("0.0", ci)).Append('/').Append(loopMax.ToString("0.0", ci));
            int gc = GC.CollectionCount(0) + GC.CollectionCount(1) + GC.CollectionCount(2);
            sb.Append("; GC ").Append(gc - gcBase).Append(" mono heap ").Append(Profiler.GetMonoUsedSizeLong() >> 20).Append('/').Append(Profiler.GetMonoHeapSizeLong() >> 20)
              .Append(" MB, Unity allocated ").Append(Profiler.GetTotalAllocatedMemoryLong() >> 20).Append(" reserved ").Append(Profiler.GetTotalReservedMemoryLong() >> 20)
              .Append(" gfx driver ").Append(Profiler.GetAllocatedMemoryForGraphicsDriver() >> 20).Append(" MB");
            foreach (var (label, rec) in recorders)
            {
                long v = Try(() => rec.LastValue, -1L);
                sb.Append(' ').Append(label).Append(' ');
                if (label == "drawCalls" || label == "batches" || label == "triangles") sb.Append(v); else sb.Append(v >> 20);
            }
            sb.Append("; ").Append(MemoryText());
            try { RecompGpuMemory.AppendHeartbeat(sb); } catch (Exception) { }
            sb.Append("; scene '").Append(sceneName).Append("' mode ").Append(modeName).Append(loading ? " LOADING" : "");
            var fac = Try(() => facilityField?.GetValue(null) as Facility, null);
            string facText = "-";
            if (fac != null || Facility.Run != null)
            {
                facText = Try(() =>
                {
                    var r = Facility.Run;
                    string cell = cellField != null && fac != null ? cellField.GetValue(fac).ToString() : "?";
                    return $"state {(fac != null ? fac.State.ToString() : "no scene object")}, level {lastLevel}, seed {(r != null ? r.seed : 0)}, explored {(fac != null ? fac.GetExplorationProgress() : 0f):0.00}, " +
                           $"player cell {cell}, alert {lastAlert}, generation {(fac != null && fac.levelGen != null ? fac.levelGen.status.ToString() : "-")}";
                }, "?");
            }
            facilityText = facText;
            inBackground = Application.runInBackground;
            sb.Append("; Facility ").Append(facText);
            var player = Try(() => playerField?.GetValue(null) as Player, null);
            if (player != null) sb.Append("; player at ").Append(Try(() => V(player.Head != null ? player.Head.position : player.transform.position), "?"));
            sb.Append("; ").Append(Try(() => RecompTrackingGuard.HeartbeatText, "tracking ?"));
            try { RecompDebugInput.AppendHeartbeat(sb); } catch (Exception) { }
            sb.Append("; sosigs ").Append(sosigs).Append(", projectiles ").Append(projectiles).Append(" (ECS entities ").Append(entities)
              .Append("), particle systems playing ").Append(particlesPlaying).Append(" (").Append(particleCount).Append(" particles), lights ").Append(lights)
              .Append(" (").Append(shadowLights).Append(" with shadows), sound channels ").Append(fmodChannels).Append(" (").Append(fmodReal).Append(" real)");
            sb.Append("; log cost ms: heartbeat ").Append(heartbeatMs.ToString("0.0", ci)).Append(", Sosig count ").Append(countMs[CSosigs].ToString("0.00", ci))
              .Append(", particle count ").Append(countMs[CParticles].ToString("0.00", ci)).Append(", light count ").Append(countMs[CLights].ToString("0.00", ci));
            sb.Append("; shots: player ").Append(playerShots).Append(", Sosigs ").Append(sosigShots).Append(", turrets and others ").Append(otherShots)
              .Append(", explosions ").Append(explosions);
            sb.Append("; XR ").Append(SessionName(lastSessionState)).Append(lastDisplay ? " display on" : " display off");
            sb.Append(", paused ").Append(Pause.IsPaused).Append(", focus ").Append(focused);
            var spec = RecompSpectatorCamera.Instance;
            sb.Append(", spectator ").Append(spec != null && spec.Active ? "on" : "off");
            try { RecompXrFrameStats.AppendHeartbeat(sb, framesInSecond); } catch (Exception) { }
            try { RecompLightLimits.AppendHeartbeat(sb); } catch (Exception) { }
            if (Screen.width != lastScreenW || Screen.height != lastScreenH || XRSettings.eyeTextureWidth != lastEyeW || XRSettings.eyeTextureHeight != lastEyeH)
            {
                if (lastScreenW != 0) Event($"resolution: window {lastScreenW}x{lastScreenH} -> {Screen.width}x{Screen.height}, eye texture {lastEyeW}x{lastEyeH} -> {XRSettings.eyeTextureWidth}x{XRSettings.eyeTextureHeight}");
                lastScreenW = Screen.width; lastScreenH = Screen.height; lastEyeW = XRSettings.eyeTextureWidth; lastEyeH = XRSettings.eyeTextureHeight;
            }
            Line("HB", sb.ToString());
            if (playerShots > 20) Line("SHOT", $"({playerShots - 20} more player shots in this second, not listed)");
            if (enemyShotLines > 20) Line("ESHOT", $"({enemyShotLines - 20} more shots by others in this second, not listed)");
            gcBase = gc;
            framesInSecond = slow20 = slow50 = 0;
            if (loopTurns == 0) HookLoopStart();           // the entry is gone from the player loop: put it back
            Array.Clear(partTicks, 0, partTicks.Length);
            partFrames = splitFrames = fixedSteps = loopTurns = 0;
            minMs = double.MaxValue; maxMs = sumMs = 0;
            cpuSum = cpuMax = gpuSum = gpuMax = presentSum = renderThreadSum = 0; timingFrames = 0;
            mainSum = mainMax = loopSum = loopMax = 0; busyFrames = 0;
            playerShots = sosigShots = otherShots = explosions = shotLines = lightLines = enemyShotLines = enemyLightLines = hitLines = 0;
        }

        static string V(Vector3 v) => $"({v.x:0.0}, {v.y:0.0}, {v.z:0.0})";
    }

    // the frame's first marks: FixedUpdate and Update before every game script
    [DefaultExecutionOrder(-32000)]
    public sealed class RecompDebugLogEarly : MonoBehaviour
    {
        void FixedUpdate() => RecompDebugLog.OnFixed();
        void Update() => RecompDebugLog.OnUpdate();
    }

    // -porttest-debug-stall (with -recomp-debug): once the Hub is up, stops the main thread for 2 s on purpose, then reads
    // the debug log back and checks it: header, heartbeats, the stall seen from the watchdog thread (start, a line while
    // it lasts, the end with a plausible length), the slow frame, mirrored Unity messages. Also the graphics memory and
    // XR frame parts of the heartbeat (RecompGpuMemory, RecompXrFrameStats): dedicated use > 0 and within the budget,
    // the game's frames counted every second; and the one-time "Graphics memory is full" line, made to appear with a
    // threshold of 0 (TestFullFraction), exactly once in the debug log and in the engine log, after the start line; and
    // the line after a graphics change: Anti-Aliasing changed and set back within a few frames (never saved) gives one
    // "Graphics memory after Anti-Aliasing <the value it had>" line in the engine log.
    // Shots by others (ESHOT): made-up shooters, inactive objects whose own code never runs, raised through the paths
    // the game's shots take: a SosigGun through PortGameEvents.RaiseShot (#401's call in SosigGun.TryToFire) with the
    // light flash a shot asks for (MuzzleFlashManager.CreateLightFlash, intensity above 0: "made"); a turret through
    // the game's EventTracker.Track(Shoot), twice in one frame as TurretBase.Fire does per projectile (one line), with
    // a light flash of intensity 0 ("none"); 25 SosigGun shots in one frame (20 lines, then the heartbeat's "more
    // shots by others" line). The XR mirror: a made-up engine log beside the debug log (TestExtraTailPath) gets an
    // OpenXR error line, a harmless [XR] line, and an unrelated line: only the error comes into the debug log as XR,
    // once; a warning through Unity's own log with [XR] in it is its WRN line only, not repeated from the real engine log.
    //   [PortTest] debuglog: N passed, M failed      (selftest.py's "debuglog" probe)
    public sealed class RecompDebugLogCheck : MonoBehaviour
    {
        const int StallMs = 2000;
        int passed, failed, msaaBefore;

        static void Log(string s) => Debug.Log("[PortTest] debuglog: " + s);

        System.Collections.IEnumerator Start()
        {
            float t0 = Time.realtimeSinceStartup;
            // the Hub is up when it has a player (Unity's name of a content scene is the SceneDef's GUID, not "Hub")
            while (FindFirstObjectByType<Player>() == null && Time.realtimeSinceStartup - t0 < 100f) yield return null;
            RecompGpuMemory.TestFullFraction = 0;     // any use counts as full: the one-time line comes at the next heartbeat
            // Anti-Aliasing changed and set back a few frames later (not saved): one line after AfterSeconds, the last value
            var settings = RecompSettings.Current;
            msaaBefore = settings.msaa;
            settings.msaa = msaaBefore == 1 ? 4 : 1;
            for (int k = 0; k < 3; k++) yield return null;
            settings.msaa = msaaBefore;
            for (float until = Time.realtimeSinceStartup + 5f; Time.realtimeSinceStartup < until;) yield return null;
            Log($"deliberate main-thread stall of {StallMs} ms now (scene '{SceneManager.GetActiveScene().name}')");
            Thread.Sleep(StallMs);
            Log("the deliberate stall is over");
            for (float until = Time.realtimeSinceStartup + 4f; Time.realtimeSinceStartup < until;) yield return null;
            yield return ShotsAndXr();
            yield return Controllers();
            Check();
        }

        // the controllers and the menus (RecompDebugInput): a made-up left controller that connects tracked, loses its
        // tracking, gets it back, presses its trigger twice and its grip once, and goes; no right controller; then a
        // press and a click on a made-up button, as the UI module reports them
        public const string FakeController = "PortTest made-up controller", FakeButton = "PortTest made-up button", FakeLabel = "Made-up Slot";
        string inputNote = "";

        System.Collections.IEnumerator Controllers()
        {
            var left = new RecompDebugInput.Sample();
            RecompDebugInput.TestSource = h => h == 0 ? left : new RecompDebugInput.Sample();
            System.Collections.IEnumerator Frames(int n) { for (int k = 0; k < n; k++) yield return null; }
            const InputTrackingState both = InputTrackingState.Position | InputTrackingState.Rotation;
            yield return Frames(3);
            left = new RecompDebugInput.Sample { Present = true, Name = FakeController, Tracked = true, State = both, HasOffset = true, Offset = new Vector3(-0.2f, -0.4f, 0.3f) };
            RecompDebugInput.TestMenuScene = true;            // the Hub counted as a menu scene: the heartbeat says where its menu is
            // over a second of it: a heartbeat with the controller tracked
            for (float until = Time.realtimeSinceStartup + 1.3f; Time.realtimeSinceStartup < until;) yield return null;
            RecompDebugInput.TestMenuScene = null;
            left.Tracked = false; left.State = InputTrackingState.None;
            yield return Frames(3);
            left.Tracked = true; left.State = both;
            yield return Frames(3);
            for (int k = 0; k < 2; k++)
            {
                left.Trigger = true;
                yield return Frames(2);
                left.Trigger = false;
                yield return Frames(2);
            }
            left.Grip = true;
            yield return Frames(2);
            left.Grip = false;
            GameObject button = null;
            try
            {
                button = new GameObject(FakeButton, typeof(RectTransform), typeof(UnityEngine.UI.Button));
                var label = new GameObject("Label", typeof(RectTransform), typeof(UnityEngine.UI.Text));
                label.transform.SetParent(button.transform, false);
                label.GetComponent<UnityEngine.UI.Text>().text = FakeLabel;
                RecompDebugInput.TestMenuClick(label);          // the press lands on the label: the line names the button
            }
            catch (Exception e) { inputNote += " button: " + e.GetType().Name + ": " + e.Message + ";"; }
            // a heartbeat with the presses, then the controller goes
            for (float until = Time.realtimeSinceStartup + 1.3f; Time.realtimeSinceStartup < until;) yield return null;
            left = new RecompDebugInput.Sample();
            yield return Frames(3);
            RecompDebugInput.TestSource = null;
            if (button != null) Destroy(button);
            yield return Frames(3);
        }

        public const string FakeGun = "PortTest made-up enemy gun", FakeTurret = "PortTest made-up turret";
        public const string FakeXrError = "[XR] [4242] [12:00:00.000][Error  ] xrEndFrame: XR_ERROR_RUNTIME_FAILURE (made up by the self-test)";
        public const string FakeXrHarmless = "[XR] [4242] [12:00:00.001][Info   ] made up by the self-test, nothing wrong";
        public const string FakeOther = "made up by the self-test: an engine line that is not about VR";
        public const string ManagedXr = "[XR] made-up warning through Unity's own log: XR_ERROR_VALIDATION_FAILURE (self-test)";
        string shotsNote = "", xrPath;
        int floodShots;

        System.Collections.IEnumerator ShotsAndXr()
        {
            GameObject holder = null;
            try
            {
                holder = new GameObject("PortTest.DebugLogShooters");
                holder.SetActive(false);                       // the components' own Awake / Start never run
                var gunGo = new GameObject(FakeGun);
                gunGo.transform.SetParent(holder.transform, false);
                gunGo.transform.position = new Vector3(1f, 1.5f, 6f);
                var gun = gunGo.AddComponent<SosigGun>();
                var turretGo = new GameObject(FakeTurret);
                turretGo.transform.SetParent(holder.transform, false);
                turretGo.transform.position = new Vector3(-2f, 3f, 8f);
                var turret = turretGo.AddComponent<TurretFloorCeiling>();
                var mgr = FindFirstObjectByType<MuzzleFlashManager>();
                // one Sosig gun shot and its light (as SosigGun.TryToFire: the shot with the sound, then the flash)
                Footlong.PortCompat.PortGameEvents.RaiseShot(gunGo.transform.position, gun);
                if (mgr != null) mgr.CreateLightFlash(gunGo.transform.position, Color.white, 1.5f, 24f, 0.05f);
                else shotsNote += " no MuzzleFlashManager in the Hub;";
                shotsNote += Turret(turret, mgr);
            }
            catch (Exception e) { shotsNote += " " + e.GetType().Name + ": " + e.Message + ";"; }
            // a new second for the flood (the heartbeat resets the counts)
            for (float until = Time.realtimeSinceStartup + 1.2f; Time.realtimeSinceStartup < until;) yield return null;
            try
            {
                var gun = holder.GetComponentInChildren<SosigGun>(true);
                for (floodShots = 0; floodShots < 25; floodShots++)
                    Footlong.PortCompat.PortGameEvents.RaiseShot(gun.transform.position, gun);
            }
            catch (Exception e) { shotsNote += " flood: " + e.GetType().Name + ";"; }
            // the XR mirror: a made-up engine log, and a warning through Unity's log
            try
            {
                xrPath = RecompDebugLog.FilePath + ".porttest_engine.log";
                File.WriteAllText(xrPath, "start of a made-up engine log\n");
                RecompDebugLog.TestExtraTailPath = xrPath;
            }
            catch (Exception e) { shotsNote += " xr file: " + e.GetType().Name + ";"; }
            for (float until = Time.realtimeSinceStartup + 0.5f; Time.realtimeSinceStartup < until;) yield return null;
            try
            {
                using (var w = new FileStream(xrPath, FileMode.Append, FileAccess.Write, FileShare.ReadWrite))
                {
                    var b = new UTF8Encoding(false).GetBytes(FakeOther + "\n" + FakeXrHarmless + "\n" + FakeXrError + "\r\n" + "a line cut in the mid");
                    w.Write(b, 0, b.Length);
                }
                Debug.LogWarning(ManagedXr);
            }
            catch (Exception e) { shotsNote += " xr write: " + e.GetType().Name + ";"; }
            for (float until = Time.realtimeSinceStartup + 1.5f; Time.realtimeSinceStartup < until;) yield return null;
            RecompDebugLog.TestExtraTailPath = null;
            if (holder != null) Destroy(holder);
        }

        // the turret: TurretBase.Fire calls EventTracker.Track(Shoot, this) per projectile before its sound and flash
        static string Turret(TurretFloorCeiling turret, MuzzleFlashManager mgr)
        {
            var tracker = FindFirstObjectByType<EventTracker>();
            if (tracker == null) return " no EventTracker in the Hub;";
            tracker.Track(EventTracker.EventType.Shoot, turret);
            tracker.Track(EventTracker.EventType.Shoot, turret);
            if (mgr != null) mgr.CreateLightFlash(turret.transform.position, Color.white, 0f, 24f, 0.05f);
            return "";
        }

        void Expect(bool ok, string what)
        {
            if (ok) passed++; else failed++;
            Log((ok ? "PASS " : "FAIL ") + what);
        }

        void Check()
        {
            string text = "";
            try
            {
                using (var s = new FileStream(RecompDebugLog.FilePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var r = new StreamReader(s)) text = r.ReadToEnd();
            }
            catch (Exception e) { Log("the debug log could not be read: " + e.Message); }
            var lines = text.Split('\n');
            Expect(text.StartsWith("=== RETUBED debug log", StringComparison.Ordinal) && text.Contains(RecompDebugLog.HeaderEnd) && text.Contains("\nGPU: "),
                   "header (title, GPU line, end marker) in " + RecompDebugLog.FilePath);
            int hb = 0, logs = 0, stallStart = -1, stillLines = 0, stallEnd = -1, slow = -1, mine = -1;
            double total = -1;
            for (int i = 0; i < lines.Length; i++)
            {
                string l = lines[i];
                if (l.Contains(" HB fps ")) hb++;
                if (l.Contains(" LOG ")) logs++;
                if (mine < 0 && l.Contains(" LOG [PortTest] debuglog: deliberate main-thread stall")) mine = i;
                if (mine >= 0 && stallStart < 0 && l.Contains(" STALL main thread stopped since ")) stallStart = i;
                if (stallStart >= 0 && stallEnd < 0 && l.Contains(" STALL still stopped: ")) stillLines++;
                if (stallStart >= 0 && stallEnd < 0 && l.Contains(" STALL over after "))
                {
                    stallEnd = i;
                    var m = System.Text.RegularExpressions.Regex.Match(l, @"over after (\d+) ms");
                    if (m.Success) total = double.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture);
                }
                if (mine >= 0 && slow < 0 && l.Contains(" SLOW frame ")) slow = i;
            }
            Expect(hb >= 3, $"heartbeats: {hb}");
            Expect(mine >= 0 && logs >= 10, $"Unity messages mirrored: {logs} LOG lines, the stall's own message {(mine >= 0 ? "found" : "MISSING")}");
            Expect(stallStart > mine && stallStart >= 0 && lines[stallStart].Contains("Update"), "stall start seen by the watchdog, in the Update phase: " + (stallStart >= 0 ? lines[stallStart].Trim() : "none"));
            Expect(stillLines >= 1, $"lines while the stall lasts: {stillLines}");
            Expect(total >= StallMs * 0.9 && total <= StallMs + 1500, $"stall end with its length: {total:0} ms (stalled {StallMs} ms)");
            Expect(slow > 0, "slow frame with its parts: " + (slow > 0 ? lines[slow].Trim() : "none"));
            // graphics memory and XR frames in the heartbeat
            int memLines = 0, memOk = 0, xrLines = 0, xrRendered = 0, fullLines = 0;
            string memSample = "none", xrSample = "none";
            var memRx = new System.Text.RegularExpressions.Regex(@"; gpu memory dedicated (\d+) / budget (\d+) MB \((\d+)%\), shared (\d+) MB, card (\d+) MB");
            var xrRx = new System.Text.RegularExpressions.Regex(@"; xr frames: rendered (\d+)(, no XR display|, sampled \d+)");
            var fullRx = new System.Text.RegularExpressions.Regex(@"^\d\d:\d\d:\d\d\.\d{3} f\d+ WRN " + System.Text.RegularExpressions.Regex.Escape(RecompGpuMemory.FullPrefix));
            foreach (string l in lines)
            {
                // the line's own entry only ("HH:mm:ss.fff fN WRN <text>"); a stall report quotes the last warning too
                if (fullRx.IsMatch(l)) fullLines++;
                if (!l.Contains(" HB fps ")) continue;
                var mm = memRx.Match(l);
                if (mm.Success)
                {
                    memLines++;
                    long used = long.Parse(mm.Groups[1].Value, CultureInfo.InvariantCulture), budget = long.Parse(mm.Groups[2].Value, CultureInfo.InvariantCulture);
                    long card = long.Parse(mm.Groups[5].Value, CultureInfo.InvariantCulture);
                    if (used > 0 && budget > 0 && used <= budget && card > 0) memOk++;
                    memSample = mm.Value;
                }
                var xm = xrRx.Match(l);
                if (xm.Success)
                {
                    xrLines++;
                    xrRendered += int.Parse(xm.Groups[1].Value, CultureInfo.InvariantCulture);
                    xrSample = xm.Value;
                }
            }
            Expect(memLines >= 3 && memOk == memLines, $"graphics memory in every heartbeat, used > 0 and within the budget: {memOk} of {memLines} ({memSample}; DXGI: {(RecompGpuMemory.Available ? "card '" + RecompGpuMemory.CardName + "'" : RecompGpuMemory.Unavailable)})");
            Expect(xrLines == hb && xrRendered > hb, $"XR frames in every heartbeat, the game's frames counted: {xrLines} of {hb} heartbeats, {xrRendered} frames ({xrSample})");
            string engineText = "";
            try
            {
                using (var s = new FileStream(Application.consoleLogPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var r = new StreamReader(s)) engineText = r.ReadToEnd();
            }
            catch (Exception e) { Log("the engine log could not be read: " + e.Message); }
            int startAt = engineText.IndexOf(RecompGpuMemory.StartPrefix, StringComparison.Ordinal);
            int fullAt = engineText.IndexOf(RecompGpuMemory.FullPrefix, StringComparison.Ordinal);
            int fullAgain = fullAt >= 0 ? engineText.IndexOf(RecompGpuMemory.FullPrefix, fullAt + 10, StringComparison.Ordinal) : -1;
            Expect(fullLines == 1 && RecompGpuMemory.FullLineWritten && startAt >= 0 && fullAt > startAt && fullAgain < 0,
                   $"the start line, then the one-time full line once (threshold 0): debug log {fullLines}, engine log start {(startAt >= 0 ? "yes" : "no")}, full {(fullAt >= 0 ? (fullAgain < 0 ? "once" : "more than once") : "no")}: {RecompGpuMemory.FullLine}");
            string afterWant = "Anti-Aliasing " + RecompGraphics.MsaaLabels(new System.Collections.Generic.List<int> { msaaBefore })[0] + ": ";
            var afterRx = new System.Text.RegularExpressions.Regex(System.Text.RegularExpressions.Regex.Escape(RecompGpuMemory.AfterPrefix + afterWant) + @"(\d+) MB of (\d+) MB budget\.");
            var afterHits = afterRx.Matches(engineText);
            int afterAll = 0;
            for (int at = engineText.IndexOf(RecompGpuMemory.AfterPrefix, StringComparison.Ordinal); at >= 0; at = engineText.IndexOf(RecompGpuMemory.AfterPrefix, at + 10, StringComparison.Ordinal)) afterAll++;
            Expect(afterAll == 1 && afterHits.Count == 1 && long.Parse(afterHits[0].Groups[1].Value, CultureInfo.InvariantCulture) > 0 && RecompGpuMemory.AfterLines == 1,
                   $"two Anti-Aliasing changes a few frames apart make one graphics memory line, with the last value: {afterAll} line(s) in the engine log, want '{RecompGpuMemory.AfterPrefix}{afterWant}...': {RecompGpuMemory.AfterLine}");
            // the engine log with time stamps (-timestamps, which the launcher's debug start passes): information only
            try
            {
                string engine = Application.consoleLogPath;
                string head = "";
                using (var s = new FileStream(engine, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var r = new StreamReader(s)) { var buf = new char[4000]; head = new string(buf, 0, r.Read(buf, 0, buf.Length)); }
                bool stamped = System.Text.RegularExpressions.Regex.IsMatch(head, @"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z\|");
                bool asked = Array.IndexOf(Environment.GetCommandLineArgs(), "-timestamps") >= 0;
                Log($"info: engine log lines carry time stamps: {stamped} (-timestamps on the command line: {asked})");
            }
            catch (Exception e) { Log("info: engine log not read: " + e.Message); }
            CheckShotsAndXr(lines);
            CheckInput(lines);
            CheckParts(lines);
            Log($"{passed} passed, {failed} failed");
        }

        // the parts of the frame and this log's own cost in the heartbeat (0.2.21)
        void CheckParts(string[] lines)
        {
            var frameRx = new System.Text.RegularExpressions.Regex(@" HB fps (\d+) frame ms min/avg/max [\d.]+/([\d.]+)/[\d.]+");
            var partsRx = new System.Text.RegularExpressions.Regex(@"; parts avg ms: scripts ([\d.]+), after LateUpdate ([\d.]+), XR pose ([\d.]+), rendering ([\d.]+), (?:frame end ([\d.]+), next frame start ([\d.]+)|submit / present / XR wait ([\d.]+)), physics ([\d.]+) in (\d+) steps");
            var costRx = new System.Text.RegularExpressions.Regex(@"; log cost ms: heartbeat ([\d.]+), Sosig count ([\d.]+), particle count ([\d.]+), light count ([\d.]+)");
            int hb = 0, parts = 0, split = 0, sums = 0, steps = 0, costs = 0, sosigCheap = 0;
            double sosigMost = 0, countMost = 0, heartbeatMost = 0;
            string sample = "none", costSample = "none";
            double F(System.Text.RegularExpressions.Group g) => g.Success ? double.Parse(g.Value, CultureInfo.InvariantCulture) : 0;
            foreach (string l in lines)
            {
                var fm = frameRx.Match(l);
                if (!fm.Success) continue;
                hb++;
                var m = partsRx.Match(l);
                if (m.Success)
                {
                    parts++;
                    if (m.Groups[5].Success) split++;
                    double avg = F(fm.Groups[2]), sum = 0;
                    for (int g = 1; g <= 8; g++) sum += F(m.Groups[g]);
                    // the parts are the whole frame from one Update to the next (rounded to 0.1 each; a second with a
                    // frame that did not render, or a long stall, averages over other frames)
                    if (System.Math.Abs(sum - avg) <= System.Math.Max(0.6, avg * 0.15)) { sums++; sample = m.Value + " = " + sum.ToString("0.0", CultureInfo.InvariantCulture) + " of " + fm.Groups[2].Value; }
                    if (int.Parse(m.Groups[9].Value, CultureInfo.InvariantCulture) > 0) steps++;
                }
                var c = costRx.Match(l);
                if (c.Success)
                {
                    costs++;
                    double s = F(c.Groups[2]);
                    if (s < 1.0) sosigCheap++;
                    sosigMost = System.Math.Max(sosigMost, s);
                    countMost = System.Math.Max(countMost, System.Math.Max(F(c.Groups[3]), F(c.Groups[4])));
                    heartbeatMost = System.Math.Max(heartbeatMost, F(c.Groups[1]));
                    costSample = c.Value;
                }
            }
            Expect(hb >= 3 && parts >= hb - 1 && sums >= parts - 3 && steps >= parts - 1,
                   $"the parts of the frame in the heartbeat add up to the frame time: {parts} of {hb} heartbeats, {sums} within 15% (or 0.6 ms) of the average frame, {steps} with fixed steps ({sample})");
            Expect(split >= parts - 1 && split > 0, $"the mark at the start of the player loop splits the time after rendering: {split} of {parts} heartbeats have 'frame end' and 'next frame start'");
            Expect(costs == hb && sosigCheap == costs,
                   $"this log's own cost in every heartbeat, the Sosig count under 1 ms: {costs} of {hb}, Sosig count at most {sosigMost:0.00} ms, particle and light counts at most {countMost:0.00} ms, heartbeat at most {heartbeatMost:0.0} ms ({costSample})");
            int listed = -2, found = -1;
            try { listed = RecompDebugLog.CountSosigs(); found = FindObjectsByType<Sosig>(FindObjectsSortMode.None).Length; }
            catch (Exception e) { Log("info: Sosig count: " + e.GetType().Name + ": " + e.Message); }
            Expect(listed == found, $"the Sosig count from the game's own list is what a search of the scene finds: {listed} and {found}");
        }

        void CheckInput(string[] lines)
        {
            if (inputNote.Length > 0) Log("info: input:" + inputNote);
            int connected = -1, lost = -1, again = -1, gone = -1, press = -1, click = -1, watching = 0, hbTracked = 0, hbInput = 0, hb = 0;
            int trig = 0, grip = 0, presses = 0, clicks = 0;
            string watchLine = "none", sample = "none";
            // groups: 1 left state, 2 its place, 3 right state, 4 its place, 5 and 6 pointing, 7 and 8 trigger, 9 and 10 grip,
            // 11 menu presses, 12 menu clicks, 13 the menu's place (menu scenes only)
            var rx = new System.Text.RegularExpressions.Regex(@"; controllers: left ([a-z ]+?)( at \([-0-9., ]+\))?, right ([a-z ]+?)( at \([-0-9., ]+\))?; pointing: left (.+?), right (.+?); presses: trigger L (\d+) R (\d+), grip L (\d+) R (\d+), menu presses (\d+), menu clicks (\d+)(; menu [^;]+)?");
            int hbPlace = 0, hbMenu = 0;
            string menuSample = "none";
            string item = "Button '" + FakeButton + "' \"" + FakeLabel + "\"";
            for (int i = 0; i < lines.Length; i++)
            {
                string l = lines[i];
                if (l.Contains(" EV left controller: connected: '" + FakeController + "', tracked")) connected = i;
                if (connected >= 0 && lost < 0 && l.Contains(" EV left controller: tracking lost after ")) lost = i;
                if (lost >= 0 && again < 0 && l.Contains(" EV left controller: tracked again after ")) again = i;
                if (again >= 0 && gone < 0 && l.Contains(" EV left controller: gone (was '" + FakeController + "')")) gone = i;
                if (l.Contains(" EV menu press: " + item + " (desktop pointer)")) press = i;
                if (l.Contains(" EV menu click: " + item + " (desktop pointer)")) click = i;
                if (l.Contains(" EV menu input: ")) { watching++; watchLine = l.Trim(); }
                if (!l.Contains(" HB fps ")) continue;
                hb++;
                var m = rx.Match(l);
                if (!m.Success) continue;
                hbInput++;
                if (m.Groups[1].Value == "tracked" && m.Groups[3].Value == "none") { hbTracked++; sample = m.Value; }
                if (m.Groups[2].Value == " at (-0.20, -0.40, 0.30)") hbPlace++;
                if (m.Groups[13].Success) { hbMenu++; menuSample = m.Groups[13].Value; }
                trig += int.Parse(m.Groups[7].Value, CultureInfo.InvariantCulture);
                grip += int.Parse(m.Groups[9].Value, CultureInfo.InvariantCulture);
                presses += int.Parse(m.Groups[11].Value, CultureInfo.InvariantCulture);
                clicks += int.Parse(m.Groups[12].Value, CultureInfo.InvariantCulture);
            }
            Expect(connected >= 0 && lost > connected && again > lost && gone > again,
                   $"a made-up controller: connected, tracking lost, tracked again, gone, in that order: lines {connected}, {lost}, {again}, {gone}");
            Expect(hbInput == hb && hbTracked >= 1, $"controllers in every heartbeat: {hbInput} of {hb}, with the made-up one tracked and no right one: {hbTracked} ({sample})");
            Expect(hbPlace >= 1, $"the made-up controller's place from the head in the heartbeat: {hbPlace} heartbeat(s) with ' at (-0.20, -0.40, 0.30)'");
            Expect(hbMenu >= 1 && hbMenu < hbInput, $"where the menu is from the view, only while the scene counts as a menu scene: {hbMenu} of {hbInput} heartbeats ({menuSample})");
            Expect(trig == 2 && grip == 1, $"presses counted in the heartbeats: trigger {trig} (pressed 2), grip {grip} (pressed 1)");
            // a picture of the game's view (RecompDebugView): 6 s after the scene's player is there
            int viewLines = 0;
            foreach (string l in lines) if (l.Contains(" EV view picture 1: ")) viewLines++;
            long viewSize = -1; bool jpg = false;
            try
            {
                string vp = RecompDebugView.PathOf(1);
                if (File.Exists(vp))
                {
                    var bytes = File.ReadAllBytes(vp);
                    viewSize = bytes.Length;
                    jpg = bytes.Length > 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF;
                }
            }
            catch (Exception e) { Log("info: view picture not read: " + e.Message); }
            Expect(viewLines == 1 && jpg && viewSize > 3000 && RecompDebugView.Taken >= 1,
                   $"a picture of the game's view beside the debug log: {viewLines} EV line(s), file {viewSize} bytes, JPG {jpg}, taken {RecompDebugView.Taken}, last error '{RecompDebugView.LastError}': {RecompDebugView.LastFile}");
            Expect(press >= 0 && click > press && presses == 1 && clicks == 1,
                   $"a press and a click on a made-up button, named by the button and its text: press line {press}, click line {click}, heartbeat counts {presses} and {clicks}");
            Expect(watching >= 1, $"the game's UI module is watched (or said to have no pointer events): {watching} line(s): {watchLine}");
        }

        void CheckShotsAndXr(string[] lines)
        {
            if (shotsNote.Length > 0) Log("info: shots:" + shotsNote);
            int gunLine = -1, turretLines = 0, turretLine = -1, eshots = 0, more = 0, xrError = 0, xrOther = 0, managedWrn = 0, managedXr = 0;
            string moreText = "";
            for (int i = 0; i < lines.Length; i++)
            {
                string l = lines[i];
                if (l.Contains(" ESHOT SosigGun '" + FakeGun + "' (not held by a Sosig) at ")) { eshots++; if (gunLine < 0) gunLine = i; }
                if (l.Contains(" ESHOT turret TurretFloorCeiling '" + FakeTurret + "' with its own gun at ")) { turretLines++; turretLine = i; }
                if (l.Contains(" ESHOT (") && l.Contains(" more shots by others in this second, not listed)")) { more++; moreText = l.Trim(); }
                if (l.Contains(" XR ") && l.Contains(FakeXrError)) xrError++;
                if (l.Contains(" XR ") && (l.Contains(FakeXrHarmless) || l.Contains(FakeOther) || l.Contains("a line cut in the mid"))) xrOther++;
                if (l.Contains(" WRN " + ManagedXr)) managedWrn++;
                if (l.Contains(" XR ") && l.Contains(ManagedXr)) managedXr++;
            }
            string Next(int i) => i >= 0 && i + 1 < lines.Length ? lines[i + 1].Trim() : "none";
            Expect(gunLine >= 0 && lines[gunLine].Contains(" m from the player's head") &&
                   Next(gunLine).Contains(" ESHOT muzzle light of the shot above: made: intensity 1.5, range 24 m, 0.05 s"),
                   "a Sosig gun's shot and its muzzle light: " + (gunLine >= 0 ? lines[gunLine].Trim() + " / " + Next(gunLine) : "no ESHOT line"));
            Expect(turretLines == 1 && Next(turretLine).Contains(" ESHOT muzzle light of the shot above: none (the game makes no light at 0 or below)"),
                   $"a turret's shot through EventTracker, two projectiles in one frame: {turretLines} line(s), the light: {Next(turretLine)}");
            Expect(eshots == 21 && more == 1 && moreText.Contains("(5 more shots by others"),
                   $"25 shots by others in one frame: {eshots} lines of the made-up gun in all (want 21: one before, 20 of the 25), " +
                   $"\"more shots by others\" lines {more} ({floodShots} raised): {moreText}");
            Expect(xrError == 1 && xrOther == 0,
                   $"a made-up OpenXR error line in an engine log mirrored as XR once: {xrError}; harmless or unrelated lines mirrored: {xrOther}");
            Expect(managedWrn == 1 && managedXr == 0,
                   $"an [XR] warning through Unity's own log: WRN lines {managedWrn}, repeated from the engine log as XR {managedXr}");
            try { if (xrPath != null) File.Delete(xrPath); } catch (Exception) { }
        }
    }
}
