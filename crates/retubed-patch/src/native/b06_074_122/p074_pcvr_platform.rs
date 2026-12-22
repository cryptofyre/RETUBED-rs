use crate::lib_helpers::{build_table_path, py_float_repr_f, read_text_lf, relift};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, Context, Result};
use serde_json::Value;

const PCVR_TEMPLATE: &str = "\
// Port-added (port/REPAIRS.md #074) - NOT recovered code: the PC VR platform.\n\
using System;\n\
using System.IO;\n\
using System.Linq;\n\
using BrainCloud;\n\
using UnityEngine;\n\
using UnityEngine.XR;\n\
\n\
namespace Footlong.Platforms\n\
{\n\
\tpublic class PCVRPlatform : PlatformBase\n\
\t{\n\
\t\tprivate readonly HandPose leftHandPose = new HandPose(Input.XRHand.Left);\n\
\n\
\t\tprivate readonly HandPose rightHandPose = new HandPose(Input.XRHand.Right);\n\
\n\
\t\tprivate static string Arg(string name)\n\
\t\t{\n\
\t\t\tstring[] args = Environment.GetCommandLineArgs();\n\
\t\t\tfor (int i = 0; i < args.Length - 1; i++)\n\
\t\t\t{\n\
\t\t\t\tif (args[i] == name)\n\
\t\t\t\t{\n\
\t\t\t\t\treturn args[i + 1];\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\treturn null;\n\
\t\t}\n\
\n\
\t\tpublic override string AudioOutputDeviceId => \"\";\n\
\n\
\t\tpublic override string ContentLoadPath\n\
\t\t{\n\
\t\t\tget\n\
\t\t\t{\n\
\t\t\t\tstring dir = Arg(\"-footlong-content\");\n\
\t\t\t\tif (string.IsNullOrEmpty(dir))\n\
\t\t\t\t{\n\
\t\t\t\t\tdir = Path.Combine(Path.GetDirectoryName(Application.dataPath), \"Content\");\n\
\t\t\t\t}\n\
\t\t\t\treturn dir;\n\
\t\t\t}\n\
\t\t}\n\
\n\
\t\tpublic override bool IsDevice => XRSettings.isDeviceActive;\n\
\n\
\t\tpublic override IPlatformOnlineServicesProvider OnlineServicesProvider { get; } = new PCOfflineServicesProvider();\n\
\n\
\t\tpublic override Awaitable InitializeAsync()\n\
\t\t{\n\
\t\t\tDebug.Log(\"[PCVRPlatform] XR device: \" + (XRSettings.isDeviceActive ? XRSettings.loadedDeviceName : \"none (desktop)\") + \"; content: \" + ContentLoadPath);\n\
\t\t\treturn Awaitable.NextFrameAsync();\n\
\t\t}\n\
\n\
\t\tpublic override HandPose GetHandTracking(Input.XRHand hand)\n\
\t\t{\n\
\t\t\treturn (hand != Input.XRHand.Left) ? rightHandPose : leftHandPose;\n\
\t\t}\n\
\n\
\t\t// As MetaPlatform's fallback hand animation (controllers without hand tracking): every frame the free hand's\n\
\t\t// pose is the default open hand with the thumb (touching a face button / stick / thumbrest), index (trigger)\n\
\t\t// and the other three fingers (grip) curled toward the game's \"ClosedHand\" HandPoseAsset. Without it the pose\n\
\t\t// was all zero quaternions: the gloves' finger physics (GlovesFloppyFingers) chased a degenerate target.\n\
\t\tprivate struct FallbackHandState\n\
\t\t{\n\
\t\t\tpublic float thumbTouchSmooth;\n\
\n\
\t\t\tpublic float indexTouchSmooth;\n\
\n\
\t\t\tpublic float indexCurlSmooth;\n\
\n\
\t\t\tpublic float gripTouchSmooth;\n\
\n\
\t\t\tpublic float gripCurlSmooth;\n\
\t\t}\n\
\n\
\t\tprivate FallbackHandState fallbackHandStateLeft;\n\
\n\
\t\tprivate FallbackHandState fallbackHandStateRight;\n\
\n\
\t\tprivate void Update()\n\
\t\t{\n\
\t\t\tDoFallbackHandAnim(Input.XRHand.Left, ref fallbackHandStateLeft, leftHandPose);\n\
\t\t\tDoFallbackHandAnim(Input.XRHand.Right, ref fallbackHandStateRight, rightHandPose);\n\
\t\t}\n\
\n\
\t\tprivate static float Smooth(float current, float target, float rate)\n\
\t\t{\n\
\t\t\treturn current + (target - current) * Mathf.Clamp01(HandAnimator.HandDeltaTime * rate);\n\
\t\t}\n\
\n\
\t\tprivate static void DoFallbackHandAnim(Input.XRHand hand, ref FallbackHandState state, HandPose pose)\n\
\t\t{\n\
\t\t\tpose.ResetToDefault();\n\
\t\t\tInput input = Singleton<Input>.I;\n\
\t\t\tif (!(bool)input)\n\
\t\t\t{\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tbool thumb = input.GetTouch(Input.XRKeyCode.Primary, hand) || input.GetTouch(Input.XRKeyCode.Secondary, hand) || input.GetTouch(Input.XRKeyCode.Stick, hand) || input.GetTouch(Input.XRKeyCode.Thumbrest, hand);\n\
\t\t\tstate.thumbTouchSmooth = Smooth(state.thumbTouchSmooth, thumb ? 1f : 0f, 30f);\n\
\t\t\tfloat trigger = input.GetAxis1D(Input.XRKeyCode.Trigger, hand);\n\
\t\t\tbool triggerTouched = input.GetTouch(Input.XRKeyCode.Trigger, hand) || 0.01f < trigger;\n\
\t\t\tfloat triggerRest = triggerTouched ? 0.3f : 0f;\n\
\t\t\tstate.indexTouchSmooth = Smooth(state.indexTouchSmooth, triggerTouched ? 1f : 0f, 30f);\n\
\t\t\tstate.indexCurlSmooth = Smooth(state.indexCurlSmooth, triggerRest + Mathf.Clamp01(trigger) * (1f - triggerRest), 50f);\n\
\t\t\tfloat grip = input.GetAxis1D(Input.XRKeyCode.Grip, hand);\n\
\t\t\tbool gripTouched = input.GetTouch(Input.XRKeyCode.Grip, hand) || 0.01f < grip;\n\
\t\t\tfloat gripRest = gripTouched ? 0.3f : 0f;\n\
\t\t\tstate.gripTouchSmooth = Smooth(state.gripTouchSmooth, gripTouched ? 1f : 0f, 30f);\n\
\t\t\tstate.gripCurlSmooth = Smooth(state.gripCurlSmooth, gripRest + Mathf.Clamp01(grip) * (1f - gripRest), 50f);\n\
\t\t\tHandPose fist = (hand != Input.XRHand.Left) ? FistRight : FistLeft;\n\
\t\t\tfor (int i = 0; i < 26; i++)\n\
\t\t\t{\n\
\t\t\t\tfloat curl;\n\
\t\t\t\tswitch (HandPose.GetFingerFromBone(i))\n\
\t\t\t\t{\n\
\t\t\t\tcase -1:\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\tcase 0:\n\
\t\t\t\t\tcurl = state.thumbTouchSmooth;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase 1:\n\
\t\t\t\t\tcurl = state.indexCurlSmooth;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase 2:\n\
\t\t\t\tcase 3:\n\
\t\t\t\tcase 4:\n\
\t\t\t\t\tcurl = state.gripCurlSmooth;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tdefault:\n\
\t\t\t\t\tcurl = 0f;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t\tpose.bonePositions[i] = Vector3.Lerp(pose.bonePositions[i], fist.bonePositions[i], Mathf.Clamp01(curl));\n\
\t\t\t\tpose.boneRotations[i] = Quaternion.Slerp(pose.boneRotations[i], fist.boneRotations[i], curl);\n\
\t\t\t}\n\
\t\t}\n\
\n\
\t\tprivate static HandPose MakePose(Input.XRHand hand, float[] p, float[] r)\n\
\t\t{\n\
\t\t\tHandPose pose = new HandPose(hand);\n\
\t\t\tfor (int i = 0; i < 26; i++)\n\
\t\t\t{\n\
\t\t\t\tpose.bonePositions[i] = new Vector3(p[3 * i], p[3 * i + 1], p[3 * i + 2]);\n\
\t\t\t\tpose.boneRotations[i] = new Quaternion(r[4 * i], r[4 * i + 1], r[4 * i + 2], r[4 * i + 3]);\n\
\t\t\t}\n\
\t\t\treturn pose;\n\
\t\t}\n\
\n\
\t\t// the game's \"ClosedHand\" HandPoseAsset (MetaPlatform.handPoseFist), from the APK (_analysis/asset_spike/handposes.py)\n\
\t\tprivate static readonly HandPose FistLeft = MakePose(Input.XRHand.Left, new float[] { @FIST_LEFT_POS@ }, new float[] { @FIST_LEFT_ROT@ });\n\
\n\
\t\tprivate static readonly HandPose FistRight = MakePose(Input.XRHand.Right, new float[] { @FIST_RIGHT_POS@ }, new float[] { @FIST_RIGHT_ROT@ });\n\
\n\
\t\t/// <summary>Test hook (port/unity_test_kit, PortTest.Game): when set and returning a pose, that pose (in the\n\
\t\t/// controllers' parent space, like a tracked pose) is used for the hand instead of the XR device.</summary>\n\
\t\tpublic static Func<Input.XRHand, Pose?> ControllerPoseOverride;\n\
\n\
\t\tprivate static readonly InputFeatureUsage<Vector3> PointerPosition = new InputFeatureUsage<Vector3>(\"PointerPosition\");\n\
\n\
\t\tprivate static readonly InputFeatureUsage<Quaternion> PointerRotation = new InputFeatureUsage<Quaternion>(\"PointerRotation\");\n\
\n\
\t\t// -pcvr-controller-pose grip45: DeckardPlatform's mapping (the OpenXR grip pose pitched 45 degrees) instead\n\
\t\tprivate static readonly bool UseGrip45 = Arg(\"-pcvr-controller-pose\") == \"grip45\";\n\
\n\
\t\t// The Quest build (MetaPlatform) uses the OVR controller pose (OVRInput.GetLocalController*), which on Meta's\n\
\t\t// OpenXR runtime is the controller's aim pose - the hand and grab-point offsets in the content are authored\n\
\t\t// against it. With the grip pose pitched 45 degrees (DeckardPlatform's mapping, for the Steam Frame's\n\
\t\t// controllers) a held gun sat pitched up against the Quest version. The aim pose when the runtime reports one\n\
\t\t// (OpenXR interaction profiles do), else DeckardPlatform's mapping.\n\
\t\tpublic override Pose GetControllerTracking(Input.XRHand hand)\n\
\t\t{\n\
\t\t\tPose? overridden = ControllerPoseOverride?.Invoke(hand);\n\
\t\t\tif (overridden.HasValue)\n\
\t\t\t{\n\
\t\t\t\treturn overridden.Value;\n\
\t\t\t}\n\
\t\t\tInputDevice device = InputDevices.GetDeviceAtXRNode((hand != Input.XRHand.Left) ? XRNode.RightHand : XRNode.LeftHand);\n\
\t\t\tif (!UseGrip45 && device.TryGetFeatureValue(PointerPosition, out Vector3 aimPosition) && device.TryGetFeatureValue(PointerRotation, out Quaternion aimRotation))\n\
\t\t\t{\n\
\t\t\t\treturn new Pose(aimPosition, aimRotation);\n\
\t\t\t}\n\
\t\t\tdevice.TryGetFeatureValue(CommonUsages.devicePosition, out Vector3 position);\n\
\t\t\tif (!device.TryGetFeatureValue(CommonUsages.deviceRotation, out Quaternion rotation))\n\
\t\t\t{\n\
\t\t\t\trotation = Quaternion.identity;\n\
\t\t\t}\n\
\t\t\treturn new Pose(position, rotation * Quaternion.Euler(45f, 0f, 0f));\n\
\t\t}\n\
\n\
\t\tpublic override void ShowOverlay(OverlayRenderer overlay)\n\
\t\t{\n\
\t\t}\n\
\n\
\t\tpublic override void HideOverlay(OverlayRenderer overlay)\n\
\t\t{\n\
\t\t}\n\
\n\
\t\tprivate sealed class PCOfflineServicesProvider : IPlatformOnlineServicesProvider\n\
\t\t{\n\
\t\t\tpublic bool TryBeginAuthenticate(BrainCloudWrapper wrapper, SuccessCallback successCallback, FailureCallback failureCallback)\n\
\t\t\t{\n\
\t\t\t\treturn false;   // offline: no account backend on PC (yet)\n\
\t\t\t}\n\
\n\
\t\t\tpublic string GetDisplayName()\n\
\t\t\t{\n\
\t\t\t\treturn Environment.UserName;\n\
\t\t\t}\n\
\n\
\t\t\tpublic OnlinePlatform GetPlatform()\n\
\t\t\t{\n\
\t\t\t\treturn OnlinePlatform.Editor;\n\
\t\t\t}\n\
\n\
\t\t\tpublic string GetAvatarUrl()\n\
\t\t\t{\n\
\t\t\t\treturn \"\";\n\
\t\t\t}\n\
\n\
\t\t\tpublic string[] GetOwnedDlc()\n\
\t\t\t{\n\
\t\t\t\tstring extra = Arg(\"-footlong-modules\");\n\
\t\t\t\tstring[] more = string.IsNullOrEmpty(extra) ? Array.Empty<string>() : extra.Split(new[] { ',' }, StringSplitOptions.RemoveEmptyEntries);\n\
\t\t\t\treturn new[] { \"footlong.base\" }.Concat(more).Distinct().ToArray();\n\
\t\t\t}\n\
\n\
\t\t\tpublic Awaitable<bool> PromptPurchaseDlc(string sku)\n\
\t\t\t{\n\
\t\t\t\tAwaitableCompletionSource<bool> source = new AwaitableCompletionSource<bool>();\n\
\t\t\t\tsource.SetResult(false);\n\
\t\t\t\treturn source.Awaitable;\n\
\t\t\t}\n\
\n\
\t\t\tpublic Awaitable BeginInstallDlc(string sku, Action<float> progressCallback, Action completeCallback)\n\
\t\t\t{\n\
\t\t\t\tcompleteCallback?.Invoke();\n\
\t\t\t\treturn Awaitable.NextFrameAsync();\n\
\t\t\t}\n\
\t\t}\n\
\t}\n\
}\n";

const PLATFORM_INIT: &str = "\
\t\t// REPAIRED (port/REPAIRS.md #074): re-lifted from CG_InitializePlatformAsync_d__14; PORT: PCVRPlatform on PC\n\
\t\tprivate async Awaitable InitializePlatformAsync()\n\
\t\t{\n\
\t\t\tawait Awaitable.WaitForSecondsAsync(0.25f);\n\
\t\t\tXRLoader activeLoader = (XRGeneralSettings.Instance != null && XRGeneralSettings.Instance.Manager != null) ? XRGeneralSettings.Instance.Manager.activeLoader : null;\n\
\t\t\tif (!Application.isMobilePlatform)\n\
\t\t\t{\n\
\t\t\t\tDebug.Log(\"[Platform] PC build, XR loader: \" + ((activeLoader != null) ? activeLoader.name : \"none\") + \" -> PCVRPlatform\");\n\
\t\t\t\tCurrent = new GameObject(\"PCVRPlatform\", typeof(PCVRPlatform)).GetComponent<PCVRPlatform>();\n\
\t\t\t}\n\
\t\t\telse if (activeLoader != null)\n\
\t\t\t{\n\
\t\t\t\tDebug.Log(\"activeLoader: \" + activeLoader.name);\n\
\t\t\t\tstring[] availableExtensions = OpenXRRuntime.GetAvailableExtensions();\n\
\t\t\t\tDebug.Log(\"Loaded OpenXR Extensions: \" + string.Join(\", \", availableExtensions));\n\
\t\t\t\tforeach (PlatformData platformData in _platforms)\n\
\t\t\t\t{\n\
\t\t\t\t\tforeach (string extension in availableExtensions)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (platformData.Name == extension)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tDebug.Log(\"Found extension '\" + platformData.Name + \"' for platform '\" + platformData.Prefab.name + \"'\");\n\
\t\t\t\t\t\t\tCurrent = UnityEngine.Object.Instantiate(platformData.Prefab);\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\tif (Current == null)\n\
\t\t\t\t{\n\
\t\t\t\t\tDebug.LogError(\"No platform found that contains extension '\" + activeLoader.name + \"'!\");\n\
\t\t\t\t\tCurrent = UnityEngine.Object.Instantiate(_defaultPlatformPrefab);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tDebug.LogWarning(\"No active XR Loader found, falling back to default platform.\");\n\
\t\t\t\tCurrent = UnityEngine.Object.Instantiate(_defaultPlatformPrefab);\n\
\t\t\t}\n\
\t\t\tUnityEngine.Object.DontDestroyOnLoad(((PlatformBase)Current).gameObject);\n\
\t\t\tDebug.Log($\"Initializing with platform {Current}\");\n\
\t\t\tawait Current.InitializeAsync();\n\
\t\t\tIsInitialized = true;\n\
\t\t}\n";

const STARTUP_LOADING: &str = "\
\t\t// REPAIRED (port/REPAIRS.md #074): re-lifted from CG_LoadingSequence_d__8 (Platform's statics were raw loads)\n\
\t\tprivate async void LoadingSequence()\n\
\t\t{\n\
\t\t\tawait Awaitable.WaitForSecondsAsync(2f);\n\
\t\t\tDebug.Log(\"[Loading] Waiting for Platform\");\n\
\t\t\twhile (!Platform.IsInitialized)\n\
\t\t\t{\n\
\t\t\t\tawait Awaitable.NextFrameAsync();\n\
\t\t\t}\n\
\t\t\tawait Awaitable.WaitForSecondsAsync(2f);\n\
\t\t\tscreens[0].SetActive(value: false);\n\
\t\t\tscreens[1].SetActive(value: true);\n\
\t\t\tDebug.Log(\"[Loading] Loading content\");\n\
\t\t\tawait ContentLoadManager.Initialize(Platform.Current.ContentLoadPath, Platform.Current.OnlineServicesProvider.GetOwnedDlc());\n\
\t\t\tawait Awaitable.WaitForSecondsAsync(2f);\n\
\t\t\tscreens[1].SetActive(value: false);\n\
\t\t\tscreens[2].SetActive(value: true);\n\
\t\t\tstring initialSceneRefStr = \"extref://footlong.base/SceneDef_StartScreen\";\n\
\t\t\tif (BuildDebugOverrides.Instance != null && !string.IsNullOrEmpty(BuildDebugOverrides.Instance.InitialSceneRef))\n\
\t\t\t{\n\
\t\t\t\tinitialSceneRefStr = BuildDebugOverrides.Instance.InitialSceneRef;\n\
\t\t\t}\n\
\t\t\tawait Awaitable.WaitForSecondsAsync(1f);\n\
\t\t\tif (ExternalReference<SceneDef>.Create(initialSceneRefStr).TryGetAsset(out SceneDef asset))\n\
\t\t\t{\n\
\t\t\t\tawait FLSceneManager.SceneTransitionAsync(asset, keepPlayerState: false, keepPlayerHealth: false);\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tDebug.LogError(\"[Loading] Initial scene to load is '\" + initialSceneRefStr + \"' but that scene does not exist in the build?\");\n\
\t\t\t}\n\
\t\t}\n";

fn format_floats(rows: &Value, label: &str) -> Result<String> {
    let outer = rows
        .as_array()
        .ok_or_else(|| anyhow!("074: {label} is not an array"))?;
    let mut out = Vec::new();
    for row in outer {
        let inner = row
            .as_array()
            .ok_or_else(|| anyhow!("074: {label} row is not an array"))?;
        for v in inner {
            let f = v
                .as_f64()
                .ok_or_else(|| anyhow!("074: {label} element is not a number"))?;
            out.push(py_float_repr_f(f));
        }
    }
    Ok(out.join(", "))
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let table_path = build_table_path(ctx, "074_hand_poses", "json")?;
    let raw = read_text_lf(&table_path)?;
    let data: Value =
        serde_json::from_str(&raw).with_context(|| format!("074: parse {}", table_path.display()))?;
    let poses = data
        .get("poses")
        .and_then(|v| v.get("ClosedHand"))
        .ok_or_else(|| anyhow!("074: missing poses.ClosedHand in {}", table_path.display()))?;

    let left_pos = format_floats(
        poses
            .get("left")
            .and_then(|v| v.get("pos"))
            .ok_or_else(|| anyhow!("074: missing left.pos"))?,
        "left.pos",
    )?;
    let left_rot = format_floats(
        poses
            .get("left")
            .and_then(|v| v.get("rot"))
            .ok_or_else(|| anyhow!("074: missing left.rot"))?,
        "left.rot",
    )?;
    let right_pos = format_floats(
        poses
            .get("right")
            .and_then(|v| v.get("pos"))
            .ok_or_else(|| anyhow!("074: missing right.pos"))?,
        "right.pos",
    )?;
    let right_rot = format_floats(
        poses
            .get("right")
            .and_then(|v| v.get("rot"))
            .ok_or_else(|| anyhow!("074: missing right.rot"))?,
        "right.rot",
    )?;

    let pcvr = PCVR_TEMPLATE
        .replace("@FIST_LEFT_POS@", &left_pos)
        .replace("@FIST_LEFT_ROT@", &left_rot)
        .replace("@FIST_RIGHT_POS@", &right_pos)
        .replace("@FIST_RIGHT_ROT@", &right_rot);

    let mut logs = Vec::new();

    let pcvr_path = "Footlong/Footlong/Platforms/PCVRPlatform.cs";
    if !tree.exists(pcvr_path) || ctx.rewrite_pcvr {
        tree.set(pcvr_path, pcvr);
        logs.push("074: PCVRPlatform.cs written".to_string());
    }

    let (c1, m1) = relift(
        tree,
        "Footlong/Footlong/Platform.cs",
        "private struct CG_InitializePlatformAsync_d__14 : IAsyncStateMachine",
        r"private Awaitable InitializePlatformAsync\(\)",
        PLATFORM_INIT,
        "074 Platform.InitializePlatformAsync",
    )?;
    if c1 {
    }
    logs.push(m1);

    let (c2, m2) = relift(
        tree,
        "Footlong/Footlong/StartupLoadingScreen.cs",
        "private struct CG_LoadingSequence_d__8 : IAsyncStateMachine",
        r"private void LoadingSequence\(\)",
        STARTUP_LOADING,
        "074 StartupLoadingScreen.LoadingSequence",
    )?;
    if c2 {
    }
    logs.push(m2);

    Ok((0, logs.join("; ")))
}
