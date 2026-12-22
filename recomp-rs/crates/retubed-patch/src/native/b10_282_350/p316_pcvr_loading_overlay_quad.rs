use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Platforms/PCVRPlatform.cs";
const NEW: &str = "Footlong/Footlong/PortCompat/PCOverlayQuad.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #316)";

const SHIM: &str = r#"// Port-added (port/REPAIRS.md #316) - NOT recovered code: the PC stand-in for the Quest compositor quad layer of the
// loading overlay (see port/patches/316_PCVRPlatform_loading_overlay_quad.py for what the Quest build does).
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Footlong.PortCompat
{
	// MetaPlatform.ShowOverlay adds an OVROverlay to the OverlayRenderer's GameObject: a Quad layer of type Overlay (over
	// the eye buffer, no depth test), textured with OverlayRenderer.RenderTexture (copied every frame), at the
	// GameObject's world pose, lossyScale meters; HideOverlay removes it. Here: a 1x1 quad child of that GameObject (same
	// pose and size), drawn by a URP Overlay camera stacked on the cameras that render to the headset, after their
	// post-processing (ViewFade's fade), on top of everything.
	[DisallowMultipleComponent]
	public sealed class PCOverlayQuad : MonoBehaviour
	{
		private static Mesh quadMesh;

		private OverlayRenderer overlay;

		private GameObject quad;

		private Material material;

		private Camera overlayCamera;

		private readonly List<Camera> stackedOn = new List<Camera>();

		private Camera[] cameras = new Camera[8];

		private int frames;

		public static void Show(OverlayRenderer overlay)
		{
			if (overlay != null && overlay.GetComponent<PCOverlayQuad>() == null)
			{
				overlay.gameObject.AddComponent<PCOverlayQuad>();
			}
		}

		public static void Hide(OverlayRenderer overlay)
		{
			PCOverlayQuad q = overlay != null ? overlay.GetComponent<PCOverlayQuad>() : null;
			if (q != null)
			{
				q.enabled = false;
				Object.Destroy(q);
			}
		}

		private void OnEnable()
		{
			Build();
		}

		private void Build()
		{
			if (quad != null)
			{
				return;
			}
			overlay = GetComponent<OverlayRenderer>();
			Texture texture = overlay != null ? overlay.RenderTexture : null;
			if (texture == null)
			{
				return;
			}
			int layer = PickLayer(overlay.camera != null ? overlay.camera.cullingMask : 0);
			if (quadMesh == null)
			{
				quadMesh = BuildMesh();
			}
			quad = new GameObject("PC overlay quad (port)");
			quad.layer = layer;
			quad.transform.SetParent(transform, false);
			quad.AddComponent<MeshFilter>().sharedMesh = quadMesh;
			MeshRenderer renderer = quad.AddComponent<MeshRenderer>();
			material = new Material(Canvas.GetDefaultCanvasMaterial());
			material.name = "PC overlay quad (port)";
			material.mainTexture = texture;
			material.SetVector("_TextureSampleAdd", Vector4.zero);
			renderer.sharedMaterial = material;
			renderer.shadowCastingMode = ShadowCastingMode.Off;
			renderer.receiveShadows = false;
			renderer.lightProbeUsage = LightProbeUsage.Off;
			renderer.reflectionProbeUsage = ReflectionProbeUsage.Off;
			renderer.motionVectorGenerationMode = MotionVectorGenerationMode.ForceNoMotion;
			renderer.allowOcclusionWhenDynamic = false;
			GameObject cameraObject = new GameObject("PC overlay camera (port)");
			Object.DontDestroyOnLoad(cameraObject);
			overlayCamera = cameraObject.AddComponent<Camera>();
			overlayCamera.cullingMask = 1 << layer;
			overlayCamera.clearFlags = CameraClearFlags.Depth;
			overlayCamera.useOcclusionCulling = false;
			overlayCamera.stereoTargetEye = StereoTargetEyeMask.Both;
			UniversalAdditionalCameraData data = overlayCamera.GetUniversalAdditionalCameraData();
			data.renderType = CameraRenderType.Overlay;
			data.renderPostProcessing = false;
			data.renderShadows = false;
			data.antialiasing = AntialiasingMode.None;
			data.requiresDepthTexture = false;
			data.requiresColorTexture = false;
			RenderPipelineManager.beginCameraRendering += OnBeginCameraRendering;
			frames = 0;
			Vector3 scale = transform.lossyScale;
			Debug.Log($"[PortOverlay] shown: quad {scale.x:0.00} x {scale.y:0.00} m at {transform.position}, texture {texture.width}x{texture.height}, layer {layer}");
			StackOnHeadsetCameras();
		}

		private void LateUpdate()
		{
			if (quad == null)
			{
				Build();
				if (quad == null)
				{
					return;
				}
			}
			if (overlay != null && overlay.RenderTexture != null && material.mainTexture != overlay.RenderTexture)
			{
				material.mainTexture = overlay.RenderTexture;
			}
			frames++;
			StackOnHeadsetCameras();
		}

		// every enabled base camera that renders to the headset (not into a texture); the compositor layer is seen
		// through whichever of them is drawing, so the quad is stacked on each
		private void StackOnHeadsetCameras()
		{
			for (int i = stackedOn.Count - 1; i >= 0; i--)
			{
				if (stackedOn[i] == null)
				{
					stackedOn.RemoveAt(i);
				}
			}
			int count = Camera.allCamerasCount;
			if (cameras.Length < count)
			{
				cameras = new Camera[count * 2];
			}
			count = Camera.GetAllCameras(cameras);
			for (int j = 0; j < count; j++)
			{
				Camera camera = cameras[j];
				cameras[j] = null;
				if (camera == null || camera == overlayCamera || camera.targetTexture != null || camera.stereoTargetEye == StereoTargetEyeMask.None || stackedOn.Contains(camera))
				{
					continue;
				}
				if (!camera.TryGetComponent(out UniversalAdditionalCameraData data) || data.renderType != CameraRenderType.Base || !data.allowXRRendering)
				{
					continue;
				}
				ScriptableRenderer renderer = data.scriptableRenderer;
				if (renderer == null || !renderer.SupportsCameraStackingType(CameraRenderType.Base))
				{
					continue;
				}
				List<Camera> stack = data.cameraStack;
				if (stack == null)
				{
					continue;
				}
				if (!stack.Contains(overlayCamera))
				{
					stack.Add(overlayCamera);
				}
				stackedOn.Add(camera);
				Debug.Log($"[PortOverlay] drawn over camera '{camera.name}' (scene '{camera.gameObject.scene.name}') after {frames} frame(s)");
			}
		}

		// the overlay camera renders with the base camera's views: same pose (the XR views are built from the camera)
		private void OnBeginCameraRendering(ScriptableRenderContext context, Camera camera)
		{
			if (overlayCamera == null || camera == overlayCamera || !stackedOn.Contains(camera))
			{
				return;
			}
			Transform t = camera.transform;
			overlayCamera.transform.SetPositionAndRotation(t.position, t.rotation);
			overlayCamera.nearClipPlane = camera.nearClipPlane;
			overlayCamera.farClipPlane = camera.farClipPlane;
			overlayCamera.fieldOfView = camera.fieldOfView;
		}

		private void OnDisable()
		{
			RenderPipelineManager.beginCameraRendering -= OnBeginCameraRendering;
			foreach (Camera camera in stackedOn)
			{
				if (camera != null && camera.TryGetComponent(out UniversalAdditionalCameraData data) && data.renderType == CameraRenderType.Base)
				{
					data.cameraStack?.Remove(overlayCamera);
				}
			}
			stackedOn.Clear();
			if (overlayCamera != null)
			{
				Object.Destroy(overlayCamera.gameObject);
			}
			if (quad != null)
			{
				Object.Destroy(quad);
				Debug.Log($"[PortOverlay] hidden after {frames} frame(s)");
			}
			if (material != null)
			{
				Object.Destroy(material);
			}
			overlayCamera = null;
			quad = null;
			material = null;
		}

		// a layer the overlay's own camera does not render (no feedback into its texture), preferably one the game leaves
		// unnamed (20-29 in v200584)
		private static int PickLayer(int overlayCameraMask)
		{
			for (int layer = 29; layer >= 20; layer--)
			{
				if ((overlayCameraMask & (1 << layer)) == 0 && string.IsNullOrEmpty(LayerMask.LayerToName(layer)))
				{
					return layer;
				}
			}
			for (int layer = 29; layer >= 0; layer--)
			{
				if ((overlayCameraMask & (1 << layer)) == 0)
				{
					return layer;
				}
			}
			return 29;
		}

		// 1 x 1 in the XY plane, facing -Z (towards the head: OverlayRenderer looks along +Z), texture upright, not mirrored
		private static Mesh BuildMesh()
		{
			Mesh mesh = new Mesh();
			mesh.name = "PC overlay quad (port)";
			mesh.hideFlags = HideFlags.DontUnloadUnusedAsset;
			mesh.vertices = new Vector3[4]
			{
				new Vector3(-0.5f, -0.5f, 0f),
				new Vector3(0.5f, -0.5f, 0f),
				new Vector3(-0.5f, 0.5f, 0f),
				new Vector3(0.5f, 0.5f, 0f)
			};
			mesh.uv = new Vector2[4]
			{
				new Vector2(0f, 0f),
				new Vector2(1f, 0f),
				new Vector2(0f, 1f),
				new Vector2(1f, 1f)
			};
			Color32 white = new Color32(byte.MaxValue, byte.MaxValue, byte.MaxValue, byte.MaxValue);
			mesh.colors32 = new Color32[4] { white, white, white, white };
			mesh.triangles = new int[6] { 0, 2, 1, 2, 3, 1 };
			mesh.RecalculateBounds();
			return mesh;
		}
	}
}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "316: no PCVRPlatform in the tree - nothing to do".into(),
        ));
    };
    let mut msgs = Vec::new();

    if !orig.contains(TAG) {
        let new_show = format!(
            "\t\tpublic override void ShowOverlay(OverlayRenderer overlay)\n\
\t\t{{\n\
\t\t\tFootlong.PortCompat.PCOverlayQuad.Show(overlay); {TAG}: PORT - Meta's OVROverlay quad layer, as a stacked camera quad\n\
\t\t}}\n\
\n\
\t\tpublic override void HideOverlay(OverlayRenderer overlay)\n\
\t\t{{\n\
\t\t\tFootlong.PortCompat.PCOverlayQuad.Hide(overlay); {TAG}: PORT\n\
\t\t}}"
        );
        let s = replace_once(
            orig,
            "A1:192:7:0:136:87c694097ccfa494:e3919ebc340576349d989a38:e3919ebc340576349d989a38",
            &new_show,
            "316: PCVRPlatform overlay anchor",
        )?;
        tree.set(P, s);
        msgs.push("316: PCVRPlatform.ShowOverlay / HideOverlay -> PCOverlayQuad".into());
    } else {
        msgs.push("316: PCVRPlatform already applied".into());
    }

    if tree.get(NEW) != Some(SHIM) {
        tree.set(NEW, SHIM.to_string());
        msgs.push(format!("316: wrote {NEW}"));
    } else {
        msgs.push("316: PCOverlayQuad.cs already current".into());
    }

    Ok((0, msgs.join("; ")))
}
