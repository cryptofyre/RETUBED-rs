using System;
using System.Collections.Generic;
using Footlong;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: pure math helpers for caliber-complete multi-light muzzle flash
    // and CPU-raycast 1-bounce colored Virtual Point Lights (VPLs).
    public static class RecompMuzzleLightingMath
    {
        public struct LightParams
        {
            public int maxBounceLights;
            public float primaryMinStrength;
            public float primaryIntensityScale;
            public float breechIntensityScale;
            public float breechRange;
            public float bounceIntensityScale;
            public float bounceRangeScale;
            public float baseDuration;
            public float bounceDuration;
            public float maxRayDist;
            public float minRayDist;
            public float minBounceSeparation;
            public float muzzleWallPullback;
            public float bounceWallPullback;

            public static LightParams ForMode(int mode)
            {
                if (mode == 2) // High
                {
                    return new LightParams
                    {
                        maxBounceLights = 3,
                        primaryMinStrength = 0.16f,
                        primaryIntensityScale = 1.30f,
                        breechIntensityScale = 0.58f,
                        breechRange = 2.4f,
                        bounceIntensityScale = 0.80f,
                        bounceRangeScale = 1.25f,
                        baseDuration = 0.105f,
                        bounceDuration = 0.120f,
                        maxRayDist = 9.5f,
                        minRayDist = 0.22f,
                        minBounceSeparation = 1.0f,
                        muzzleWallPullback = 0.07f,
                        bounceWallPullback = 0.20f
                    };
                }

                // Standard (mode 1 or fallback)
                return new LightParams
                {
                    maxBounceLights = 2,
                    primaryMinStrength = 0.14f,
                    primaryIntensityScale = 1.05f,
                    breechIntensityScale = 0.42f,
                    breechRange = 1.8f,
                    bounceIntensityScale = 0.55f,
                    bounceRangeScale = 1.0f,
                    baseDuration = 0.075f,
                    bounceDuration = 0.085f,
                    maxRayDist = 7.5f,
                    minRayDist = 0.22f,
                    minBounceSeparation = 1.0f,
                    muzzleWallPullback = 0.07f,
                    bounceWallPullback = 0.20f
                };
            }
        }

        public static float RecoverFlashStrength(float requestedIntensity, float requestedRadius, float minFloor = 0.14f)
        {
            float fromI = (requestedIntensity + 0.2f) / 2.2f;
            float fromR = requestedRadius > 0f ? (requestedRadius / 24f) * 0.85f : 0f;
            float raw = Mathf.Max(fromI, fromR);
            if (requestedRadius > 0f && requestedRadius < 0.4f && requestedIntensity < -0.18f)
                return Mathf.Clamp01(Mathf.Max(raw, 0.06f));
            return Mathf.Clamp01(Mathf.Max(raw, minFloor));
        }

        public static void BuildBounceRayDirections(Vector3 muzzleFwd, Vector3 muzzleUp, int shotParity, Vector3[] outDirs)
        {
            if (outDirs == null || outDirs.Length < 6)
                throw new ArgumentException("outDirs must have length >= 6");

            Vector3 fwd = muzzleFwd.sqrMagnitude > 1e-6f ? muzzleFwd.normalized : Vector3.forward;
            Vector3 upHint = muzzleUp.sqrMagnitude > 1e-6f ? muzzleUp.normalized : Vector3.up;
            if (Mathf.Abs(Vector3.Dot(fwd, upHint)) > 0.95f)
                upHint = Mathf.Abs(Vector3.Dot(fwd, Vector3.right)) < 0.9f ? Vector3.right : Vector3.forward;

            Vector3 right = Vector3.Cross(upHint, fwd).normalized;
            Vector3 up = Vector3.Cross(fwd, right).normalized;

            outDirs[0] = fwd;
            outDirs[1] = (fwd * 0.72f - up * 0.69f).normalized;
            outDirs[2] = (fwd * 0.60f - right * 0.80f).normalized;
            outDirs[3] = (fwd * 0.60f + right * 0.80f).normalized;
            outDirs[4] = (fwd * 0.72f + up * 0.69f).normalized;
            float sideSign = (shotParity & 1) == 0 ? 1f : -1f;
            outDirs[5] = (right * (sideSign * 0.82f) - fwd * 0.57f).normalized;
        }

        public static float ScoreBounceHit(Vector3 rayDir, Vector3 hitNormal, float distance)
        {
            if (float.IsNaN(distance) || float.IsInfinity(distance) || distance < 0f) return 0f;
            if (rayDir.sqrMagnitude < 1e-6f || hitNormal.sqrMagnitude < 1e-6f) return 0f;
            Vector3 d = rayDir.normalized;
            Vector3 n = hitNormal.normalized;
            float facing = Vector3.Dot(-d, n);
            if (facing <= 0.05f) return 0f;
            return facing / (1f + distance * distance * 0.35f);
        }

        public static Color BlendBounceColor(Color baseFlashColor, Color surfaceAlbedo, float surfaceWeight)
        {
            float w = Mathf.Clamp01(surfaceWeight);
            float r = Mathf.Clamp(surfaceAlbedo.r, 0.25f, 1.0f);
            float g = Mathf.Clamp(surfaceAlbedo.g, 0.25f, 1.0f);
            float b = Mathf.Clamp(surfaceAlbedo.b, 0.25f, 1.0f);
            Color tinted = new Color(baseFlashColor.r * r, baseFlashColor.g * g, baseFlashColor.b * b, 1f);
            return Color.Lerp(baseFlashColor, tinted, w);
        }

        public static float EvaluateDecayEnvelope(float age, float duration)
        {
            if (duration <= 1e-5f || age < 0f || age >= duration) return 0f;
            float t = Mathf.Clamp01(age / duration);
            return (1f - t) * (1f - t) * Mathf.Exp(-1.8f * t);
        }

        public static Color EvaluateCoolColor(Color peakColor, float normalizedAge)
        {
            float t = Mathf.Clamp01(normalizedAge);
            Color cool = new Color(peakColor.r, peakColor.g * 0.38f, peakColor.b * 0.14f, 1f);
            return Color.Lerp(peakColor, cool, t * t * 0.85f + t * 0.15f);
        }

        public static Vector3 PullBackFromWall(Vector3 hitPoint, Vector3 hitNormal, float pullback)
        {
            Vector3 n = hitNormal.sqrMagnitude > 1e-6f ? hitNormal.normalized : Vector3.up;
            return hitPoint + n * Mathf.Max(0f, pullback);
        }
    }

    // PORT - NOT recovered code: PC-only pooled muzzle flash lighting with caliber-complete fill,
    // breech/ejection-port flash for held guns, and CPU-raycast 1-bounce colored Virtual Point Lights (VPLs).
    // Strictly stays inside the Forward+ 32-light cap (PoolSize = 6, shadows Off, disabled when idle) and
    // unconditionally honors -no-muzzle-flash (PortMuzzleLight.Off).
    [DefaultExecutionOrder(205)]
    public sealed class RecompMuzzleLighting : MonoBehaviour
    {
        public enum LightingMode
        {
            Off = 0,
            Standard = 1,
            High = 2
        }

        public static readonly string[] ModeLabels = { "Off", "Standard", "High" };

        const int PoolSize = 6;
        const int BounceRayCount = 6;
        static readonly Color WarmPeakColor = new Color(1.0f, 0.86f, 0.64f, 1f);
        static readonly string[] ExcludedLightLayerNames = { "UI", "Overlay UI", "VROverlay", "PostProcessing" };

        struct LightSlot
        {
            public Light light;
            public bool active;
            public float startTime;
            public float duration;
            public float peakIntensity;
            public float peakRange;
            public Color peakColor;
        }

        struct PendingShot
        {
            public bool valid;
            public int frame;
            public bool isPlayerGun;
            public Vector3 muzzlePos;
            public Vector3 muzzleFwd;
            public Vector3 muzzleUp;
            public Vector3 breechPos;
            public Transform gunRoot;
        }

        struct BounceCandidate
        {
            public bool valid;
            public float score;
            public Vector3 pos;
            public Color color;
            public float distance;
        }

        static RecompMuzzleLighting instance;

        public static bool TestOverrideAutomated;
        public static int ActiveLightCount { get; private set; }
        public static int LastBounceCount { get; private set; }
        public static int TotalFlashesTriggered { get; private set; }

        readonly LightSlot[] pool = new LightSlot[PoolSize];
        readonly Vector3[] rayDirs = new Vector3[BounceRayCount];
        readonly RaycastHit[] hitBuf = new RaycastHit[8];
        readonly BounceCandidate[] candidates = new BounceCandidate[BounceRayCount];

        PendingShot pending;
        int shotParity;
        int rayLayerMask;
        int lightCullingMask;
        bool masksReady;
        bool poolReady;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var go = new GameObject("Recomp.MuzzleLighting");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompMuzzleLighting>();
        }

        public static void ResetStats()
        {
            LastBounceCount = 0;
            TotalFlashesTriggered = 0;
        }

        public static void TriggerTestFlash(
            Vector3 muzzlePos,
            Vector3 muzzleFwd,
            Vector3 breechPos,
            float requestedIntensity,
            float requestedRadius,
            bool isPlayerGun)
        {
            if (instance == null) Install();
            if (instance == null) return;
            if (!IsActiveNow(out int mode)) return;
            instance.EmitFlash(
                muzzlePos,
                muzzleFwd.sqrMagnitude > 1e-6f ? muzzleFwd.normalized : Vector3.forward,
                Vector3.up,
                breechPos,
                null,
                requestedIntensity,
                requestedRadius,
                isPlayerGun,
                mode);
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
            DisableAllLights();
            if (instance == this) instance = null;
        }

        void OnSceneUnloaded(Scene scene)
        {
            pending = default;
            DisableAllLights();
        }

        static bool IsActiveNow(out int mode)
        {
            mode = RecompSettings.Current.muzzleLightingMode;
            if (mode <= 0) return false;
            if (PortMuzzleLight.Off) return false;
            if (Pause.IsPaused || RecompFocusPause.Holding) return false;
            if (RecompRuntime.AutomatedRun() && !TestOverrideAutomated) return false;
            return true;
        }

        void EnsureMasks()
        {
            if (masksReady) return;
            masksReady = true;
            int exLight = 0;
            for (int i = 0; i < ExcludedLightLayerNames.Length; i++)
            {
                int layer = LayerMask.NameToLayer(ExcludedLightLayerNames[i]);
                if (layer >= 0 && layer < 32)
                    exLight |= 1 << layer;
            }
            lightCullingMask = ~exLight;

            int exRay = exLight;
            string[] extraRay = { "CharacterController", "PlayerBody", "InteractionTrigger", "TriggerPin", "TriggerSocket", "NavMesh", "TeleportBlocker", "DistantGrabBlocker" };
            for (int i = 0; i < extraRay.Length; i++)
            {
                int layer = LayerMask.NameToLayer(extraRay[i]);
                if (layer >= 0 && layer < 32)
                    exRay |= 1 << layer;
            }
            rayLayerMask = ~exRay;
        }

        void EnsurePool()
        {
            EnsureMasks();
            if (poolReady) return;
            poolReady = true;
            for (int i = 0; i < PoolSize; i++)
            {
                var go = new GameObject("MuzzleLight_" + i);
                go.transform.SetParent(transform, false);
                var l = go.AddComponent<Light>();
                l.type = LightType.Point;
                l.shadows = LightShadows.None;
                l.renderMode = LightRenderMode.Auto;
                l.cullingMask = lightCullingMask;
                l.enabled = false;
                pool[i] = new LightSlot { light = l };
            }
        }

        void DisableAllLights()
        {
            for (int i = 0; i < pool.Length; i++)
            {
                pool[i].active = false;
                if (pool[i].light != null)
                    pool[i].light.enabled = false;
            }
            ActiveLightCount = 0;
        }

        int AllocateSlot()
        {
            int oldestIdx = 0;
            float oldestTime = float.MaxValue;
            for (int i = 0; i < pool.Length; i++)
            {
                if (!pool[i].active) return i;
                if (pool[i].startTime < oldestTime)
                {
                    oldestTime = pool[i].startTime;
                    oldestIdx = i;
                }
            }
            return oldestIdx;
        }

        void SpawnLight(Vector3 position, Color color, float intensity, float range, float duration)
        {
            if (PortMuzzleLight.Off || intensity <= 0.001f || range <= 0.01f || duration <= 0.005f) return;
            EnsurePool();
            int idx = AllocateSlot();
            var slot = pool[idx];
            var l = slot.light;
            if (l == null) return;

            l.transform.position = position;
            l.color = color;
            l.intensity = PortMuzzleLight.Dark ? PortMuzzleLight.DarkIntensity : intensity;
            l.range = PortMuzzleLight.Tiny ? PortMuzzleLight.TinyRange : range;
            l.enabled = true;

            bool wasActive = slot.active;
            slot.active = true;
            slot.startTime = Time.unscaledTime;
            slot.duration = duration;
            slot.peakIntensity = intensity;
            slot.peakRange = range;
            slot.peakColor = color;
            pool[idx] = slot;
            if (!wasActive) ActiveLightCount++;
        }

        void OnShot(Vector3 pos, UnityEngine.Object source)
        {
            if (!IsActiveNow(out int mode)) return;

            if (pending.valid)
            {
                EmitFlash(pending.muzzlePos, pending.muzzleFwd, pending.muzzleUp, pending.breechPos, pending.gunRoot, -0.2f, 0f, pending.isPlayerGun, mode);
                pending.valid = false;
            }

            if (source is FirearmBase gun)
            {
                Transform muzzle = gun.transform;
                try
                {
                    var barrels = gun.GetBarrels();
                    if (barrels != null && barrels.Length > 0 && barrels[0] != null && barrels[0].MuzzleTransform != null)
                        muzzle = barrels[0].MuzzleTransform;
                }
                catch (Exception) { }

                Transform breech = muzzle;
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

                pending = new PendingShot
                {
                    valid = true,
                    frame = Time.frameCount,
                    isPlayerGun = true,
                    muzzlePos = muzzle.position,
                    muzzleFwd = muzzle.forward,
                    muzzleUp = muzzle.up,
                    breechPos = breech != null ? breech.position : muzzle.position,
                    gunRoot = gunRoot
                };
            }
            else
            {
                Vector3 fwd = source is Component comp ? comp.transform.forward : Vector3.forward;
                Vector3 up = source is Component comp2 ? comp2.transform.up : Vector3.up;
                pending = new PendingShot
                {
                    valid = true,
                    frame = Time.frameCount,
                    isPlayerGun = false,
                    muzzlePos = pos,
                    muzzleFwd = fwd,
                    muzzleUp = up,
                    breechPos = pos,
                    gunRoot = source is Component comp3 ? comp3.transform.root : null
                };
            }
        }

        void OnMuzzleLightRequested(Vector3 pos, float intensity, float radius, float duration)
        {
            if (!IsActiveNow(out int mode)) return;

            if (pending.valid && pending.frame == Time.frameCount && (pending.muzzlePos - pos).sqrMagnitude <= 4.0f)
            {
                EmitFlash(pending.muzzlePos, pending.muzzleFwd, pending.muzzleUp, pending.breechPos, pending.gunRoot, intensity, radius, pending.isPlayerGun, mode);
                pending.valid = false;
                return;
            }

            Vector3 fwd = Vector3.forward;
            if (Camera.main != null)
                fwd = (pos - Camera.main.transform.position).sqrMagnitude > 0.01f
                    ? (pos - Camera.main.transform.position).normalized
                    : Camera.main.transform.forward;
            EmitFlash(pos, fwd, Vector3.up, pos, null, intensity, radius, isPlayerGun: false, mode);
        }

        bool ClosestValidHit(Vector3 origin, Vector3 dir, float maxDist, Transform ignoreRoot, out RaycastHit bestHit)
        {
            bestHit = default;
            int count = Physics.RaycastNonAlloc(origin, dir, hitBuf, maxDist, rayLayerMask, QueryTriggerInteraction.Ignore);
            float bestDist = float.MaxValue;
            bool found = false;
            for (int i = 0; i < count; i++)
            {
                var h = hitBuf[i];
                if (h.collider == null || h.distance <= 0.01f) continue;
                if (ignoreRoot != null && h.transform.IsChildOf(ignoreRoot)) continue;
                if (h.distance < bestDist)
                {
                    bestDist = h.distance;
                    bestHit = h;
                    found = true;
                }
            }
            return found;
        }

        static Color ReadSurfaceAlbedo(Collider col)
        {
            if (col == null) return Color.white;
            var r = col.GetComponent<Renderer>();
            if (r == null) return Color.white;
            // Read sharedMaterial only to avoid creating leaked material instances.
            var mat = r.sharedMaterial;
            if (mat == null) return Color.white;
            if (mat.HasProperty("_BaseColor")) return mat.GetColor("_BaseColor");
            if (mat.HasProperty("_Color")) return mat.GetColor("_Color");
            return Color.white;
        }

        void EmitFlash(
            Vector3 muzzlePos,
            Vector3 muzzleFwd,
            Vector3 muzzleUp,
            Vector3 breechPos,
            Transform gunRoot,
            float requestedIntensity,
            float requestedRadius,
            bool isPlayerGun,
            int mode)
        {
            if (PortMuzzleLight.Off) return;
            EnsurePool();

            var p = RecompMuzzleLightingMath.LightParams.ForMode(mode);
            float strength = RecompMuzzleLightingMath.RecoverFlashStrength(requestedIntensity, requestedRadius, p.primaryMinStrength);
            float range = Mathf.Max(2.8f, requestedRadius > 0.1f ? requestedRadius : 24f * strength);
            Vector3 fwd = muzzleFwd.sqrMagnitude > 1e-6f ? muzzleFwd.normalized : Vector3.forward;

            // Pull primary muzzle light slightly off any touching wall to avoid clipping through cover.
            Vector3 safeMuzzlePos = muzzlePos;
            if (ClosestValidHit(muzzlePos - fwd * 0.10f, fwd, 0.25f, gunRoot, out RaycastHit wallHit))
                safeMuzzlePos = RecompMuzzleLightingMath.PullBackFromWall(wallHit.point, wallHit.normal, p.muzzleWallPullback);

            // Fill small calibers that Quest skips (requestedIntensity <= 0.05) and add warm fill in High mode.
            if (requestedIntensity <= 0.05f || mode == 2)
            {
                float fillIntensity = requestedIntensity <= 0.05f
                    ? Mathf.Max(0.45f, strength * 2.2f * p.primaryIntensityScale)
                    : Mathf.Clamp(strength * 0.85f * p.primaryIntensityScale, 0.25f, 1.4f);
                SpawnLight(safeMuzzlePos, WarmPeakColor, fillIntensity, Mathf.Min(range, 10f), p.baseDuration);
            }

            // Secondary ejection-port/breech flash on player-held weapons catches the slide & hands.
            if (isPlayerGun)
            {
                float breechIntensity = Mathf.Max(0.28f, strength * 1.4f * p.breechIntensityScale);
                SpawnLight(breechPos + Vector3.up * 0.02f, WarmPeakColor, breechIntensity, p.breechRange, 0.045f);
            }

            // CPU-raycast 1-bounce colored Virtual Point Lights (VPLs).
            RecompMuzzleLightingMath.BuildBounceRayDirections(fwd, muzzleUp, shotParity++, rayDirs);
            int candCount = 0;
            for (int i = 0; i < BounceRayCount; i++)
            {
                candidates[i].valid = false;
                if (!ClosestValidHit(safeMuzzlePos, rayDirs[i], p.maxRayDist, gunRoot, out RaycastHit h)) continue;
                if (h.distance < p.minRayDist) continue;
                float score = RecompMuzzleLightingMath.ScoreBounceHit(rayDirs[i], h.normal, h.distance);
                if (score <= 0f) continue;
                Color alb = ReadSurfaceAlbedo(h.collider);
                candidates[i] = new BounceCandidate
                {
                    valid = true,
                    score = score,
                    pos = RecompMuzzleLightingMath.PullBackFromWall(h.point, h.normal, p.bounceWallPullback),
                    color = RecompMuzzleLightingMath.BlendBounceColor(WarmPeakColor, alb, 0.55f),
                    distance = h.distance
                };
                candCount++;
            }

            int bouncesSpawned = 0;
            float minSepSq = p.minBounceSeparation * p.minBounceSeparation;
            Vector3 firstBouncePos = Vector3.zero;
            Vector3 secondBouncePos = Vector3.zero;
            if (candCount > 0)
            {
                for (int pick = 0; pick < p.maxBounceLights; pick++)
                {
                    int bestIdx = -1;
                    float bestScore = 0f;
                    for (int i = 0; i < BounceRayCount; i++)
                    {
                        if (!candidates[i].valid || candidates[i].score <= bestScore) continue;
                        if (bouncesSpawned >= 1 && (candidates[i].pos - firstBouncePos).sqrMagnitude < minSepSq) continue;
                        if (bouncesSpawned >= 2 && (candidates[i].pos - secondBouncePos).sqrMagnitude < minSepSq) continue;
                        bestScore = candidates[i].score;
                        bestIdx = i;
                    }
                    if (bestIdx < 0) break;
                    var c = candidates[bestIdx];
                    candidates[bestIdx].valid = false;

                    float bounceIntensity = Mathf.Clamp(strength * 2.0f * p.bounceIntensityScale * Mathf.Clamp01(0.65f + c.score * 0.55f), 0.22f, 2.2f);
                    float bounceRange = Mathf.Clamp((2.6f + c.distance * 0.7f) * p.bounceRangeScale, 2.4f, 9.0f);
                    SpawnLight(c.pos, c.color, bounceIntensity, bounceRange, p.bounceDuration);

                    if (bouncesSpawned == 0) firstBouncePos = c.pos;
                    else if (bouncesSpawned == 1) secondBouncePos = c.pos;
                    bouncesSpawned++;
                }
            }

            LastBounceCount = bouncesSpawned;
            TotalFlashesTriggered++;
        }

        void LateUpdate()
        {
            if (PortMuzzleLight.Off || RecompSettings.Current.muzzleLightingMode <= 0)
            {
                pending = default;
                if (ActiveLightCount > 0) DisableAllLights();
                return;
            }

            if (pending.valid && pending.frame < Time.frameCount)
            {
                if (IsActiveNow(out int mode))
                    EmitFlash(pending.muzzlePos, pending.muzzleFwd, pending.muzzleUp, pending.breechPos, pending.gunRoot, -0.2f, 0f, pending.isPlayerGun, mode);
                pending.valid = false;
            }

            float now = Time.unscaledTime;
            int active = 0;
            for (int i = 0; i < pool.Length; i++)
            {
                if (!pool[i].active) continue;
                var slot = pool[i];
                var l = slot.light;
                if (l == null)
                {
                    pool[i].active = false;
                    continue;
                }

                float age = now - slot.startTime;
                float env = RecompMuzzleLightingMath.EvaluateDecayEnvelope(age, slot.duration);
                if (env <= 0.002f)
                {
                    l.enabled = false;
                    pool[i].active = false;
                    continue;
                }

                l.intensity = PortMuzzleLight.Dark ? PortMuzzleLight.DarkIntensity : slot.peakIntensity * env;
                l.range = PortMuzzleLight.Tiny ? PortMuzzleLight.TinyRange : slot.peakRange;
                l.color = RecompMuzzleLightingMath.EvaluateCoolColor(slot.peakColor, age / slot.duration);
                active++;
            }
            ActiveLightCount = active;
        }
    }
}
