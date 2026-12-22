using System;
using System.Diagnostics;
using System.Reflection;
using Footlong;
using Footlong.PCG;
using Unity.Jobs.LowLevel.Unsafe;
using UnityEngine;
using UnityEngine.SceneManagement;
using Debug = UnityEngine.Debug;

namespace PortTest
{
    // PORT - NOT recovered code: pure math helpers for dynamic loading upload boosts,
    // Job System worker count selection, and pre-fade GC gating. Kept engine-minimal so
    // it compiles and tests standalone under C# 9.0.
    public static class RecompLoadBoosterMath
    {
        public struct UploadProfile
        {
            public int asyncUploadTimeSlice;
            public int asyncUploadBufferSize;
            public bool asyncUploadPersistentBuffer;
            public UnityEngine.ThreadPriority backgroundLoadingPriority;
        }

        public static int ComputeTargetWorkerCount(int setting, int logicalCores, int maxWorkers, int defaultWorkers)
        {
            int safeMax = Mathf.Max(1, maxWorkers);
            int safeDefault = Mathf.Clamp(defaultWorkers, 1, safeMax);
            if (setting == 0)
                return safeDefault;
            if (setting < 0)
            {
                // Physical / P-core / single-CCD friendly cap (avoids spilling onto E-cores or across CCDs).
                int half = Mathf.Max(2, logicalCores / 2);
                return Mathf.Clamp(half, 1, Mathf.Min(8, safeMax));
            }
            return Mathf.Clamp(setting, 1, safeMax);
        }

        public static UploadProfile EvaluateProfile(
            bool fastLoading,
            bool isLoading,
            int baseTimeSlice,
            int baseBufferMb,
            bool basePersistent,
            UnityEngine.ThreadPriority basePriority)
        {
            if (!fastLoading)
            {
                return new UploadProfile
                {
                    asyncUploadTimeSlice = baseTimeSlice,
                    asyncUploadBufferSize = baseBufferMb,
                    asyncUploadPersistentBuffer = basePersistent,
                    backgroundLoadingPriority = basePriority
                };
            }

            // Keep buffer size constant (at least 64 MB) and persistent across transitions so Unity
            // never frees and reallocates the async upload ring buffer mid-session.
            int targetBuf = Mathf.Max(64, baseBufferMb);
            if (isLoading)
            {
                return new UploadProfile
                {
                    asyncUploadTimeSlice = 16,
                    asyncUploadBufferSize = targetBuf,
                    asyncUploadPersistentBuffer = true,
                    backgroundLoadingPriority = UnityEngine.ThreadPriority.High
                };
            }

            return new UploadProfile
            {
                asyncUploadTimeSlice = Mathf.Clamp(baseTimeSlice, 2, 4),
                asyncUploadBufferSize = targetBuf,
                asyncUploadPersistentBuffer = true,
                backgroundLoadingPriority = UnityEngine.ThreadPriority.BelowNormal
            };
        }

        public static bool ShouldRunPreFadeGc(
            bool fastLoading,
            bool gcSmoothingBusy,
            bool behindLoadScreen,
            float now,
            float lastGcTime,
            float minCooldownSec = 5f)
        {
            return fastLoading && !gcSmoothingBusy && behindLoadScreen && (now - lastGcTime >= minCooldownSec);
        }
    }

    // PORT - NOT recovered code: PC-first loading accelerator, worker thread tuner, pre-fade GC cleanup,
    // and Facility load-stage timing telemetry.
    //   * During loading screens / Facility generation: ramps backgroundLoadingPriority to High (50 ms/frame),
    //     asyncUploadTimeSlice to 16 ms, and keeps a 64+ MB persistent async upload ring buffer.
    //   * During live play: throttles backgroundLoadingPriority to BelowNormal (2 ms/frame) and upload slice
    //     to 2-4 ms while keeping the persistent ring buffer allocated to cut in-play streaming hitches.
    //   * Optionally sweeps garbage behind the loading screen before fade-in (when GcSmoothing is not active).
    //   * Enables GridLevelGenerator.debugClock (cached reflection) so Facility stage timings appear in logs.
    //   * Exposes JobsUtility.JobWorkerCount tuning (Auto / Physical / 4 / 6 / 8 / 12, or -pcvr-job-workers <N>).
    [DefaultExecutionOrder(-30500)]
    public sealed class RecompLoadBooster : MonoBehaviour
    {
        public static readonly int[] JobWorkerOptions = { 0, -1, 4, 6, 8, 12 };
        public static readonly string[] JobWorkerLabels = { "Auto", "Physical", "4", "6", "8", "12" };

        const float PostActivationBoostSec = 0.75f;
        const float PreFadeGcCooldownSec = 5.0f;

        static RecompLoadBooster instance;
        static bool haveBase;
        static int baseUploadTimeSlice = 2;
        static int baseUploadBufferSize = 16;
        static bool baseUploadPersistent;
        static UnityEngine.ThreadPriority baseBackgroundPriority = UnityEngine.ThreadPriority.Normal;
        static int defaultWorkerCount = 4;
        static int maxWorkerCount = 4;
        static bool cliWorkerOverridePresent;
        static int cliWorkerOverride;
        static int lastWorkerSettingApplied = int.MinValue;
        static bool lastBoostStateLogged;
        static bool haveLoggedBoost;
        static bool debugClockLooked;
        static FieldInfo debugClockField;
        static int debugClockGenId;

        public static bool IsBoostedNow { get; private set; }
        public static int AppliedWorkerCount { get; private set; }
        public static int PreFadeGcCount { get; private set; }
        public static float LastSceneLoadSeconds { get; private set; }

        bool wasLoading;
        bool wasFacilityGenerating;
        float loadStartTime;
        float postActivationBoostUntil;
        float lastGcTime = -100f;
        int lastLoggedTimeSlice = -1;
        int lastLoggedBufMb = -1;
        bool lastLoggedPersistent;
        UnityEngine.ThreadPriority lastLoggedPriority = (UnityEngine.ThreadPriority)(-1);

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Install()
        {
            CaptureBase();
            ParseCliOverride();
            if (instance != null) return;
            var go = new GameObject("Recomp.LoadBooster");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompLoadBooster>();
            instance.loadStartTime = Time.realtimeSinceStartup;
            instance.wasLoading = true;
            ApplySettings(RecompSettings.Current);
        }

        static void ParseCliOverride()
        {
            if (cliWorkerOverridePresent) return;
            try
            {
                var args = Environment.GetCommandLineArgs();
                int idx = Array.IndexOf(args, "-pcvr-job-workers");
                if (idx >= 0 && idx + 1 < args.Length && int.TryParse(args[idx + 1], out int val))
                {
                    cliWorkerOverridePresent = true;
                    cliWorkerOverride = val;
                }
            }
            catch (Exception) { }
        }

        static void CaptureBase()
        {
            if (haveBase) return;
            haveBase = true;
            baseUploadTimeSlice = Mathf.Max(1, QualitySettings.asyncUploadTimeSlice);
            baseUploadBufferSize = Mathf.Max(4, QualitySettings.asyncUploadBufferSize);
            baseUploadPersistent = QualitySettings.asyncUploadPersistentBuffer;
            baseBackgroundPriority = Application.backgroundLoadingPriority;
            try
            {
                defaultWorkerCount = Mathf.Max(1, JobsUtility.JobWorkerCount);
                maxWorkerCount = Mathf.Max(1, JobsUtility.JobWorkerMaximumCount);
                AppliedWorkerCount = defaultWorkerCount;
            }
            catch (Exception)
            {
                defaultWorkerCount = Mathf.Max(1, SystemInfo.processorCount - 1);
                maxWorkerCount = defaultWorkerCount;
                AppliedWorkerCount = defaultWorkerCount;
            }
        }

        static string WorkerModeLabel(int setting)
        {
            if (setting == 0) return "Auto";
            if (setting < 0) return "Physical";
            return setting.ToString();
        }

        public static void ApplySettings(RecompSettings s)
        {
            CaptureBase();
            if (s == null) return;

            int effectiveSetting = cliWorkerOverridePresent ? cliWorkerOverride : s.jobWorkerCount;
            if (effectiveSetting != lastWorkerSettingApplied)
            {
                lastWorkerSettingApplied = effectiveSetting;
                int target = RecompLoadBoosterMath.ComputeTargetWorkerCount(
                    effectiveSetting, SystemInfo.processorCount, maxWorkerCount, defaultWorkerCount);
                try
                {
                    if (effectiveSetting == 0)
                        JobsUtility.ResetJobWorkerCount();
                    else
                        JobsUtility.JobWorkerCount = target;
                    AppliedWorkerCount = JobsUtility.JobWorkerCount;
                    Debug.Log($"[Recomp] load: job workers {AppliedWorkerCount} (mode {WorkerModeLabel(effectiveSetting)}, max {maxWorkerCount}, logical {SystemInfo.processorCount})");
                }
                catch (Exception ex)
                {
                    Debug.LogWarning($"[Recomp] load: could not set job workers ({ex.Message})");
                }
            }

            if (instance != null)
                instance.RefreshProfile(s, instance.ComputeLoadingState(out _));
        }

        void OnEnable()
        {
            SceneManager.sceneLoaded -= OnSceneLoaded;
            SceneManager.sceneLoaded += OnSceneLoaded;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        void OnDisable()
        {
            SceneManager.sceneLoaded -= OnSceneLoaded;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
        }

        void OnDestroy()
        {
            SceneManager.sceneLoaded -= OnSceneLoaded;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            if (haveBase)
            {
                QualitySettings.asyncUploadTimeSlice = baseUploadTimeSlice;
                QualitySettings.asyncUploadBufferSize = baseUploadBufferSize;
                QualitySettings.asyncUploadPersistentBuffer = baseUploadPersistent;
                Application.backgroundLoadingPriority = baseBackgroundPriority;
                try { JobsUtility.ResetJobWorkerCount(); } catch (Exception) { }
            }
            if (instance == this) instance = null;
        }

        void OnSceneUnloaded(Scene scene)
        {
            postActivationBoostUntil = Mathf.Max(postActivationBoostUntil, Time.realtimeSinceStartup + PostActivationBoostSec);
            RefreshProfile(RecompSettings.Current, true);
        }

        void OnSceneLoaded(Scene scene, LoadSceneMode mode)
        {
            if (mode != LoadSceneMode.Single) return;
            float now = Time.realtimeSinceStartup;
            postActivationBoostUntil = now + PostActivationBoostSec;

            var s = RecompSettings.Current;
            RefreshProfile(s, true);

            bool behindLoadScreen = FLSceneManager._loadingScreen != null || ShaderWarmup.Active || Singleton<Facility>.I != null;
            if (RecompLoadBoosterMath.ShouldRunPreFadeGc(s.fastLoading, GcSmoothing.Busy, behindLoadScreen, now, lastGcTime, PreFadeGcCooldownSec))
                RunPreFadeGc("scene load", now);
        }

        void EnableFacilityClockIfPresent(GridLevelGenerator levelGen)
        {
            if (levelGen == null) return;
            int id = levelGen.GetInstanceID();
            if (id == debugClockGenId) return;
            debugClockGenId = id;
            if (!debugClockLooked)
            {
                debugClockLooked = true;
                try
                {
                    debugClockField = typeof(GridLevelGenerator).GetField("debugClock", BindingFlags.NonPublic | BindingFlags.Instance);
                }
                catch (Exception) { debugClockField = null; }
            }
            if (debugClockField != null)
            {
                try { debugClockField.SetValue(levelGen, true); }
                catch (Exception) { }
            }
        }

        bool ComputeLoadingState(out bool facilityGenerating)
        {
            bool sceneLoading = false;
            try
            {
                sceneLoading = FLSceneManager.IsLoadingNewScene || FLSceneManager._loadingScreen != null || ShaderWarmup.Active;
            }
            catch (Exception) { }

            facilityGenerating = false;
            try
            {
                var fac = Singleton<Facility>.I;
                var gen = fac != null ? fac.levelGen : null;
                if (gen != null)
                {
                    EnableFacilityClockIfPresent(gen);
                    facilityGenerating = !gen.DoneGenerating;
                }
            }
            catch (Exception) { }

            return sceneLoading || facilityGenerating || (Time.realtimeSinceStartup < postActivationBoostUntil);
        }

        void RefreshProfile(RecompSettings s, bool isLoading)
        {
            bool fast = s != null && s.fastLoading;
            var prof = RecompLoadBoosterMath.EvaluateProfile(
                fast, isLoading, baseUploadTimeSlice, baseUploadBufferSize, baseUploadPersistent, baseBackgroundPriority);

            if (QualitySettings.asyncUploadPersistentBuffer != prof.asyncUploadPersistentBuffer)
                QualitySettings.asyncUploadPersistentBuffer = prof.asyncUploadPersistentBuffer;
            if (QualitySettings.asyncUploadBufferSize != prof.asyncUploadBufferSize)
                QualitySettings.asyncUploadBufferSize = prof.asyncUploadBufferSize;
            if (QualitySettings.asyncUploadTimeSlice != prof.asyncUploadTimeSlice)
                QualitySettings.asyncUploadTimeSlice = prof.asyncUploadTimeSlice;
            if (Application.backgroundLoadingPriority != prof.backgroundLoadingPriority)
                Application.backgroundLoadingPriority = prof.backgroundLoadingPriority;

            IsBoostedNow = fast && isLoading;

            if (!haveLoggedBoost
                || lastBoostStateLogged != IsBoostedNow
                || lastLoggedTimeSlice != prof.asyncUploadTimeSlice
                || lastLoggedBufMb != prof.asyncUploadBufferSize
                || lastLoggedPersistent != prof.asyncUploadPersistentBuffer
                || lastLoggedPriority != prof.backgroundLoadingPriority)
            {
                haveLoggedBoost = true;
                lastBoostStateLogged = IsBoostedNow;
                lastLoggedTimeSlice = prof.asyncUploadTimeSlice;
                lastLoggedBufMb = prof.asyncUploadBufferSize;
                lastLoggedPersistent = prof.asyncUploadPersistentBuffer;
                lastLoggedPriority = prof.backgroundLoadingPriority;
                Debug.Log($"[Recomp] load: {(IsBoostedNow ? "BOOST" : (fast ? "PLAY" : "QUEST"))} " +
                          $"(bgPriority {prof.backgroundLoadingPriority}, uploadSlice {prof.asyncUploadTimeSlice} ms, " +
                          $"uploadBuf {prof.asyncUploadBufferSize} MB, persistent {prof.asyncUploadPersistentBuffer})");
            }
        }

        void RunPreFadeGc(string reason, float now)
        {
            lastGcTime = now;
            long beforeBytes = GC.GetTotalMemory(false);
            var sw = Stopwatch.StartNew();
            GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, true);
            sw.Stop();
            long afterBytes = GC.GetTotalMemory(false);
            PreFadeGcCount++;
            double beforeMb = beforeBytes / 1048576.0;
            double afterMb = afterBytes / 1048576.0;
            double reclaimedMb = System.Math.Max(0.0, beforeMb - afterMb);
            Debug.Log($"[Recomp] load: pre-fade GC ({reason}) reclaimed {reclaimedMb:F1} MB in {sw.Elapsed.TotalMilliseconds:F1} ms (heap {beforeMb:F1} -> {afterMb:F1} MB)");
        }

        void Update()
        {
            var s = RecompSettings.Current;
            bool loadingNow = ComputeLoadingState(out bool facilityGenerating);
            float now = Time.realtimeSinceStartup;

            if (wasFacilityGenerating && !facilityGenerating)
            {
                postActivationBoostUntil = Mathf.Max(postActivationBoostUntil, now + PostActivationBoostSec);
                if (RecompLoadBoosterMath.ShouldRunPreFadeGc(s.fastLoading, GcSmoothing.Busy, true, now, lastGcTime, PreFadeGcCooldownSec))
                    RunPreFadeGc("facility ready", now);
            }
            wasFacilityGenerating = facilityGenerating;

            if (loadingNow && !wasLoading)
                loadStartTime = now;
            else if (!loadingNow && wasLoading)
            {
                LastSceneLoadSeconds = Mathf.Max(0f, now - loadStartTime);
                if (LastSceneLoadSeconds > 0.2f)
                    Debug.Log($"[Recomp] load: transition finished in {LastSceneLoadSeconds:F2} s");
            }
            wasLoading = loadingNow;

            RefreshProfile(s, loadingNow);
        }
    }
}
