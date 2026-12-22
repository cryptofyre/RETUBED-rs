using System.Linq;
using UnityEditor;
using UnityEditor.XR.Management;
using UnityEditor.XR.Management.Metadata;
using UnityEditor.XR.OpenXR.Features;
using UnityEngine;
using UnityEngine.XR.Management;
using UnityEngine.XR.OpenXR;

namespace PortTest.Editor
{
    // PC VR settings for the Windows player (called by PortTestSetup.Build through reflection, so the base kit also
    // compiles in projects without OpenXR): the OpenXR loader for Standalone, started with the app (no headset ->
    // the player runs on the desktop and the game's Platform picks PCVRPlatform either way, REPAIRS #074), the
    // controller interaction profiles PC headsets present, and multi-pass rendering (the shipped Quest shader
    // programs are known to work non-stereo in the PC player; their stereo variants are untested on PC).
    public static class XrSetup
    {
        // Every controller profile a PC runtime may present (REPAIRS #355, work package controllers): the runtime picks
        // the one matching the physical controller when the app suggests it, and remaps the others (SteamVR, VDXR)
        // or gives no input at all (runtimes that cannot remap). Footlong.PortCompat.ControllerProfiles (#353/#354)
        // knows each one's legacy device name and fills its gaps.
        static readonly string[] Profiles =
        {
            "com.unity.openxr.feature.input.oculustouch",               // Rift / Rift S / Quest 1-2 Touch; every Meta controller on SteamVR / VDXR
            "com.unity.openxr.feature.input.metaquestplus",             // Quest 3 / 3S Touch Plus (XR_META_touch_controller_plus)
            "com.unity.openxr.feature.input.metaquestpro",              // Touch Pro (XR_FB_touch_controller_pro)
            "com.unity.openxr.feature.input.valveindex",                // Index (SteamVR)
            "com.unity.openxr.feature.input.htcvive",                   // Vive / Vive Pro wands (SteamVR)
            "com.unity.openxr.feature.input.microsoftmotioncontroller", // Windows Mixed Reality motion controllers (WMR runtime, SteamVR)
            "com.unity.openxr.feature.input.hpreverb",                  // HP Reverb G2 controllers (XR_EXT_hp_mixed_reality_controller)
            "com.unity.openxr.feature.input.khrsimpleprofile",          // fallback
            "com.porttest.openxr.feature.input.htcvivecosmos",          // kit PortOpenXRProfiles (XR_HTC_vive_cosmos_controller_interaction)
            "com.porttest.openxr.feature.input.htcvivefocus3",          // kit (XR_HTC_vive_focus3_controller_interaction)
            "com.porttest.openxr.feature.input.pico4",                  // kit (XR_BD_controller_interaction)
            "com.porttest.openxr.feature.input.piconeo3",               // kit (XR_BD_controller_interaction)
            "com.porttest.openxr.feature.input.steamframe",             // kit (XR_VALVE_frame_controller_interaction)
            "com.unity.openxr.feature.input.eyetracking",               // eye gaze (XR_EXT_eye_gaze_interaction): RecompFoveation; absent on a runtime without it
            "com.porttest.openxr.feature.handtracking",                 // kit PortHandTracking (XR_EXT_hand_tracking joints): RecompFingers
        };

        public static void Configure()
        {
            const BuildTargetGroup group = BuildTargetGroup.Standalone;
            EditorBuildSettings.TryGetConfigObject(XRGeneralSettings.k_SettingsKey, out XRGeneralSettingsPerBuildTarget perTarget);
            if (perTarget == null)
            {
                perTarget = AssetDatabase.LoadAssetAtPath<XRGeneralSettingsPerBuildTarget>("Assets/XR/XRGeneralSettingsPerBuildTarget.asset");
                if (perTarget == null)
                {
                    perTarget = ScriptableObject.CreateInstance<XRGeneralSettingsPerBuildTarget>();
                    System.IO.Directory.CreateDirectory("Assets/XR");
                    AssetDatabase.CreateAsset(perTarget, "Assets/XR/XRGeneralSettingsPerBuildTarget.asset");
                }
                EditorBuildSettings.AddConfigObject(XRGeneralSettings.k_SettingsKey, perTarget, true);
            }
            if (!perTarget.HasSettingsForBuildTarget(group)) perTarget.CreateDefaultSettingsForBuildTarget(group);
            if (!perTarget.HasManagerSettingsForBuildTarget(group)) perTarget.CreateDefaultManagerSettingsForBuildTarget(group);
            var settings = perTarget.SettingsForBuildTarget(group);
            settings.InitManagerOnStart = true;
            bool assigned = XRPackageMetadataStore.AssignLoader(settings.Manager, typeof(OpenXRLoader).FullName, group);

            var openxr = OpenXRSettings.GetSettingsForBuildTargetGroup(group);
            if (openxr != null)
            {
                openxr.renderMode = OpenXRSettings.RenderMode.MultiPass;
                // features of kit classes are added to the settings asset by the OpenXR editor on domain reload; make sure
                // they exist before enabling (no-op when present)
                FeatureHelpers.RefreshFeatures(group);
                var found = FeatureHelpers.GetFeaturesWithIdsForBuildTarget(group, Profiles);
                foreach (var f in found)
                {
                    f.enabled = true;
                    EditorUtility.SetDirty(f);
                }
                var missing = Profiles.Where(id => FeatureHelpers.GetFeaturesWithIdsForBuildTarget(group, new[] { id }).Length == 0).ToArray();
                if (missing.Length > 0) Debug.LogWarning("[PortTest] XR: interaction profile features not found: " + string.Join(", ", missing));
                EditorUtility.SetDirty(openxr);
            }
            EditorUtility.SetDirty(settings);
            EditorUtility.SetDirty(settings.Manager);
            EditorUtility.SetDirty(perTarget);
            AssetDatabase.SaveAssets();
            var loaders = string.Join(", ", settings.Manager.activeLoaders.Select(l => l.GetType().Name));
            var on = openxr == null ? "-" : string.Join(", ", openxr.GetFeatures().Where(f => f.enabled).Select(f => f.GetType().Name));
            Debug.Log($"[PortTest] XR: Standalone loaders [{loaders}] (assigned now: {assigned}), init on start, render mode {openxr?.renderMode}; features on: {on}");
        }
    }
}
