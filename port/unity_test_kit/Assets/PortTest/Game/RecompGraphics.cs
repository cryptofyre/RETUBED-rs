using System;
using System.Collections.Generic;
using System.Globalization;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using UnityEngine.XR;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400) - NOT recovered code: the PC-only graphics levers of the "Recomp Graphics"
    // Configure page. Rule: every lever's first option is "Quest (...)" = the engine value the build already runs with
    // (the Quest pipeline values RenderParity put into the project; the game's own Graphics tab untouched), and while a
    // lever is at "Quest" this class does not touch the engine value at all - so the defaults reproduce today's picture
    // by construction. A lever that was changed and is set back to Quest restores the exact value read before the first
    // change. All levers apply at run time (no restart, no scene reload).
    //
    //   LOD Distance        QualitySettings.lodBias x {Quest 1x, 1.5, 2, 3, 4, 8}: LODGroup switch distances (pop-in).
    //   Render Scale        URP asset renderScale: XR eye-buffer scale (URP sets XRDisplaySubsystem.scaleOfAllRenderTargets
    //                       from it for every XR camera; also the spectator / desktop cameras). Quest value = 1.0 on PC
    //                       (GraphicsSetter, which sets 1.2 on Quest, is only on the Android/Deckard platform prefabs).
    //                       The game's own Graphics > Resolution Scale (XRSettings.renderViewportScale = choice /
    //                       eyeTextureResolutionScale, capped at 1, computed when that choice changes) still applies.
    //   Anti-Aliasing       URP asset msaaSampleCount (Quest 2x): URP passes it to the XR display every frame.
    //   Anisotropic         QualitySettings.anisotropicFiltering: Quest = Enable (per texture), or ForceEnable (Unity's
    //   Filtering           default global limits; never changed here, so going back is exact).
    //   Texture Quality     the offset of one texture mipmap limit group, GroupName ("RecompWorld"), never the global
    //                       limit: Full Res = the group's value in the build (0, RenderParity creates the group), Half /
    //                       Quarter / Eighth Res = that + 1 / 2 / 3 (H3VR's names). Only textures whose serialized group
    //                       is GroupName get smaller: the world textures that recomp/player/mipgroups.py tags in the
    //                       converted content (every build: convert.py's texture stage). Everything
    //                       else keeps its full size by construction (UI, sprites, item icons, the in-game screens,
    //                       reticles, data textures, plugin textures). Run-time ignoreMipmapLimit was tried and cannot
    //                       work: Unity refuses it on textures that are not readable, which is every content texture.
    //                       "Built" = the stamp recomp_mipgroups.json in the content folder (-footlong-content) names the
    //                       group and every file it lists still has its recorded size, and the player has the group.
    //                       Not built: the row is greyed out and nothing is touched; the switch is ignored (one line).
    //                       The row runs Eighth Res (left, bar empty) to Full Res (right, bar full); the setting keeps
    //                       0 = Full Res.
    //                       Switch: -pcvr-texture-quality full|half|quarter|eighth (or 0..3) sets it for the session
    //                       without saving; moving the row hands control back to the row.
    public static class RecompGraphics
    {
        public static readonly float[] LodScales = { 1f, 1.5f, 2f, 3f, 4f, 8f };
        public static readonly float[] MeshLodThresholds = { 1f, 0.5f, 0.25f, 0f };
        static readonly float[] RenderScaleSteps = { 0.8f, 1f, 1.2f, 1.4f, 1.6f, 1.8f, 2f };
        static readonly int[] MsaaSteps = { 1, 2, 4, 8 };
        static readonly int[] AdditionalLightSteps = { 4, 6, 8 };

        public struct Snapshot
        {
            public float lodBias;
            public int maximumLODLevel;
            public int mipmapLimit;
            public AnisotropicFiltering anisotropic;
            public int qualityAntiAliasing;
            public float renderScale;
            public int msaa;
            public float eyeTextureScale;
            public HDRColorBufferPrecision hdrPrecision;
            public int colorGradingLutSize;
            public float meshLodThreshold;
            public int maxAdditionalLights;
            public bool softParticles;
            public bool realtimeReflectionProbes;

            // eyeTextureScale is left out: with XR running URP writes it from renderScale every frame (derived, logged only)
            public bool SameAs(Snapshot o) =>
                lodBias == o.lodBias && maximumLODLevel == o.maximumLODLevel && mipmapLimit == o.mipmapLimit && anisotropic == o.anisotropic
                && qualityAntiAliasing == o.qualityAntiAliasing && renderScale == o.renderScale && msaa == o.msaa
                && hdrPrecision == o.hdrPrecision && colorGradingLutSize == o.colorGradingLutSize
                && Mathf.Approximately(meshLodThreshold, o.meshLodThreshold) && maxAdditionalLights == o.maxAdditionalLights
                && softParticles == o.softParticles && realtimeReflectionProbes == o.realtimeReflectionProbes;

            public override string ToString() =>
                $"lodBias {lodBias:0.###}, maxLOD {maximumLODLevel}, mipLimit {mipmapLimit}, aniso {anisotropic}, QS.antiAliasing {qualityAntiAliasing}, " +
                $"URP renderScale {renderScale:0.###}, URP msaa {msaa}, XR eyeTextureScale {eyeTextureScale:0.###}, " +
                $"HDR {hdrPrecision}, LUT {colorGradingLutSize}, meshLod {meshLodThreshold:0.###}, maxAddLights {maxAdditionalLights}, softParticles {softParticles}, rtProbes {realtimeReflectionProbes}";
        }

        public static UniversalRenderPipelineAsset Asset => GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;

        public static Snapshot Read()
        {
            var a = Asset;
            return new Snapshot
            {
                lodBias = QualitySettings.lodBias,
                maximumLODLevel = QualitySettings.maximumLODLevel,
                mipmapLimit = QualitySettings.globalTextureMipmapLimit,
                anisotropic = QualitySettings.anisotropicFiltering,
                qualityAntiAliasing = QualitySettings.antiAliasing,
                renderScale = a != null ? a.renderScale : -1f,
                msaa = a != null ? a.msaaSampleCount : -1,
                eyeTextureScale = XRSettings.eyeTextureResolutionScale,
                hdrPrecision = a != null ? a.hdrColorBufferPrecision : HDRColorBufferPrecision._32Bits,
                colorGradingLutSize = a != null ? a.colorGradingLutSize : -1,
                meshLodThreshold = QualitySettings.meshLodThreshold,
                maxAdditionalLights = a != null ? a.maxAdditionalLightsCount : -1,
                softParticles = QualitySettings.softParticles,
                realtimeReflectionProbes = QualitySettings.realtimeReflectionProbes,
            };
        }

        // the engine values before this class changed anything (read once, at boot: RenderParity's / the build's values)
        public static Snapshot Base { get; private set; }
        static bool haveBase;
        static bool lodOver, scaleOver, msaaOver, anisoOver, texOver;
        static bool hdrOver, lutOver, meshLodOver, lightsOver, softParticlesOver, reflProbesOver;

        public static void CaptureBase()
        {
            if (haveBase) return;
            Base = Read();
            haveBase = true;
            Debug.Log("[Recomp] graphics: build values (the \"Quest\" options) " + Base);
        }

        // ------------------------------------------------------------------ options

        public static string[] LodLabels()
        {
            var a = new string[LodScales.Length];
            for (int i = 0; i < a.Length; i++) a[i] = i == 0 ? "Quest (1x)" : LodScales[i].ToString("0.#", CultureInfo.InvariantCulture) + "x";
            return a;
        }

        public static int LodIndex()
        {
            int i = Array.FindIndex(LodScales, x => Mathf.Approximately(x, RecompSettings.Current.lodBiasScale));
            return i < 0 ? 0 : i;
        }

        // Render Scale: option 0 = Quest (0 in the settings), then the steps that differ from the build's value
        public static List<float> RenderScaleOptions()
        {
            CaptureBase();
            // in order of scale, the Quest option (0 = the build's value, untouched) in its place: 0.8x | Quest (1.0x) |
            // 1.2x ... (user, 2026-12-09). The setting stores the scale (0 = Quest), never the option index.
            var l = new List<float>();
            bool placed = false;
            foreach (var x in RenderScaleSteps)
            {
                if (!placed && x >= Base.renderScale - 0.001f) { l.Add(0f); placed = true; }
                if (Mathf.Abs(x - Base.renderScale) > 0.001f) l.Add(x);
            }
            if (!placed) l.Add(0f);
            return l;
        }

        public static string[] RenderScaleLabels(List<float> opts)
        {
            var a = new string[opts.Count];
            for (int i = 0; i < a.Length; i++)
                a[i] = opts[i] == 0f ? $"Quest ({Base.renderScale.ToString("0.0#", CultureInfo.InvariantCulture)}x)" : opts[i].ToString("0.0#", CultureInfo.InvariantCulture) + "x";
            return a;
        }

        public static List<int> MsaaOptions()
        {
            CaptureBase();
            // ordered by sample count, the Quest option (0 = the build's value, untouched) in its place: Off | Quest (2x
            // MSAA) | 4x | 8x (user, round 12). The setting stores the sample count (0 = Quest), never the option index,
            // so the order can change without touching saved choices.
            var l = new List<int> { 0 };
            foreach (var x in MsaaSteps) if (x != Base.msaa) l.Add(x);
            l.Sort((a, b) => (a == 0 ? Base.msaa : a).CompareTo(b == 0 ? Base.msaa : b));
            return l;
        }

        public static string MsaaName(int samples) => samples <= 1 ? "Off" : samples + "x MSAA";

        public static string[] MsaaLabels(List<int> opts)
        {
            var a = new string[opts.Count];
            // the label follows the option's VALUE (0 = Quest), never its position: one table (MsaaOptions) for both
            // (recomp12: the labels still said Quest at position 0 after the options were reordered)
            for (int i = 0; i < a.Length; i++) a[i] = opts[i] == 0 ? $"Quest ({MsaaName(Base.msaa)})" : MsaaName(opts[i]);
            return a;
        }

        public static readonly string[] AnisotropicLabels = { "Quest (Per Texture)", "Forced On" };

        public static string[] HdrPrecisionLabels()
        {
            CaptureBase();
            return new[] { Base.hdrPrecision == HDRColorBufferPrecision._64Bits ? "Quest (64-bit)" : "Quest (32-bit)", "64-bit" };
        }

        public static string[] ColorLutLabels()
        {
            CaptureBase();
            return new[] { $"Quest ({Base.colorGradingLutSize})", "64" };
        }

        public static string[] MeshLodLabels()
        {
            CaptureBase();
            return new[]
            {
                $"Quest ({Base.meshLodThreshold.ToString("0.0#", CultureInfo.InvariantCulture)})",
                "High (0.5)",
                "Ultra (0.25)",
                "Max (0.0)",
            };
        }

        public static int MeshLodIndex()
        {
            int i = Array.FindIndex(MeshLodThresholds, x => Mathf.Approximately(x, RecompSettings.Current.meshLodThreshold));
            return i < 0 ? 0 : i;
        }

        public static List<int> AdditionalLightOptions()
        {
            CaptureBase();
            var l = new List<int> { 0 };
            foreach (var x in AdditionalLightSteps) if (x != Base.maxAdditionalLights) l.Add(x);
            l.Sort((a, b) => (a == 0 ? Base.maxAdditionalLights : a).CompareTo(b == 0 ? Base.maxAdditionalLights : b));
            return l;
        }

        public static string[] AdditionalLightLabels(List<int> opts)
        {
            var a = new string[opts.Count];
            for (int i = 0; i < a.Length; i++) a[i] = opts[i] == 0 ? $"Quest ({Base.maxAdditionalLights})" : opts[i].ToString(CultureInfo.InvariantCulture);
            return a;
        }

        // ------------------------------------------------------------------ texture quality

        public const string GroupName = "RecompWorld";
        public const string BuiltStamp = "recomp_mipgroups.json";
        // setting value (0 = Full Res) per slider position, left to right: Eighth Res with the bar empty, Full Res full
        public static readonly string[] TextureQualityLabels = { "Eighth Res", "Quarter Res", "Half Res", "Full Res" };
        static readonly string[] LevelNames = { "Full Res", "Half Res", "Quarter Res", "Eighth Res" };
        public const string TextureSwitch = "-pcvr-texture-quality";

        public static string TextureQualityName(int level) => level >= 0 && level < LevelNames.Length ? LevelNames[level] : LevelNames[0];
        public static int TextureSliderIndex(int level) => 3 - Mathf.Clamp(level, 0, 3);
        public static int TextureLevelAt(int index) => 3 - Mathf.Clamp(index, 0, 3);

        /// <summary>The switch's level (0..3), or -1 when it is not given or not understood.</summary>
        public static int ParseTextureSwitch(string[] args)
        {
            if (args == null) return -1;
            for (int i = 0; i < args.Length - 1; i++)
            {
                if (!string.Equals(args[i], TextureSwitch, StringComparison.OrdinalIgnoreCase)) continue;
                string v = (args[i + 1] ?? "").Trim().ToLowerInvariant();
                switch (v)
                {
                    case "full": case "0": return 0;
                    case "half": case "1": return 1;
                    case "quarter": case "2": return 2;
                    case "eighth": case "3": return 3;
                }
                return -1;
            }
            return -1;
        }

        [Serializable] class StampFile { public string name; public long size; }
        [Serializable] class Stamp { public int version; public string group; public bool partial; public int tagged; public StampFile[] entries; }

        static int built = -1;
        public static string BuiltReason { get; private set; } = "";

        /// <summary>The content is built for Texture Quality (read once, at the first use).</summary>
        public static bool TexturesBuilt
        {
            get
            {
                if (built < 0)
                {
                    string why;
                    bool ok;
                    try { ok = ReadBuilt(out why); }
                    catch (Exception ex) { ok = false; why = "the stamp could not be read: " + ex.Message; }
                    built = ok ? 1 : 0;
                    BuiltReason = why;
                    Debug.Log($"[Recomp] graphics: Texture Quality {(ok ? "is available" : "is not available")} ({why})");
                }
                return built == 1;
            }
        }

        static string ContentFolder()
        {
            var a = Environment.GetCommandLineArgs();
            int i = Array.IndexOf(a, "-footlong-content");
            return i >= 0 && i + 1 < a.Length ? a[i + 1] : null;
        }

        static bool ReadBuilt(out string why)
        {
            if (!TextureMipmapLimitGroups.HasGroup(GroupName)) { why = $"this build has no mipmap limit group {GroupName}"; return false; }
            string dir = ContentFolder();
            if (string.IsNullOrEmpty(dir)) { why = "no content folder on the command line"; return false; }
            string path = System.IO.Path.Combine(dir, BuiltStamp);
            if (!System.IO.File.Exists(path)) { why = "the content is not built for it (no " + BuiltStamp + ")"; return false; }
            var st = JsonUtility.FromJson<Stamp>(System.IO.File.ReadAllText(path));
            if (st == null || st.version != 1 || st.group != GroupName || st.entries == null || st.entries.Length == 0)
            { why = BuiltStamp + " is not one this build reads"; return false; }
            foreach (var e in st.entries)
            {
                var f = new System.IO.FileInfo(System.IO.Path.Combine(dir, e.name ?? ""));
                if (!f.Exists || f.Length != e.size) { why = $"{e.name} changed since it was built"; return false; }
            }
            why = $"{st.tagged} textures in {st.entries.Length} files{(st.partial ? ", partial (a developer's test)" : "")}";
            return true;
        }

        static int textureSwitch = -2;   // -2 = not read yet, -1 = none (or handed back to the row)

        /// <summary>The session's switch level, or -1 (also when the content is not built for it).</summary>
        public static int TextureSwitchLevel
        {
            get
            {
                if (textureSwitch == -2)
                {
                    try { textureSwitch = ParseTextureSwitch(Environment.GetCommandLineArgs()); }
                    catch (Exception) { textureSwitch = -1; }
                    if (textureSwitch >= 0 && !TexturesBuilt)
                    {
                        Debug.Log($"[Recomp] graphics: {TextureSwitch} is ignored. The texture quality options are not built.");
                        textureSwitch = -1;
                    }
                    else if (textureSwitch >= 0)
                        Debug.Log($"[Recomp] graphics: Texture Quality is {TextureQualityName(textureSwitch)} for this session ({TextureSwitch} on the command line). The saved choice is kept.");
                }
                return textureSwitch;
            }
        }

        /// <summary>The row was moved (or reset): the row decides from now on.</summary>
        public static void ReleaseTextureSwitch()
        {
            if (TextureSwitchLevel >= 0) Debug.Log($"[Recomp] graphics: {TextureSwitch} no longer applies. The row decides now.");
            textureSwitch = -1;
        }

        /// <summary>The level in effect: 0 when the content is not built for it.</summary>
        public static int TextureQualityLevel(RecompSettings s)
        {
            if (!TexturesBuilt) return 0;
            int sw = TextureSwitchLevel;
            return sw >= 0 ? sw : s != null ? s.textureQuality : 0;
        }

        static bool haveGroupBase;
        static TextureMipmapLimitSettings groupBase;

        /// <summary>The group's current offset, or int.MinValue when the player has no such group.</summary>
        public static int GroupBias()
        {
            try { return TextureMipmapLimitGroups.HasGroup(GroupName) ? QualitySettings.GetTextureMipmapLimitSettings(GroupName).limitBias : int.MinValue; }
            catch (Exception) { return int.MinValue; }
        }

        public static int GroupBaseBias => haveGroupBase ? groupBase.limitBias : 0;

        static void ApplyTextureQuality(RecompSettings s)
        {
            int level = TextureQualityLevel(s);
            if (level <= 0 && !texOver) return;     // Full Res, never changed: nothing is touched
            if (!haveGroupBase)
            {
                groupBase = QualitySettings.GetTextureMipmapLimitSettings(GroupName);
                haveGroupBase = true;
            }
            var want = level > 0
                ? new TextureMipmapLimitSettings { limitBiasMode = TextureMipmapLimitBiasMode.OffsetGlobalLimit, limitBias = groupBase.limitBias + level }
                : groupBase;
            var now = QualitySettings.GetTextureMipmapLimitSettings(GroupName);
            if (now.limitBias != want.limitBias || now.limitBiasMode != want.limitBiasMode)
                QualitySettings.SetTextureMipmapLimitSettings(GroupName, want);
            if (level != lastTextureLevel || !texOver)
                Debug.Log($"[Recomp] graphics: Texture Quality {TextureQualityName(level)} (group {GroupName} offset {want.limitBias})");
            lastTextureLevel = level;
            texOver = level > 0;
        }

        static int lastTextureLevel;

        // ------------------------------------------------------------------ apply

        public static void Apply(RecompSettings s)
        {
            CaptureBase();
            var a = Asset;
            // LOD distance
            if (!Mathf.Approximately(s.lodBiasScale, 1f))
            {
                float want = Base.lodBias * s.lodBiasScale;
                if (QualitySettings.lodBias != want) QualitySettings.lodBias = want;
                lodOver = true;
            }
            else if (lodOver)
            {
                QualitySettings.lodBias = Base.lodBias;
                lodOver = false;
            }
            // render scale
            if (a != null)
            {
                if (s.renderScale > 0f)
                {
                    if (a.renderScale != s.renderScale) a.renderScale = s.renderScale;
                    scaleOver = true;
                }
                else if (scaleOver)
                {
                    a.renderScale = Base.renderScale;
                    scaleOver = false;
                }
                // anti-aliasing
                if (s.msaa > 0)
                {
                    if (a.msaaSampleCount != s.msaa) a.msaaSampleCount = s.msaa;
                    msaaOver = true;
                }
                else if (msaaOver)
                {
                    a.msaaSampleCount = Base.msaa;
                    msaaOver = false;
                }
                // HDR color buffer precision
                if (s.hdr64Bit)
                {
                    if (a.hdrColorBufferPrecision != HDRColorBufferPrecision._64Bits) a.hdrColorBufferPrecision = HDRColorBufferPrecision._64Bits;
                    hdrOver = true;
                }
                else if (hdrOver)
                {
                    a.hdrColorBufferPrecision = Base.hdrPrecision;
                    hdrOver = false;
                }
                // color grading LUT size
                if (s.colorLut64)
                {
                    if (a.colorGradingLutSize != 64) a.colorGradingLutSize = 64;
                    lutOver = true;
                }
                else if (lutOver)
                {
                    a.colorGradingLutSize = Base.colorGradingLutSize;
                    lutOver = false;
                }
                // per-object additional lights (stays inside RecompLightLimits' 32-light shader cap)
                if (s.maxAdditionalLights > 0)
                {
                    if (a.maxAdditionalLightsCount != s.maxAdditionalLights) a.maxAdditionalLightsCount = s.maxAdditionalLights;
                    lightsOver = true;
                }
                else if (lightsOver)
                {
                    a.maxAdditionalLightsCount = Base.maxAdditionalLights;
                    lightsOver = false;
                }
            }
            // anisotropic filtering
            if (s.anisotropic == 1)
            {
                if (QualitySettings.anisotropicFiltering != AnisotropicFiltering.ForceEnable) QualitySettings.anisotropicFiltering = AnisotropicFiltering.ForceEnable;
                if (!anisoOver) Texture.SetGlobalAnisotropicFilteringLimits(16, 16);
                anisoOver = true;
            }
            else if (anisoOver)
            {
                QualitySettings.anisotropicFiltering = Base.anisotropic;
                Texture.SetGlobalAnisotropicFilteringLimits(-1, -1);
                anisoOver = false;
            }
            // mesh LOD threshold (Unity 6000.3)
            if (!Mathf.Approximately(s.meshLodThreshold, 1f))
            {
                if (!Mathf.Approximately(QualitySettings.meshLodThreshold, s.meshLodThreshold)) QualitySettings.meshLodThreshold = s.meshLodThreshold;
                meshLodOver = true;
            }
            else if (meshLodOver)
            {
                QualitySettings.meshLodThreshold = Base.meshLodThreshold;
                meshLodOver = false;
            }
            // soft particles
            if (s.softParticles)
            {
                if (!QualitySettings.softParticles) QualitySettings.softParticles = true;
                softParticlesOver = true;
            }
            else if (softParticlesOver)
            {
                QualitySettings.softParticles = Base.softParticles;
                softParticlesOver = false;
            }
            // realtime reflection probes
            if (s.realtimeReflectionProbes)
            {
                if (!QualitySettings.realtimeReflectionProbes) QualitySettings.realtimeReflectionProbes = true;
                reflProbesOver = true;
            }
            else if (reflProbesOver)
            {
                QualitySettings.realtimeReflectionProbes = Base.realtimeReflectionProbes;
                reflProbesOver = false;
            }
            // texture quality
            try { ApplyTextureQuality(s); }
            catch (Exception ex)
            {
                if (!textureFailedLogged) Debug.LogWarning("[Recomp] graphics: Texture Quality could not be applied: " + ex.Message);
                textureFailedLogged = true;
            }
            // the graphics memory line a few seconds after one of the levers that move it changed (RecompGpuMemory)
            try { NoteChange(s); } catch (Exception) { }
        }

        static bool textureFailedLogged;

        static bool haveSeen;
        static int seenTexture, seenMsaa;
        static float seenScale;

        // every Apply: three compares; the labels are made only when a value changed (the first Apply only remembers)
        static void NoteChange(RecompSettings s)
        {
            int tex = TextureQualityLevel(s);
            if (!haveSeen)
            {
                seenTexture = tex; seenScale = s.renderScale; seenMsaa = s.msaa;
                haveSeen = true;
                return;
            }
            if (tex != seenTexture)
            {
                seenTexture = tex;
                RecompGpuMemory.AfterChange("Texture Quality", TextureQualityName(tex));
            }
            if (s.renderScale != seenScale)
            {
                seenScale = s.renderScale;
                RecompGpuMemory.AfterChange("Render Scale", RenderScaleLabels(new List<float> { s.renderScale })[0]);
            }
            if (s.msaa != seenMsaa)
            {
                seenMsaa = s.msaa;
                RecompGpuMemory.AfterChange("Anti-Aliasing", MsaaLabels(new List<int> { s.msaa })[0]);
            }
        }

        public static bool AnyOverride => lodOver || scaleOver || msaaOver || anisoOver || texOver || hdrOver || lutOver || meshLodOver || lightsOver || softParticlesOver || reflProbesOver;
    }
}
