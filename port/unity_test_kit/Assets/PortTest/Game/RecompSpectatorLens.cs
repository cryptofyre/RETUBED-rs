using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace PortTest
{
    // PORT (wp-recomp, port/REPAIRS.md #400) - NOT recovered code: the spectator camera's "Lens" (Recomp page).
    // Rectilinear (default) = the spectator camera renders straight to the window, exactly as before: nothing here runs.
    // Barrel = a barrel (fisheye-style) lens on the spectator picture only. The headset cameras are not touched.
    //
    // Why this way: URP's LensDistortion override would need the UberPost _DISTORTION variant, which the player build
    // may strip (no volume profile in the build uses LensDistortion), and a custom shader would have to be added to the
    // build. Instead: the spectator camera renders into a RenderTexture, and a second camera (orthographic, non-XR, depth
    // above the spectator, no post-processing) draws that texture onto the window through a 64 x 36 grid mesh whose UVs
    // carry the distortion, with the built-in UI material (Canvas.GetDefaultCanvasMaterial: always in the build, as
    // PCOverlayQuad #316 uses it). No shader variant or build step is involved.
    //
    // Mapping (output point p, aspect-normalized: x in [-a, a], y in [-1, 1], r^2 = x^2 + y^2, corner rc^2 = a^2 + 1):
    //   source = p * (1 + k r^2) / (1 + k rc^2)
    // The corners map to the source corners exactly and every other point inside them: the frame stays filled, no black
    // corners. Straight lines bow outwards; the center is magnified and the edges compressed. The camera renders with a
    // wider FOV so that the frame's vertical center line still spans the FOV setting: tan(render/2) = tan(fov/2) / s(0,1),
    // s(0,1) = (1 + k) / (1 + k rc^2) (render FOV capped at 170 deg). k = 0.6 x Barrel Strength / 100 (default 40 -> 0.24,
    // the look of a wide action camera / the usual VR spectator barrel view).
    // Cost (Barrel only): none for the scene render (same size, now into a texture), plus one orthographic camera drawing
    // a 2,304-triangle mesh with no lighting or post-processing at the window's resolution (well under 0.1 ms on PC).
    [DisallowMultipleComponent]
    public sealed class RecompSpectatorLens : MonoBehaviour
    {
        public const int GridX = 64, GridY = 36;
        public const float MaxK = 0.6f;
        public const float MaxRenderFov = 170f;
        static readonly Vector3 RigPosition = new Vector3(0f, -10000f, 0f);

        public static RecompSpectatorLens Instance { get; private set; }

        // the probe: render the final spectator picture (either lens) into this texture instead of the window
        public RenderTexture CaptureTarget;

        public Camera DisplayCamera { get; private set; }
        public RenderTexture Source { get; private set; }

        // what the lens mesh and the preview sample: Source itself, or (Source multisampled) its resolved, mipmapped copy
        public RenderTexture Display => resolved != null ? resolved : Source;
        public float Supersample { get; private set; } = 1f;
        public int SourceMsaa { get; private set; } = 1;

        // QUALITY (round 8): the spectator renders into Source (a) with the pipeline's MSAA (URP takes the sample count
        // of a camera's target texture: a 1-sample RT had silently turned MSAA off on the Barrel / preview path), (b)
        // larger than the window by the barrel's center magnification 1 + k rc^2 (2.0 at strength 40, 16:9), capped at
        // 1.41 live (twice the pixels; the full factor costs 4x the spectator's pixels) and at SupersampleOverride for
        // the showcase, so the magnified center is not upsampled, and (c) mipmapped (trilinear), so the compressed edges do
        // not alias. Rectilinear without the preview renders straight to the window as before (pipeline MSAA).
        public static float SupersampleOverride;
        public const float LiveMaxSupersample = 1.20f;
        RenderTexture resolved;
        CommandBuffer resolveCmd;
        bool sourceMips;
        int meshGridX = -1, meshGridY = -1;
        public bool SourceMips => sourceMips;
        public Mesh GridMesh { get; private set; }
        // the spectator renders into Source and the lens camera draws it to the window (Barrel, or the preview on)
        public bool BarrelActive => DisplayCamera != null && DisplayCamera.enabled;
        public bool Routed => BarrelActive;

        GameObject rig;
        Material material;
        float meshK = -1f, meshAspect = -1f;

        public static float K(RecompSettings s) =>
            s.lens == (int)RecompSettings.Lens.Barrel ? Mathf.Clamp01(s.barrelStrength / RecompSettings.SmoothnessMax) * MaxK : 0f;

        // the vertical FOV the spectator camera renders with
        public static float RenderFov(RecompSettings s, float aspect)
        {
            float fov = Mathf.Clamp(s.fov, RecompSettings.FovMin, RecompSettings.FovMax);
            float k = K(s);
            if (k <= 0f) return fov;
            float rc2 = aspect * aspect + 1f;
            float sy = (1f + k) / (1f + k * rc2);
            float half = Mathf.Atan(Mathf.Tan(fov * 0.5f * Mathf.Deg2Rad) / sy) * Mathf.Rad2Deg;
            return Mathf.Min(2f * half, MaxRenderFov);
        }

        // output point (aspect-normalized) -> source UV
        public static Vector2 SourceUv(float x, float y, float aspect, float k)
        {
            float rc2 = aspect * aspect + 1f;
            float f = (1f + k * (x * x + y * y)) / (1f + k * rc2);
            return new Vector2(x * f / aspect * 0.5f + 0.5f, y * f * 0.5f + 0.5f);
        }

        // target spectator render size (never upscales above window or capture target)
        public static Vector2Int TargetResolution(int windowW, int windowH, int maxHeight, bool captureOverride)
        {
            windowW = Mathf.Max(16, windowW);
            windowH = Mathf.Max(16, windowH);
            if (captureOverride || maxHeight <= 0 || windowH <= maxHeight)
                return new Vector2Int(windowW, windowH);
            float aspect = (float)windowW / windowH;
            int rw = Mathf.Max(16, (Mathf.RoundToInt(maxHeight * aspect) + 1) & ~1);
            return new Vector2Int(rw, maxHeight);
        }

        public static int EffectiveMsaa(RecompSettings s, Camera spectator, UniversalRenderPipelineAsset asset)
        {
            int vrMsaa = asset != null ? Mathf.Max(1, asset.msaaSampleCount) : 1;
            if (s == null) return spectator != null && spectator.allowMSAA ? vrMsaa : 1;
            switch (s.spectatorMsaa)
            {
                case 1: return 1;
                case 2: return 2;
                default: return vrMsaa;
            }
        }

        public static float ComputeBarrelFactor(float k, float aspect, int targetH, float urpRenderScale, float supersampleOverride)
        {
            if (k <= 0f) return 1f;
            float rc2 = aspect * aspect + 1f;
            if (supersampleOverride > 0f)
                return Mathf.Clamp(1f + k * rc2, 1f, Mathf.Max(1f, supersampleOverride));
            if (targetH > 1440) return 1f;
            float rs = urpRenderScale > 1f ? urpRenderScale : 1f;
            return Mathf.Clamp((1f + k * rc2) / rs, 1f, LiveMaxSupersample);
        }

        void Awake()
        {
            Instance = this;
            RenderPipelineManager.endCameraRendering += OnEndCamera;
        }

        // resolve the multisampled Source into the copy right after the spectator camera rendered it
        void OnEndCamera(ScriptableRenderContext context, Camera cam)
        {
            if (resolved == null || Source == null || cam == null || cam.targetTexture != Source) return;
            if (resolveCmd == null) resolveCmd = new CommandBuffer { name = "Recomp lens resolve" };
            resolveCmd.Clear();
            resolveCmd.Blit(Source, resolved);
            if (sourceMips) resolveCmd.GenerateMips(resolved);
            context.ExecuteCommandBuffer(resolveCmd);
            context.Submit();
        }

        void OnDestroy()
        {
            if (Instance == this) Instance = null;
            if (rig != null) Destroy(rig);
            if (material != null) Destroy(material);
            if (GridMesh != null) Destroy(GridMesh);
            RenderPipelineManager.endCameraRendering -= OnEndCamera;
            if (resolveCmd != null) { resolveCmd.Release(); resolveCmd = null; }
            ReleaseTargets();
        }

        void ReleaseTargets()
        {
            if (Source != null) { Source.Release(); Destroy(Source); Source = null; }
            if (resolved != null) { resolved.Release(); Destroy(resolved); resolved = null; }
        }

        // every frame before rendering (RecompSpectatorCamera.UpdatePose)
        public void UpdateLens(Camera spectator, RecompSettings s)
        {
            float k = K(s);
            int w = CaptureTarget != null ? CaptureTarget.width : Screen.width;
            int h = CaptureTarget != null ? CaptureTarget.height : Screen.height;
            w = Mathf.Max(16, w);
            h = Mathf.Max(16, h);
            Vector2Int target = TargetResolution(w, h, s.spectatorResolution, CaptureTarget != null);
            bool downscaled = target.x < w || target.y < h;
            float aspect = (float)w / h;
            spectator.fieldOfView = RenderFov(s, aspect);
            var asset = GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;
            int msaa = EffectiveMsaa(s, spectator, asset);
            spectator.allowMSAA = msaa > 1;
            // a frame cap that skips frames also goes through Source: the lens camera redraws the last picture in the
            // frames the spectator camera does not render (the window is never left undrawn)
            bool active = RecompSpectatorCamera.Instance != null && RecompSpectatorCamera.Instance.Active;
            bool held = RecompSpectatorCamera.Instance != null && RecompSpectatorCamera.Instance.Limited;
            if (k <= 0f && !downscaled && !RecompPreview.On && !held)
            {
                // Rectilinear at native size: straight to the window (or the probe's texture), as without a lens
                spectator.targetTexture = CaptureTarget;
                if (DisplayCamera != null) DisplayCamera.enabled = false;
                return;
            }
            float factor = ComputeBarrelFactor(k, aspect, target.y, asset != null ? asset.renderScale : 1f, SupersampleOverride);
            int sw = Mathf.Min(16384, Mathf.RoundToInt(target.x * factor)), sh = Mathf.Min(8640, Mathf.RoundToInt(target.y * factor));
            bool wantMips = k > 0.01f && (sw > w || sh > h);
            if (Source == null || Source.width != sw || Source.height != sh || SourceMsaa != msaa || sourceMips != wantMips)
            {
                spectator.targetTexture = null;
                ReleaseTargets();
                Supersample = factor;
                SourceMsaa = msaa;
                sourceMips = wantMips;
                Source = new RenderTexture(sw, sh, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "Recomp spectator lens source (port)", antiAliasing = msaa };
                if (msaa == 1)
                {
                    Source.useMipMap = wantMips;
                    Source.autoGenerateMips = wantMips;
                    Source.filterMode = wantMips ? FilterMode.Trilinear : FilterMode.Bilinear;
                }
                Source.Create();
                if (msaa > 1)
                {
                    resolved = new RenderTexture(sw, sh, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB)
                    { name = "Recomp spectator lens resolved (port)", useMipMap = wantMips, autoGenerateMips = false, filterMode = wantMips ? FilterMode.Trilinear : FilterMode.Bilinear };
                    resolved.Create();
                }
                if (material != null) material.mainTexture = Display;
                Debug.Log($"[Recomp] spectator lens: source {sw}x{sh} (target {target.x}x{target.y} of window {w}x{h}, x{factor:0.00}), MSAA {msaa}, {(wantMips ? "mipmapped" : "bilinear")}");
            }
            spectator.targetTexture = Source;
            if (rig == null) BuildRig(spectator);
            int gx = k > 0f ? GridX : 1;
            int gy = k > 0f ? GridY : 1;
            if (!Mathf.Approximately(k, meshK) || !Mathf.Approximately(aspect, meshAspect) || gx != meshGridX || gy != meshGridY)
                BuildMesh(aspect, k, gx, gy);
            var cam = DisplayCamera;
            cam.aspect = aspect;
            cam.orthographicSize = 1f;
            cam.depth = spectator.depth + 1f;
            cam.targetTexture = CaptureTarget;
            cam.enabled = active;
        }

        void BuildRig(Camera spectator)
        {
            int layer = PickLayer(spectator.cullingMask);
            rig = new GameObject("Recomp spectator lens (port)");
            DontDestroyOnLoad(rig);
            rig.transform.position = RigPosition;
            var quad = new GameObject("lens mesh");
            quad.layer = layer;
            quad.transform.SetParent(rig.transform, false);
            quad.transform.localPosition = new Vector3(0f, 0f, 1f);
            GridMesh = new Mesh { name = "Recomp spectator lens (port)" };
            GridMesh.hideFlags = HideFlags.DontSave;
            quad.AddComponent<MeshFilter>().sharedMesh = GridMesh;
            var mr = quad.AddComponent<MeshRenderer>();
            material = new Material(Canvas.GetDefaultCanvasMaterial()) { name = "Recomp spectator lens (port)" };
            material.mainTexture = Display;
            material.SetVector("_TextureSampleAdd", Vector4.zero);
            mr.sharedMaterial = material;
            mr.shadowCastingMode = ShadowCastingMode.Off;
            mr.receiveShadows = false;
            mr.lightProbeUsage = LightProbeUsage.Off;
            mr.reflectionProbeUsage = ReflectionProbeUsage.Off;
            mr.motionVectorGenerationMode = MotionVectorGenerationMode.ForceNoMotion;
            mr.allowOcclusionWhenDynamic = false;
            var camGo = new GameObject("lens camera");
            camGo.transform.SetParent(rig.transform, false);
            var cam = camGo.AddComponent<Camera>();
            cam.enabled = false;
            cam.orthographic = true;
            cam.orthographicSize = 1f;
            cam.nearClipPlane = 0.5f;
            cam.farClipPlane = 1.5f;
            cam.cullingMask = 1 << layer;
            cam.clearFlags = CameraClearFlags.Nothing;
            cam.backgroundColor = Color.black;
            cam.stereoTargetEye = StereoTargetEyeMask.None;
            cam.targetDisplay = 0;
            cam.useOcclusionCulling = false;
            cam.allowHDR = false;
            cam.allowMSAA = false;
            var d = cam.GetUniversalAdditionalCameraData();
            d.renderType = CameraRenderType.Base;
            d.allowXRRendering = false;
            d.renderPostProcessing = false;
            d.renderShadows = false;
            d.antialiasing = AntialiasingMode.None;
            d.requiresDepthOption = CameraOverrideOption.Off;
            d.requiresColorOption = CameraOverrideOption.Off;
            DisplayCamera = cam;
            Debug.Log($"[Recomp] spectator lens: barrel rig on layer {layer}");
        }

        void BuildMesh(float aspect, float k, int gx, int gy)
        {
            meshK = k;
            meshAspect = aspect;
            meshGridX = gx;
            meshGridY = gy;
            var v = new Vector3[(gx + 1) * (gy + 1)];
            var uv = new Vector2[v.Length];
            var col = new Color32[v.Length];
            for (int j = 0; j <= gy; j++)
            {
                for (int i = 0; i <= gx; i++)
                {
                    float x = (2f * i / gx - 1f) * aspect, y = 2f * j / gy - 1f;
                    int n = j * (gx + 1) + i;
                    v[n] = new Vector3(x, y, 0f);
                    uv[n] = SourceUv(x, y, aspect, k);
                    col[n] = new Color32(255, 255, 255, 255);
                }
            }
            var tri = new int[gx * gy * 6];
            int t = 0;
            for (int j = 0; j < gy; j++)
            {
                for (int i = 0; i < gx; i++)
                {
                    int a = j * (gx + 1) + i, b = a + 1, c = a + gx + 1, e = c + 1;
                    tri[t++] = a; tri[t++] = c; tri[t++] = b;
                    tri[t++] = b; tri[t++] = c; tri[t++] = e;
                }
            }
            GridMesh.Clear();
            GridMesh.vertices = v;
            GridMesh.uv = uv;
            GridMesh.colors32 = col;
            GridMesh.triangles = tri;
            GridMesh.RecalculateBounds();
        }

        // an unnamed layer the spectator (= Head) camera does not render
        static int PickLayer(int spectatorMask)
        {
            for (int layer = 28; layer >= 20; layer--)
                if ((spectatorMask & (1 << layer)) == 0 && string.IsNullOrEmpty(LayerMask.LayerToName(layer))) return layer;
            for (int layer = 28; layer >= 0; layer--)
                if ((spectatorMask & (1 << layer)) == 0) return layer;
            return 28;
        }
    }
}
