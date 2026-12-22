using System;
using System.Collections.Generic;
using System.Reflection;
using Footlong;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using Volume = UnityEngine.Rendering.Volume;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400/#401) - NOT recovered code: the spectator camera's own post-processing,
    // camera shake and "Screen Effects" switch. Nothing here touches the headset cameras.
    //
    // POST-PROCESSING (Motion Blur, Bloom, Chromatic Aberration, Film Grain; all Off by default): one global Volume on a
    // layer of its own (an unnamed layer 20-29 with no other Volume on it). Only the spectator camera has that layer in
    // its volumeLayerMask (Head cameras: 1 << 30 only), so the effects exist in the spectator picture alone - and so in
    // the Barrel lens and the preview, which are built from it. Priority 1000 (above the game's layer-30 volumes, which do
    // not use these four overrides). With every effect off the volume is disabled: today's picture exactly.
    // Values (restrained):
    //   Bloom               threshold 1.0, intensity 0.35, scatter 0.6, low-quality filtering (_BLOOM_LQ), no dirt
    //   Chromatic Aberration intensity 0.075
    //   Film Grain          Thin1, intensity 0.2, response 0.8
    //   Motion Blur         Off / Camera / Camera + Objects: both URP CameraAndObjects + RecompObjectMotionPass
    //                       (spectator only): Camera = camera motion from depth + true motion for everything attached
    //                       to the player (round 16: held items no longer get the camera streak when walking or
    //                       turning); Camera + Objects = that + moving world objects WITH TRAILS (round 18: velocity
    //                       dilation in RecompObjectMotionPass, High quality gather, object motion clamped to 0.12 of
    //                       the height per frame). Low quality, intensity 0.3, clamp
    //                       0.05 in both (at 120 fps the per-frame motion is small: 0.3 of the frame's motion, clamped
    //                       at 5 % of the screen, stays a short streak, not a smear)
    //   Depth of Field      Bokeh (Gaussian blurs only beyond a distance: no near blur), focal length 28 mm, focus and
    //                       aperture driven every frame (below). URP's Bokeh CoC is NORMALIZED to its kernel radius:
    //                       u = (1 - focus / depth) x maxCoC, maxCoC = (f[mm] / N) x f[m] / (focus - f[m]), |u| <= 1, and
    //                       u = 1 is 14 px of the source height (0.05 of the height below 280 px). (Round 6 used f 7 mm
    //                       f/16 reading u as a fraction of the frame height: u ~ 0.006 = 0.08 px, i.e. no visible blur.)
    //                       The blur shows as the half-resolution Bokeh image blended in by FragComposite: none below a
    //                       CoC radius of 2 px, fully from 4 px (smoothstep), so the visible smear is about twice the
    //                       radius plus the half-res softness (round 7's 4-5 px radius background looked 8-12 px wide).
    //                       Tuned down (round 8), radius in px at any window height >= 280 px (the kernel is 14 px):
    //                       far state, focus 10 m, f/8: maxCoC 0.0098 -> 0.3 m 4.4 px, 0.5 m 2.6 px (half blended),
    //                       1 m 1.2 px and beyond: untouched (below the 2 px blend start). Near state: f/8 -> f/11 at
    //                       0.4 m, far background u ~0.21 = 3 px (half blended): slightly soft. Aiming (far): f/18 ->
    //                       rear sight at 0.25 m 2.4 px (barely blended), 0.4 m 1.5 px (sharp).
    //                       Focus: a 15 mm sphere cast along the spectator's forward (physics, against the layers it draws
    //                       minus triggers / player capsule / barriers; held items and hands have colliders) - cheap and
    //                       immediate, no GPU readback. Near when the center is < 0.9 m for 120 ms; far again when > 1.1 m
    //                       for 150 ms; focus moves in diopters with SmoothDamp (smooth time 0.07 s: a ~0.25-0.3 s
    //                       camera-like rack, small changes tracked smoothly). Aiming rule: see UpdateFocus. The depth
    //                       texture URP needs for it is made for the spectator camera only (URP turns it on for a camera
    //                       whose post-processing uses depth; motion blur proved it works); the pipeline asset and the
    //                       Head camera are not changed. Cost when on: a depth copy/prepass and the Bokeh passes at half
    //                       resolution.
    //                       Scope view (0.2.15): a magnified scope's lens shows its picture on an opaque surface a few
    //                       cm from the eye, so the depth texture puts that picture at the lens and the blur smeared it
    //                       like the scope body. While a scope renders its picture (the game's Scope.IsRendering, any
    //                       scope in Scope.scopes) the effect is faded out over ~0.15 s (focal length 28 -> 1 mm: the
    //                       circle of confusion goes with its square) and then switched off; back the same way 0.25 s after
    //                       no scope renders. Test switch -porttest-no-scope-dof-off (the before run).
    // The profile comes from Resources/RecompSpectatorEffects (made in the editor by PortTest.Editor.RecompEffectsProfile:
    // a VolumeProfile under Assets is what keeps URP from stripping the _BLOOM_LQ / _CHROMATIC_ABERRATION / _FILM_GRAIN
    // UberPost variants and the motion blur pass, "Strip Unused Post Processing Variants" being on); without it the same
    // values are built in code and a warning says the variants may be missing from the player.
    //
    // CAMERA SHAKE (Off by default): added after smoothing (RecompSpectatorCamera.UpdatePose applies Offset() to the final
    // pose; the smoothed pose is never changed). Triggers: PortGameEvents.Shot (FirearmBase.Fire, SosigGun.TryToFire) and
    // .Explosion (the *Explosion.Explode methods) - port-only static events (#401), each subscriber in its own
    // try/catch; and the player's health dropping (Player.CurrentHealth, polled: a read). Impulse per event:
    //   amplitude a = 1 within "full" distance of the spectator, falling as ((cut - d) / (cut - full))^2 to 0 at "cut":
    //     gunshot full 0.6 m (own gun at arm's length), cut 2.5 m, peak rotation 0.4 deg, translation 2 mm
    //     explosion full 1.5 m, cut 5 m, peak 0.5 deg, 3 mm
    //     player hit a = 0.5 fixed, peak 0.4 deg (-> 0.2 deg), 1.5 mm (-> 0.75 mm)
    //   shape: cos(2 pi 28 Hz t + phase) x exp(-t / 25 ms) x (1 - t / 120 ms), gone after 120 ms (real time); mostly an
    //   upward pitch kick (pitch 0.7-1.0, yaw +-0.35, roll +-0.25 of the peak), translation mostly backwards; random per
    //   event. Impulses add; the sum is clamped to 0.5 deg per axis and 4 mm. (Round 16: every amplitude and the clamp halved,
    //   user: "a little bit intense"; timing and distances unchanged.) These are the values of the row's "Low"; "High"
    //   (RecompSettings.cameraShakeStrength 2) is twice every amplitude and twice the clamp: the shake before round 16.
    //
    // SCREEN EFFECTS (On by default = today's picture). Off removes from the spectator picture only, by switching them
    // off in beginCameraRendering of the spectator camera and back on in endCameraRendering (URP updates the volumes for
    // a camera after beginCameraRendering):
    //   TunnelingVignette iris meshes (the hit "mustard" vignette of PlayerHitVFXController and the locomotion comfort
    //   vignette): forceRenderingOff; the game's effect Volumes (PlayerRadiationReceiver.pfx, SecuritySystem.pfx,
    //   GravityStormWeather.increasePFX/decreasePFX, TimeStormWeather.slowdownVFX/speedupVFX, and every Volume whose
    //   GameObject name contains "PFX", e.g. "Pause PFX" desaturation, "Radiation PFX"): weight 0. Not removed: ViewFade
    //   (scene-transition fade: kept in the spectator picture), the scene's own grading volumes.
    [DisallowMultipleComponent]
    public sealed class RecompSpectatorFx : MonoBehaviour
    {
        public const int VolumePriority = 1000;
        public const string ProfileResource = "RecompSpectatorEffects";

        // ---------------------------------------------------------------- shake constants
        public const float ShakeFreq = 28f, ShakeTau = 0.025f, ShakeLife = 0.12f;
        public const float ShotFull = 0.6f, ShotCut = 2.5f, ShotRot = 0.4f, ShotPos = 0.002f;
        public const float BlastFull = 1.5f, BlastCut = 5f, BlastRot = 0.5f, BlastPos = 0.003f;
        public const float HitAmp = 0.5f, HitRot = 0.4f, HitPos = 0.0015f;
        public const float ClampRot = 0.5f, ClampPos = 0.004f;

        // ---------------------------------------------------------------- depth of field constants
        public const float DofFocalLength = 28f, DofApertureFar = 8f, DofApertureNear = 11f;
        public const float DofFarFocus = 10f, DofMinFocus = 0.15f, DofNearEnter = 0.9f, DofNearExit = 1.1f;
        public const float DofDwellIn = 0.12f, DofDwellOut = 0.15f, DofRackSmooth = 0.07f, DofProbeRadius = 0.015f;
        // layers the focus cast ignores: Ignore Raycast, CharacterController, InteractionTrigger, TriggerPin,
        // TriggerSocket, PlayerBarrier, TeleportBlocker, PlayerBarrierWalkable, DistantGrabBlocker, ProjectileBlocker
        const int DofIgnoreLayers = (1 << 2) | (1 << 6) | (1 << 7) | (1 << 8) | (1 << 9) | (1 << 12) | (1 << 16) | (1 << 17) | (1 << 18) | (1 << 19);

        public static RecompSpectatorFx Instance { get; private set; }
        public static int Layer { get; private set; } = -1;

        public Volume EffectsVolume { get; private set; }
        public VolumeProfile Profile { get; private set; }
        public bool ProfileFromResources { get; private set; }

        // probe statistics
        public static int ShotsSeen, ExplosionsSeen, HitsSeen;
        public int ScreenFxHiddenRenders { get; private set; }

        RecompSpectatorCamera spec;
        Bloom bloom;
        ChromaticAberration chroma;
        FilmGrain grain;
        MotionBlur blur;
        DepthOfField dof;

        // depth of field state (probe)
        public float FocusDistance { get; private set; } = DofFarFocus;
        public float CenterDistance { get; private set; } = float.PositiveInfinity;
        public bool NearFocus { get; private set; }
        float diopter = 1f / DofFarFocus, diopterVel, nearSince = -1f, farSince = -1f;

        // ---------------------------------------------------------------- set-up

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Install()
        {
            PortGameEvents.Shot -= OnShot;
            PortGameEvents.Shot += OnShot;
            PortGameEvents.Explosion -= OnExplosion;
            PortGameEvents.Explosion += OnExplosion;
            ProbeNoScopeDofOff = Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-no-scope-dof-off") >= 0;
        }

        // the effect values, in one place (the editor's profile asset is made with the same numbers)
        public static void Configure(VolumeProfile p)
        {
            var b = p.TryGet(out Bloom bb) ? bb : p.Add<Bloom>(false);
            b.threshold.Override(1.0f);
            b.intensity.Override(0.35f);
            b.scatter.Override(0.6f);
            b.highQualityFiltering.Override(false);
            b.dirtIntensity.Override(0f);
            var c = p.TryGet(out ChromaticAberration cc) ? cc : p.Add<ChromaticAberration>(false);
            c.intensity.Override(0.075f);   // halved from 0.15 (user, 2026-12-09)
            var g = p.TryGet(out FilmGrain gg) ? gg : p.Add<FilmGrain>(false);
            g.type.Override(FilmGrainLookup.Thin1);
            g.intensity.Override(0.2f);
            g.response.Override(0.8f);
            var m = p.TryGet(out MotionBlur mm) ? mm : p.Add<MotionBlur>(false);
            m.mode.Override(MotionBlurMode.CameraOnly);
            m.quality.Override(MotionBlurQuality.Low);
            m.intensity.Override(0.3f);
            m.clamp.Override(0.05f);
            var d = p.TryGet(out DepthOfField dd) ? dd : p.Add<DepthOfField>(false);
            d.mode.Override(DepthOfFieldMode.Bokeh);
            d.focusDistance.Override(DofFarFocus);
            d.focalLength.Override(DofFocalLength);
            d.aperture.Override(DofApertureFar);
            d.bladeCount.Override(6);
            d.bladeCurvature.Override(1f);
            d.bladeRotation.Override(0f);
        }

        void Awake()
        {
            Instance = this;
            spec = GetComponent<RecompSpectatorCamera>();
            Layer = PickLayer();
            var src = Resources.Load<VolumeProfile>(ProfileResource);
            ProfileFromResources = src != null;
            Profile = src != null ? Instantiate(src) : ScriptableObject.CreateInstance<VolumeProfile>();
            Profile.name = "Recomp spectator effects (port)";
            Configure(Profile);
            Profile.TryGet(out bloom);
            Profile.TryGet(out chroma);
            Profile.TryGet(out grain);
            Profile.TryGet(out blur);
            Profile.TryGet(out dof);
            var go = new GameObject("Recomp spectator effects (port)");
            go.layer = Layer;
            go.transform.SetParent(transform, false);
            EffectsVolume = go.AddComponent<Volume>();
            EffectsVolume.isGlobal = true;
            EffectsVolume.priority = VolumePriority;
            EffectsVolume.weight = 1f;
            EffectsVolume.sharedProfile = Profile;
            EffectsVolume.enabled = false;
            RenderPipelineManager.beginCameraRendering += OnBeginCamera;
            RenderPipelineManager.endCameraRendering += OnEndCamera;
            if (!ProfileFromResources)
                Debug.LogWarning("[Recomp] spectator effects: Resources/" + ProfileResource + " missing - effects built in code; their shader variants may be stripped from this player (run PortTest.Editor.RecompEffectsProfile.Ensure before building)");
            Debug.Log($"[Recomp] spectator effects: volume on layer {Layer}, priority {VolumePriority}, profile {(ProfileFromResources ? "from Resources" : "built in code")}");
        }

        void OnDestroy()
        {
            RenderPipelineManager.beginCameraRendering -= OnBeginCamera;
            RenderPipelineManager.endCameraRendering -= OnEndCamera;
            RestoreScreenFx();
            if (Profile != null) Destroy(Profile);
            if (Instance == this) Instance = null;
        }

        // an unnamed layer 20-29 that no Volume in the loaded scenes uses (prefers 21)
        static int PickLayer()
        {
            var used = new HashSet<int>();
            foreach (var v in FindObjectsByType<Volume>(FindObjectsInactive.Include, FindObjectsSortMode.None)) used.Add(v.gameObject.layer);
            if (string.IsNullOrEmpty(LayerMask.LayerToName(21)) && !used.Contains(21)) return 21;
            for (int l = 20; l <= 29; l++)
                if (string.IsNullOrEmpty(LayerMask.LayerToName(l)) && !used.Contains(l)) return l;
            return 21;
        }

        // every frame, before rendering (RecompSpectatorCamera.UpdatePose)
        public void UpdateFx(RecompSettings s)
        {
            if (bloom != null) bloom.active = s.bloom;
            if (chroma != null) chroma.active = s.chromaticAberration;
            if (grain != null) grain.active = s.filmGrain;
            int mb = s.motionBlurMode;
            // round 16: both rows run URP's CameraAndObjects (it reads the motion-vector texture: URP's camera motion
            // from depth everywhere, then RecompObjectMotionPass): "Camera" draws only what is attached to the player
            // (held items, hands, gloves, wrist menu: true screen motion, ~0 when moving with the view, instead of the
            // camera streak the depth reconstruction gives them); "Camera + Objects" adds the moving world objects
            bool legacy = ProbeLegacyCamera && mb == (int)RecompSettings.MotionBlurMode.Camera;
            UpdateObjectMotion(mb != (int)RecompSettings.MotionBlurMode.Off && !legacy, mb == (int)RecompSettings.MotionBlurMode.CameraAndObjects);
            if (blur != null)
            {
                blur.active = mb != (int)RecompSettings.MotionBlurMode.Off;
                var want = ObjectMotionActive ? MotionBlurMode.CameraAndObjects : MotionBlurMode.CameraOnly;
                if (blur.mode.value != want) blur.mode.value = want;
                // objects at 90-120 fps move little per frame: 0.5 in the object mode so a flying casing shows a streak
                float intensity = mb == (int)RecompSettings.MotionBlurMode.CameraAndObjects ? ObjectBlurIntensity : CameraBlurIntensity;
                intensity *= s.motionBlurStrength;   // Low = half the blur length
                if (blur.intensity.value != intensity) blur.intensity.value = intensity;
                // round 18: Camera + Objects gathers 8 samples (High) instead of 4: the trails are smooth ramps, not 4
                // ghost copies (a full-screen pass at the spectator's size; Camera keeps Low, its look unchanged)
                var quality = mb == (int)RecompSettings.MotionBlurMode.CameraAndObjects ? ObjectBlurQuality : MotionBlurQuality.Low;
                if (blur.quality.value != quality) blur.quality.value = quality;
                MotionBlurModeNow = $"{(blur.active ? blur.mode.value.ToString() : "off")} q {blur.quality.value} i {blur.intensity.value:0.##} c {blur.clamp.value:0.##}" +
                    (ObjectMotionActive ? (ObjectWorldMovers ? " + attached + world movers" : " + player-attached only") : "");
            }
            UpdateScopeView(s.depthOfField);
            if (dof != null)
            {
                dof.active = s.depthOfField && !(ScopeView && ScopeBlend >= 1f);
                float focal = Mathf.Lerp(DofFocalLength, ScopeFocalMin, ScopeBlend);
                if (dof.focalLength.value != focal) dof.focalLength.value = focal;
            }
            bool any = s.bloom || s.chromaticAberration || s.filmGrain || s.motionBlurMode != 0 || s.depthOfField;
            if (EffectsVolume.enabled != any) EffectsVolume.enabled = any;
            if (s.depthOfField) UpdateFocus();
            else { NearFocus = false; diopter = 1f / DofFarFocus; diopterVel = 0f; nearSince = farSince = -1f; FocusDistance = DofFarFocus; }
            PollPlayerHit(s);
        }

        // ---------------------------------------------------------------- focus
        // Center distance: a 15 mm sphere cast along the spectator's forward (all hits, nearest first), skipping hits
        // that start inside a collider, triggers (QueryTriggerInteraction.Ignore), transparent surfaces (renderer queue
        // >= 2500) and - while a held firearm is AIMED - the firearm's whole item (sights, optic, suppressor, magazine,
        // attachments: the compound / item root, RecompPlayerAttached.ItemRoot) and the player's own body (both hands and
        // their hitboxes - a two-handed hold's support hand - gloves, arms, rig, wearables): the focus then goes to what
        // is beyond the sights (far: a shooter's eye / a body cam does not focus on the rear sight).
        // Aimed (round 16, after a real-play misfire with a Modern1911 in the challenge range): a firearm held by either
        // hand (InteractionHand.HoldingInteractable -> FirearmBase; polled each frame), tested against the HEAD (the
        // player's real, unsmoothed eye pose, Player.Head) - not the smoothed spectator, which at Smoothness 50 (half-life
        // 0.125 s) lags a 90 deg/s head turn by ~16 deg, so round 9-15's test against the spectator (12 / 18 deg) dropped
        // out exactly while the player swung between targets. Aimed when the bore (Barrel.MuzzleTransform forward) is
        // within 25 deg of the head's forward (35 to stop: the eyes look along the sights, the head need not), the
        // muzzle is in front of the head within 1 m (arm's length), and the head center is within 10 cm of the bore line
        // (15 to stop: sights 2-3 cm above the bore, either eye 3.2 cm to the side, a canted cheek weld). Once aimed it
        // stays aimed for 0.4 s after the test fails while the gun is still held (a brief drop-out - a fast swing, a
        // recoil kick, a frame of tracking noise - does not rack). A gun held low pointing forward (bore line far from the
        // eye) and an inspected gun (bore across the view) are not aimed and rack as any near object. The game has no bow /
        // aimed thrown item; melee weapons and tools are not firearms.
        // Bare hands: a hit on a hand (its body hitbox PlayerBodyHitboxes/hand L|R, or a collider under Player.LeftHand / RightHand or the InteractionHand) that holds nothing needs a 600 ms
        // dwell instead of 120 ms (a hand crossing the view does not rack; one held up to look at does). The wrist menu
        // is a world-space UI without a physics collider the cast can hit (not verified), so it does not rack.
        // While aiming (blend over 0.15 s) the aperture closes to f/18 in the far state: the rear sight (0.25 m) gets a
        // 2.4 px CoC (barely blended), the front sight (0.4 m) 1.5 px (sharp): readable, never smeared.
        // Log: one "[Recomp] focus:" line when the focus racks near / far and when aiming starts / stops (at most 5 a
        // second), naming the collider and the aiming test values, so a session log explains any misfire.
        public const float AimEnterDeg = 25f, AimExitDeg = 35f, DofHandDwell = 0.6f, AimBlendTime = 0.15f;
        public const float AimHold = 0.4f, AimReach = 1.0f;
        public const float DofApertureAim = 18f;

        static readonly RaycastHit[] focusHits = new RaycastHit[16];

        // probe seams: a firearm to treat as held (the probe cannot drive a real grab and aim on the desktop rig), and a
        // call right before the focus cast (to place a test object that something else moves every frame)
        public static FirearmBase ProbeHeldOverride;
        public static Action ProbeBeforeFocus;

        public bool Aiming { get; private set; }
        public bool AimHolding { get; private set; }                 // aimed only through the 0.4 s hold this frame
        public bool AimFromHead { get; private set; }                // tested against Player.Head (else the spectator)
        public float AimAngle { get; private set; } = 180f;          // bore vs head forward (the best candidate)
        public float AimMuzzleDistance { get; private set; } = float.PositiveInfinity;
        public float SpectatorLagAngle { get; private set; }         // spectator forward vs head forward
        public FirearmBase AimedFirearm { get; private set; }
        public string AimCandidateName { get; private set; } = "";
        public float RawCenterDistance { get; private set; } = float.PositiveInfinity;
        public bool CenterIsBareHand { get; private set; }
        float aimBlend, aimBlendVel, aimTrueAt = -10f;

        static FirearmBase HeldFirearm(InteractionHand h)
        {
            var it = RecompPlayerAttached.Held(h);
            if (it == null) return null;
            // the FirearmBase can sit above or below the held Interactable (the G17's is on a child of the item root; a
            // gun with an affixed magazine / attachment is held through its compound "Affixment Root" above it)
            var f = it.GetComponentInParent<FirearmBase>();
            if (f == null) f = it.GetComponentInChildren<FirearmBase>();
            if (f == null) { var r = RecompPlayerAttached.ItemRoot(it); if (r != null) f = r.GetComponentInChildren<FirearmBase>(); }
            // (not through a root that is the Player: a holstered gun is not the one in the hand)
            if (f == null && it.transform.root.GetComponentInChildren<Player>() == null) f = it.transform.root.GetComponentInChildren<FirearmBase>();
            return f;
        }

        static Vector3 BoreForward(FirearmBase f, out Vector3 muzzle)
        {
            muzzle = f.transform.position;
            try
            {
                var barrels = f.GetBarrels();
                if (barrels != null && barrels.Length > 0 && barrels[0] != null && barrels[0].MuzzleTransform != null)
                {
                    muzzle = barrels[0].MuzzleTransform.position;
                    return barrels[0].MuzzleTransform.forward;
                }
            }
            catch (Exception) { }
            return f.transform.forward;
        }

        // the eye on the bore line (the sights sit a few cm above it): a gun held low but pointing forward is not aimed
        // (round 9: the showcase's low-held gun counted as aimed at 6 deg)
        public const float AimLineEnter = 0.10f, AimLineExit = 0.15f;
        public float AimLineDistance { get; private set; } = float.PositiveInfinity;
        Transform aimRoot, aimItemRoot;
        Rigidbody aimBody;

        void UpdateAiming(Transform cam, Player p, float now)
        {
            Transform eye = p != null && p.Head != null ? p.Head : cam;
            AimFromHead = eye != cam;
            SpectatorLagAngle = Vector3.Angle(cam.forward, eye.forward);
            FirearmBase best = null, diag = null;
            Interactable bestItem = null;
            float bestAngle = 180f, bestLine = float.PositiveInfinity, bestMuzzle = float.PositiveInfinity;
            float diagAngle = 180f, diagLine = float.PositiveInfinity, diagMuzzle = float.PositiveInfinity;
            void Consider(FirearmBase f, Interactable item)
            {
                if (f == null) return;
                var fwd = BoreForward(f, out var muzzle).normalized;
                var toMuzzle = muzzle - eye.position;
                float a = Vector3.Angle(fwd, eye.forward);
                float line = Vector3.Cross(eye.position - muzzle, fwd).magnitude;
                float dist = toMuzzle.magnitude;
                bool keep = Aiming && f == AimedFirearm;
                bool ok = Vector3.Dot(toMuzzle, eye.forward) > 0f && Vector3.Dot(toMuzzle, fwd) > 0f && dist <= AimReach
                          && line <= (keep ? AimLineExit : AimLineEnter) && a <= (keep ? AimExitDeg : AimEnterDeg);
                if (ok && a < bestAngle) { best = f; bestItem = item; bestAngle = a; bestLine = line; bestMuzzle = dist; }
                if (a < diagAngle) { diag = f; diagAngle = a; diagLine = line; diagMuzzle = dist; }
            }
            Consider(ProbeHeldOverride, null);
            FirearmBase heldL = null, heldR = null;
            if (p != null)
            {
                heldL = HeldFirearm(p.LeftInteractionHand);
                heldR = HeldFirearm(p.RightInteractionHand);
                Consider(heldL, RecompPlayerAttached.Held(p.LeftInteractionHand));
                Consider(heldR, RecompPlayerAttached.Held(p.RightInteractionHand));
            }
            if (best != null)
            {
                aimTrueAt = now;
                Aiming = true;
                AimHolding = false;
                if (AimedFirearm != best || bestItem != null) aimItemRoot = bestItem != null ? RecompPlayerAttached.ItemRoot(bestItem) : null;
                AimedFirearm = best;
                AimAngle = bestAngle; AimLineDistance = bestLine; AimMuzzleDistance = bestMuzzle;
            }
            else
            {
                bool stillHeld = AimedFirearm != null && (AimedFirearm == ProbeHeldOverride || AimedFirearm == heldL || AimedFirearm == heldR);
                bool hold = Aiming && stillHeld && now - aimTrueAt < AimHold;
                Aiming = hold;
                AimHolding = hold;
                if (!hold) { AimedFirearm = null; aimItemRoot = null; }
                AimAngle = diagAngle; AimLineDistance = diagLine; AimMuzzleDistance = diagMuzzle;
            }
            AimCandidateName = (best != null ? best : diag) != null ? (best != null ? best : diag).name : "";
            // the whole item (the FirearmBase may sit below the item's root; attachments, optics, magazine under it) and its body
            aimRoot = null;
            aimBody = null;
            if (AimedFirearm != null)
            {
                var r = AimedFirearm.transform;
                while (r.parent != null && (r.parent.GetComponent<Interactable>() != null || r.parent.GetComponent<FirearmBase>() != null || r.parent.GetComponent<Rigidbody>() != null)
                       && r.parent.GetComponent<Player>() == null && r.parent.GetComponent<InteractionHand>() == null) r = r.parent;
                aimRoot = r;
                aimBody = AimedFirearm.GetComponentInParent<Rigidbody>();
            }
        }

        // the focus log (rate-limited)
        float focusLogAt = -10f;
        int focusLogSuppressed;

        void LogFocus(string what)
        {
            float now = Time.realtimeSinceStartup;
            if (now - focusLogAt < 0.2f) { focusLogSuppressed++; return; }
            focusLogAt = now;
            string aim = $"aiming {Aiming}{(AimHolding ? " (hold)" : "")}: '{AimCandidateName}' bore {AimAngle:0.0} deg from the {(AimFromHead ? "head" : "spectator")} (25/35), " +
                         $"eye {AimLineDistance * 100f:0.0} cm off the bore line (10/15), muzzle {AimMuzzleDistance:0.00} m (<= {AimReach:0.#}), last aimed {Mathf.Min(99f, now - aimTrueAt):0.00} s ago; spectator {SpectatorLagAngle:0.0} deg off the head";
            Debug.Log($"[Recomp] focus: {what} | {aim}" + (focusLogSuppressed > 0 ? $" (+{focusLogSuppressed} lines suppressed)" : ""));
            focusLogSuppressed = 0;
        }

        // the last center hit (diagnostics: what focus is on)
        public string CenterHitName { get; private set; } = "";

        static string PathOf(Transform t)
        {
            var parts = new List<string>();
            for (int i = 0; t != null && i < 6; t = t.parent, i++) parts.Add(t.name);
            parts.Reverse();
            return string.Join("/", parts);
        }

        static bool Under(Collider c, Transform root) => root != null && c.transform.IsChildOf(root);

        public const float CameraBlurIntensity = 0.3f, ObjectBlurIntensity = 0.5f;
        // trails (round 18): object motion clamped to 0.12 of the frame height per frame (a trail of at most +-0.06 of
        // the height at intensity 0.5); High quality gather in Camera + Objects
        public const float ObjectMaxMotion = 0.12f;
        public const MotionBlurQuality ObjectBlurQuality = MotionBlurQuality.High;

        // 1 = a left-hand body hitbox, 2 = right, 0 = not a hand hitbox
        static int HitboxHand(Collider c)
        {
            var t = c.transform;
            for (var x = t; x != null; x = x.parent)
            {
                if (x.name != "PlayerBodyHitboxes") continue;
                string n = t.name.ToLowerInvariant();
                if (n.StartsWith("hand")) return n.EndsWith("l") ? 1 : n.EndsWith("r") ? 2 : 0;
                return 0;
            }
            return 0;
        }

        // colliders nobody sees: the player's body hitboxes (Player/Playspace/PlayerBodyHitboxes/..., round 10: focus went
        // to 'hand R' at 0.26 m), trigger-less helper volumes; anything with no renderer on it, above or below it
        static bool Invisible(Collider c)
        {
            for (var t = c.transform; t != null; t = t.parent)
                if (t.name == "PlayerBodyHitboxes") return true;
            if (c.GetComponent<Renderer>() != null || c.GetComponentInParent<Renderer>() != null || c.GetComponentInChildren<Renderer>() != null) return false;
            // a collider of an item whose meshes are siblings (the G17: colliders and models under the item's body;
            // round 12 skipped it and side-on inspection no longer racked, recomp11 D8)
            var body = c.attachedRigidbody;
            if (body != null && body.GetComponentInChildren<Renderer>() != null) return false;
            var item = c.GetComponentInParent<Interactable>();
            if (item != null && item.GetComponentInChildren<Renderer>() != null) return false;
            return true;
        }

        static bool Transparent(Collider c)
        {
            var r = c.GetComponent<Renderer>();
            if (r == null) r = c.GetComponentInParent<Renderer>();
            var m = r != null ? r.sharedMaterial : null;
            return m != null && m.renderQueue >= 2500;
        }

        // focus: center distance (sphere cast with the rules above), dwell with hysteresis, smooth rack in diopters
        void UpdateFocus()
        {
            var cam = spec != null ? spec.Camera : null;
            if (cam == null) return;
            float now = Time.realtimeSinceStartup;
            var t = cam.transform;
            try { ProbeBeforeFocus?.Invoke(); } catch (Exception) { }
            Player p = null;
            try { p = Singleton<Player>.I; } catch (Exception) { }
            bool wasAiming = Aiming, wasNear = NearFocus;
            UpdateAiming(t, p, now);
            Transform lh = p != null ? p.LeftHand : null, rh = p != null ? p.RightHand : null;
            Transform lih = p != null && p.LeftInteractionHand != null ? p.LeftInteractionHand.transform : null;
            Transform rih = p != null && p.RightInteractionHand != null ? p.RightInteractionHand.transform : null;
            int mask = cam.cullingMask & ~DofIgnoreLayers;
            int n = Physics.SphereCastNonAlloc(t.position, DofProbeRadius, t.forward, focusHits, 50f, mask, QueryTriggerInteraction.Ignore);
            Array.Sort(focusHits, 0, n, HitDistance);   // IComparer
            float center = float.PositiveInfinity, raw = float.PositiveInfinity;
            bool bareHand = false;
            for (int i = 0; i < n; i++)
            {
                var h = focusHits[i];
                var c = h.collider;
                if (c == null || h.distance <= 0f) continue;   // started inside it (the player's own capsules, the head)
                // the hands are found through their body hitboxes (Player/Playspace/PlayerBodyHitboxes/hand L|R, the
                // colliders a cast meets on a hand); every other hitbox is invisible and skipped
                int hitboxHand = HitboxHand(c);
                if (hitboxHand == 0 && (Transparent(c) || Invisible(c))) continue;
                if (raw == float.PositiveInfinity) raw = h.distance + DofProbeRadius;
                bool leftHand = hitboxHand == 1 || Under(c, lh) || Under(c, lih);
                bool rightHand = hitboxHand == 2 || Under(c, rh) || Under(c, rih);
                if (Aiming && AimedFirearm != null)
                {
                    // the aimed gun and everything of the player's own body (both hands / gloves, arms, the rig,
                    // wearables under the Player) are looked through, not at
                    if (Under(c, aimRoot) || Under(c, aimItemRoot) || Under(c, AimedFirearm.transform) || (aimBody != null && c.attachedRigidbody == aimBody)) continue;
                    if (leftHand || rightHand || (p != null && Under(c, p.transform))) continue;
                }
                CenterHitName = PathOf(c.transform);
                center = h.distance + DofProbeRadius;
                bareHand = (leftHand && !(p != null && p.LeftInteractionHand != null && p.LeftInteractionHand.IsHoldingSomething))
                        || (rightHand && !(p != null && p.RightInteractionHand != null && p.RightInteractionHand.IsHoldingSomething));
                break;
            }
            if (center == float.PositiveInfinity) CenterHitName = "";
            RawCenterDistance = raw;
            CenterIsBareHand = bareHand;
            CenterDistance = center < float.PositiveInfinity ? Mathf.Max(DofMinFocus, center) : float.PositiveInfinity;
            float dwellIn = bareHand ? DofHandDwell : DofDwellIn;
            if (!NearFocus)
            {
                if (CenterDistance < DofNearEnter) { if (nearSince < 0f) nearSince = now; if (now - nearSince >= dwellIn) { NearFocus = true; farSince = -1f; } }
                else nearSince = -1f;
            }
            else
            {
                if (CenterDistance > DofNearExit) { if (farSince < 0f) farSince = now; if (now - farSince >= DofDwellOut) { NearFocus = false; nearSince = -1f; } }
                else farSince = -1f;
            }
            if (NearFocus != wasNear)
                LogFocus(NearFocus ? $"rack NEAR {CenterDistance:0.00} m on '{CenterHitName}'{(bareHand ? " (bare hand)" : "")}, cast raw {RawCenterDistance:0.00} m"
                                   : $"rack FAR, center {(float.IsInfinity(CenterDistance) ? "nothing within 50 m" : $"{CenterDistance:0.00} m on '{CenterHitName}'")}");
            else if (Aiming != wasAiming)
                LogFocus(Aiming ? $"aiming starts, center {CenterDistance:0.00} m on '{CenterHitName}'" : $"aiming stops, cast raw {RawCenterDistance:0.00} m, center {CenterDistance:0.00} m on '{CenterHitName}'");
            float target = NearFocus ? 1f / Mathf.Clamp(Mathf.Min(CenterDistance, DofNearExit), DofMinFocus, DofFarFocus) : 1f / DofFarFocus;
            float dt = Mathf.Max(1e-4f, Time.unscaledDeltaTime);
            diopter = Mathf.SmoothDamp(diopter, target, ref diopterVel, DofRackSmooth, Mathf.Infinity, dt);
            FocusDistance = 1f / Mathf.Max(diopter, 1e-3f);
            aimBlend = Mathf.SmoothDamp(aimBlend, Aiming && !NearFocus ? 1f : 0f, ref aimBlendVel, AimBlendTime * 0.3f, Mathf.Infinity, dt);
            // aperture: f/8 at far focus, up to f/11 at 0.4 m (far background ~3 px radius); aiming (far): f/18
            float k = Mathf.Clamp01((diopter - 1f / DofFarFocus) / (1f / 0.4f - 1f / DofFarFocus));
            dof.focusDistance.value = FocusDistance;
            dof.aperture.value = Mathf.Lerp(Mathf.Lerp(DofApertureFar, DofApertureNear, k), DofApertureAim, aimBlend);
        }

        static readonly IComparer<RaycastHit> HitDistance = Comparer<RaycastHit>.Create((a, b) => a.distance.CompareTo(b.distance));

        // ---------------------------------------------------------------- scope view (see the header)
        public const float ScopeOffHold = 0.25f, ScopeBlendTime = 0.15f, ScopeFocalMin = 1f;
        public static bool ProbeNoScopeDofOff;                       // -porttest-no-scope-dof-off: the before run
        public bool ScopeView { get; private set; }                  // a scope renders its picture (with the hold)
        public float ScopeBlend { get; private set; }                // 0 = depth of field as set, 1 = off
        public string ScopeViewName { get; private set; } = "";
        float scopeSeenAt = -10f, scopeBlendVel;

        // the game's own list of enabled scopes (Scope.OnEnable / OnDisable) and its rendering flag (set each LateUpdate
        // by Scope_ScopeCamera for the one scope the head looks through): no search, no allocation
        static Scope RenderingScope()
        {
            var list = Scope.scopes;
            if (list == null) return null;
            for (int i = 0; i < list.Count; i++)
            {
                var sc = list[i];
                if (sc != null && sc.IsRendering) return sc;
            }
            return null;
        }

        void UpdateScopeView(bool dofOn)
        {
            float now = Time.realtimeSinceStartup;
            bool watch = dofOn && !ProbeNoScopeDofOff;
            Scope sc = null;
            try { if (watch) sc = RenderingScope(); } catch (Exception) { }
            bool was = ScopeView;
            if (sc != null)
            {
                scopeSeenAt = now;
                if (!was) ScopeViewName = sc.name;
                ScopeView = true;
            }
            else if (ScopeView && (!watch || now - scopeSeenAt >= ScopeOffHold)) ScopeView = false;
            if (!dofOn) { ScopeBlend = 0f; scopeBlendVel = 0f; }
            else
            {
                float dt = Mathf.Max(1e-4f, Time.unscaledDeltaTime);
                float b = Mathf.SmoothDamp(ScopeBlend, ScopeView ? 1f : 0f, ref scopeBlendVel, ScopeBlendTime * 0.3f, Mathf.Infinity, dt);
                if (ScopeView && b > 0.99f) { b = 1f; scopeBlendVel = 0f; }
                else if (!ScopeView && b < 0.01f) { b = 0f; scopeBlendVel = 0f; }
                ScopeBlend = b;
            }
            if (ScopeView != was && dofOn)
                LogFocus(ScopeView ? $"scope view: depth of field off while '{ScopeViewName}' shows its picture" : $"scope view ends: depth of field back ('{ScopeViewName}')");
        }

        // the Bokeh CoC (normalized, URP) and its radius in pixels for a source of the given height
        public float CocAt(float depth, out float aperture)
        {
            aperture = dof != null ? dof.aperture.value : DofApertureFar;
            float f = (dof != null ? dof.focalLength.value : DofFocalLength), P = dof != null ? dof.focusDistance.value : DofFarFocus;
            float F = f / 1000f, A = f / aperture;
            float maxCoC = A * F / (P - F);
            return Mathf.Clamp((1f - P / depth) * maxCoC, -1f, 1f);
        }

        public static float KernelPixels(int sourceHeight) => Mathf.Min(0.05f, 14f / Mathf.Max(1, sourceHeight)) * sourceHeight;

        // ---------------------------------------------------------------- Motion Blur "Camera + Objects" (RecompObjectMotion)

        RecompObjectMotionPass objectPass;
        readonly RecompObjectMotionCounter objectCounter = new RecompObjectMotionCounter();
        public static bool ObjectMotionActive { get; private set; }
        // probe: "Camera" as before round 16 (URP CameraOnly, no object pass), for a before / after comparison
        public static bool ProbeLegacyCamera;
        public static bool ObjectWorldMovers { get; private set; }        // "Camera + Objects": world movers drawn too
        public static int ObjectPassWorldMovers { get; private set; }     // this frame
        public static int ObjectPassSweepCopies { get; private set; }     // this frame: trail copies (each drawn per sub-mesh)
        public static int ObjectPassAttached { get; private set; }        // this frame: player-attached draws
        public static int ObjectPassAttachedSkinned { get; private set; }
        public static int ObjectPassAttachedCanvas { get; private set; }
        public static bool IsPlayerAttached(Renderer r) => Instance != null && Instance.objectCounter.IsAttached(r);
        // the spectator volume's MotionBlur state as set this frame (probe)
        public static string MotionBlurModeNow { get; private set; } = "";

        // probe seam: called once per rendered frame right before the mover sample (moves a test object in step with it)
        public static Action ProbeBeforeSample;
        public static int ObjectPassEnqueued { get; private set; }
        public static int ObjectPassRenderers { get; private set; }      // renderers drawn this frame (estimate)
        public static float ObjectPassRenderersAvg { get; private set; }  // over the last second
        public static int ObjectPassRenderersMax { get; private set; }
        public static string ObjectMaterialSource { get; private set; } = "";
        float objSecondStart = -1f, objSum;
        int objFrames, objMax;

        void UpdateObjectMotion(bool on, bool worldMovers)
        {
            if (on && objectPass == null)
            {
                var m = RecompObjectMotionPass.LoadMaterial(out var src);
                ObjectMaterialSource = src;
                if (m != null) objectPass = new RecompObjectMotionPass(m, objectCounter);
                Debug.Log($"[Recomp] object motion blur: override material {src}" + (m == null ? " - not available, both modes are URP CameraOnly (held items get the camera streak)" : ""));
            }
            ObjectMotionActive = on && objectPass != null;
            ObjectWorldMovers = ObjectMotionActive && worldMovers;
            if (!ObjectMotionActive)
            {
                if (objectCounter.Candidates > 0 || objectCounter.AttachedCount > 0) objectCounter.Clear();
                ObjectPassRenderers = ObjectPassSweepCopies = ObjectPassWorldMovers = ObjectPassAttached = ObjectPassAttachedSkinned = ObjectPassAttachedCanvas = 0;
                objSecondStart = -1f;
                return;
            }
            // sampled once per rendered frame, at the spectator's first beginContextRendering (after Update, LateUpdate,
            // physics interpolation and onBeforeRender poses, before any camera renders), against the matrices of the
            // previous frame's sample: a rigidbody moved in FixedUpdate (interpolated) or a gun moved by the hand counts
            // on every rendered frame it moved
            try { ProbeBeforeSample?.Invoke(); } catch (Exception) { }
            objectCounter.SweepCamera = spec != null ? spec.Camera : null;
            objectCounter.SweepScale = worldMovers && objectPass.SweepAvailable ? ObjectBlurIntensity * RecompSettings.Current.motionBlurStrength : 0f;
            objectCounter.MaxMotion = ObjectMaxMotion;
            objectCounter.Sample(spec != null && spec.Camera != null ? spec.Camera.cullingMask : ~0, worldMovers);
            ObjectPassSweepCopies = objectCounter.SweepCopies;
            ObjectPassRenderers = objectCounter.Moving;
            ObjectPassWorldMovers = objectCounter.WorldMovers;
            ObjectPassAttached = objectCounter.AttachedDrawn;
            ObjectPassAttachedSkinned = objectCounter.AttachedSkinnedDrawn;
            ObjectPassAttachedCanvas = objectCounter.AttachedCanvasDrawn;
            float now = Time.realtimeSinceStartup;
            if (objSecondStart < 0f) { objSecondStart = now; objSum = 0f; objFrames = 0; objMax = 0; }
            objSum += ObjectPassRenderers; objFrames++; objMax = Mathf.Max(objMax, ObjectPassRenderers);
            if (now - objSecondStart >= 1f)
            {
                ObjectPassRenderersAvg = objFrames > 0 ? objSum / objFrames : 0f;
                ObjectPassRenderersMax = objMax;
                // once a second: only in Play (Debug), where it goes to the debug log (it filled the mods console otherwise)
                if (RecompDebugLog.Active)
                Debug.Log($"[Recomp] object motion blur ({(worldMovers ? "Camera + Objects" : "Camera")}): {ObjectPassRenderersAvg:0.0} draws/frame (max {objMax}); now {ObjectPassAttached} player-attached " +
                          $"({ObjectPassAttachedSkinned} skinned, {ObjectPassAttachedCanvas} UI) of {objectCounter.AttachedCount} under {objectCounter.AttachedRoots} roots, {ObjectPassWorldMovers} world movers of {objectCounter.Candidates} candidates " +
                          $"({objectCounter.Skinned} unattached skinned, not drawn); trails: {ObjectPassSweepCopies} copies now, last frame {RecompObjectMotionPass.LastSweepDraws} sweep draws" +
                          $"{(objectPass.SweepAvailable ? "" : " (no sweep pass: no trails)")}{(RecompObjectMotionPass.SweepSkippedTaa ? " (TAA on: no trails)" : "")}; pass recorded {objectPass.Recorded}, no target {objectPass.SkippedNoTarget}");
                objSecondStart = now; objSum = 0f; objFrames = 0; objMax = 0;
            }
        }

        // ---------------------------------------------------------------- screen effects (spectator only)

        static readonly (string type, string[] fields)[] EffectVolumeFields =
        {
            ("Footlong.PlayerRadiationReceiver", new[] { "pfx" }),
            ("Footlong.SecuritySystem", new[] { "pfx" }),
            ("Footlong.GravityStormWeather", new[] { "increasePFX", "decreasePFX" }),
            ("Footlong.TimeStormWeather", new[] { "slowdownVFX", "speedupVFX" }),
        };

        readonly List<Renderer> irisRenderers = new List<Renderer>();
        // the locomotion comfort vignette (Player._vignette): never in the spectator picture, whatever Screen Effects
        // says (user decision 2026-12-08). The hit "mustard" vignette (PlayerHitVFXController.Vignette) follows the toggle.
        readonly List<Renderer> comfortRenderers = new List<Renderer>();
        public IReadOnlyList<Renderer> ComfortRenderers => comfortRenderers;
        readonly List<Volume> effectVolumes = new List<Volume>();
        float targetsAt = -10f;
        int targetsScene = -1;
        readonly List<(Renderer r, bool off)> hiddenRenderers = new List<(Renderer, bool)>();
        readonly List<(Volume v, float w)> zeroedVolumes = new List<(Volume, float)>();

        public IReadOnlyList<Renderer> IrisRenderers => irisRenderers;
        public IReadOnlyList<Volume> EffectVolumes => effectVolumes;

        public void RefreshTargets()
        {
            targetsAt = Time.realtimeSinceStartup;
            targetsScene = UnityEngine.SceneManagement.SceneManager.sceneCount;
            irisRenderers.Clear();
            comfortRenderers.Clear();
            effectVolumes.Clear();
            const BindingFlags f = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
            var irisField = typeof(TunnelingVignette).GetField("_IrisMesh", f);
            foreach (var tv in FindObjectsByType<TunnelingVignette>(FindObjectsInactive.Include, FindObjectsSortMode.None))
                if (irisField?.GetValue(tv) is Renderer r && r != null && !irisRenderers.Contains(r)) irisRenderers.Add(r);
            var comfortField = typeof(Player).GetField("_vignette", f);
            foreach (var pl in FindObjectsByType<Player>(FindObjectsInactive.Include, FindObjectsSortMode.None))
                if (comfortField?.GetValue(pl) is TunnelingVignette ctv && ctv != null && irisField?.GetValue(ctv) is Renderer cr && cr != null)
                {
                    if (!comfortRenderers.Contains(cr)) comfortRenderers.Add(cr);
                    irisRenderers.Remove(cr);
                }
            var asm = typeof(Player).Assembly;
            foreach (var (typeName, fields) in EffectVolumeFields)
            {
                var t = asm.GetType(typeName);
                if (t == null) continue;
                foreach (var o in FindObjectsByType(t, FindObjectsInactive.Include, FindObjectsSortMode.None))
                    foreach (var name in fields)
                        if (t.GetField(name, f)?.GetValue(o) is Volume v && v != null && !effectVolumes.Contains(v)) effectVolumes.Add(v);
            }
            foreach (var v in FindObjectsByType<Volume>(FindObjectsInactive.Include, FindObjectsSortMode.None))
            {
                if (v == null || v == EffectsVolume || v.GetComponent<ViewFade>() != null) continue;
                if (v.gameObject.name.IndexOf("PFX", StringComparison.OrdinalIgnoreCase) >= 0 && !effectVolumes.Contains(v)) effectVolumes.Add(v);
            }
        }

        void OnBeginCamera(ScriptableRenderContext ctx, Camera cam)
        {
            if (spec == null || cam != spec.Camera) return;
            if (ObjectMotionActive && objectPass != null && spec.Camera.TryGetComponent(out UniversalAdditionalCameraData ocd) && ocd.scriptableRenderer != null)
            {
                ocd.scriptableRenderer.EnqueuePass(objectPass);
                ObjectPassEnqueued++;
            }
            if (Time.realtimeSinceStartup - targetsAt > 2f || targetsScene != UnityEngine.SceneManagement.SceneManager.sceneCount) RefreshTargets();
            RestoreScreenFx();
            foreach (var r in comfortRenderers)
            {
                if (r == null) continue;
                hiddenRenderers.Add((r, r.forceRenderingOff));
                r.forceRenderingOff = true;
            }
            if (RecompSettings.Current.screenEffects) return;
            foreach (var r in irisRenderers)
            {
                if (r == null) continue;
                hiddenRenderers.Add((r, r.forceRenderingOff));
                r.forceRenderingOff = true;
            }
            foreach (var v in effectVolumes)
            {
                if (v == null) continue;
                zeroedVolumes.Add((v, v.weight));
                v.weight = 0f;
            }
            ScreenFxHiddenRenders++;
        }

        void OnEndCamera(ScriptableRenderContext ctx, Camera cam)
        {
            if (spec != null && cam == spec.Camera) RestoreScreenFx();
        }

        void RestoreScreenFx()
        {
            foreach (var (r, off) in hiddenRenderers) if (r != null) r.forceRenderingOff = off;
            foreach (var (v, w) in zeroedVolumes) if (v != null) v.weight = w;
            hiddenRenderers.Clear();
            zeroedVolumes.Clear();
        }

        // ---------------------------------------------------------------- camera shake

        struct Impulse
        {
            public float t0, rot, pos, phase;
            public Vector3 rotDir, posDir;
        }

        static readonly List<Impulse> impulses = new List<Impulse>();
        static System.Random rng = new System.Random();

        // probe: a fixed seed makes the next impulses repeatable
        public static void SeedRandom(int seed) => rng = new System.Random(seed);

        public static bool ShakeEnabled => RecompSettings.Current.spectator && RecompSettings.Current.cameraShake && Instance != null;

        // 1 = Low (the constants above), 2 = High (twice them: amplitudes and clamp)
        public static float ShakeStrength => RecompSettings.Current.cameraShakeStrength >= 1.5f ? 2f : 1f;

        static float Falloff(float d, float full, float cut)
        {
            if (d <= full) return 1f;
            if (d >= cut) return 0f;
            float x = (cut - d) / (cut - full);
            return x * x;
        }

        static float Rand(float a, float b) => a + (float)rng.NextDouble() * (b - a);

        static void Add(float amp, float rot, float pos)
        {
            if (amp <= 0f) return;
            amp *= ShakeStrength;
            impulses.Add(new Impulse
            {
                t0 = Time.realtimeSinceStartup,
                rot = amp * rot,
                pos = amp * pos,
                phase = Rand(-0.3f, 0.3f),
                rotDir = new Vector3(-Rand(0.7f, 1.0f), Rand(-0.35f, 0.35f), Rand(-0.25f, 0.25f)),
                posDir = new Vector3(Rand(-0.3f, 0.3f), Rand(0.2f, 0.5f), -Rand(0.6f, 1.0f)),
            });
            if (impulses.Count > 32) impulses.RemoveAt(0);
        }

        static float DistanceToSpectator(Vector3 p)
        {
            var s = RecompSpectatorCamera.Instance;
            return s != null ? Vector3.Distance(p, s.transform.position) : float.PositiveInfinity;
        }

        public static float LastEventAmplitude { get; private set; }

        static void OnShot(Vector3 position, UnityEngine.Object source)
        {
            ShotsSeen++;
            if (!ShakeEnabled || Time.timeScale == 0f) return;
            float a = Falloff(DistanceToSpectator(position), ShotFull, ShotCut);
            LastEventAmplitude = a;
            Add(a, ShotRot, ShotPos);
        }

        static void OnExplosion(Vector3 position, UnityEngine.Object source)
        {
            ExplosionsSeen++;
            if (!ShakeEnabled || Time.timeScale == 0f) return;
            float a = Falloff(DistanceToSpectator(position), BlastFull, BlastCut);
            LastEventAmplitude = a;
            Add(a, BlastRot, BlastPos);
        }

        Player hitPlayer;
        float lastHealth = -1f;

        internal void PollPlayerHit(RecompSettings s)
        {
            Player p = null;
            try { p = Singleton<Player>.I; } catch (Exception) { }
            if (p == null) { hitPlayer = null; return; }
            float h = p.CurrentHealth;
            if (p == hitPlayer && h < lastHealth - 1e-4f && h > 0f)
            {
                HitsSeen++;
                if (ShakeEnabled && Time.timeScale != 0f) { LastEventAmplitude = HitAmp; Add(HitAmp, HitRot, HitPos); }
            }
            hitPlayer = p;
            lastHealth = h;
        }

        // the shake offset now: rotation (euler degrees, camera local) and translation (meters, camera local)
        public static bool Offset(out Vector3 euler, out Vector3 pos)
        {
            euler = Vector3.zero;
            pos = Vector3.zero;
            float now = Time.realtimeSinceStartup;
            for (int i = impulses.Count - 1; i >= 0; i--)
            {
                var k = impulses[i];
                float age = now - k.t0;
                if (age >= ShakeLife || age < 0f) { impulses.RemoveAt(i); continue; }
                float env = Mathf.Exp(-age / ShakeTau) * (1f - age / ShakeLife);
                float osc = Mathf.Cos(2f * Mathf.PI * ShakeFreq * age + k.phase);
                euler += k.rotDir * (k.rot * env * osc);
                pos += k.posDir * (k.pos * env * osc);
            }
            if (impulses.Count == 0) return false;
            float clampRot = ClampRot * ShakeStrength, clampPos = ClampPos * ShakeStrength;
            euler = new Vector3(Mathf.Clamp(euler.x, -clampRot, clampRot), Mathf.Clamp(euler.y, -clampRot, clampRot), Mathf.Clamp(euler.z, -clampRot, clampRot));
            if (pos.magnitude > clampPos) pos = pos.normalized * clampPos;
            return true;
        }

        public static int ActiveImpulses => impulses.Count;

        public static void ClearShake() => impulses.Clear();
    }
}
