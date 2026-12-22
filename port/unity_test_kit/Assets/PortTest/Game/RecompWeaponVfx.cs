using System;
using System.Collections.Generic;
using System.Reflection;
using Footlong;
using Footlong.AI;
using Footlong.FirearmModules;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: pure math helpers for casing smoke contrails, barrel heat smoke,
    // and muzzle sparks. Kept engine-minimal so it compiles and tests standalone under C# 9.0.
    public static class RecompWeaponVfxMath
    {
        public struct VfxParams
        {
            public float casingTrailDuration;
            public float casingEmitSpacing;
            public float casingRestWispInterval;
            public float casingRestWispDuration;
            public float casingRestSpeedThreshold;
            public float casingSmokeAlpha;
            public float casingSmokeSize;
            public float casingSmokeLifetime;
            public float trailTime;
            public float trailWidthStart;
            public float trailWidthMid;
            public float trailWidthEnd;
            public float trailAlphaPeak;
            public float barrelHeatPerShot;
            public float barrelHeatCoolRate;
            public float barrelSmokeThreshold;
            public float barrelSmokeIntervalMin;
            public float barrelSmokeIntervalMax;
            public int sparkCountMin;
            public int sparkCountMax;
            public float sparkSpeedMin;
            public float sparkSpeedMax;
            public float sparkConeDeg;

            public static VfxParams ForMode(int mode)
            {
                if (mode == 2) // Rich
                {
                    return new VfxParams
                    {
                        casingTrailDuration = 3.2f,
                        casingEmitSpacing = 0.011f,
                        casingRestWispInterval = 0.065f,
                        casingRestWispDuration = 1.35f,
                        casingRestSpeedThreshold = 0.22f,
                        casingSmokeAlpha = 0.20f,
                        casingSmokeSize = 0.014f,
                        casingSmokeLifetime = 1.15f,
                        trailTime = 0.95f,
                        trailWidthStart = 0.0055f,
                        trailWidthMid = 0.025f,
                        trailWidthEnd = 0.038f,
                        trailAlphaPeak = 0.46f,
                        barrelHeatPerShot = 0.28f,
                        barrelHeatCoolRate = 0.16f,
                        barrelSmokeThreshold = 0.52f,
                        barrelSmokeIntervalMin = 0.040f,
                        barrelSmokeIntervalMax = 0.11f,
                        sparkCountMin = 10,
                        sparkCountMax = 22,
                        sparkSpeedMin = 3.2f,
                        sparkSpeedMax = 8.5f,
                        sparkConeDeg = 26f
                    };
                }

                // Standard (mode 1 or fallback)
                return new VfxParams
                {
                    casingTrailDuration = 2.0f,
                    casingEmitSpacing = 0.016f,
                    casingRestWispInterval = 0.085f,
                    casingRestWispDuration = 0.85f,
                    casingRestSpeedThreshold = 0.22f,
                    casingSmokeAlpha = 0.15f,
                    casingSmokeSize = 0.011f,
                    casingSmokeLifetime = 0.75f,
                    trailTime = 0.55f,
                    trailWidthStart = 0.0045f,
                    trailWidthMid = 0.018f,
                    trailWidthEnd = 0.028f,
                    trailAlphaPeak = 0.34f,
                    barrelHeatPerShot = 0.24f,
                    barrelHeatCoolRate = 0.20f,
                    barrelSmokeThreshold = 0.62f,
                    barrelSmokeIntervalMin = 0.055f,
                    barrelSmokeIntervalMax = 0.14f,
                    sparkCountMin = 5,
                    sparkCountMax = 12,
                    sparkSpeedMin = 2.8f,
                    sparkSpeedMax = 7.2f,
                    sparkConeDeg = 22f
                };
            }
        }

        public static float AddBarrelHeat(float currentHeat, float flashStrength, in VfxParams p)
        {
            float baseHeat = currentHeat > 0f ? currentHeat : 0f;
            float scale = Mathf.Lerp(0.65f, 1.35f, Mathf.Clamp01(flashStrength));
            return Mathf.Clamp01(baseHeat + p.barrelHeatPerShot * scale);
        }

        public static float DecayBarrelHeat(float currentHeat, float dt, in VfxParams p)
        {
            if (dt <= 0f) return Mathf.Clamp01(currentHeat);
            return Mathf.Max(0f, currentHeat - p.barrelHeatCoolRate * dt);
        }

        public static int ComputeTrailEmitCount(float distanceMoved, float spacing, int maxPerStep)
        {
            if (distanceMoved <= 0f || spacing <= 1e-5f || maxPerStep <= 0) return 0;
            return Mathf.Clamp((int)(distanceMoved / spacing), 0, maxPerStep);
        }

        public static float ComputeCasingSmokeAlpha(float age, float duration, float baseAlpha)
        {
            if (duration <= 1e-5f || age < 0f || age >= duration) return 0f;
            float t = Mathf.Clamp01(age / duration);
            return Mathf.Clamp01(baseAlpha * (1f - t) * (1f - 0.5f * t));
        }

        public static int ComputeSparkCount(float flashStrength, in VfxParams p)
        {
            return Mathf.RoundToInt(Mathf.Lerp(p.sparkCountMin, p.sparkCountMax, Mathf.Clamp01(flashStrength)));
        }

        static readonly string[] CasingTokens =
        {
            "casing", "shell", "brass", "hull", "spent", "round", "cartridge",
            "9mm", "45acp", "556", "762", "357", "12g", "22lr", "308", "10mm", "380"
        };

        public static bool MatchesCasingName(string name)
        {
            if (string.IsNullOrEmpty(name) || IsBulletMaterialName(name)) return false;
            for (int i = 0; i < CasingTokens.Length; i++)
            {
                if (name.IndexOf(CasingTokens[i], StringComparison.OrdinalIgnoreCase) >= 0)
                    return true;
            }
            return false;
        }

        public static bool IsBulletMaterialName(string name)
        {
            if (string.IsNullOrEmpty(name)) return false;
            return name.StartsWith("Bullet_", StringComparison.OrdinalIgnoreCase)
                || name.IndexOf("bullet", StringComparison.OrdinalIgnoreCase) >= 0
                || name.IndexOf("projectile", StringComparison.OrdinalIgnoreCase) >= 0
                || name.IndexOf("warhead", StringComparison.OrdinalIgnoreCase) >= 0;
        }

        public static bool IsPoolTeleport(Vector3 prevPos, Vector3 curPos, Vector3 vel, float dt, float maxJumpDist, float maxPredError)
        {
            return IsPoolTeleport(prevPos, curPos, vel, vel, dt, maxJumpDist, maxPredError);
        }

        public static bool IsPoolTeleport(Vector3 prevPos, Vector3 curPos, Vector3 prevVel, Vector3 curVel, float dt, float maxJumpDist, float maxPredError)
        {
            Vector3 delta = curPos - prevPos;
            if (delta.sqrMagnitude > maxJumpDist * maxJumpDist)
                return true;
            if (dt > 1e-4f)
            {
                float errLimitSq = maxPredError * maxPredError;
                Vector3 errCur = delta - curVel * dt;
                Vector3 errPrev = delta - prevVel * dt;
                if (errCur.sqrMagnitude > errLimitSq && errPrev.sqrMagnitude > errLimitSq)
                    return true;
                if (delta.sqrMagnitude > 0.06f * 0.06f && errPrev.sqrMagnitude > errLimitSq)
                    return true;
            }
            return false;
        }

        public static bool IsTransformRigidbodyDesync(Vector3 transformPos, Vector3 rbPos, float maxDesyncDist = 0.04f)
        {
            return (transformPos - rbPos).sqrMagnitude > maxDesyncDist * maxDesyncDist;
        }

        public static Color32 EvaluateSoftSmokePixel(float u, float v)
        {
            float dx = u * 2f - 1f;
            float dy = v * 2f - 1f;
            float r = Mathf.Sqrt(dx * dx + dy * dy);
            if (r >= 0.96f) return new Color32(255, 255, 255, 0);

            float edge = 1f - Mathf.Clamp01(r / 0.96f);
            float radial = Mathf.Exp(-r * r * 3.2f) * edge;
            float wisp = 0.78f + 0.14f * Mathf.Sin(dx * 5.2f + dy * 3.7f) + 0.08f * Mathf.Cos(dx * 8.1f - dy * 7.3f);
            byte a = (byte)Mathf.Clamp(Mathf.RoundToInt(radial * wisp * 215f), 0, 255);
            return new Color32(255, 255, 255, a);
        }

        public static Color32 EvaluateSmokeRibbonPixel(float u, float v)
        {
            if (v <= 0.04f || v >= 0.96f) return new Color32(255, 255, 255, 0);

            float edgeFade = Mathf.Clamp01((v - 0.04f) / 0.18f) * Mathf.Clamp01((0.96f - v) / 0.18f);
            float vCenter = 0.5f
                + 0.10f * Mathf.Sin(u * Mathf.PI * 2f)
                + 0.05f * Mathf.Cos(u * Mathf.PI * 4f + 0.7f);
            float dist = (v - vCenter) / 0.34f;
            float cross = Mathf.Exp(-dist * dist * 2.4f) * edgeFade;
            float wisp = 0.58f
                + 0.24f * Mathf.Sin(u * Mathf.PI * 4f + v * 2.2f)
                + 0.18f * Mathf.Cos(u * Mathf.PI * 6f - v * 3.1f);
            byte a = (byte)Mathf.Clamp(Mathf.RoundToInt(cross * wisp * 235f), 0, 255);
            return new Color32(255, 255, 255, a);
        }

        public static Color32 EvaluateSparkPixel(float u, float v)
        {
            float dx = u * 2f - 1f;
            float dy = v * 2f - 1f;
            float r2 = dx * dx + dy * dy;
            const float limit2 = 0.96f * 0.96f;
            if (r2 >= limit2) return new Color32(255, 255, 255, 0);

            float g = Mathf.Exp(-r2 * 7.5f) * (1f - Mathf.Clamp01(r2 / limit2));
            byte a = (byte)Mathf.Clamp(Mathf.RoundToInt(g * 255f), 0, 255);
            return new Color32(255, 255, 255, a);
        }
    }

    // PORT - NOT recovered code: PC-only continuous wispy casing smoke contrails (pooled world-space
    // TrailRenderers), delicate sustained-fire muzzle heat wisps, and colliding unburnt-powder sparks.
    // Strictly rejects live unfired bullets (Bullet_* material or non-spent Round state), recently
    // hand-held/thrown items, and pooled shells recycled back inside a gun chamber. Uses zero-alloc
    // OverlapSphereNonAlloc scans (no FindObjectsByType<MeshRenderer> spikes).
    [DefaultExecutionOrder(210)]
    public sealed class RecompWeaponVfx : MonoBehaviour
    {
        public enum VfxMode
        {
            Off = 0,
            Standard = 1,
            Rich = 2
        }

        public static readonly string[] ModeLabels = { "Off", "Standard", "Rich" };

        const int MaxHotGuns = 4;
        const int MaxTrackedCasings = 48;
        const int MaxRecentlyHeld = 8;
        const int MaxCooldowns = 16;
        const int SmokeMaxParticles = 512;
        const int SparkMaxParticles = 192;
        const int TextureSize = 64;
        const int RibbonTexWidth = 128;
        const int RibbonTexHeight = 32;
        const float CasingScanRadius = 0.65f;
        const float FastScanDuration = 0.32f;
        const float CasingScanDuration = 2.5f;
        const float CasingScanInterval = 0.05f;
        const float MaxCasingMass = 0.15f;
        const float MaxCasingBoundsDim = 0.16f;
        const float MinEjectSpeedSq = 0.42f;          // ~0.65 m/s outward ejection
        const float MinBreechClearanceSq = 0.035f * 0.035f;
        const float MaxFrameJumpDist = 0.18f;
        const float MaxPredErrorDist = 0.10f;
        const float TeleportCooldownSec = 0.15f;
        const float HeldGunSmokeRejectDistSq = 0.24f * 0.24f;
        const float MinFloorWispTravelSq = 0.12f * 0.12f;
        const float RecentlyHeldWindowSec = 3.0f;
        const float UnconfirmedRoundShotWindowSec = 0.25f;

        static readonly string[] ExcludedLayerNames =
        {
            "CharacterController",
            "PlayerBody",
            "PlayerBarrier",
            "PlayerBarrierWalkable",
            "InteractionTrigger",
            "TriggerPin",
            "TriggerSocket",
            "UI",
            "Overlay UI",
            "NavMesh",
            "TeleportBlocker",
            "DistantGrabBlocker",
            "ProjectileBlocker",
            "PostProcessing",
            "VROverlay"
        };

        struct HotGunSlot
        {
            public bool active;
            public bool isTest;
            public FirearmBase gun;
            public Transform muzzle;
            public Transform breech;
            public Transform gunRoot;
            public Vector3 fallbackMuzzlePos;
            public Vector3 fallbackMuzzleFwd;
            public Vector3 fallbackBreechPos;
            public float heat;
            public float lastFlashStrength;
            public float lastShotTime;
            public int lastShotFrame;
            public float nextSmokeTime;
            public float fastScanUntil;
            public float nextCasingScanTime;
            public float casingScanUntil;
        }

        struct TrackedCasing
        {
            public bool active;
            public bool isTest;
            public bool settled;
            public bool trailDetached;
            public bool trailArmed;
            public Transform target;
            public Transform initialParent;
            public Rigidbody rb;
            public TrailRenderer trail;
            public Vector3 spawnPos;
            public Vector3 lastPos;
            public Vector3 lastVel;
            public float maxDistFromOriginSq;
            public float spawnedAt;
            public float settledAt;
            public float nextRestWispAt;
            public float fadeUntil;
        }

        struct RecentlyHeldEntry
        {
            public int interactableId;
            public float heldAt;
        }

        struct CooldownEntry
        {
            public int rbId;
            public float until;
        }

        static RecompWeaponVfx instance;

        public static bool TestOverrideAutomated;
        public static int ActiveCasingCount { get; private set; }
        public static int ActiveHotGunCount { get; private set; }
        public static int ActiveTrailCount { get; private set; }
        public static int TotalTrailsStarted { get; private set; }
        public static int SmokeParticleCount => instance != null && instance.smokePs != null ? instance.smokePs.particleCount : 0;
        public static int SparkParticleCount => instance != null && instance.sparkPs != null ? instance.sparkPs.particleCount : 0;
        public static int TotalSmokeEmitted { get; private set; }
        public static int TotalSparksEmitted { get; private set; }

        // One-time cached reflection for Round / RoundData spent state
        static bool roundReflectDone;
        static FieldInfo roundDataField;
        static MemberInfo roundSpentMember;
        static bool roundSpentInverted;
        static bool roundSpentOnData;

        static readonly string[] SpentNames = { "isSpent", "spent", "fired", "isFired", "IsSpent", "IsFired", "Spent", "Fired" };
        static readonly string[] LiveNames = { "isLive", "hasBullet", "hasProjectile", "IsLive", "HasBullet", "HasProjectile" };

        readonly HotGunSlot[] hotGuns = new HotGunSlot[MaxHotGuns];
        readonly TrackedCasing[] casings = new TrackedCasing[MaxTrackedCasings];
        readonly TrailRenderer[] trailPool = new TrailRenderer[MaxTrackedCasings];
        readonly RecentlyHeldEntry[] recentlyHeld = new RecentlyHeldEntry[MaxRecentlyHeld];
        readonly CooldownEntry[] teleportCooldowns = new CooldownEntry[MaxCooldowns];
        readonly Transform[] heldGunTransforms = new Transform[2];
        readonly HashSet<int> preExistingRoundIds = new HashSet<int>();
        readonly HashSet<Transform> excludedGunTransforms = new HashSet<Transform>();
        readonly Collider[] overlapBuf = new Collider[32];
        readonly List<Renderer> rendScratch = new List<Renderer>(4);
        readonly List<VirtualJoint> vjScratch = new List<VirtualJoint>(8);
        readonly List<Joint> jointScratch = new List<Joint>(4);

        ParticleSystem smokePs;
        ParticleSystem sparkPs;
        Texture2D smokeTex;
        Texture2D ribbonTex;
        Texture2D sparkTex;
        Material smokeMat;
        Material ribbonMat;
        Material sparkMat;
        AnimationCurve stdWidthCurve;
        AnimationCurve richWidthCurve;
        Gradient stdTrailGrad;
        Gradient richTrailGrad;
        int recentlyHeldCursor;
        int cooldownCursor;
        int heldGunCount;
        int excludedLayerMask;
        int worldLayerMask;
        bool layerMasksReady;
        bool trailsAllocated;
        System.Random rng = new System.Random(582);

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var go = new GameObject("Recomp.WeaponVfx");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompWeaponVfx>();
        }

        public static void ResetStats()
        {
            TotalSmokeEmitted = 0;
            TotalSparksEmitted = 0;
            TotalTrailsStarted = 0;
        }

        public static void NotifyTestShot(Vector3 muzzlePos, Vector3 muzzleFwd, Vector3 breechPos, float flashStrength)
        {
            if (instance == null) Install();
            if (instance == null) return;
            instance.HandleTestShot(muzzlePos, muzzleFwd, breechPos, flashStrength);
        }

        public static void TrackTestCasing(Rigidbody casingRb)
        {
            if (casingRb == null) return;
            if (instance == null) Install();
            if (instance == null) return;
            if (!IsActiveNow(out int mode)) return;
            instance.EnsureParticleSystems();
            var p = RecompWeaponVfxMath.VfxParams.ForMode(mode);
            instance.RegisterCasing(casingRb.transform, casingRb, casingRb.position, casingRb.position, isTest: true, mode, in p);
        }

        void OnEnable()
        {
            PortGameEvents.Shot -= OnShot;
            PortGameEvents.Shot += OnShot;
            PortMuzzleLight.Requested -= OnMuzzleLightRequested;
            PortMuzzleLight.Requested += OnMuzzleLightRequested;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        void OnDisable()
        {
            PortGameEvents.Shot -= OnShot;
            PortMuzzleLight.Requested -= OnMuzzleLightRequested;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
        }

        void OnDestroy()
        {
            PortGameEvents.Shot -= OnShot;
            PortMuzzleLight.Requested -= OnMuzzleLightRequested;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            ClearAllState(clearParticles: true);
            if (smokeMat != null) Destroy(smokeMat);
            if (ribbonMat != null) Destroy(ribbonMat);
            if (sparkMat != null) Destroy(sparkMat);
            if (smokeTex != null) Destroy(smokeTex);
            if (ribbonTex != null) Destroy(ribbonTex);
            if (sparkTex != null) Destroy(sparkTex);
            smokeMat = null;
            ribbonMat = null;
            sparkMat = null;
            smokeTex = null;
            ribbonTex = null;
            sparkTex = null;
            if (instance == this) instance = null;
        }

        void OnSceneUnloaded(Scene scene)
        {
            ClearAllState(clearParticles: true);
        }

        static bool IsActiveNow(out int mode)
        {
            mode = RecompSettings.Current.weaponVfxMode;
            if (mode <= 0) return false;
            if (Pause.IsPaused || RecompFocusPause.Holding) return false;
            if (RecompRuntime.AutomatedRun() && !TestOverrideAutomated) return false;
            return true;
        }

        void EnsureLayerMasks()
        {
            if (layerMasksReady) return;
            layerMasksReady = true;
            int ex = 0;
            for (int i = 0; i < ExcludedLayerNames.Length; i++)
            {
                int layer = LayerMask.NameToLayer(ExcludedLayerNames[i]);
                if (layer >= 0 && layer < 32)
                    ex |= 1 << layer;
            }
            excludedLayerMask = ex;
            worldLayerMask = ~ex;
        }

        static void EnsureRoundReflection()
        {
            if (roundReflectDone) return;
            roundReflectDone = true;
            try
            {
                const BindingFlags Flags = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;
                var rt = typeof(Round);
                roundSpentMember = FindBoolMember(rt, SpentNames, Flags, out roundSpentInverted);
                if (roundSpentMember != null)
                {
                    roundSpentOnData = false;
                    return;
                }
                roundDataField = rt.GetField("roundData", Flags) ?? rt.GetField("_roundData", Flags);
                if (roundDataField != null)
                {
                    roundSpentMember = FindBoolMember(roundDataField.FieldType, SpentNames, Flags, out roundSpentInverted);
                    if (roundSpentMember != null) roundSpentOnData = true;
                }
            }
            catch (Exception)
            {
                roundSpentMember = null;
            }
        }

        static MemberInfo FindBoolMember(Type t, string[] spentNames, BindingFlags flags, out bool inverted)
        {
            inverted = false;
            for (int i = 0; i < spentNames.Length; i++)
            {
                var f = t.GetField(spentNames[i], flags);
                if (f != null && f.FieldType == typeof(bool)) return f;
                var pr = t.GetProperty(spentNames[i], flags);
                if (pr != null && pr.PropertyType == typeof(bool) && pr.CanRead) return pr;
            }
            inverted = true;
            for (int i = 0; i < LiveNames.Length; i++)
            {
                var f = t.GetField(LiveNames[i], flags);
                if (f != null && f.FieldType == typeof(bool)) return f;
                var pr = t.GetProperty(LiveNames[i], flags);
                if (pr != null && pr.PropertyType == typeof(bool) && pr.CanRead) return pr;
            }
            inverted = false;
            return null;
        }

        static bool TryGetRoundSpentState(Round round, out bool isSpent)
        {
            isSpent = false;
            if (round == null) return false;
            EnsureRoundReflection();
            if (roundSpentMember == null) return false;
            try
            {
                object target = roundSpentOnData ? roundDataField?.GetValue(round) : round;
                if (target == null) return false;
                bool val;
                if (roundSpentMember is FieldInfo fi) val = (bool)fi.GetValue(target);
                else if (roundSpentMember is PropertyInfo pi) val = (bool)pi.GetValue(target);
                else return false;
                isSpent = roundSpentInverted ? !val : val;
                return true;
            }
            catch (Exception)
            {
                return false;
            }
        }

        Texture2D BuildProceduralTexture(string name, bool smoke)
        {
            var tex = new Texture2D(TextureSize, TextureSize, TextureFormat.RGBA32, false);
            tex.name = name;
            tex.wrapMode = TextureWrapMode.Clamp;
            tex.filterMode = FilterMode.Bilinear;
            tex.hideFlags = HideFlags.HideAndDontSave;
            var pixels = new Color32[TextureSize * TextureSize];
            float inv = 1f / (TextureSize - 1);
            for (int y = 0; y < TextureSize; y++)
            {
                float v = y * inv;
                int row = y * TextureSize;
                for (int x = 0; x < TextureSize; x++)
                {
                    float u = x * inv;
                    pixels[row + x] = smoke
                        ? RecompWeaponVfxMath.EvaluateSoftSmokePixel(u, v)
                        : RecompWeaponVfxMath.EvaluateSparkPixel(u, v);
                }
            }
            tex.SetPixels32(pixels);
            tex.Apply(false, true);
            return tex;
        }

        Texture2D BuildRibbonTexture(string name)
        {
            var tex = new Texture2D(RibbonTexWidth, RibbonTexHeight, TextureFormat.RGBA32, false);
            tex.name = name;
            tex.wrapModeU = TextureWrapMode.Repeat;
            tex.wrapModeV = TextureWrapMode.Clamp;
            tex.filterMode = FilterMode.Bilinear;
            tex.hideFlags = HideFlags.HideAndDontSave;
            var pixels = new Color32[RibbonTexWidth * RibbonTexHeight];
            float invU = 1f / (RibbonTexWidth - 1);
            float invV = 1f / (RibbonTexHeight - 1);
            for (int y = 0; y < RibbonTexHeight; y++)
            {
                float v = y * invV;
                int row = y * RibbonTexWidth;
                for (int x = 0; x < RibbonTexWidth; x++)
                {
                    float u = x * invU;
                    pixels[row + x] = RecompWeaponVfxMath.EvaluateSmokeRibbonPixel(u, v);
                }
            }
            tex.SetPixels32(pixels);
            tex.Apply(false, true);
            return tex;
        }

        static Material CreateParticleMaterial(Texture2D tex, string name)
        {
            Shader sh = Shader.Find("Sprites/Default");
            Material mat = sh != null ? new Material(sh) : new Material(Canvas.GetDefaultCanvasMaterial());
            mat.name = name;
            mat.mainTexture = tex;
            mat.color = Color.white;
            mat.hideFlags = HideFlags.HideAndDontSave;
            return mat;
        }

        static AnimationCurve MakeWidthCurve(in RecompWeaponVfxMath.VfxParams p)
        {
            var wc = new AnimationCurve();
            wc.AddKey(0f, p.trailWidthStart);
            wc.AddKey(0.45f, p.trailWidthMid);
            wc.AddKey(1f, p.trailWidthEnd);
            return wc;
        }

        static Gradient MakeTrailGradient(in RecompWeaponVfxMath.VfxParams p)
        {
            var grad = new Gradient();
            Color smokeRgb = new Color(0.90f, 0.90f, 0.88f);
            grad.SetKeys(
                new GradientColorKey[]
                {
                    new GradientColorKey(smokeRgb, 0f),
                    new GradientColorKey(smokeRgb, 1f)
                },
                new GradientAlphaKey[]
                {
                    new GradientAlphaKey(0f, 0f),
                    new GradientAlphaKey(p.trailAlphaPeak, 0.07f),
                    new GradientAlphaKey(p.trailAlphaPeak * 0.52f, 0.48f),
                    new GradientAlphaKey(0f, 1f)
                });
            return grad;
        }

        void ApplyTrailStyle(TrailRenderer tr, int mode, in RecompWeaponVfxMath.VfxParams p)
        {
            tr.time = p.trailTime;
            tr.widthCurve = mode == 2 ? richWidthCurve : stdWidthCurve;
            tr.widthMultiplier = 1f;
            tr.colorGradient = mode == 2 ? richTrailGrad : stdTrailGrad;
        }

        void EnsureTrailPool()
        {
            if (trailsAllocated) return;
            trailsAllocated = true;

            var std = RecompWeaponVfxMath.VfxParams.ForMode(1);
            var rich = RecompWeaponVfxMath.VfxParams.ForMode(2);
            stdWidthCurve = MakeWidthCurve(in std);
            richWidthCurve = MakeWidthCurve(in rich);
            stdTrailGrad = MakeTrailGradient(in std);
            richTrailGrad = MakeTrailGradient(in rich);

            ribbonTex = BuildRibbonTexture("Recomp.SmokeRibbonTex");
            ribbonMat = CreateParticleMaterial(ribbonTex, "Recomp.SmokeRibbonMat");

            for (int i = 0; i < MaxTrackedCasings; i++)
            {
                var go = new GameObject("CasingTrail_" + i);
                go.transform.SetParent(transform, false);
                var tr = go.AddComponent<TrailRenderer>();
                tr.sharedMaterial = ribbonMat;
                tr.alignment = LineAlignment.View;
                tr.textureMode = LineTextureMode.Tile;
                tr.textureScale = new Vector2(3.5f, 1f);
                tr.minVertexDistance = 0.008f;
                tr.numCornerVertices = 2;
                tr.numCapVertices = 2;
                tr.autodestruct = false;
                tr.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
                tr.receiveShadows = false;
                tr.emitting = false;
                tr.Clear();
                tr.enabled = false;
                trailPool[i] = tr;
            }
        }

        void EnsureParticleSystems()
        {
            EnsureLayerMasks();
            EnsureTrailPool();

            if (smokePs == null)
            {
                smokeTex = BuildProceduralTexture("Recomp.SoftSmokeTex", smoke: true);
                smokeMat = CreateParticleMaterial(smokeTex, "Recomp.SoftSmokeMat");

                var go = new GameObject("SmokeParticles");
                go.transform.SetParent(transform, false);
                smokePs = go.AddComponent<ParticleSystem>();
                var main = smokePs.main;
                main.loop = true;
                main.playOnAwake = false;
                main.maxParticles = SmokeMaxParticles;
                main.simulationSpace = ParticleSystemSimulationSpace.World;
                main.gravityModifier = -0.06f;
                main.startSpeed = 0f;
                main.startSize = 0.012f;
                main.startLifetime = 0.85f;
                main.startColor = Color.white;

                var emission = smokePs.emission;
                emission.enabled = false;

                var limitVel = smokePs.limitVelocityOverLifetime;
                limitVel.enabled = true;
                limitVel.limit = 0.65f;
                limitVel.dampen = 0.08f;

                var sol = smokePs.sizeOverLifetime;
                sol.enabled = true;
                var sizeCurve = new AnimationCurve();
                sizeCurve.AddKey(0f, 0.55f);
                sizeCurve.AddKey(1f, 2.8f);
                sol.size = new ParticleSystem.MinMaxCurve(1f, sizeCurve);

                var col = smokePs.colorOverLifetime;
                col.enabled = true;
                var grad = new Gradient();
                grad.SetKeys(
                    new GradientColorKey[]
                    {
                        new GradientColorKey(Color.white, 0f),
                        new GradientColorKey(new Color(0.88f, 0.88f, 0.86f), 1f)
                    },
                    new GradientAlphaKey[]
                    {
                        new GradientAlphaKey(0f, 0f),
                        new GradientAlphaKey(1f, 0.14f),
                        new GradientAlphaKey(0.55f, 0.62f),
                        new GradientAlphaKey(0f, 1f)
                    });
                col.color = new ParticleSystem.MinMaxGradient(grad);

                var noise = smokePs.noise;
                noise.enabled = true;
                noise.strengthMultiplier = 0.14f;
                noise.frequency = 1.6f;
                noise.scrollSpeedMultiplier = 0.35f;
                noise.damping = true;
                noise.quality = ParticleSystemNoiseQuality.Medium;

                var psr = go.GetComponent<ParticleSystemRenderer>();
                psr.renderMode = ParticleSystemRenderMode.Billboard;
                psr.sharedMaterial = smokeMat;
                psr.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
                psr.receiveShadows = false;
                smokePs.Play();
            }

            if (sparkPs == null)
            {
                sparkTex = BuildProceduralTexture("Recomp.SparkTex", smoke: false);
                sparkMat = CreateParticleMaterial(sparkTex, "Recomp.SparkMat");

                var go = new GameObject("SparkParticles");
                go.transform.SetParent(transform, false);
                sparkPs = go.AddComponent<ParticleSystem>();
                var main = sparkPs.main;
                main.loop = true;
                main.playOnAwake = false;
                main.maxParticles = SparkMaxParticles;
                main.simulationSpace = ParticleSystemSimulationSpace.World;
                main.gravityModifier = 1.35f;
                main.startSpeed = 0f;
                main.startSize = 0.006f;
                main.startLifetime = 0.25f;
                main.startColor = Color.white;

                var emission = sparkPs.emission;
                emission.enabled = false;

                var collision = sparkPs.collision;
                collision.enabled = true;
                collision.type = ParticleSystemCollisionType.World;
                collision.mode = ParticleSystemCollisionMode.Collision3D;
                collision.bounce = 0.45f;
                collision.dampen = 0.35f;
                collision.radiusScale = 0.3f;
                collision.collidesWith = worldLayerMask;

                var sol = sparkPs.sizeOverLifetime;
                sol.enabled = true;
                var sizeCurve = new AnimationCurve();
                sizeCurve.AddKey(0f, 1.0f);
                sizeCurve.AddKey(1f, 0.25f);
                sol.size = new ParticleSystem.MinMaxCurve(1f, sizeCurve);

                var col = sparkPs.colorOverLifetime;
                col.enabled = true;
                var grad = new Gradient();
                grad.SetKeys(
                    new GradientColorKey[]
                    {
                        new GradientColorKey(new Color(1.0f, 0.96f, 0.80f), 0f),
                        new GradientColorKey(new Color(1.0f, 0.56f, 0.16f), 0.45f),
                        new GradientColorKey(new Color(0.55f, 0.16f, 0.04f), 1f)
                    },
                    new GradientAlphaKey[]
                    {
                        new GradientAlphaKey(1f, 0f),
                        new GradientAlphaKey(0.85f, 0.65f),
                        new GradientAlphaKey(0f, 1f)
                    });
                col.color = new ParticleSystem.MinMaxGradient(grad);

                var psr = go.GetComponent<ParticleSystemRenderer>();
                psr.renderMode = ParticleSystemRenderMode.Stretch;
                psr.velocityScale = 0.028f;
                psr.lengthScale = 1.6f;
                psr.sharedMaterial = sparkMat;
                psr.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
                psr.receiveShadows = false;
                sparkPs.Play();
            }
        }

        void ClearAllState(bool clearParticles)
        {
            for (int i = 0; i < hotGuns.Length; i++) hotGuns[i] = default;
            for (int i = 0; i < recentlyHeld.Length; i++) recentlyHeld[i] = default;
            for (int i = 0; i < teleportCooldowns.Length; i++) teleportCooldowns[i] = default;
            for (int i = 0; i < casings.Length; i++)
            {
                if (trailPool[i] != null)
                {
                    trailPool[i].emitting = false;
                    trailPool[i].Clear();
                    trailPool[i].enabled = false;
                }
                casings[i] = default;
            }
            heldGunTransforms[0] = null;
            heldGunTransforms[1] = null;
            heldGunCount = 0;
            preExistingRoundIds.Clear();
            excludedGunTransforms.Clear();
            ActiveHotGunCount = 0;
            ActiveCasingCount = 0;
            ActiveTrailCount = 0;
            if (clearParticles)
            {
                if (smokePs != null) smokePs.Stop(true, ParticleSystemStopBehavior.StopEmittingAndClear);
                if (sparkPs != null) sparkPs.Stop(true, ParticleSystemStopBehavior.StopEmittingAndClear);
            }
        }

        float Rand01() => (float)rng.NextDouble();
        float RandRange(float min, float max) => min + (max - min) * Rand01();

        Vector3 RandomConeDir(Vector3 forward, float coneDeg)
        {
            Vector3 fwd = forward.sqrMagnitude > 1e-6f ? forward.normalized : Vector3.forward;
            Vector3 refUp = Mathf.Abs(Vector3.Dot(fwd, Vector3.up)) > 0.92f ? Vector3.right : Vector3.up;
            Vector3 right = Vector3.Cross(refUp, fwd).normalized;
            Vector3 up = Vector3.Cross(fwd, right).normalized;

            float angle = RandRange(0f, coneDeg) * Mathf.Deg2Rad;
            float azimuth = RandRange(0f, Mathf.PI * 2f);
            float sinA = Mathf.Sin(angle);
            float cosA = Mathf.Cos(angle);
            return (fwd * cosA + right * (Mathf.Cos(azimuth) * sinA) + up * (Mathf.Sin(azimuth) * sinA)).normalized;
        }

        void EmitSmokePuff(Vector3 pos, Vector3 vel, float size, float lifetime, float alpha)
        {
            if (alpha <= 0.005f || smokePs == null) return;
            var ep = new ParticleSystem.EmitParams();
            ep.position = pos;
            ep.velocity = vel;
            ep.startSize = size;
            ep.startLifetime = lifetime;
            ep.rotation = RandRange(0f, 360f);
            byte shade = (byte)Mathf.Clamp(Mathf.RoundToInt(RandRange(205f, 240f)), 0, 255);
            byte a = (byte)Mathf.Clamp(Mathf.RoundToInt(alpha * 255f), 0, 255);
            ep.startColor = new Color32(shade, shade, (byte)(shade - 4), a);
            smokePs.Emit(ep, 1);
            TotalSmokeEmitted++;
        }

        void EmitSparks(Vector3 pos, Vector3 forward, float flashStrength, in RecompWeaponVfxMath.VfxParams p, int overrideCount = -1)
        {
            if (sparkPs == null) return;
            int count = overrideCount >= 0 ? overrideCount : RecompWeaponVfxMath.ComputeSparkCount(flashStrength, in p);
            for (int i = 0; i < count; i++)
            {
                Vector3 dir = RandomConeDir(forward, p.sparkConeDeg);
                float spd = RandRange(p.sparkSpeedMin, p.sparkSpeedMax) * Mathf.Lerp(0.75f, 1.25f, Rand01());
                var ep = new ParticleSystem.EmitParams();
                ep.position = pos + dir * RandRange(0f, 0.025f);
                ep.velocity = dir * spd;
                ep.startSize = RandRange(0.004f, 0.008f);
                ep.startLifetime = RandRange(0.14f, 0.34f);
                ep.startColor = new Color(1f, RandRange(0.72f, 0.96f), RandRange(0.32f, 0.72f), 1f);
                sparkPs.Emit(ep, 1);
                TotalSparksEmitted++;
            }
        }

        void RecordHeldItem(InteractionHand ih, float now)
        {
            var held = RecompPlayerAttached.Held(ih);
            if (held == null) return;
            int id = held.GetInstanceID();
            for (int i = 0; i < MaxRecentlyHeld; i++)
            {
                if (recentlyHeld[i].interactableId == id)
                {
                    recentlyHeld[i].heldAt = now;
                    break;
                }
                if (i == MaxRecentlyHeld - 1)
                {
                    recentlyHeld[recentlyHeldCursor] = new RecentlyHeldEntry { interactableId = id, heldAt = now };
                    recentlyHeldCursor = (recentlyHeldCursor + 1) % MaxRecentlyHeld;
                }
            }
            var gun = held.GetComponentInParent<FirearmBase>(true);
            if (gun != null && heldGunCount < 2)
                heldGunTransforms[heldGunCount++] = gun.transform;
        }

        void PollHeldItems(float now)
        {
            heldGunCount = 0;
            heldGunTransforms[0] = null;
            heldGunTransforms[1] = null;
            var player = Singleton<Player>.I;
            if (player == null) return;
            var ihL = player.LeftInteractionHand != null ? player.LeftInteractionHand : player.GetInteractionHand(Footlong.Input.XRHand.Left);
            var ihR = player.RightInteractionHand != null ? player.RightInteractionHand : player.GetInteractionHand(Footlong.Input.XRHand.Right);
            RecordHeldItem(ihL, now);
            RecordHeldItem(ihR, now);
        }

        bool WasRecentlyHeld(Interactable it, float now)
        {
            if (it == null) return false;
            int id = it.GetInstanceID();
            for (int i = 0; i < MaxRecentlyHeld; i++)
            {
                if (recentlyHeld[i].interactableId == id && now - recentlyHeld[i].heldAt < RecentlyHeldWindowSec)
                    return true;
            }
            return false;
        }

        void AddTeleportCooldown(Rigidbody rb, float now)
        {
            if (rb == null) return;
            teleportCooldowns[cooldownCursor] = new CooldownEntry { rbId = rb.GetInstanceID(), until = now + TeleportCooldownSec };
            cooldownCursor = (cooldownCursor + 1) % MaxCooldowns;
        }

        bool IsOnTeleportCooldown(Rigidbody rb, float now)
        {
            if (rb == null) return false;
            int id = rb.GetInstanceID();
            for (int i = 0; i < MaxCooldowns; i++)
            {
                if (teleportCooldowns[i].rbId == id && now < teleportCooldowns[i].until)
                    return true;
            }
            return false;
        }

        bool IsNearHeldGun(Vector3 pos)
        {
            for (int i = 0; i < heldGunCount; i++)
            {
                var t = heldGunTransforms[i];
                if (t != null && (pos - t.position).sqrMagnitude < HeldGunSmokeRejectDistSq)
                    return true;
            }
            for (int i = 0; i < hotGuns.Length; i++)
            {
                if (!hotGuns[i].active || hotGuns[i].isTest) continue;
                Vector3 bp = hotGuns[i].breech != null ? hotGuns[i].breech.position : hotGuns[i].fallbackBreechPos;
                if ((pos - bp).sqrMagnitude < HeldGunSmokeRejectDistSq)
                    return true;
                Vector3 mp = hotGuns[i].muzzle != null ? hotGuns[i].muzzle.position : hotGuns[i].fallbackMuzzlePos;
                if ((pos - mp).sqrMagnitude < HeldGunSmokeRejectDistSq)
                    return true;
            }
            return false;
        }

        int FindOrAllocHotGunSlot(FirearmBase gun, bool isTest)
        {
            int free = -1;
            int oldestIdx = 0;
            float oldestTime = float.MaxValue;
            for (int i = 0; i < hotGuns.Length; i++)
            {
                if (hotGuns[i].active)
                {
                    if (!isTest && gun != null && ReferenceEquals(hotGuns[i].gun, gun))
                        return i;
                    if (isTest && hotGuns[i].isTest)
                        return i;
                    if (hotGuns[i].lastShotTime < oldestTime)
                    {
                        oldestTime = hotGuns[i].lastShotTime;
                        oldestIdx = i;
                    }
                }
                else if (free < 0)
                {
                    free = i;
                }
            }
            return free >= 0 ? free : oldestIdx;
        }

        void CollectGunExcludedTransforms(FirearmBase gun, Transform gunRoot)
        {
            excludedGunTransforms.Clear();
            if (gunRoot != null) excludedGunTransforms.Add(gunRoot);
            if (gun == null) return;
            excludedGunTransforms.Add(gun.transform);

            Transform searchRoot = gunRoot != null ? gunRoot : gun.transform;
            vjScratch.Clear();
            searchRoot.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                var vj = vjScratch[i];
                if (vj == null) continue;
                if (vj.Joint != null)
                {
                    excludedGunTransforms.Add(vj.Joint.transform);
                    if (vj.Joint.connectedBody != null)
                        excludedGunTransforms.Add(vj.Joint.connectedBody.transform);
                }
                if (vj.virtualRigidbody != null)
                    excludedGunTransforms.Add(vj.virtualRigidbody.transform);
                if (vj.connectedVirtualBody != null)
                    excludedGunTransforms.Add(vj.connectedVirtualBody.transform);
            }
        }

        bool IsPartOfExcludedGun(Transform t, Transform gunRoot)
        {
            if (t == null) return true;
            if (gunRoot != null && t.IsChildOf(gunRoot)) return true;
            foreach (var ex in excludedGunTransforms)
            {
                if (ex != null && t.IsChildOf(ex))
                    return true;
            }
            return false;
        }

        void SnapshotStationaryRoundsAt(Vector3 center)
        {
            if (preExistingRoundIds.Count > 256)
                preExistingRoundIds.Clear();
            int hits = Physics.OverlapSphereNonAlloc(
                center, 0.75f, overlapBuf, worldLayerMask, QueryTriggerInteraction.Collide);
            for (int i = 0; i < hits; i++)
            {
                var col = overlapBuf[i];
                if (col == null) continue;
                var rb = col.attachedRigidbody;
                if (rb == null || rb.isKinematic || !rb.useGravity) continue;
                if (rb.linearVelocity.sqrMagnitude < 0.04f) // < 0.20 m/s
                    preExistingRoundIds.Add(rb.GetInstanceID());
            }
        }

        void OnShot(Vector3 pos, UnityEngine.Object source)
        {
            if (!IsActiveNow(out int mode)) return;
            var gun = source as FirearmBase;
            if (gun == null) return;

            EnsureParticleSystems();
            var p = RecompWeaponVfxMath.VfxParams.ForMode(mode);
            float now = Time.unscaledTime;

            Transform muzzle = gun.transform;
            try
            {
                var barrels = gun.GetBarrels();
                if (barrels != null && barrels.Length > 0 && barrels[0] != null && barrels[0].MuzzleTransform != null)
                    muzzle = barrels[0].MuzzleTransform;
            }
            catch (Exception) { }

            Transform breech = gun.transform;
            try
            {
                var bolts = gun.GetCyclicBolts();
                if (bolts != null && bolts.Length > 0 && bolts[0] != null)
                {
                    if (bolts[0].BreechParent != null)
                        breech = bolts[0].BreechParent;
                    else if (bolts[0].BoltAnimTransform != null && bolts[0].BoltAnimTransform.Transform != null)
                        breech = bolts[0].BoltAnimTransform.Transform;
                }
            }
            catch (Exception) { }

            Transform gunRoot = gun.transform.root;
            try
            {
                if (gun.interactable != null)
                {
                    var root = RecompPlayerAttached.ItemRoot(gun.interactable);
                    if (root != null) gunRoot = root;
                }
            }
            catch (Exception) { }

            Vector3 breechPos = breech != null ? breech.position : gun.transform.position;
            SnapshotStationaryRoundsAt(breechPos);
            if ((gun.transform.position - breechPos).sqrMagnitude > 0.12f * 0.12f)
                SnapshotStationaryRoundsAt(gun.transform.position);

            int idx = FindOrAllocHotGunSlot(gun, isTest: false);
            var slot = hotGuns[idx];
            float prevHeat = slot.active ? slot.heat : 0f;
            float flashStrength = slot.active && slot.lastFlashStrength > 0.05f ? slot.lastFlashStrength : 0.35f;
            slot.active = true;
            slot.isTest = false;
            slot.gun = gun;
            slot.muzzle = muzzle;
            slot.breech = breech;
            slot.gunRoot = gunRoot;
            slot.fallbackMuzzlePos = muzzle.position;
            slot.fallbackMuzzleFwd = muzzle.forward;
            slot.fallbackBreechPos = breechPos;
            slot.heat = RecompWeaponVfxMath.AddBarrelHeat(prevHeat, flashStrength, in p);
            slot.lastFlashStrength = flashStrength;
            slot.lastShotTime = now;
            slot.lastShotFrame = Time.frameCount;
            slot.fastScanUntil = now + FastScanDuration;
            slot.casingScanUntil = now + CasingScanDuration;
            slot.nextCasingScanTime = now;
            hotGuns[idx] = slot;

            EmitSparks(muzzle.position, muzzle.forward, flashStrength, in p);
            if (breech != muzzle)
            {
                Vector3 breechOut = (breech.right + Vector3.up * 0.45f).normalized;
                EmitSparks(breech.position, breechOut, flashStrength, in p, overrideCount: mode == 2 ? 2 : 1);
            }
        }

        void HandleTestShot(Vector3 muzzlePos, Vector3 muzzleFwd, Vector3 breechPos, float flashStrength)
        {
            if (!IsActiveNow(out int mode)) return;
            EnsureParticleSystems();
            var p = RecompWeaponVfxMath.VfxParams.ForMode(mode);
            float now = Time.unscaledTime;

            int idx = FindOrAllocHotGunSlot(null, isTest: true);
            var slot = hotGuns[idx];
            float prevHeat = slot.active ? slot.heat : 0f;
            slot.active = true;
            slot.isTest = true;
            slot.gun = null;
            slot.muzzle = null;
            slot.breech = null;
            slot.gunRoot = null;
            slot.fallbackMuzzlePos = muzzlePos;
            slot.fallbackMuzzleFwd = muzzleFwd.sqrMagnitude > 1e-6f ? muzzleFwd.normalized : Vector3.forward;
            slot.fallbackBreechPos = breechPos;
            slot.heat = RecompWeaponVfxMath.AddBarrelHeat(prevHeat, flashStrength, in p);
            slot.lastFlashStrength = Mathf.Clamp01(flashStrength);
            slot.lastShotTime = now;
            slot.lastShotFrame = Time.frameCount;
            slot.fastScanUntil = 0f;
            slot.casingScanUntil = 0f;
            slot.nextCasingScanTime = 0f;
            hotGuns[idx] = slot;

            EmitSparks(muzzlePos, slot.fallbackMuzzleFwd, flashStrength, in p);
        }

        void OnMuzzleLightRequested(Vector3 pos, float intensity, float radius, float duration)
        {
            if (!IsActiveNow(out int mode)) return;
            int frame = Time.frameCount;
            float bestDistSq = 1.5f * 1.5f;
            int bestIdx = -1;
            for (int i = 0; i < hotGuns.Length; i++)
            {
                if (!hotGuns[i].active || hotGuns[i].lastShotFrame != frame) continue;
                Vector3 mp = hotGuns[i].muzzle != null ? hotGuns[i].muzzle.position : hotGuns[i].fallbackMuzzlePos;
                float dSq = (mp - pos).sqrMagnitude;
                if (dSq < bestDistSq)
                {
                    bestDistSq = dSq;
                    bestIdx = i;
                }
            }
            if (bestIdx < 0) return;

            var p = RecompWeaponVfxMath.VfxParams.ForMode(mode);
            float recovered = RecompMuzzleLightingMath.RecoverFlashStrength(intensity, radius, 0.12f);
            var slot = hotGuns[bestIdx];
            float delta = recovered - slot.lastFlashStrength;
            if (delta > 0.01f)
                slot.heat = Mathf.Clamp01(slot.heat + p.barrelHeatPerShot * 0.5f * delta);
            slot.lastFlashStrength = recovered;
            hotGuns[bestIdx] = slot;
        }

        bool HasLiveBulletMesh(Rigidbody rb)
        {
            rendScratch.Clear();
            rb.GetComponentsInChildren(false, rendScratch);
            for (int i = 0; i < rendScratch.Count; i++)
            {
                var r = rendScratch[i];
                if (r == null || !r.enabled || !r.gameObject.activeInHierarchy) continue;
                var sm = r.sharedMaterial;
                if (sm != null && RecompWeaponVfxMath.IsBulletMaterialName(sm.name))
                    return true;
            }
            return false;
        }

        bool HasCasingToken(Rigidbody rb)
        {
            if (RecompWeaponVfxMath.MatchesCasingName(rb.gameObject.name))
                return true;
            if (rb.transform.parent != null && RecompWeaponVfxMath.MatchesCasingName(rb.transform.parent.name))
                return true;
            rendScratch.Clear();
            rb.GetComponentsInChildren(false, rendScratch);
            for (int i = 0; i < rendScratch.Count; i++)
            {
                var r = rendScratch[i];
                if (r == null) continue;
                if (RecompWeaponVfxMath.MatchesCasingName(r.name))
                    return true;
                var sm = r.sharedMaterial;
                if (sm != null && RecompWeaponVfxMath.MatchesCasingName(sm.name))
                    return true;
            }
            return false;
        }

        bool HasActiveJoint(Rigidbody rb)
        {
            jointScratch.Clear();
            rb.GetComponents(jointScratch);
            if (jointScratch.Count > 0) return true;
            vjScratch.Clear();
            rb.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                if (vjScratch[i] != null && vjScratch[i].Joint != null)
                    return true;
            }
            return false;
        }

        bool IsAlreadyTracked(Rigidbody rb)
        {
            for (int i = 0; i < casings.Length; i++)
            {
                if (casings[i].active && !casings[i].trailDetached && casings[i].rb == rb)
                    return true;
            }
            return false;
        }

        static bool IsHeldOrStored(Transform t)
        {
            if (t == null) return true;
            var it = t.GetComponentInParent<Interactable>();
            if (it != null && it.IsBeingHeld) return true;
            var st = t.GetComponentInParent<Storable>();
            if (st != null && (st.IsInStorage || st.HarnessedTo != null)) return true;
            return false;
        }

        void TryRegisterCasingRb(Rigidbody rb, Vector3 breechPos, Transform gunRoot, float lastShotTime, float now, int mode, in RecompWeaponVfxMath.VfxParams p)
        {
            if (rb == null || rb.isKinematic || !rb.useGravity) return;
            if (rb.mass > MaxCasingMass) return;
            if (IsPartOfExcludedGun(rb.transform, gunRoot)) return;
            if (IsAlreadyTracked(rb) || IsOnTeleportCooldown(rb, now)) return;
            if (rb.GetComponentInParent<Player>() != null || rb.GetComponentInParent<HandCollider>() != null || rb.GetComponentInParent<SosigBody>() != null) return;
            if (HasActiveJoint(rb)) return;

            var it = rb.GetComponentInParent<Interactable>();
            if (it != null && (it.IsBeingHeld || WasRecentlyHeld(it, now))) return;
            var st = rb.GetComponentInParent<Storable>();
            if (st != null && (st.IsInStorage || st.HarnessedTo != null)) return;

            // Reject live unfired bullets strictly.
            if (HasLiveBulletMesh(rb)) return;

            var round = rb.GetComponentInParent<Round>() ?? rb.GetComponentInChildren<Round>();
            bool confirmedSpent = false;
            if (round != null && TryGetRoundSpentState(round, out bool isSpent))
            {
                if (!isSpent) return;
                confirmedSpent = true;
            }

            Vector3 vel = rb.linearVelocity;
            float speedSq = vel.sqrMagnitude;
            if (speedSq <= MinEjectSpeedSq) return;

            // Require genuine clearance outside the breech & outward velocity (never parked chamber shells).
            Vector3 toBody = rb.position - breechPos;
            if (toBody.sqrMagnitude <= MinBreechClearanceSq || Vector3.Dot(vel, toBody) <= 0f)
                return;

            // Pickupable unconfirmed Round must appear tightly within the shot window.
            if (it != null && !confirmedSpent && now - lastShotTime > UnconfirmedRoundShotWindowSec)
                return;

            int id = rb.GetInstanceID();
            bool preExisting = preExistingRoundIds.Contains(id);
            if (preExisting && !confirmedSpent && speedSq <= 1.0f) return;

            var col = rb.GetComponentInChildren<Collider>();
            if (col != null)
            {
                Vector3 sz = col.bounds.size;
                if (Mathf.Max(sz.x, Mathf.Max(sz.y, sz.z)) > MaxCasingBoundsDim)
                    return;
            }

            if (!confirmedSpent && !HasCasingToken(rb) && preExisting) return;

            RegisterCasing(rb.transform, rb, rb.position, rb.position, isTest: false, mode, in p);
        }

        void ScanCasingsAt(Vector3 center, Vector3 breechPos, Transform gunRoot, float lastShotTime, float now, int mode, in RecompWeaponVfxMath.VfxParams p)
        {
            int hits = Physics.OverlapSphereNonAlloc(
                center, CasingScanRadius, overlapBuf, worldLayerMask, QueryTriggerInteraction.Collide);
            for (int i = 0; i < hits; i++)
            {
                var col = overlapBuf[i];
                if (col == null) continue;
                var rb = col.attachedRigidbody;
                if (rb == null) continue;
                TryRegisterCasingRb(rb, breechPos, gunRoot, lastShotTime, now, mode, in p);
            }
        }

        void RegisterCasing(
            Transform target,
            Rigidbody rb,
            Vector3 startPos,
            Vector3 currentPos,
            bool isTest,
            int mode,
            in RecompWeaponVfxMath.VfxParams p)
        {
            if (target == null) return;
            EnsureTrailPool();

            int free = -1;
            int bestDetachedIdx = -1;
            float bestDetachedAt = float.MaxValue;
            int bestSettledIdx = -1;
            float bestSettledAt = float.MaxValue;
            int oldestFlyingIdx = 0;
            float oldestFlyingAt = float.MaxValue;
            for (int i = 0; i < casings.Length; i++)
            {
                if (casings[i].active)
                {
                    if (!casings[i].trailDetached && ((rb != null && casings[i].rb == rb) || casings[i].target == target))
                        return;
                    if (casings[i].trailDetached)
                    {
                        if (casings[i].fadeUntil < bestDetachedAt)
                        {
                            bestDetachedAt = casings[i].fadeUntil;
                            bestDetachedIdx = i;
                        }
                    }
                    else if (casings[i].settled)
                    {
                        if (casings[i].settledAt < bestSettledAt)
                        {
                            bestSettledAt = casings[i].settledAt;
                            bestSettledIdx = i;
                        }
                    }
                    else if (casings[i].spawnedAt < oldestFlyingAt)
                    {
                        oldestFlyingAt = casings[i].spawnedAt;
                        oldestFlyingIdx = i;
                    }
                }
                else if (free < 0)
                {
                    free = i;
                }
            }

            int idx = free >= 0 ? free
                : (bestDetachedIdx >= 0 ? bestDetachedIdx
                : (bestSettledIdx >= 0 ? bestSettledIdx : oldestFlyingIdx));
            var tr = trailPool[idx];
            if (tr != null)
            {
                tr.emitting = false;
                tr.enabled = false;
                ApplyTrailStyle(tr, mode, in p);
                tr.transform.position = currentPos;
                tr.Clear();
                TotalTrailsStarted++;
                TotalSmokeEmitted++;
            }

            float now = Time.unscaledTime;
            casings[idx] = new TrackedCasing
            {
                active = true,
                isTest = isTest,
                settled = false,
                trailDetached = false,
                trailArmed = false,
                target = target,
                initialParent = target.parent,
                rb = rb,
                trail = tr,
                spawnPos = startPos,
                lastPos = currentPos,
                lastVel = rb != null ? rb.linearVelocity : Vector3.zero,
                maxDistFromOriginSq = 0f,
                spawnedAt = now,
                settledAt = 0f,
                nextRestWispAt = now,
                fadeUntil = 0f
            };
        }

        void FreeUnarmedOrDetach(int idx, ref TrackedCasing c, float now, float trailTime, ref int activeTrails)
        {
            if (!c.trailArmed)
            {
                if (c.trail != null)
                {
                    c.trail.emitting = false;
                    c.trail.Clear();
                    c.trail.enabled = false;
                }
                casings[idx] = default;
                return;
            }
            DetachTrail(ref c, now, trailTime);
            casings[idx] = c;
            activeTrails++;
        }

        void DetachTrail(ref TrackedCasing c, float now, float trailTime)
        {
            if (c.trail != null) c.trail.emitting = false;
            c.trailDetached = true;
            c.fadeUntil = now + trailTime + 0.05f;
        }

        void LateUpdate()
        {
            if (!IsActiveNow(out int mode))
            {
                if (RecompSettings.Current.weaponVfxMode <= 0 && (ActiveHotGunCount > 0 || ActiveCasingCount > 0 || ActiveTrailCount > 0 || SmokeParticleCount > 0 || SparkParticleCount > 0))
                    ClearAllState(clearParticles: true);
                return;
            }

            float now = Time.unscaledTime;
            PollHeldItems(now);

            if (smokePs == null && ActiveHotGunCount == 0 && ActiveCasingCount == 0 && ActiveTrailCount == 0)
            {
                bool any = false;
                for (int i = 0; i < hotGuns.Length; i++) if (hotGuns[i].active) { any = true; break; }
                for (int i = 0; i < casings.Length; i++) if (casings[i].active) { any = true; break; }
                if (!any) return;
            }

            EnsureParticleSystems();
            var p = RecompWeaponVfxMath.VfxParams.ForMode(mode);
            float dt = Time.deltaTime;

            int activeGuns = 0;
            for (int i = 0; i < hotGuns.Length; i++)
            {
                if (!hotGuns[i].active) continue;
                var slot = hotGuns[i];
                if (!slot.isTest && slot.gun == null)
                {
                    hotGuns[i] = default;
                    continue;
                }

                slot.heat = RecompWeaponVfxMath.DecayBarrelHeat(slot.heat, dt, in p);
                Vector3 muzzlePos = slot.muzzle != null ? slot.muzzle.position : slot.fallbackMuzzlePos;
                Vector3 muzzleFwd = slot.muzzle != null ? slot.muzzle.forward : slot.fallbackMuzzleFwd;
                Vector3 breechPos = slot.breech != null ? slot.breech.position : slot.fallbackBreechPos;

                // Subtle rising muzzle heat wisps ONLY after sustained rapid fire.
                if (slot.heat > p.barrelSmokeThreshold && now >= slot.nextSmokeTime)
                {
                    float norm = Mathf.Clamp01((slot.heat - p.barrelSmokeThreshold) / Mathf.Max(0.05f, 1f - p.barrelSmokeThreshold));
                    float interval = Mathf.Lerp(p.barrelSmokeIntervalMax, p.barrelSmokeIntervalMin, norm);
                    slot.nextSmokeTime = now + interval;

                    float alpha = p.casingSmokeAlpha * Mathf.Lerp(0.35f, 0.85f, norm);
                    float size = p.casingSmokeSize * Mathf.Lerp(1.1f, 2.0f, norm);
                    float life = p.casingSmokeLifetime * Mathf.Lerp(0.85f, 1.35f, norm);
                    Vector3 drift = Vector3.up * RandRange(0.16f, 0.30f) + muzzleFwd * RandRange(0.02f, 0.09f);
                    EmitSmokePuff(muzzlePos + muzzleFwd * 0.018f, drift, size, life, alpha);
                }

                if (!slot.isTest && now < slot.casingScanUntil)
                {
                    bool fast = now < slot.fastScanUntil;
                    if (fast || now >= slot.nextCasingScanTime)
                    {
                        slot.nextCasingScanTime = now + CasingScanInterval;
                        Vector3 gunCenter = slot.gun != null ? slot.gun.transform.position : breechPos;
                        CollectGunExcludedTransforms(slot.gun, slot.gunRoot);
                        ScanCasingsAt(breechPos, breechPos, slot.gunRoot, slot.lastShotTime, now, mode, in p);
                        if ((gunCenter - breechPos).sqrMagnitude > 0.12f * 0.12f)
                            ScanCasingsAt(gunCenter, breechPos, slot.gunRoot, slot.lastShotTime, now, mode, in p);
                    }
                }

                if (slot.heat <= 0.001f && now >= slot.casingScanUntil)
                {
                    hotGuns[i] = default;
                }
                else
                {
                    hotGuns[i] = slot;
                    activeGuns++;
                }
            }
            ActiveHotGunCount = activeGuns;

            int activeCasings = 0;
            int activeTrails = 0;
            for (int i = 0; i < casings.Length; i++)
            {
                if (!casings[i].active) continue;
                var c = casings[i];
                var tr = c.trail;

                if (c.trailDetached)
                {
                    if (now >= c.fadeUntil)
                    {
                        if (tr != null)
                        {
                            tr.emitting = false;
                            tr.Clear();
                            tr.enabled = false;
                        }
                        casings[i] = default;
                    }
                    else
                    {
                        activeTrails++;
                    }
                    continue;
                }

                float age = now - c.spawnedAt;
                bool invalid = c.target == null || !c.target.gameObject.activeInHierarchy || age >= p.casingTrailDuration;
                if (!invalid && !c.isTest && IsHeldOrStored(c.target))
                    invalid = true;
                if (!invalid && c.rb != null && (c.rb.isKinematic || !c.rb.useGravity))
                    invalid = true;
                if (!invalid && c.target.parent != c.initialParent)
                    invalid = true;

                if (invalid)
                {
                    FreeUnarmedOrDetach(i, ref c, now, p.trailTime, ref activeTrails);
                    continue;
                }

                if (!c.isTest && c.rb != null && RecompWeaponVfxMath.IsTransformRigidbodyDesync(c.target.position, c.rb.position, 0.04f))
                {
                    AddTeleportCooldown(c.rb, now);
                    FreeUnarmedOrDetach(i, ref c, now, p.trailTime, ref activeTrails);
                    continue;
                }

                Vector3 pos = c.rb != null ? c.rb.position : c.target.position;
                Vector3 vel = c.rb != null ? c.rb.linearVelocity : Vector3.zero;
                float distSq = (pos - c.lastPos).sqrMagnitude;

                if (!c.isTest && RecompWeaponVfxMath.IsPoolTeleport(c.lastPos, pos, c.lastVel, vel, dt, MaxFrameJumpDist, MaxPredErrorDist))
                {
                    AddTeleportCooldown(c.rb, now);
                    FreeUnarmedOrDetach(i, ref c, now, p.trailTime, ref activeTrails);
                    continue;
                }

                float originDistSq = (pos - c.spawnPos).sqrMagnitude;
                if (originDistSq > c.maxDistFromOriginSq)
                    c.maxDistFromOriginSq = originDistSq;

                if (!c.isTest && c.maxDistFromOriginSq > 0.20f * 0.20f && IsNearHeldGun(pos))
                {
                    AddTeleportCooldown(c.rb, now);
                    FreeUnarmedOrDetach(i, ref c, now, p.trailTime, ref activeTrails);
                    continue;
                }

                float speed = c.rb != null ? vel.magnitude : (dt > 1e-4f ? Mathf.Sqrt(distSq) / dt : 0f);
                if (!c.settled && speed > p.casingRestSpeedThreshold)
                {
                    if (tr != null)
                    {
                        if (!c.trailArmed)
                        {
                            tr.transform.position = c.lastPos;
                            tr.Clear();
                            tr.enabled = true;
                            tr.emitting = true;
                            tr.transform.position = pos;
                            c.trailArmed = true;
                        }
                        else
                        {
                            tr.transform.position = pos;
                            if (!tr.enabled) tr.enabled = true;
                            if (!tr.emitting) tr.emitting = true;
                        }
                        activeTrails++;
                    }
                    if (distSq > 0.004f * 0.004f)
                        TotalSmokeEmitted++;
                    c.lastPos = pos;
                    c.lastVel = vel;
                }
                else
                {
                    // Parked/recycled motionless shell sitting inside or beside a held gun must never smoke.
                    if (!c.isTest && IsNearHeldGun(pos))
                    {
                        FreeUnarmedOrDetach(i, ref c, now, p.trailTime, ref activeTrails);
                        continue;
                    }

                    if (!c.settled)
                    {
                        c.settled = true;
                        c.settledAt = now;
                        if (tr != null) tr.emitting = false;
                    }

                    float restAge = now - c.settledAt;
                    bool traveledAway = c.isTest || (pos - c.spawnPos).sqrMagnitude > MinFloorWispTravelSq;
                    if (traveledAway && restAge < p.casingRestWispDuration && now >= c.nextRestWispAt)
                    {
                        c.nextRestWispAt = now + p.casingRestWispInterval * 1.5f;
                        float alpha = RecompWeaponVfxMath.ComputeCasingSmokeAlpha(restAge, p.casingRestWispDuration, p.casingSmokeAlpha * 0.45f);
                        Vector3 drift = Vector3.up * RandRange(0.08f, 0.16f) + new Vector3(RandRange(-0.02f, 0.02f), 0f, RandRange(-0.02f, 0.02f));
                        EmitSmokePuff(pos + Vector3.up * 0.006f, drift, p.casingSmokeSize * RandRange(0.9f, 1.35f), p.casingSmokeLifetime * RandRange(0.8f, 1.15f), alpha);
                    }

                    if (restAge >= p.casingRestWispDuration)
                    {
                        c.trailDetached = true;
                        c.fadeUntil = Mathf.Max(now, c.settledAt + p.trailTime + 0.05f);
                    }
                    else if (tr != null && c.trailArmed && now < c.settledAt + p.trailTime + 0.05f)
                    {
                        activeTrails++;
                    }
                    c.lastPos = pos;
                    c.lastVel = vel;
                }

                casings[i] = c;
                activeCasings++;
            }
            ActiveCasingCount = activeCasings;
            ActiveTrailCount = activeTrails;
        }
    }
}
