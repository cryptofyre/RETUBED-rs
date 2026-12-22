using System;
using System.Collections.Generic;
using System.Reflection;
using Footlong;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using UnityEngine.XR;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400) - NOT recovered code: the desktop spectator camera of the Recomp page.
    // The game has no spectator / casting camera of its own (searched: Spectator, Mirror (PlayerMirror is the in-world
    // mirror), Cast, gameViewRenderMode, mirror blit: none), so this is new.
    //
    // A non-XR camera (stereoTargetEye None, allowXRRendering off, targets display 1, depth 100 = after the headset
    // cameras) that renders to the desktop window, set up like the Player's Head camera (culling mask, clear, HDR, MSAA,
    // near/far, URP renderer, post-processing on with the Head's volume mask 1<<30 "PostProcessing", shadows,
    // antialiasing, dithering, stop-NaN): the same picture the player sees, so the ViewFade fade and the pause
    // desaturation (layer-30 volumes) show on it too. Not tagged MainCamera (the game's Camera.main stays the Head).
    // The PC loading-overlay quad (#316) is stacked only on headset cameras, so it is not on this picture.
    //
    // Pose, every frame at beginContextRendering (after TrackedPoseDriver's onBeforeRender update): the chosen eye
    // (Left / Centered / Right) = the Head transform plus the HMD's eye offset from its center eye
    // (CommonUsages.left/rightEyePosition/Rotation relative to centerEyePosition/Rotation, from the XR head device);
    // without an XR device, +-32 mm along the head's right (a 64 mm IPD). Smoothness s (0..100): exponential damping of
    // position and rotation with half-life (s/100)^2 * 0.5 s on unscaled time (0 = locked to the eye); a jump of more
    // than 2 m (teleport, scene change) snaps. FOV = the setting, vertical degrees.
    //
    // While it renders (from the first frame a Head camera is found) RecompRuntime sets the XR mirror blit mode to
    // None, so the window shows only this camera.
    // Cost: one more full camera render per frame at the window's resolution (culling, URP main-light shadow pass,
    // opaque/transparent, post-processing); the headset cameras and their frame timing are not touched otherwise, and
    // the mirror blit it replaces is skipped.
    [DisallowMultipleComponent]
    public sealed class RecompSpectatorCamera : MonoBehaviour
    {
        public const float SpectatorDepth = 100f;
        public const float FallbackHalfIpd = 0.032f;
        public const float MaxHalfLife = 0.5f;
        public const float SnapDistance = 2f;

        public static RecompSpectatorCamera Instance { get; private set; }

        public Camera Camera { get; private set; }

        public Camera Head { get; private set; }

        // "XR device" or "fallback 64 mm IPD" or "center": where the last eye offset came from
        public string EyeSource { get; private set; } = "";

        UniversalAdditionalCameraData data;
        Vector3 smoothPos;
        Transform smoothSpace;
        Quaternion smoothRot = Quaternion.identity;
        bool hasPose;
        int lastPoseFrame = -1;

        // snap-turn easing (UpdatePose)
        public const float SnapTurnAngle = 10f;      // degrees in one frame
        public const float SnapTurnMaxShift = 0.5f;  // meters the eye may move with the turn
        public int SnapTurnsEased { get; private set; }
        public Quaternion TurnLag => turnLagRot;
        Quaternion turnLagRot = Quaternion.identity, prevSpaceRot = Quaternion.identity;
        Vector3 turnLagPos, prevSpacePos;
        Transform lagSpace;
        bool hadSpace;

        // the spectator picture is being shown (a Head camera was found). Camera.enabled is per frame from then on:
        // false in the frames a frame cap skips.
        public bool Active { get; private set; }

        // FRAME CAP (Recomp Spectator > Frame Cap, and VSync with a headset): Limited = the cap is below the rate frames
        // arrive at, so some frames are skipped. Then the camera renders into the lens' Source texture only when a
        // picture is due (a schedule on real time: at 90 Hz a 60 cap renders 2 frames of 3, a 30 cap every third) and
        // the lens camera redraws the last picture every frame. Not Limited (cap at or above the headset's rate, or
        // Unlimited) = exactly as without a cap: straight to the window, every frame.
        public bool Limited { get; private set; }
        public float Cap { get; private set; }
        public int RenderedFrames { get; private set; }
        public int SkippedFrames { get; private set; }
        double nextDue;
        float share = 1f, measuredHz;
        double windowStart;
        int windowFrames;

        void LateUpdate()
        {
            if (!Active || Camera == null) return;
            float cap = RecompRuntime.SpectatorCap(RecompSettings.Current);
            float source = RecompRuntime.FrameSourceRate();
            bool limited = cap > 0f && (source <= 0f || cap < source - 0.5f);
            if (limited != Limited || (limited && !Mathf.Approximately(cap, Cap)))
            {
                Debug.Log($"[Recomp] spectator camera: frame cap {(cap > 0f ? cap.ToString("0.##") : "unlimited")}, frames arrive at {(source > 0f ? source.ToString("0.##") + " Hz" : "an unknown rate")}: " +
                          (limited ? "limited (renders into the lens texture when due)" : "not limited (renders every frame)"));
                nextDue = 0;
            }
            Limited = limited;
            Cap = cap;
            bool render = true;
            // the rate frames really arrive at, measured over the last quarter second (a headset game that misses its
            // rate, or a free-running window, has no nominal one)
            double clock = Time.realtimeSinceStartupAsDouble;
            windowFrames++;
            if (windowStart <= 0) { windowStart = clock; windowFrames = 0; }
            else if (clock - windowStart >= 0.25) { measuredHz = (float)(windowFrames / (clock - windowStart)); windowStart = clock; windowFrames = 0; }
            if (limited && measuredHz > 0f)
            {
                // choose by counting frames: cap / rate of them, evenly spread. Real time per frame is not used: the main
                // thread's clock is uneven from frame to frame under a synchronized present (measured: a 120 cap at
                // 165 Hz gave 58 renders/s that way).
                share += Mathf.Min(1f, cap / measuredHz);
                if (share >= 1f) share -= Mathf.Floor(share);
                else render = false;
            }
            else if (limited)
            {
                double now = Time.realtimeSinceStartupAsDouble, interval = 1.0 / cap;
                if (now + 0.0005 >= nextDue) nextDue = nextDue <= 0 || now - nextDue > interval ? now + interval : nextDue + interval;
                else render = false;
            }
            if (Camera.enabled != render) Camera.enabled = render;
            if (render) RenderedFrames++; else SkippedFrames++;
        }

        public static void SetEnabled(bool on)
        {
            if (on && Instance == null)
            {
                var go = new GameObject("Recomp spectator camera (port)");
                DontDestroyOnLoad(go);
                Instance = go.AddComponent<RecompSpectatorCamera>();
                Debug.Log("[Recomp] spectator camera: on");
            }
            else if (!on && Instance != null)
            {
                var i = Instance;
                Instance = null;
                if (i.Camera != null) i.Camera.enabled = false;
                Destroy(i.gameObject);
                Debug.Log("[Recomp] spectator camera: off");
            }
        }

        void Awake()
        {
            Camera = gameObject.AddComponent<Camera>();
            Camera.stereoTargetEye = StereoTargetEyeMask.None;
            Camera.targetDisplay = 0;
            Camera.targetTexture = null;
            Camera.depth = SpectatorDepth;
            Camera.enabled = false;   // until a Head camera is found (it is set up from it); the XR mirror stays until then
            data = Camera.GetUniversalAdditionalCameraData();
            data.renderType = CameraRenderType.Base;
            data.allowXRRendering = false;
            fx = gameObject.AddComponent<RecompSpectatorFx>();   // spectator-only post-processing, shake, screen effects
            Apply(RecompSettings.Current);
            RenderPipelineManager.beginContextRendering += OnBeginContextRendering;
        }

        void OnDestroy()
        {
            RenderPipelineManager.beginContextRendering -= OnBeginContextRendering;
            if (Instance == this) Instance = null;
        }

        RecompSpectatorLens lens;
        RecompSpectatorFx fx;

        // the pose before the shake (probe: the shake is the difference)
        public Vector3 UnshakenPosition { get; private set; }
        public Quaternion UnshakenRotation { get; private set; } = Quaternion.identity;

        // FOV and lens (RecompSpectatorLens: Rectilinear = render to the window at the FOV setting, as before; Barrel =
        // render into a texture with a wider FOV, distorted onto the window)
        void Apply(RecompSettings s)
        {
            if (lens == null) lens = GetComponent<RecompSpectatorLens>();
            if (lens == null) lens = gameObject.AddComponent<RecompSpectatorLens>();
            lens.UpdateLens(Camera, s);
        }

        static Camera FindHead(Camera exclude)
        {
            try
            {
                var p = Singleton<Player>.I;
                if (p != null && p.Head != null && p.Head.TryGetComponent(out Camera c) && c.isActiveAndEnabled) return c;
            }
            catch (Exception) { }
            var m = Camera.main;
            return m != null && m != exclude && m.isActiveAndEnabled ? m : null;
        }

        static readonly FieldInfo rendererIndexField = typeof(UniversalAdditionalCameraData).GetField("m_RendererIndex", BindingFlags.NonPublic | BindingFlags.Instance);

        // the Head camera's settings (each content scene brings its own Player / Head)
        static int SpectatorVolumeBit => RecompSpectatorFx.Layer >= 0 ? 1 << RecompSpectatorFx.Layer : 0;

        void CopyFrom(Camera h)
        {
            Head = h;
            Camera.cullingMask = h.cullingMask;
            Camera.clearFlags = h.clearFlags;
            Camera.backgroundColor = h.backgroundColor;
            Camera.nearClipPlane = h.nearClipPlane;
            Camera.farClipPlane = h.farClipPlane;
            Camera.allowHDR = h.allowHDR;
            Camera.allowMSAA = RecompSpectatorLens.EffectiveMsaa(RecompSettings.Current, h, GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset) > 1;
            Camera.useOcclusionCulling = h.useOcclusionCulling;
            Camera.depth = Mathf.Max(SpectatorDepth, h.depth + 1f);
            if (h.TryGetComponent(out UniversalAdditionalCameraData hd))
            {
                data.renderPostProcessing = hd.renderPostProcessing;
                data.volumeLayerMask = hd.volumeLayerMask | SpectatorVolumeBit;   // + the spectator-only effects layer
                data.renderShadows = hd.renderShadows;
                data.antialiasing = hd.antialiasing;
                data.antialiasingQuality = hd.antialiasingQuality;
                data.stopNaN = hd.stopNaN;
                data.dithering = hd.dithering;
                data.requiresDepthOption = hd.requiresDepthOption;
                data.requiresColorOption = hd.requiresColorOption;
                try
                {
                    if (rendererIndexField != null) data.SetRenderer((int)rendererIndexField.GetValue(hd));
                }
                catch (Exception) { }
            }
            else
            {
                data.renderPostProcessing = true;
                data.volumeLayerMask = (1 << 30) | SpectatorVolumeBit;   // the game's layer 30 "PostProcessing" (level0 Head)
            }
            hasPose = false;
            Debug.Log($"[Recomp] spectator camera follows '{h.name}' (scene '{h.gameObject.scene.name}'): cullingMask 0x{h.cullingMask:X}, " +
                      $"postProcessing {data.renderPostProcessing}, volumeMask 0x{data.volumeLayerMask.value:X}, depth {Camera.depth}");
        }

        // the chosen eye relative to the head (center eye) transform
        public bool EyeOffset(RecompSettings.Eye eye, out Vector3 localPos, out Quaternion localRot)
        {
            localPos = Vector3.zero;
            localRot = Quaternion.identity;
            if (eye == RecompSettings.Eye.Centered) { EyeSource = "center"; return true; }
            var dev = InputDevices.GetDeviceAtXRNode(XRNode.Head);
            if (dev.isValid
                && dev.TryGetFeatureValue(CommonUsages.centerEyePosition, out Vector3 cp)
                && dev.TryGetFeatureValue(CommonUsages.centerEyeRotation, out Quaternion cr)
                && dev.TryGetFeatureValue(eye == RecompSettings.Eye.Left ? CommonUsages.leftEyePosition : CommonUsages.rightEyePosition, out Vector3 ep)
                && dev.TryGetFeatureValue(eye == RecompSettings.Eye.Left ? CommonUsages.leftEyeRotation : CommonUsages.rightEyeRotation, out Quaternion er)
                && (ep - cp).sqrMagnitude > 1e-8f && (ep - cp).sqrMagnitude < 0.01f)
            {
                var inv = Quaternion.Inverse(cr);
                localPos = inv * (ep - cp);
                localRot = inv * er;
                EyeSource = "XR device";
                return true;
            }
            localPos = new Vector3(eye == RecompSettings.Eye.Left ? -FallbackHalfIpd : FallbackHalfIpd, 0f, 0f);
            EyeSource = "fallback 64 mm IPD";
            return true;
        }

        void OnBeginContextRendering(ScriptableRenderContext context, List<Camera> cameras)
        {
            if (lastPoseFrame == Time.frameCount || Camera == null) return;
            lastPoseFrame = Time.frameCount;
            UpdatePose(Time.unscaledDeltaTime);
        }

        public void UpdatePose(float dt)
        {
            var s = RecompSettings.Current;
            Apply(s);
            var h = FindHead(Camera);
            if (h == null) return;   // between scenes: keep the last pose
            if (h != Head) CopyFrom(h);
            if (!Active) { Active = true; Camera.enabled = true; }
            EyeOffset((RecompSettings.Eye)s.eye, out var lp, out var lr);
            // Smoothing is done in the head's tracking space (its parent, the Playspace): only the real head motion is
            // damped. Locomotion, turning, jumping and falling move the Playspace and pass through undamped, so the
            // hands and the inventory stay where they belong in the picture (user report 2026-12-08). smoothPos /
            // smoothRot are tracking-space values.
            var t = h.transform;
            var space = t.parent;
            Vector3 targetPos = t.localPosition + t.localRotation * lp;
            Quaternion targetRot = t.localRotation * lr;
            if (space == null) { targetPos = t.TransformPoint(lp); targetRot = t.rotation * lr; }
            float k = Mathf.Clamp01(s.smoothness / RecompSettings.SmoothnessMax);
            float halfLife = k * k * MaxHalfLife;
            if (!hasPose || space != smoothSpace || halfLife <= 1e-4f || (targetPos - smoothPos).sqrMagnitude > SnapDistance * SnapDistance)
            {
                smoothPos = targetPos;
                smoothRot = targetRot;
                smoothSpace = space;
                hasPose = true;
            }
            else
            {
                float a = 1f - Mathf.Pow(0.5f, Mathf.Max(0f, dt) / halfLife);
                smoothPos = Vector3.Lerp(smoothPos, targetPos, a);
                smoothRot = Quaternion.Slerp(smoothRot, targetRot, a);
            }
            Vector3 pos = space != null ? space.TransformPoint(smoothPos) : smoothPos;
            Quaternion rot = space != null ? space.rotation * smoothRot : smoothRot;
            // SNAP TURNS (user, 2026-12-09): with Smoothness above 0 a snap turn is eased instead of jolting. A snap is
            // the tracking space turning more than SnapTurnAngle in one frame (smooth turning and locomotion stay under
            // it and still pass through undamped). The turn the space just made is kept as a world-space lag (rotation,
            // and the small shift of the eye that goes with it), so the picture starts from where it was, and the lag
            // decays to nothing with the Smoothness half-life. Smoothness 0, a new space, or a jump of the eye by more
            // than SnapTurnMaxShift (a teleport that also turns) = no lag: instant, as before.
            if (space != null && hadSpace && space == lagSpace && halfLife > 1e-4f)
            {
                Quaternion spaceRot = space.rotation;
                if (Quaternion.Angle(prevSpaceRot, spaceRot) > SnapTurnAngle)
                {
                    Vector3 before = prevSpacePos + prevSpaceRot * Vector3.Scale(space.lossyScale, smoothPos);
                    if ((before - pos).sqrMagnitude <= SnapTurnMaxShift * SnapTurnMaxShift)
                    {
                        turnLagRot = prevSpaceRot * Quaternion.Inverse(spaceRot) * turnLagRot;
                        turnLagPos += before - pos;
                        SnapTurnsEased++;
                    }
                    else { turnLagRot = Quaternion.identity; turnLagPos = Vector3.zero; }
                }
                float decay = 1f - Mathf.Pow(0.5f, Mathf.Max(0f, dt) / halfLife);
                turnLagRot = Quaternion.Slerp(turnLagRot, Quaternion.identity, decay);
                turnLagPos = Vector3.Lerp(turnLagPos, Vector3.zero, decay);
                pos += turnLagPos;
                rot = turnLagRot * rot;
            }
            else { turnLagRot = Quaternion.identity; turnLagPos = Vector3.zero; }
            hadSpace = space != null;
            lagSpace = space;
            if (space != null) { prevSpacePos = space.position; prevSpaceRot = space.rotation; }
            UnshakenPosition = pos;
            UnshakenRotation = rot;
            // camera shake: added to the final pose only (never fed back into the smoothed pose, independent of Smoothness)
            if (RecompSpectatorFx.ShakeEnabled && RecompSpectatorFx.Offset(out Vector3 shakeEuler, out Vector3 shakePos))
            {
                pos += rot * shakePos;
                rot = rot * Quaternion.Euler(shakeEuler);
            }
            else if (!RecompSpectatorFx.ShakeEnabled) RecompSpectatorFx.ClearShake();
            transform.SetPositionAndRotation(pos, rot);
            if (fx != null)
            {
                if (!Active || Camera.enabled) fx.UpdateFx(s);
                else if (s.cameraShake) fx.PollPlayerHit(s);
            }
        }
    }
}
