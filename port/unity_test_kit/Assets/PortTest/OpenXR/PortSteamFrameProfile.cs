// Port-added (port/REPAIRS.md #355): OpenXR interaction profile for Valve Steam Frame controllers, which Unity's OpenXR
// package (1.16.1) does not ship. Component paths follow ValveSoftware/Unity
// com.valvesoftware.openxr.utils/Runtime/Interactions/SteamFrameControllerProfile.cs
// (XR_VALVE_frame_controller_interaction, /interaction_profiles/valve/frame_controller_valve).
// Physical layout is asymmetric: the right hand has A/B/X/Y + Menu; the left hand has a D-pad + View (no /input/x or
// /input/y on leftHand, so PortControllerProfile.Common is not used). Legacy usages follow Unity's Oculus Touch profile:
// right A/B and left D-pad down/up = Primary/Secondary (matching Vive wand and WMR and avoiding diagonal rocker presses),
// left View and right Menu = MenuButton, thumbstick = Primary2DAxis, grip pose = Device, aim pose = Pointer.
// No Input System layout: the game reads the legacy XR devices only.
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.XR;
using UnityEngine.XR.OpenXR;
using UnityEngine.XR.OpenXR.Features;
#if UNITY_EDITOR
using UnityEditor;
#endif

namespace PortTest.OpenXR
{
#if UNITY_EDITOR
    [UnityEditor.XR.OpenXR.Features.OpenXRFeature(UiName = "Port: Valve Steam Frame Controller Profile",
        BuildTargetGroups = new[] { BuildTargetGroup.Standalone },
        Company = "PortTest", Desc = "/interaction_profiles/valve/frame_controller_valve for the PC port",
        OpenxrExtensionStrings = "XR_VALVE_frame_controller_interaction", Version = "0.0.1",
        Category = UnityEditor.XR.OpenXR.Features.FeatureCategory.Interaction, FeatureId = featureId)]
#endif
    public class PortSteamFrameProfile : PortControllerProfile
    {
        public const string featureId = "com.porttest.openxr.feature.input.steamframe";
        protected override string ProfilePath => "/interaction_profiles/valve/frame_controller_valve";
        protected override string ExtensionName => "XR_VALVE_frame_controller_interaction";
        protected override string DeviceName => "Steam Frame Controller OpenXR (port)";
        protected override string Manufacturer => "Valve";
        protected override string MapName => "portsteamframe";
        protected override Binding[] Bindings => new[]
        {
            new Binding("primarybutton", ActionType.Binary, "PrimaryButton", "/input/dpad_down/click", Hand.Left),
            new Binding("primarybutton", ActionType.Binary, "PrimaryButton", "/input/a/click", Hand.Right),
            new Binding("primarytouched", ActionType.Binary, "PrimaryTouch", "/input/dpad_down/touch", Hand.Left),
            new Binding("primarytouched", ActionType.Binary, "PrimaryTouch", "/input/a/touch", Hand.Right),
            new Binding("secondarybutton", ActionType.Binary, "SecondaryButton", "/input/dpad_up/click", Hand.Left),
            new Binding("secondarybutton", ActionType.Binary, "SecondaryButton", "/input/b/click", Hand.Right),
            new Binding("secondarytouched", ActionType.Binary, "SecondaryTouch", "/input/dpad_up/touch", Hand.Left),
            new Binding("secondarytouched", ActionType.Binary, "SecondaryTouch", "/input/b/touch", Hand.Right),
            new Binding("menu", ActionType.Binary, "MenuButton", "/input/view/click", Hand.Left),
            new Binding("menu", ActionType.Binary, "MenuButton", "/input/menu/click", Hand.Right),
            new Binding("menutouched", ActionType.Binary, "MenuTouch", "/input/view/touch", Hand.Left),
            new Binding("menutouched", ActionType.Binary, "MenuTouch", "/input/menu/touch", Hand.Right),
            new Binding("grip", ActionType.Axis1D, "Grip", "/input/squeeze/value"),
            new Binding("grippressed", ActionType.Binary, "GripButton", "/input/squeeze/click"),
            new Binding("griptouched", ActionType.Binary, "GripTouch", "/input/squeeze/touch"),
            new Binding("trigger", ActionType.Axis1D, "Trigger", "/input/trigger/value"),
            new Binding("triggerpressed", ActionType.Binary, "TriggerButton", "/input/trigger/click"),
            new Binding("triggertouched", ActionType.Binary, "TriggerTouch", "/input/trigger/touch"),
            new Binding("thumbstick", ActionType.Axis2D, "Primary2DAxis", "/input/thumbstick"),
            new Binding("thumbstickclicked", ActionType.Binary, "Primary2DAxisClick", "/input/thumbstick/click"),
            new Binding("thumbsticktouched", ActionType.Binary, "Primary2DAxisTouch", "/input/thumbstick/touch"),
            new Binding("shoulder", ActionType.Binary, "ShoulderButton", "/input/shoulder/click"),
            new Binding("shouldertouched", ActionType.Binary, "ShoulderTouch", "/input/shoulder/touch"),
            new Binding("devicepose", ActionType.Pose, "Device", "/input/grip/pose"),
            new Binding("pointer", ActionType.Pose, "Pointer", "/input/aim/pose"),
            new Binding("haptic", ActionType.Vibrate, "Haptic", "/output/haptic"),
        };
    }
}
