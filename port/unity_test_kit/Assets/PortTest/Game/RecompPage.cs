using System;
using System.Collections.Generic;
using System.Reflection;
using Footlong.VendOS.UI;
using UnityEngine;
using UnityEngine.UI;
using ConfiguRApp = Footlong.VendOS.ConfiguR.ConfiguR;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400) - NOT recovered code: the "Recomp" page of the VendOS Configure app (PC
    // settings), the last entry of its page list.
    //
    // Built when the game builds its own pages: ConfiguR raises PortPagesRequested (#400) after its last category tab
    // and row exist. The tab is ConfiguR's own `_tabButton` prefab (PortAddPage), the rows are its own row prefabs
    // (PortAddRow) set up through the widgets' own API exactly as DoInitialize does for a game setting:
    //   Spectator Camera  VendOSToggle      ("Off" / "On", like every Bool setting)
    //   Smoothness        FreeVendOSSlider  0..100 (integer display)              - only while the spectator camera is on
    //   FOV               FreeVendOSSlider  50..120 vertical degrees              - only while the spectator camera is on
    //   Eye               FixedVendOSSlider Left Eye / Centered / Right Eye       - only while the spectator camera is on
    //   Lens              FixedVendOSSlider Rectilinear / Barrel                  - only while the spectator camera is on
    //   Barrel Strength   FreeVendOSSlider  0..100 (default 40)                   - only with the spectator camera on, Lens Barrel
    //   Spectator Preview VendOSToggle      Off / On (not saved; RecompPreview)    - only while the spectator camera is on
    //   Mirror Eye        FixedVendOSSlider Left Eye / Right Eye                  - only while the spectator camera is off
    //   Window Mode       FixedVendOSSlider Full Screen / Borderless Windowed / Windowed
    //   Resolution        FreeVendOSSlider  steps through every distinct size from Screen.resolutions - Full Screen only
    //   Refresh Rate      FreeVendOSSlider  steps through every rate for that size                    - Full Screen only
    //   (whole-number steps 0..n-1; the slider's own value read-out above the track shows only the current entry,
    //   "2560 x 1440" / "144 Hz", instead of the index: one label per step did not fit, and the lists are long)
    // so fonts, colors, spacing, layout (the rows go into the same GridLayoutGroup), sounds and button reactions are
    // the game's. The game has no disabled-row state of its own (ConfiguR never makes a row non-interactable), so an
    // inapplicable row gets a CanvasGroup: not interactable (its Selectables show the prefab's own disabled tint and
    // ignore input), no raycasts (no hover sound), alpha 0.35.
    public static class RecompPage
    {
        public const string Key = "recomp";
        public const string Title = "RETUBED Desktop";
        public const string SpectatorKey = "recomp_spectator";
        public const string SpectatorTitle = "RETUBED Spectator";
        public const string GraphicsKey = "recomp_graphics";
        public const string GraphicsTitle = "RETUBED Graphics";
        public const string RowLodDistance = "LOD Distance";
        public const string RowRenderScale = "Render Scale";
        public const string RowAntiAliasing = "Anti-Aliasing";
        public const string RowAnisotropic = "Anisotropic Filtering";
        public const string RowTextureQuality = "Texture Quality";
        public const string RowFoveation = "Foveated Rendering";
        public const string RowFoveationEyes = "Foveation Follows Eyes";
        public const string RowHdrPrecision = "HDR Precision";
        public const string RowColorLut = "Color LUT";
        public const string RowMeshDetail = "Mesh Detail";
        public const string RowAdditionalLights = "Per-Object Lights";
        public const string RowSoftParticles = "Soft Particles";
        public const string RowRealtimeReflections = "RT Reflections";
        public const string RowReset = "Reset to Quest Defaults";
        public const string HapticsKey = "recomp_haptics";
        public const string HapticsTitle = "RETUBED Haptics";
        public const string RowMechanicalHaptics = "Weapon Haptics";
        public const string RowTriggerClicks = "Trigger Clicks";
        public const string RowHapticStrength = "Haptic Strength";
        public const string RowHapticRenderMode = "Haptic Mode";
        public const string RowHapticUpdateMode = "Haptic Rate";
        public const string RowFingerTracking = "Finger Tracking";
        public const string RowPhysicsRateCap = "Physics Rate";
        public const string RowPhysicsQuality = "Physics Quality";
        public const string RowPropCarry = "Prop Carry";
        public const string RowContactCompliance = "Contact Handling";
        public const string RowFastLoading = "Fast Loading";
        public const string RowJobWorkers = "Job Workers";
        public const string RowWeaponVfx = "Weapon VFX";
        public const string RowMuzzleLighting = "Muzzle Light";
        public static readonly string[] HapticsRowOrder = { RowMechanicalHaptics, RowTriggerClicks, RowHapticStrength, RowHapticRenderMode, RowHapticUpdateMode, RowFingerTracking, RowPhysicsRateCap, RowPhysicsQuality, RowPropCarry, RowContactCompliance, RowFastLoading, RowJobWorkers };
        public static readonly string[] FingerTrackingLabels = { "Off", "Auto", "Index" };
        public static readonly string[] PhysicsRateCapLabels = { "Display", "72 Hz", "90 Hz", "120 Hz" };
        public static readonly string[] PhysicsQualityLabels = RecompPhysics.SolverQualityLabels;
        public static readonly string[] PropCarryLabels = RecompPropCarry.ModeLabels;
        public static readonly string[] ContactComplianceLabels = RecompContactCompliance.ModeLabels;
        public static readonly string[] JobWorkerLabels = RecompLoadBooster.JobWorkerLabels;
        public static readonly string[] WeaponVfxLabels = RecompWeaponVfx.ModeLabels;
        public static readonly string[] MuzzleLightingLabels = RecompMuzzleLighting.ModeLabels;
        public const string Psvr2Key = "recomp_psvr2";
        public const string Psvr2Title = "RETUBED PSVR2 (Experimental)";
        public const string RowPsvr2Triggers = "Adaptive Triggers";
        public const string RowPsvr2TriggerStrength = "Trigger Strength";
        public const string RowPsvr2Rumble = "Headset Vibration";
        public const string RowPsvr2RumbleStrength = "Vibration Strength";
        public static readonly string[] Psvr2RowOrder = { RowPsvr2Triggers, RowPsvr2TriggerStrength, RowPsvr2Rumble, RowPsvr2RumbleStrength };
        public static readonly string[] GraphicsRowOrder = { RowLodDistance, RowRenderScale, RowAntiAliasing, RowAnisotropic, RowTextureQuality, RowFoveation, RowFoveationEyes,
            RowHdrPrecision, RowColorLut, RowMeshDetail, RowAdditionalLights, RowSoftParticles, RowRealtimeReflections, RowWeaponVfx, RowMuzzleLighting, RowReset };
        public const float DisabledAlpha = 0.35f;

        public const string RowSpectator = "Spectator Camera";
        public const string RowSmoothness = "Smoothness";
        public const string RowFov = "FOV";
        public const string RowEye = "Eye";
        public const string RowLens = "Lens";
        public const string RowBarrelStrength = "Barrel Strength";
        public const string RowPreview = "Spectator Preview";
        public const string RowMotionBlur = "Motion Blur";
        public const string RowBloom = "Bloom";
        public const string RowChromatic = "Chromatic Aberration";
        public const string RowFilmGrain = "Film Grain";
        public const string RowDepthOfField = "Depth of Field";
        public const string RowShake = "Camera Shake";
        public const string RowScreenEffects = "Screen Effects";
        public const string RowMirrorEye = "Mirror Eye";
        public const string RowWindowMode = "Window Mode";
        public const string RowResolution = "Resolution";
        public const string RowRefresh = "Refresh Rate";
        public const string RowVSync = "VSync";
        public const string RowFrameCap = "Frame Cap";
        public const string RowSpectatorResolution = "Render Res";
        public const string RowSpectatorMsaa = "Spectator AA";
        public static readonly string[] SpectatorMsaaLabels = { "Off", "2x", "Match VR" };
        // "Recomp" (window + mirror), "Recomp Spectator", then "Recomp Graphics" (last)
        public static readonly string[] RowOrder = { RowMirrorEye, RowWindowMode, RowResolution, RowRefresh, RowVSync };
        public static readonly string[] SpectatorRowOrder = { RowSpectator, RowSmoothness, RowFov, RowEye, RowLens, RowBarrelStrength, RowFrameCap, RowSpectatorResolution, RowSpectatorMsaa, RowPreview,
            RowMotionBlur, RowBloom, RowChromatic, RowFilmGrain, RowDepthOfField, RowShake, RowScreenEffects };

        public static readonly string[] EyeLabels = { "Left Eye", "Centered", "Right Eye" };
        // the eye shown while none is chosen is marked "(default)": Right (user, 2026-12-15; the build's own mirror showed
        // Left with OpenXR on the user's headset, boot_play_1208_112551.log: Default -> LeftEye). Where the provider does
        // not honor LeftEye / RightEye the build's own eye is marked, as before (RecompRuntime.DefaultMirrorEye)
        public static string[] MirrorEyeLabels => RecompRuntime.DefaultMirrorEye == (int)RecompSettings.MirrorEye.Right
            ? new[] { "Left Eye", "Right Eye (default)" } : new[] { "Left Eye (default)", "Right Eye" };
        public static readonly string[] LensLabels = { "Rectilinear", "Barrel" };
        public static readonly string[] MotionBlurLabels = { "Off", "Low", "High" };
        public static readonly string[] ShakeLabels = { "Off", "Low", "High" };
        public static readonly string[] WindowModeLabels = { "Full Screen", "Borderless Windowed", "Windowed" };

        const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;

        public sealed class Page
        {
            public string Key;
            public string RowKey;     // the tab the next rows go to (the Recomp page also fills the Recomp Spectator tab)
            public ConfiguRApp Owner;
            public Button Tab, SpectatorTab;
            public FixedVendOSSlider MotionBlur;
            public VendOSToggle Bloom, Chromatic, FilmGrain, DepthOfField, ScreenEffects;
            public FixedVendOSSlider Shake;
            public readonly List<string> SpectatorRows = new List<string>();
            public VendOSToggle Spectator;
            public FreeVendOSSlider Smoothness, Fov;
            public FixedVendOSSlider Eye, MirrorEye, WindowMode, Lens;
            public FreeVendOSSlider BarrelStrength;
            public VendOSToggle Preview;
            public FreeVendOSSlider Resolution, Refresh, FrameCap, SpectatorResolution;
            public FixedVendOSSlider SpectatorMsaa;
            public VendOSToggle VSync;
            public string[] FrameCapLabels, SpectatorResolutionLabels;
            public string[] ResolutionLabels, RefreshLabels;
            public List<Vector2Int> Sizes;
            public List<RefreshRate> Rates;
            public Vector2Int RatesSize;
            public readonly List<KeyValuePair<string, Component>> Rows = new List<KeyValuePair<string, Component>>();
            public readonly List<KeyValuePair<FreeVendOSSlider, Func<string[]>>> Steps = new List<KeyValuePair<FreeVendOSSlider, Func<string[]>>>();
            // Recomp Graphics page
            public FreeVendOSSlider RenderScale;
            public FixedVendOSSlider LodDistance, AntiAliasing;   // few options: per-option labels, as the game's rows
            public FixedVendOSSlider Anisotropic, TextureQuality, Foveation;
            public VendOSToggle FoveationEyes;
            public FixedVendOSSlider HdrPrecision, ColorLut, MeshDetail, AdditionalLights;
            public VendOSToggle SoftParticles, RealtimeReflections;
            public string[] HdrLabels, ColorLutLabels, MeshLodLabels, AdditionalLightLabels;
            public List<int> AdditionalLightOptions;
            // Recomp Haptics & Input page
            public VendOSToggle MechanicalHaptics, TriggerClicks, FastLoading;
            public FreeVendOSSlider HapticStrength;
            public FixedVendOSSlider HapticRenderMode, HapticUpdateMode, FingerTracking, PhysicsRateCap, PhysicsQuality, PropCarry, ContactCompliance, JobWorkers, WeaponVfx, MuzzleLighting;
            public string[] HapticStrengthLabels;
            public FreeVendOSSlider Psvr2TriggerStrength, Psvr2RumbleStrength;
            public Button Reset;
            public string[] LodLabels, RenderScaleLabels, MsaaLabels;
            public List<float> RenderScaleOptions;
            public List<int> MsaaOptions;

            public bool Alive => Owner != null && Tab != null;

            public Component Row(string name)
            {
                foreach (var kv in Rows) if (kv.Key == name) return kv.Value;
                return null;
            }
        }

        public static readonly List<Page> Pages = new List<Page>();

        static bool refreshing;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Install()
        {
            ConfiguRApp.PortPagesRequested -= Build;
            ConfiguRApp.PortPagesRequested += Build;
            RecompSettings.Changed -= RefreshAll;
            RecompSettings.Changed += RefreshAll;
            RecompPreview.StateChanged -= RefreshAll;
            RecompPreview.StateChanged += RefreshAll;
            RecompPsvr2.AvailabilityChanged -= EnsurePsvr2;
            RecompPsvr2.AvailabilityChanged += EnsurePsvr2;
        }

        public static Page For(ConfiguRApp c, string key = Key)
        {
            foreach (var p in Pages) if (p.Owner == c && p.Key == key && p.Alive) return p;
            return null;
        }

        public static Page GraphicsFor(ConfiguRApp c) => For(c, GraphicsKey);
        public static Page HapticsFor(ConfiguRApp c) => For(c, HapticsKey);

        static void Build(ConfiguRApp c)
        {
            Pages.RemoveAll(x => !x.Alive);
            if (For(c) != null) return;
            var p = new Page { Owner = c, Key = Key, RowKey = SpectatorKey };
            p.Tab = c.PortAddPage(Key, Title);
            p.SpectatorTab = c.PortAddPage(SpectatorKey, SpectatorTitle);

            // ---- Recomp Spectator tab
            p.Spectator = c.PortAddRow(SpectatorKey, c.PortTogglePrefab);
            p.Spectator.SetValues(RowSpectator, "Off", "On", () => RecompSettings.Current.spectator ? 1f : 0f);
            p.Spectator.OnChange.AddListener(on =>
            {
                var s = RecompSettings.Current;
                if (refreshing || s.spectator == on) return;
                s.spectator = on;
                RecompSettings.NotifyChanged(saveNow: true);
            });
            p.Rows.Add(new KeyValuePair<string, Component>(RowSpectator, p.Spectator));

            p.Smoothness = FreeRow(p, RowSmoothness, RecompSettings.SmoothnessMin, RecompSettings.SmoothnessMax,
                () => RecompSettings.Current.smoothness, v => RecompSettings.Current.smoothness = v);
            p.Fov = FreeRow(p, RowFov, RecompSettings.FovMin, RecompSettings.FovMax,
                () => RecompSettings.Current.fov, v => RecompSettings.Current.fov = v);

            p.Eye = FixedRow(p, RowEye, EyeLabels, () => RecompSettings.Current.eye, i =>
            {
                if (i == RecompSettings.Current.eye) return false;
                RecompSettings.Current.eye = i;
                return true;
            });
            p.Lens = FixedRow(p, RowLens, LensLabels, () => RecompSettings.Current.lens, i =>
            {
                if (i == RecompSettings.Current.lens) return false;
                RecompSettings.Current.lens = i;
                return true;
            });
            p.BarrelStrength = FreeRow(p, RowBarrelStrength, 0f, 100f,
                () => RecompSettings.Current.barrelStrength, v => RecompSettings.Current.barrelStrength = v);
            // Frame Cap: 30 .. 144 FPS / Unlimited (default 120): the most often the spectator picture is rendered
            p.FrameCapLabels = Array.ConvertAll(RecompSettings.FrameCapOptions, v => v > 0 ? v + " FPS" : "Unlimited");
            p.FrameCap = StepRow(p, RowFrameCap, () => p.FrameCapLabels, () => Math.Max(0, Array.IndexOf(RecompSettings.FrameCapOptions, RecompSettings.Current.spectatorFrameCap)), i =>
            {
                if (i < 0 || i >= RecompSettings.FrameCapOptions.Length || RecompSettings.FrameCapOptions[i] == RecompSettings.Current.spectatorFrameCap) return false;
                RecompSettings.Current.spectatorFrameCap = RecompSettings.FrameCapOptions[i];
                return true;
            });
            p.SpectatorResolutionLabels = Array.ConvertAll(RecompSettings.SpectatorResolutionOptions, v => v <= 0 ? "Native" : v == 2160 ? "4K" : v + "p");
            p.SpectatorResolution = StepRow(p, RowSpectatorResolution, () => p.SpectatorResolutionLabels, () => Math.Max(0, Array.IndexOf(RecompSettings.SpectatorResolutionOptions, RecompSettings.Current.spectatorResolution)), i =>
            {
                if (i < 0 || i >= RecompSettings.SpectatorResolutionOptions.Length || RecompSettings.SpectatorResolutionOptions[i] == RecompSettings.Current.spectatorResolution) return false;
                RecompSettings.Current.spectatorResolution = RecompSettings.SpectatorResolutionOptions[i];
                return true;
            });
            p.SpectatorMsaa = FixedRow(p, RowSpectatorMsaa, SpectatorMsaaLabels, () => Math.Max(0, Array.IndexOf(RecompSettings.SpectatorMsaaOptions, RecompSettings.Current.spectatorMsaa)), i =>
            {
                if (i < 0 || i >= RecompSettings.SpectatorMsaaOptions.Length || RecompSettings.SpectatorMsaaOptions[i] == RecompSettings.Current.spectatorMsaa) return false;
                RecompSettings.Current.spectatorMsaa = RecompSettings.SpectatorMsaaOptions[i];
                return true;
            });
            // Spectator Preview: not a setting (Off at boot, not saved; RecompPreview)
            p.Preview = c.PortAddRow(SpectatorKey, c.PortTogglePrefab);
            p.Preview.SetValues(RowPreview, "Off", "On", () => RecompPreview.On && RecompPreview.Instance != null && RecompPreview.Instance.Owner == p.Owner ? 1f : 0f);
            p.Preview.OnChange.AddListener(on =>
            {
                if (refreshing) return;
                RecompPreview.SetOn(on, p.Owner);
            });
            p.Rows.Add(new KeyValuePair<string, Component>(RowPreview, p.Preview));
            p.MotionBlur = FixedRow(p, RowMotionBlur, MotionBlurLabels, () => RecompSettings.Current.MotionBlurLevel, i =>
            {
                if (i == RecompSettings.Current.MotionBlurLevel) return false;
                RecompSettings.Current.MotionBlurLevel = i;
                return true;
            });
            p.Bloom = ToggleRow(p, RowBloom, () => RecompSettings.Current.bloom, v => RecompSettings.Current.bloom = v);
            p.Chromatic = ToggleRow(p, RowChromatic, () => RecompSettings.Current.chromaticAberration, v => RecompSettings.Current.chromaticAberration = v);
            p.FilmGrain = ToggleRow(p, RowFilmGrain, () => RecompSettings.Current.filmGrain, v => RecompSettings.Current.filmGrain = v);
            p.DepthOfField = ToggleRow(p, RowDepthOfField, () => RecompSettings.Current.depthOfField, v => RecompSettings.Current.depthOfField = v);
            p.Shake = FixedRow(p, RowShake, ShakeLabels, () => RecompSettings.Current.CameraShakeLevel, i =>
            {
                if (i == RecompSettings.Current.CameraShakeLevel) return false;
                RecompSettings.Current.CameraShakeLevel = i;
                return true;
            });
            p.ScreenEffects = ToggleRow(p, RowScreenEffects, () => RecompSettings.Current.screenEffects, v => RecompSettings.Current.screenEffects = v);
            foreach (var kv in p.Rows) p.SpectatorRows.Add(kv.Key);

            // ---- Recomp tab (window + mirror)
            p.RowKey = Key;
            // the default eye (RecompRuntime.DefaultMirrorEye) is shown until the user moves the slider (then the choice is
            // stored and applied)
            p.MirrorEye = FixedRow(p, RowMirrorEye, MirrorEyeLabels, () => RecompRuntime.DisplayedMirrorEye, i =>
            {
                if (i == RecompRuntime.DisplayedMirrorEye) return false;
                RecompSettings.Current.mirrorEye = i;
                return true;
            });
            p.WindowMode = FixedRow(p, RowWindowMode, WindowModeLabels, () => RecompSettings.Current.windowMode, i =>
            {
                if (i == RecompSettings.Current.windowMode) return false;
                RecompSettings.Current.windowMode = i;
                return true;
            });

            p.Sizes = RecompRuntime.FullScreenSizes();
            p.ResolutionLabels = SizeLabels(p.Sizes);
            p.Resolution = StepRow(p, RowResolution, () => p.ResolutionLabels, () => RecompRuntime.SelectedSizeIndex(p.Sizes), i =>
            {
                if (i < 0 || i >= p.Sizes.Count || i == RecompRuntime.SelectedSizeIndex(p.Sizes)) return false;
                RecompSettings.Current.width = p.Sizes[i].x;
                RecompSettings.Current.height = p.Sizes[i].y;
                return true;
            });
            p.RatesSize = p.Sizes[RecompRuntime.SelectedSizeIndex(p.Sizes)];
            p.Rates = RecompRuntime.RatesFor(p.RatesSize);
            p.RefreshLabels = RecompRuntime.RateLabels(p.Rates);
            p.Refresh = StepRow(p, RowRefresh, () => p.RefreshLabels, () => RecompRuntime.SelectedRateIndex(p.Rates), i =>
            {
                if (i < 0 || i >= p.Rates.Count || i == RecompRuntime.SelectedRateIndex(p.Rates)) return false;
                RecompSettings.Current.refreshNumerator = (int)p.Rates[i].numerator;
                RecompSettings.Current.refreshDenominator = (int)p.Rates[i].denominator;
                return true;
            });
            p.VSync = ToggleRow(p, RowVSync, () => RecompSettings.Current.vsync, v => RecompSettings.Current.vsync = v);

            Pages.Add(p);
            UpdateStates(p);
            BuildGraphics(c);
            BuildHaptics(c);
            if (RecompPsvr2.Available) BuildPsvr2(c);
            Debug.Log($"[Recomp] page: '{Title}' and '{SpectatorTitle}' added as Configure tabs {c.PortTabs.Count - 2}-{c.PortTabs.Count - 1} on '{c.name}' (scene '{c.gameObject.scene.name}'), {p.Rows.Count} rows; " +
                      $"resolutions {string.Join(", ", SizeLabels(p.Sizes))}; rates {string.Join(", ", p.RefreshLabels)}; settings {RecompSettings.Current}");
        }

        public static Page Psvr2For(ConfiguRApp c) => For(c, Psvr2Key);

        // "Recomp PSVR2 (Experimental)": only while the PSVR2 Toolkit driver is connected (RecompPsvr2.Available). Added
        // after "Recomp Graphics"; when the driver connects after a menu was built, it is added to that menu then.
        static void BuildPsvr2(ConfiguRApp c)
        {
            if (c == null || For(c, Psvr2Key) != null) return;
            var v = new Page { Owner = c, Key = Psvr2Key, RowKey = Psvr2Key };
            v.Tab = c.PortAddPage(Psvr2Key, Psvr2Title);
            ToggleRow(v, RowPsvr2Triggers, () => RecompSettings.Current.psvr2Triggers, on => RecompSettings.Current.psvr2Triggers = on);
            v.Psvr2TriggerStrength = FreeRow(v, RowPsvr2TriggerStrength, 10f, 100f, () => RecompSettings.Current.psvr2TriggerStrength, x => RecompSettings.Current.psvr2TriggerStrength = x);
            ToggleRow(v, RowPsvr2Rumble, () => RecompSettings.Current.psvr2Rumble, on => RecompSettings.Current.psvr2Rumble = on);
            v.Psvr2RumbleStrength = FreeRow(v, RowPsvr2RumbleStrength, 10f, 100f, () => RecompSettings.Current.psvr2RumbleStrength, x => RecompSettings.Current.psvr2RumbleStrength = x);
            Pages.Add(v);
            UpdateStates(v);
            Debug.Log($"[Recomp] page: '{Psvr2Title}' added as Configure tab {c.PortTabs.Count} on '{c.name}', {v.Rows.Count} rows");
        }

        static void EnsurePsvr2()
        {
            if (!RecompPsvr2.Available) return;
            Pages.RemoveAll(x => !x.Alive);
            var owners = new List<ConfiguRApp>();
            foreach (var p in Pages) if (p.Key == Key && !owners.Contains(p.Owner)) owners.Add(p.Owner);
            foreach (var c in owners)
            {
                try { BuildPsvr2(c); }
                catch (Exception ex) { Debug.Log("[Recomp] page: the PSVR2 tab could not be added to an open menu (it appears with the next one): " + ex.Message); }
            }
        }

        // "Recomp Graphics", the last tab: every lever's first option is the build's own value (RecompGraphics)
        static void BuildGraphics(ConfiguRApp c)
        {
            var g = new Page { Owner = c, Key = GraphicsKey, RowKey = GraphicsKey };
            g.Tab = c.PortAddPage(GraphicsKey, GraphicsTitle);
            g.LodLabels = RecompGraphics.LodLabels();
            g.LodDistance = FixedRow(g, RowLodDistance, g.LodLabels, RecompGraphics.LodIndex, i =>
            {
                if (i < 0 || i >= RecompGraphics.LodScales.Length || i == RecompGraphics.LodIndex()) return false;
                RecompSettings.Current.lodBiasScale = RecompGraphics.LodScales[i];
                return true;
            });
            g.RenderScaleOptions = RecompGraphics.RenderScaleOptions();
            g.RenderScaleLabels = RecompGraphics.RenderScaleLabels(g.RenderScaleOptions);
            g.RenderScale = StepRow(g, RowRenderScale, () => g.RenderScaleLabels, () => Math.Max(0, g.RenderScaleOptions.IndexOf(RecompSettings.Current.renderScale)), i =>
            {
                if (i < 0 || i >= g.RenderScaleOptions.Count || g.RenderScaleOptions[i] == RecompSettings.Current.renderScale) return false;
                RecompSettings.Current.renderScale = g.RenderScaleOptions[i];
                return true;
            });
            g.MsaaOptions = RecompGraphics.MsaaOptions();
            g.MsaaLabels = RecompGraphics.MsaaLabels(g.MsaaOptions);
            g.AntiAliasing = FixedRow(g, RowAntiAliasing, g.MsaaLabels, () => Math.Max(0, g.MsaaOptions.IndexOf(RecompSettings.Current.msaa)), i =>
            {
                if (i < 0 || i >= g.MsaaOptions.Count || g.MsaaOptions[i] == RecompSettings.Current.msaa) return false;
                RecompSettings.Current.msaa = g.MsaaOptions[i];
                return true;
            });
            g.Anisotropic = FixedRow(g, RowAnisotropic, RecompGraphics.AnisotropicLabels, () => RecompSettings.Current.anisotropic, i =>
            {
                if (i == RecompSettings.Current.anisotropic) return false;
                RecompSettings.Current.anisotropic = i;
                return true;
            });
            // Texture Quality (RecompGraphics): H3VR's names, Eighth Res at the left (bar empty) to Full Res at the right (bar
            // full); the setting keeps 0 = Full Res. Greyed out until the content is built for it (UpdateStates). The row shows
            // what applies, a -pcvr-texture-quality switch included; moving it hands control back to the row
            g.TextureQuality = FixedRow(g, RowTextureQuality, RecompGraphics.TextureQualityLabels,
                () => RecompGraphics.TextureSliderIndex(RecompGraphics.TexturesBuilt ? RecompGraphics.TextureQualityLevel(RecompSettings.Current) : 0), i =>
            {
                if (!RecompGraphics.TexturesBuilt || i < 0 || i >= RecompGraphics.TextureQualityLabels.Length) return false;
                int level = RecompGraphics.TextureLevelAt(i);
                if (level == RecompGraphics.TextureQualityLevel(RecompSettings.Current)) return false;
                RecompGraphics.ReleaseTextureSwitch();
                RecompSettings.Current.textureQuality = level;
                return true;
            });
            // foveated rendering (RecompFoveation): Off = the Quest picture. Follows the eyes on a headset that tracks them
            // and has the row below on; otherwise the sharp region stays on each lens's axis
            g.Foveation = FixedRow(g, RowFoveation, RecompFoveation.Labels, () => RecompSettings.Current.foveation, i =>
            {
                if (i < 0 || i >= RecompFoveation.Labels.Length || i == RecompSettings.Current.foveation) return false;
                RecompSettings.Current.foveation = i;
                return true;
            });
            g.FoveationEyes = ToggleRow(g, RowFoveationEyes, () => RecompSettings.Current.foveationEyeTracking, v => RecompSettings.Current.foveationEyeTracking = v);
            g.HdrLabels = RecompGraphics.HdrPrecisionLabels();
            g.HdrPrecision = FixedRow(g, RowHdrPrecision, g.HdrLabels, () => RecompSettings.Current.hdr64Bit ? 1 : 0, i =>
            {
                bool v = i == 1;
                if (v == RecompSettings.Current.hdr64Bit) return false;
                RecompSettings.Current.hdr64Bit = v;
                return true;
            });
            g.ColorLutLabels = RecompGraphics.ColorLutLabels();
            g.ColorLut = FixedRow(g, RowColorLut, g.ColorLutLabels, () => RecompSettings.Current.colorLut64 ? 1 : 0, i =>
            {
                bool v = i == 1;
                if (v == RecompSettings.Current.colorLut64) return false;
                RecompSettings.Current.colorLut64 = v;
                return true;
            });
            g.MeshLodLabels = RecompGraphics.MeshLodLabels();
            g.MeshDetail = FixedRow(g, RowMeshDetail, g.MeshLodLabels, RecompGraphics.MeshLodIndex, i =>
            {
                if (i < 0 || i >= RecompGraphics.MeshLodThresholds.Length || i == RecompGraphics.MeshLodIndex()) return false;
                RecompSettings.Current.meshLodThreshold = RecompGraphics.MeshLodThresholds[i];
                return true;
            });
            g.AdditionalLightOptions = RecompGraphics.AdditionalLightOptions();
            g.AdditionalLightLabels = RecompGraphics.AdditionalLightLabels(g.AdditionalLightOptions);
            g.AdditionalLights = FixedRow(g, RowAdditionalLights, g.AdditionalLightLabels, () => Math.Max(0, g.AdditionalLightOptions.IndexOf(RecompSettings.Current.maxAdditionalLights)), i =>
            {
                if (i < 0 || i >= g.AdditionalLightOptions.Count || g.AdditionalLightOptions[i] == RecompSettings.Current.maxAdditionalLights) return false;
                RecompSettings.Current.maxAdditionalLights = g.AdditionalLightOptions[i];
                return true;
            });
            g.SoftParticles = ToggleRow(g, RowSoftParticles, () => RecompSettings.Current.softParticles, v => RecompSettings.Current.softParticles = v);
            g.RealtimeReflections = ToggleRow(g, RowRealtimeReflections, () => RecompSettings.Current.realtimeReflectionProbes, v => RecompSettings.Current.realtimeReflectionProbes = v);
            g.WeaponVfx = FixedRow(g, RowWeaponVfx, WeaponVfxLabels,
                () => RecompSettings.Current.weaponVfxMode,
                i =>
                {
                    if (i < 0 || i >= WeaponVfxLabels.Length || i == RecompSettings.Current.weaponVfxMode) return false;
                    RecompSettings.Current.weaponVfxMode = i;
                    return true;
                });
            g.MuzzleLighting = FixedRow(g, RowMuzzleLighting, MuzzleLightingLabels,
                () => RecompSettings.Current.muzzleLightingMode,
                i =>
                {
                    if (i < 0 || i >= MuzzleLightingLabels.Length || i == RecompSettings.Current.muzzleLightingMode) return false;
                    RecompSettings.Current.muzzleLightingMode = i;
                    return true;
                });
            // the game's button row (as Locomotion's "Calibrate Height")
            g.Reset = c.PortAddRow(GraphicsKey, c.PortSettingButtonPrefab);
            SetText(FindTmp(g.Reset), RowReset);
            g.Reset.onClick.AddListener(() =>
            {
                RecompSettings.Current.ResetGraphics();
                RecompGraphics.ReleaseTextureSwitch();
                RecompSettings.NotifyChanged(saveNow: true);
            });
            g.Rows.Add(new KeyValuePair<string, Component>(RowReset, g.Reset));
            Pages.Add(g);
            UpdateStates(g);
            Debug.Log($"[Recomp] page: '{GraphicsTitle}' added as Configure tab {c.PortTabs.Count}, {g.Rows.Count} rows; LOD {string.Join("/", g.LodLabels)}; " +
                      $"render scale {string.Join("/", g.RenderScaleLabels)}; AA {string.Join("/", g.MsaaLabels)}; build values {RecompGraphics.Base}");
        }

        static void BuildHaptics(ConfiguRApp c)
        {
            var h = new Page { Owner = c, Key = HapticsKey, RowKey = HapticsKey };
            h.Tab = c.PortAddPage(HapticsKey, HapticsTitle);
            h.MechanicalHaptics = ToggleRow(h, RowMechanicalHaptics, () => RecompSettings.Current.mechanicalHaptics, v => RecompSettings.Current.mechanicalHaptics = v);
            h.TriggerClicks = ToggleRow(h, RowTriggerClicks, () => RecompSettings.Current.triggerClicks, v => RecompSettings.Current.triggerClicks = v);
            int gainSteps = Mathf.RoundToInt((RecompSettings.HapticGainMax - RecompSettings.HapticGainMin) / RecompSettings.HapticGainStep) + 1;
            h.HapticStrengthLabels = new string[gainSteps];
            for (int i = 0; i < gainSteps; i++)
                h.HapticStrengthLabels[i] = Mathf.RoundToInt(RecompSettings.HapticGainMin + i * RecompSettings.HapticGainStep) + "%";
            h.HapticStrength = StepRow(h, RowHapticStrength, () => h.HapticStrengthLabels,
                () => Mathf.Clamp(Mathf.RoundToInt((RecompSettings.Current.hapticGain - RecompSettings.HapticGainMin) / RecompSettings.HapticGainStep), 0, h.HapticStrengthLabels.Length - 1),
                i =>
                {
                    float v = RecompSettings.HapticGainMin + i * RecompSettings.HapticGainStep;
                    if (Mathf.Approximately(v, RecompSettings.Current.hapticGain)) return false;
                    RecompSettings.Current.hapticGain = v;
                    return true;
                });
            h.HapticRenderMode = FixedRow(h, RowHapticRenderMode, RecompHapticClips.RenderModeLabels, () => RecompSettings.Current.hapticRenderMode, i =>
            {
                if (i < 0 || i >= RecompHapticClips.RenderModeLabels.Length || i == RecompSettings.Current.hapticRenderMode) return false;
                RecompHapticClips.ReleaseCliSwitches();
                RecompSettings.Current.hapticRenderMode = i;
                return true;
            });
            h.HapticUpdateMode = FixedRow(h, RowHapticUpdateMode, RecompHapticClips.UpdateModeLabels, () => RecompSettings.Current.hapticUpdateMode, i =>
            {
                if (i < 0 || i >= RecompHapticClips.UpdateModeLabels.Length || i == RecompSettings.Current.hapticUpdateMode) return false;
                RecompHapticClips.ReleaseCliSwitches();
                RecompSettings.Current.hapticUpdateMode = i;
                return true;
            });
            h.FingerTracking = FixedRow(h, RowFingerTracking, FingerTrackingLabels, () => RecompSettings.Current.fingerTracking, i =>
            {
                if (i < 0 || i >= FingerTrackingLabels.Length || i == RecompSettings.Current.fingerTracking) return false;
                RecompSettings.Current.fingerTracking = i;
                return true;
            });
            h.PhysicsRateCap = FixedRow(h, RowPhysicsRateCap, PhysicsRateCapLabels,
                () => Math.Max(0, Array.IndexOf(RecompSettings.PhysicsRateCapOptions, RecompSettings.Current.physicsRateCap)),
                i =>
                {
                    if (i < 0 || i >= RecompSettings.PhysicsRateCapOptions.Length || RecompSettings.PhysicsRateCapOptions[i] == RecompSettings.Current.physicsRateCap) return false;
                    RecompSettings.Current.physicsRateCap = RecompSettings.PhysicsRateCapOptions[i];
                    return true;
                });
            h.PhysicsQuality = FixedRow(h, RowPhysicsQuality, PhysicsQualityLabels,
                () => RecompSettings.Current.physicsSolverQuality,
                i =>
                {
                    if (i < 0 || i >= PhysicsQualityLabels.Length || i == RecompSettings.Current.physicsSolverQuality) return false;
                    RecompSettings.Current.physicsSolverQuality = i;
                    return true;
                });
            h.PropCarry = FixedRow(h, RowPropCarry, PropCarryLabels,
                () => RecompSettings.Current.propCarryMode,
                i =>
                {
                    if (i < 0 || i >= PropCarryLabels.Length || i == RecompSettings.Current.propCarryMode) return false;
                    RecompSettings.Current.propCarryMode = i;
                    return true;
                });
            h.ContactCompliance = FixedRow(h, RowContactCompliance, ContactComplianceLabels,
                () => RecompSettings.Current.contactComplianceMode,
                i =>
                {
                    if (i < 0 || i >= ContactComplianceLabels.Length || i == RecompSettings.Current.contactComplianceMode) return false;
                    RecompSettings.Current.contactComplianceMode = i;
                    return true;
                });
            h.FastLoading = ToggleRow(h, RowFastLoading, () => RecompSettings.Current.fastLoading, on => RecompSettings.Current.fastLoading = on);
            h.JobWorkers = FixedRow(h, RowJobWorkers, JobWorkerLabels,
                () => Math.Max(0, Array.IndexOf(RecompSettings.JobWorkerOptions, RecompSettings.Current.jobWorkerCount)),
                i =>
                {
                    if (i < 0 || i >= RecompSettings.JobWorkerOptions.Length || RecompSettings.JobWorkerOptions[i] == RecompSettings.Current.jobWorkerCount) return false;
                    RecompSettings.Current.jobWorkerCount = RecompSettings.JobWorkerOptions[i];
                    return true;
                });
            Pages.Add(h);
            UpdateStates(h);
            Debug.Log($"[Recomp] page: '{HapticsTitle}' added as Configure tab {c.PortTabs.Count}, {h.Rows.Count} rows");
        }

        static Component FindTmp(Component root)
        {
            if (root == null) return null;
            foreach (var c in root.GetComponentsInChildren<Component>(true))
                if (c != null && c.GetType().FullName.StartsWith("TMPro.") && c.GetType().GetProperty("text") != null) return c;
            return null;
        }

        public static string ButtonText(Component root)
        {
            var t = FindTmp(root);
            return t != null ? t.GetType().GetProperty("text").GetValue(t) as string : null;
        }

        // an On/Off setting row, as the game's Bool settings (VendOSToggle "Off" / "On")
        static VendOSToggle ToggleRow(Page p, string name, Func<bool> get, Action<bool> set)
        {
            var r = p.Owner.PortAddRow(p.RowKey, p.Owner.PortTogglePrefab);
            r.SetValues(name, "Off", "On", () => get() ? 1f : 0f);
            r.OnChange.AddListener(on =>
            {
                if (refreshing || get() == on) return;
                set(on);
                RecompSettings.NotifyChanged(saveNow: true);
            });
            p.Rows.Add(new KeyValuePair<string, Component>(name, r));
            return r;
        }

        static FreeVendOSSlider FreeRow(Page p, string name, float min, float max, Func<float> get, Action<float> set)
        {
            var r = p.Owner.PortAddRow(p.RowKey, p.Owner.PortFreeSliderPrefab);
            r.RoundToInt = true;
            r.SetOptions(name, min, max, get);
            // SetOptions only writes the value text through a value change; make one so the text shows the setting
            var slider = r.GetComponentInChildren<Slider>(true);
            if (slider != null)
            {
                float v = slider.value;
                slider.SetValueWithoutNotify(v >= slider.maxValue ? v - 1f : v + 1f);
                slider.value = v;
            }
            r.OnChange.AddListener(v =>
            {
                if (refreshing) return;
                float x = Mathf.Round(v);
                if (Mathf.Approximately(get(), x)) return;
                set(x);
                RecompSettings.NotifyChanged(saveNow: false);   // a drag: saved 0.5 s after the last change
            });
            p.Rows.Add(new KeyValuePair<string, Component>(name, r));
            return r;
        }

        static FixedVendOSSlider FixedRow(Page p, string name, string[] labels, Func<int> get, Func<int, bool> set)
        {
            var r = p.Owner.PortAddRow(p.RowKey, p.Owner.PortFixedSliderPrefab);
            r.SetOptions(name, labels, () => get());
            r.OnChange.AddListener(i =>
            {
                if (refreshing) return;
                if (set(i)) RecompSettings.NotifyChanged(saveNow: true);
            });
            p.Rows.Add(new KeyValuePair<string, Component>(name, r));
            return r;
        }

        static string[] SizeLabels(List<Vector2Int> sizes)
        {
            var a = new string[sizes.Count];
            for (int i = 0; i < a.Length; i++) a[i] = RecompRuntime.SizeLabel(sizes[i]);
            return a;
        }

        // a list row: the game's FreeVendOSSlider in whole steps 0..n-1, its value read-out showing the entry's label
        static FreeVendOSSlider StepRow(Page p, string name, Func<string[]> labels, Func<int> get, Func<int, bool> set)
        {
            var r = p.Owner.PortAddRow(p.RowKey, p.Owner.PortFreeSliderPrefab);
            r.RoundToInt = true;
            var slider = r.GetComponentInChildren<Slider>(true);
            if (slider != null)
            {
                slider.wholeNumbers = true;
                // after FreeVendOSSlider's own listener (registered in Awake) has written the number: the label instead
                slider.onValueChanged.AddListener(_ => ShowStep(r, labels()));
            }
            r.SetOptions(name, 0f, Mathf.Max(0, labels().Length - 1), () => get());
            ShowStep(r, labels());
            r.OnChange.AddListener(v =>
            {
                if (refreshing) return;
                if (set(Mathf.RoundToInt(v))) RecompSettings.NotifyChanged(saveNow: true);
            });
            p.Rows.Add(new KeyValuePair<string, Component>(name, r));
            p.Steps.Add(new KeyValuePair<FreeVendOSSlider, Func<string[]>>(r, labels));
            return r;
        }

        static readonly FieldInfo valueTextField = typeof(FreeVendOSSlider).GetField("_valueText", Any);

        static void ShowStep(FreeVendOSSlider r, string[] labels)
        {
            var slider = r != null ? r.GetComponentInChildren<Slider>(true) : null;
            if (slider == null || labels == null || labels.Length == 0) return;
            int i = Mathf.Clamp(Mathf.RoundToInt(slider.value), 0, labels.Length - 1);
            SetText(valueTextField?.GetValue(r) as Component, labels[i]);
        }

        static void SetText(Component tmp, string text)
        {
            if (tmp == null) return;
            tmp.GetType().GetProperty("text")?.SetValue(tmp, text);
        }

        // the value read-out of a list row (probe)
        public static string StepText(FreeVendOSSlider r)
        {
            var tmp = r != null ? valueTextField?.GetValue(r) as Component : null;
            return tmp != null ? tmp.GetType().GetProperty("text")?.GetValue(tmp) as string : null;
        }

        static void CallRefreshValue(Component widget)
        {
            if (widget == null) return;
            var m = widget.GetType().GetMethod("RefreshValue", Any);
            m?.Invoke(widget, null);
        }

        // after a change from anywhere (page, probe, reload): values, the rate list of the chosen size, row states
        public static void RefreshAll()
        {
            Pages.RemoveAll(x => !x.Alive);
            if (refreshing) return;
            refreshing = true;
            try
            {
                foreach (var p in Pages)
                {
                    var size = p.Sizes != null ? p.Sizes[RecompRuntime.SelectedSizeIndex(p.Sizes)] : p.RatesSize;
                    if (p.Sizes != null && size != p.RatesSize)
                    {
                        p.RatesSize = size;
                        p.Rates = RecompRuntime.RatesFor(size);
                        var rates = p.Rates;
                        p.RefreshLabels = RecompRuntime.RateLabels(rates);
                        p.Refresh.SetOptions(RowRefresh, 0f, Mathf.Max(0, rates.Count - 1), () => RecompRuntime.SelectedRateIndex(rates));
                    }
                    foreach (var kv in p.Rows) CallRefreshValue(kv.Value);
                    foreach (var st in p.Steps) ShowStep(st.Key, st.Value());
                    UpdateStates(p);
                }
            }
            catch (Exception ex)
            {
                Debug.LogException(ex);
            }
            finally
            {
                refreshing = false;
            }
        }

        public static void UpdateStates(Page p)
        {
            var s = RecompSettings.Current;
            bool spectator = s.spectator;
            bool fullScreen = s.windowMode == (int)RecompSettings.WindowMode.FullScreen;
            SetRowEnabled(p.Psvr2TriggerStrength, s.psvr2Triggers);
            SetRowEnabled(p.Psvr2RumbleStrength, s.psvr2Rumble);
            SetRowEnabled(p.Smoothness, spectator);
            SetRowEnabled(p.Fov, spectator);
            SetRowEnabled(p.Eye, spectator);
            SetRowEnabled(p.Lens, spectator);
            SetRowEnabled(p.BarrelStrength, spectator && s.lens == (int)RecompSettings.Lens.Barrel);
            SetRowEnabled(p.FrameCap, spectator);
            SetRowEnabled(p.SpectatorResolution, spectator);
            SetRowEnabled(p.SpectatorMsaa, spectator);
            SetRowEnabled(p.Preview, spectator);
            SetRowEnabled(p.MotionBlur, spectator);
            SetRowEnabled(p.Bloom, spectator);
            SetRowEnabled(p.Chromatic, spectator);
            SetRowEnabled(p.FilmGrain, spectator);
            SetRowEnabled(p.DepthOfField, spectator);
            SetRowEnabled(p.Shake, spectator);
            SetRowEnabled(p.ScreenEffects, spectator);
            SetRowEnabled(p.MirrorEye, !spectator);
            SetRowEnabled(p.Spectator, true);
            SetRowEnabled(p.WindowMode, true);
            SetRowEnabled(p.Resolution, fullScreen);
            SetRowEnabled(p.Refresh, fullScreen);
            SetRowEnabled(p.TextureQuality, RecompGraphics.TexturesBuilt);
            SetRowEnabled(p.TriggerClicks, s.mechanicalHaptics && !(RecompPsvr2.Available && s.psvr2Triggers));
        }

        static void SetRowEnabled(Component row, bool on)
        {
            if (row == null) return;
            var g = row.GetComponent<CanvasGroup>();
            if (g == null)
            {
                if (on) return;
                g = row.gameObject.AddComponent<CanvasGroup>();
            }
            g.interactable = on;
            g.blocksRaycasts = on;
            g.alpha = on ? 1f : DisabledAlpha;
        }

        public static bool RowEnabled(Component row)
        {
            if (row == null) return false;
            var g = row.GetComponent<CanvasGroup>();
            return g == null || (g.interactable && g.blocksRaycasts);
        }

        // the row's label text (TMP, read by reflection: the kit has no TextMeshPro reference)
        public static string RowLabel(Component row)
        {
            if (row == null) return null;
            FieldInfo f = null;
            for (var t = row.GetType(); t != null && f == null; t = t.BaseType)
                f = t.GetField(row is VendOSToggle ? "_label" : "Label", Any | BindingFlags.DeclaredOnly);
            var tmp = f?.GetValue(row) as Component;
            return tmp != null ? tmp.GetType().GetProperty("text")?.GetValue(tmp) as string : null;
        }
    }
}
