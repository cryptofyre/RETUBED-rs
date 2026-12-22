using System;
using System.IO;
using UnityEngine;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400) - NOT recovered code: the PC-only settings behind the VendOS Configure page
    // "Recomp" (RecompPage). The Quest build has none of this.
    //
    // Stored in <RecompPaths.PersistentDataPath>/recomp_settings.json (JsonUtility; Application.persistentDataPath, or
    // <RECOMPLAUNCHER_DATA>\userdata under RecompLauncher: port/REPAIRS.md #550), not in the game's Settings save:
    // that one is per save profile and is loaded after the first scene starts (Settings.Start / ActiveProfileChanged),
    // while the window settings must be applied before the first scene, and they belong to the machine, not to a
    // profile. The game's save format is untouched.
    //
    // Defaults: spectator camera off, smoothness 50 (of 0..100), FOV 75 deg vertical, eye Right, mirror eye not chosen
    // (the desktop mirror shows the Right eye, see RecompRuntime XR MIRROR), window mode Borderless Windowed at the
    // display's native resolution, refresh rate the highest for the chosen resolution, windowed size 1280 x 720.
    [Serializable]
    public sealed class RecompSettings
    {
        public const int CurrentVersion = 1;
        public const float SmoothnessMin = 0f, SmoothnessMax = 100f;
        public const float FovMin = 50f, FovMax = 120f;
        public const float HapticGainMin = 0f, HapticGainMax = 150f, HapticGainStep = 5f;
        public static readonly int[] PhysicsRateCapOptions = { 0, 72, 90, 120 };
        public static readonly int[] JobWorkerOptions = { 0, -1, 4, 6, 8, 12 };

        public enum Eye { Left = 0, Centered = 1, Right = 2 }
        public enum MirrorEye { Left = 0, Right = 1 }
        public enum Lens { Rectilinear = 0, Barrel = 1 }
        public enum WindowMode { FullScreen = 0, BorderlessWindowed = 1, Windowed = 2 }

        public int version = CurrentVersion;
        public bool spectator = false;
        public float smoothness = 30f;        // 0 = locked to the eye pose, 100 = heaviest damping
        public float fov = 75f;               // vertical degrees
        public int eye = (int)Eye.Right;
        public int lens = (int)Lens.Barrel;        // the spectator camera's lens (RecompSpectatorLens)
        public float barrelStrength = 5f;          // 0..100, Barrel only
        // spectator-only post-processing and shake (RecompSpectatorFx): Off by default
        public bool bloom, chromaticAberration, filmGrain, depthOfField, cameraShake;
        // the Camera Shake row is Off / Low / High (user, 2026-12-13): Low = the shake as it has been since its
        // amplitudes were halved, High = twice that (the amplitudes and clamp before the halving). cameraShake stays
        // whether there is any shake (a saved On keeps shaking as before: Low); cameraShakeStrength is 1 (Low) or 2 (High).
        public float cameraShakeStrength = 1f;
        public int CameraShakeLevel
        {
            get => !cameraShake ? 0 : cameraShakeStrength < 1.5f ? 1 : 2;
            set
            {
                cameraShake = value > 0;
                if (value > 0) cameraShakeStrength = value == 1 ? 1f : 2f;
            }
        }
        public enum MotionBlurMode { Off = 0, Camera = 1, CameraAndObjects = 2 }
        public int motionBlurMode = (int)MotionBlurMode.Off;
        // the Motion Blur row is Off / Low / High (user, 2026-12-09): High = Camera + Objects as before, Low = the same
        // at half the intensity (blur length and trails). motionBlurMode stays what is rendered (a saved Camera choice
        // keeps rendering as Camera until the row is moved); motionBlurStrength is 0.5 (Low) or 1 (High).
        public float motionBlurStrength = 1f;
        public int MotionBlurLevel
        {
            get => motionBlurMode == (int)MotionBlurMode.Off ? 0 : motionBlurStrength < 0.75f ? 1 : 2;
            set
            {
                motionBlurMode = value <= 0 ? (int)MotionBlurMode.Off : (int)MotionBlurMode.CameraAndObjects;
                if (value > 0) motionBlurStrength = value == 1 ? 0.5f : 1f;
            }
        }
        // round 6 stored motion blur as a bool: read for migration (true -> Camera), always written false
        public bool motionBlur;
        public bool screenEffects = true;          // the game's screen effects in the spectator picture (On = today)
        // the most often the spectator picture is rendered, frames per second; 0 = Unlimited (every headset frame)
        public static readonly int[] FrameCapOptions = { 30, 60, 72, 90, 120, 144, 0 };
        public int spectatorFrameCap = 60;         // the default (user, 2026-12-12; 120 before): lighter on the graphics card
        // Spectator render resolution cap (vertical pixels; 0 = Native window resolution, never upscales above window height)
        public static readonly int[] SpectatorResolutionOptions = { 720, 1080, 1440, 2160, 0 };
        public int spectatorResolution = 1080;     // default 1080p so 4K/8K monitors do not render a full native spectator pass
        // Spectator anti-aliasing: 1 = Off (fastest, skips MSAA resolve RT & blit), 2 = 2x MSAA, 0 = Match VR
        public static readonly int[] SpectatorMsaaOptions = { 1, 2, 0 };
        public int spectatorMsaa = 1;
        // VSync (RecompRuntime.ApplyVSync): the window is synchronized to the monitor when no headset paces the frames;
        // with a headset the spectator picture is rendered at most once per monitor refresh
        public bool vsync = true;
        public int mirrorEye = -1;            // -1 = not chosen: the default eye, Right (RecompRuntime.DefaultMirrorEye)
        public int windowMode = (int)WindowMode.BorderlessWindowed;
        public int width, height;             // Full Screen resolution; 0 = the display's native resolution
        public int refreshNumerator, refreshDenominator;   // Full Screen refresh rate; 0 = the highest for the resolution
        public int windowedWidth = 1280, windowedHeight = 720;

        // Recomp Graphics (RecompGraphics): the defaults are "Quest" = the engine value is not touched
        public float lodBiasScale = 1f;       // QualitySettings.lodBias multiplier
        public float renderScale = 0f;        // URP renderScale; 0 = Quest
        public int msaa = 0;                  // URP MSAA samples; 0 = Quest
        public int anisotropic = 0;           // 0 = Quest (per texture), 1 = forced on
        // Texture Quality (RecompGraphics): 0 Full Res (nothing touched), 1 Half Res, 2 Quarter Res, 3 Eighth Res = that many
        // of each world texture's largest mip levels left out (the RecompWorld group). The row shows it reversed (Full Res
        // at the right); this value keeps its meaning
        public int textureQuality = 0;
        public int foveation = 0;            // RecompFoveation: 0 = off (Quest picture), 1 Low, 2 Medium, 3 High
        public bool foveationEyeTracking = true;   // follow the eyes when the headset tracks them (else fixed). The OpenXR eye
                                                   // gaze input is only in a session started with this on and foveation not
                                                   // Off (RecompEyeGaze); the default (foveation Off) never has it
        // not on the page (recomp_settings.json only): turn the rate image upside down. For a headset runtime whose eye
        // pictures turn out to be stored the other way up than the desktop's (the sharp spot then moves down when the eyes
        // look up); could not be checked without eye-tracking hardware
        public bool foveationFlipVertical = false;
        // Additional shader-safe PCVR visual levers (RecompGraphics): defaults leave the build's values untouched
        public bool hdr64Bit = false;                  // HDR color buffer precision: false = Quest (32-bit), true = 64-bit
        public bool colorLut64 = false;                // Color grading LUT size: false = Quest (32), true = 64
        public float meshLodThreshold = 1f;            // QualitySettings.meshLodThreshold: 1.0 = Quest, lower = sharper
        public int maxAdditionalLights = 0;            // URP per-object additional lights: 0 = Quest (4), 6, or 8
        public bool softParticles = false;             // QualitySettings.softParticles: false = Quest, true = On
        public bool realtimeReflectionProbes = false;  // QualitySettings.realtimeReflectionProbes: false = Quest, true = On

        // RETUBED Haptics & Input tab: finger tracking works by itself on a controller that senses the fingers.
        // RecompFingers: 0 = off (the Quest hand), 1 = automatic (every hand the runtime gives joints for), 2 = only
        // hands holding an Index controller
        public int fingerTracking = 1;
        public bool mechanicalHaptics = true;          // procedural weapon mechanical pulses (RecompMechanicalHaptics)
        public bool triggerClicks = true;              // analog trigger wall & sear reset ticks (suppressed when PSVR2 triggers are active)
        public float hapticGain = 100f;                // master haptic gain percent (0..150, default 100 = 1.0x)
        public int hapticRenderMode = 0;               // RecompHapticClips.RenderMode: 0 Auto, 1 Amplitude, 2 Frequency, 3 PCM
        public int hapticUpdateMode = 0;               // RecompHapticClips.UpdateMode: 0 Every Frame, 1 Hold
        public int physicsRateCap = 0;                 // TimeManager.PortPhysicsRateCap (#580): 0 = Display Hz, 72, 90, 120
        public int physicsSolverQuality = 1;           // RecompPhysics.SolverQuality: 0 Quest (6/1), 1 High (10/2), 2 Ultra (16/3)
        public int propCarryMode = 1;                  // RecompPropCarry.CarryMode: 0 Off, 1 Balanced, 2 Strong
        public int contactComplianceMode = 1;          // RecompContactCompliance.ComplianceMode: 0 Off, 1 Balanced, 2 Soft
        public bool fastLoading = true;                // RecompLoadBooster: ramp upload/background threads during loads
        public int jobWorkerCount = 0;                 // RecompLoadBooster: 0 Auto, -1 Physical, 4/6/8/12
        public int weaponVfxMode = 1;                  // RecompWeaponVfx.VfxMode: 0 Off, 1 Standard, 2 Rich
        public int muzzleLightingMode = 1;             // RecompMuzzleLighting.LightingMode: 0 Off, 1 Standard, 2 High

        // Recomp PSVR2 (experimental; the tab exists only while the PSVR2 Toolkit driver is connected, RecompPsvr2)
        public bool psvr2Triggers = true;          // adaptive triggers follow the held firearm's trigger
        public float psvr2TriggerStrength = 75f;   // percent
        public bool psvr2Rumble = true;            // headset motor: a pulse per shot and when hurt
        public float psvr2RumbleStrength = 75f;    // percent (the motor has no strength: longer pulses)

        static RecompSettings current;

        // true when the settings came from a file (the window settings are only applied at boot if the user saved some)
        public static bool LoadedFromFile { get; private set; }

        public static event Action Changed;

        // a probe points this at its own file so the user's settings file is never written by a test
        public static string FilePathOverride;

        public static string FilePath => FilePathOverride ?? Path.Combine(RecompPaths.PersistentDataPath, "recomp_settings.json");

        public static RecompSettings Current
        {
            get
            {
                if (current == null)
                {
                    current = Load(FilePath, out bool fromFile);
                    LoadedFromFile = fromFile;
                }
                return current;
            }
        }

        public RecompSettings Clone() => JsonUtility.FromJson<RecompSettings>(JsonUtility.ToJson(this));

        public void Sanitize()
        {
            if (float.IsNaN(smoothness)) smoothness = 30f;
            if (float.IsNaN(fov)) fov = 75f;
            smoothness = Mathf.Round(Mathf.Clamp(smoothness, SmoothnessMin, SmoothnessMax));
            fov = Mathf.Round(Mathf.Clamp(fov, FovMin, FovMax));
            if (eye < 0 || eye > 2) eye = (int)Eye.Right;
            if (fingerTracking < 0 || fingerTracking > 2) fingerTracking = 1;
            if (float.IsNaN(hapticGain)) hapticGain = 100f;
            hapticGain = Mathf.Round(Mathf.Clamp(hapticGain, HapticGainMin, HapticGainMax) / HapticGainStep) * HapticGainStep;
            if (hapticRenderMode < 0 || hapticRenderMode > 3) hapticRenderMode = 0;
            if (hapticUpdateMode < 0 || hapticUpdateMode > 1) hapticUpdateMode = 0;
            if (Array.IndexOf(PhysicsRateCapOptions, physicsRateCap) < 0) physicsRateCap = 0;
            if (physicsSolverQuality < 0 || physicsSolverQuality > 2) physicsSolverQuality = 1;
            if (propCarryMode < 0 || propCarryMode > 2) propCarryMode = 1;
            if (contactComplianceMode < 0 || contactComplianceMode > 2) contactComplianceMode = 1;
            if (Array.IndexOf(JobWorkerOptions, jobWorkerCount) < 0) jobWorkerCount = 0;
            if (weaponVfxMode < 0 || weaponVfxMode > 2) weaponVfxMode = 1;
            if (muzzleLightingMode < 0 || muzzleLightingMode > 2) muzzleLightingMode = 1;
            if (float.IsNaN(psvr2TriggerStrength)) psvr2TriggerStrength = 75f;
            if (float.IsNaN(psvr2RumbleStrength)) psvr2RumbleStrength = 75f;
            psvr2TriggerStrength = Mathf.Round(Mathf.Clamp(psvr2TriggerStrength, 10f, 100f));
            psvr2RumbleStrength = Mathf.Round(Mathf.Clamp(psvr2RumbleStrength, 10f, 100f));
            if (motionBlur) { if (motionBlurMode == (int)MotionBlurMode.Off) motionBlurMode = (int)MotionBlurMode.Camera; motionBlur = false; }
            if (motionBlurMode < 0 || motionBlurMode > 2) motionBlurMode = (int)MotionBlurMode.Off;
            motionBlurStrength = !float.IsNaN(motionBlurStrength) && motionBlurStrength < 0.75f ? 0.5f : 1f;
            cameraShakeStrength = !float.IsNaN(cameraShakeStrength) && cameraShakeStrength >= 1.5f ? 2f : 1f;
            if (lens != (int)Lens.Rectilinear && lens != (int)Lens.Barrel) lens = (int)Lens.Barrel;
            if (float.IsNaN(barrelStrength)) barrelStrength = 5f;
            barrelStrength = Mathf.Round(Mathf.Clamp(barrelStrength, 0f, 100f));
            if (Array.IndexOf(FrameCapOptions, spectatorFrameCap) < 0) spectatorFrameCap = 60;
            if (Array.IndexOf(SpectatorResolutionOptions, spectatorResolution) < 0) spectatorResolution = 1080;
            if (Array.IndexOf(SpectatorMsaaOptions, spectatorMsaa) < 0) spectatorMsaa = 1;
            if (mirrorEye < -1 || mirrorEye > 1) mirrorEye = -1;
            if (windowMode < 0 || windowMode > 2) windowMode = (int)WindowMode.BorderlessWindowed;
            if (width < 0 || height < 0 || (width == 0) != (height == 0)) width = height = 0;
            if (refreshNumerator < 0 || refreshDenominator <= 0) refreshNumerator = refreshDenominator = 0;
            if (windowedWidth < 320 || windowedHeight < 200) { windowedWidth = 1280; windowedHeight = 720; }
            if (float.IsNaN(lodBiasScale) || Array.FindIndex(RecompGraphics.LodScales, x => Mathf.Approximately(x, lodBiasScale)) < 0) lodBiasScale = 1f;
            if (float.IsNaN(renderScale) || renderScale < 0.5f || renderScale > 2f) renderScale = 0f;
            if (msaa != 0 && msaa != 1 && msaa != 2 && msaa != 4 && msaa != 8) msaa = 0;
            if (anisotropic != 0 && anisotropic != 1) anisotropic = 0;
            if (textureQuality < 0 || textureQuality > 3) textureQuality = 0;
            if (float.IsNaN(meshLodThreshold) || Array.FindIndex(RecompGraphics.MeshLodThresholds, x => Mathf.Approximately(x, meshLodThreshold)) < 0) meshLodThreshold = 1f;
            if (maxAdditionalLights != 0 && maxAdditionalLights != 4 && maxAdditionalLights != 6 && maxAdditionalLights != 8) maxAdditionalLights = 0;
            version = CurrentVersion;
        }

        // Read-only peek safe at SubsystemRegistration (does not populate current or LoadedFromFile)
        public static int PeekSavedHapticRenderMode()
        {
            try
            {
                string path = FilePath;
                if (!File.Exists(path)) return 0;
                var s = JsonUtility.FromJson<RecompSettings>(File.ReadAllText(path));
                return s != null ? Mathf.Clamp(s.hapticRenderMode, 0, 3) : 0;
            }
            catch (Exception)
            {
                return 0;
            }
        }

        public static RecompSettings Load(string path, out bool fromFile)
        {
            fromFile = false;
            var s = new RecompSettings();
            try
            {
                if (File.Exists(path))
                {
                    JsonUtility.FromJsonOverwrite(File.ReadAllText(path), s);
                    fromFile = true;
                }
            }
            catch (Exception ex)
            {
                Debug.LogWarning($"[Recomp] settings: {path} unreadable ({ex.Message}); using defaults");
                s = new RecompSettings();
                fromFile = false;
            }
            s.Sanitize();
            return s;
        }

        public bool Save(string path)
        {
            try
            {
                Sanitize();
                var dir = Path.GetDirectoryName(path);
                if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                var tmp = path + ".tmp";
                File.WriteAllText(tmp, JsonUtility.ToJson(this, true));
                if (File.Exists(path)) File.Delete(path);
                File.Move(tmp, path);
                return true;
            }
            catch (Exception ex)
            {
                Debug.LogWarning($"[Recomp] settings: could not save {path}: {ex.Message}");
                return false;
            }
        }

        public void ResetGraphics()
        {
            var d = new RecompSettings();
            lodBiasScale = d.lodBiasScale;
            renderScale = d.renderScale;
            msaa = d.msaa;
            anisotropic = d.anisotropic;
            textureQuality = d.textureQuality;
            foveation = d.foveation;
            foveationEyeTracking = d.foveationEyeTracking;
            hdr64Bit = d.hdr64Bit;
            colorLut64 = d.colorLut64;
            meshLodThreshold = d.meshLodThreshold;
            maxAdditionalLights = d.maxAdditionalLights;
            softParticles = d.softParticles;
            realtimeReflectionProbes = d.realtimeReflectionProbes;
            weaponVfxMode = d.weaponVfxMode;
            muzzleLightingMode = d.muzzleLightingMode;
        }

        public bool GraphicsAreDefault =>
            Mathf.Approximately(lodBiasScale, 1f) && renderScale == 0f && msaa == 0 && anisotropic == 0 && textureQuality == 0 && foveation == 0
            && !hdr64Bit && !colorLut64 && Mathf.Approximately(meshLodThreshold, 1f) && maxAdditionalLights == 0 && !softParticles && !realtimeReflectionProbes;

        public bool SameAs(RecompSettings o) => o != null && JsonUtility.ToJson(this) == JsonUtility.ToJson(o);

        // the page and the probe change Current through this: applies the change (spectator camera, mirror, window) and
        // saves (a slider drag is saved once, 0.5 s after the last change)
        public static void NotifyChanged(bool saveNow = false)
        {
            Current.Sanitize();
            RecompRuntime.ApplyCurrent();
            RecompRuntime.RequestSave(saveNow);
            try { Changed?.Invoke(); }
            catch (Exception ex) { Debug.LogException(ex); }
        }

        // replaces the in-memory settings (probe: defaults, reload); does not save
        public static void ReplaceCurrent(RecompSettings s)
        {
            current = s ?? new RecompSettings();
            current.Sanitize();
            RecompRuntime.ApplyCurrent();
            try { Changed?.Invoke(); }
            catch (Exception ex) { Debug.LogException(ex); }
        }

        public static void SaveNow() => Current.Save(FilePath);

        public override string ToString() =>
            $"spectator {spectator}, smoothness {smoothness}, fov {fov}, eye {(Eye)eye}, lens {(Lens)lens}{(lens == 1 ? $" {barrelStrength}" : "")}, fx mb {(MotionBlurMode)motionBlurMode} x{motionBlurStrength:0.#} bloom {bloom} ca {chromaticAberration} grain {filmGrain} dof {depthOfField} shake {(cameraShake ? (cameraShakeStrength >= 1.5f ? "High" : "Low") : "Off")} screen {screenEffects}, frame cap {(spectatorFrameCap > 0 ? spectatorFrameCap.ToString() : "unlimited")}, specRes {(spectatorResolution > 0 ? spectatorResolution + "p" : "native")}, specMsaa {(spectatorMsaa == 1 ? "Off" : spectatorMsaa == 2 ? "2x" : "VR")}, vsync {vsync}, mirrorEye {(mirrorEye < 0 ? "default" : ((MirrorEye)mirrorEye).ToString())}, " +
            $"graphics lod x{lodBiasScale}, renderScale {(renderScale > 0f ? renderScale.ToString("0.##") : "Quest")}, msaa {(msaa > 0 ? msaa.ToString() : "Quest")}, aniso {(anisotropic == 1 ? "forced" : "Quest")}, textures {RecompGraphics.TextureQualityName(textureQuality)}, hdr64 {hdr64Bit}, lut64 {colorLut64}, meshLod {meshLodThreshold:0.##}, lights {(maxAdditionalLights > 0 ? maxAdditionalLights.ToString() : "Quest")}, softParticles {softParticles}, rtReflections {realtimeReflectionProbes}, " +
            $"haptics mech {mechanicalHaptics} trig {triggerClicks} gain {hapticGain:0}% render {hapticRenderMode} update {hapticUpdateMode} fingers {fingerTracking} physCap {(physicsRateCap > 0 ? physicsRateCap + "Hz" : "display")} physQual {physicsSolverQuality} propCarry {propCarryMode} contactComp {contactComplianceMode} fastLoad {fastLoading} jobWorkers {jobWorkerCount} wpnVfx {weaponVfxMode} mzlLight {muzzleLightingMode}, " +
            $"window {(WindowMode)windowMode} {(width > 0 ? $"{width}x{height}" : "native")} @ {(refreshDenominator > 0 ? $"{(double)refreshNumerator / refreshDenominator:0.##} Hz" : "highest")}, windowed {windowedWidth}x{windowedHeight}";
    }
}
