use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const REL: &str = "Footlong.Ballistics/Footlong/Ballistics/TrailRenderData.cs";
const MARK: &str = "REBUILT BY HAND (port/REPAIRS.md #044)";

const UPDATE_METHOD: &str = r#"		public void UpdateFromECS(DynamicBuffer<TrailSegment> segments, DynamicBuffer<TrailEventMarker> markers, Bounds bounds, BulletTrailSettings settings)
		{
			// REBUILT BY HAND (port/REPAIRS.md #044)
			if (segments.Length == 0 && markers.Length == 0)
			{
				return;
			}
			Bounds = bounds;
			if (_block == null)
			{
				_block = new MaterialPropertyBlock();
				_markerTransforms = new NativeList<Matrix4x4>(Allocator.Persistent);
			}
			if (_segmentBuffer == null || segments.Length > _segmentCapacity)
			{
				_segmentBuffer?.Dispose();
				_colorBuffer?.Dispose();
				_segmentCapacity = (128 >= segments.Length) ? 128 : segments.Length;
				_segmentBuffer = new GraphicsBuffer(GraphicsBuffer.Target.Structured, _segmentCapacity, 16);
				_colorBuffer = new GraphicsBuffer(GraphicsBuffer.Target.Structured, _segmentCapacity, 16);
				_block.SetBuffer(_propPositions, _segmentBuffer);
				_block.SetBuffer(_propColors, _colorBuffer);
			}
			if (segments.Length >= 1)
			{
				NativeArray<float4> positions = new NativeArray<float4>(segments.Length, Allocator.Temp);
				NativeArray<float4> colors = new NativeArray<float4>(segments.Length, Allocator.Temp);
				for (int i = 0; i < segments.Length; i++)
				{
					TrailSegment segment = segments[i];
					positions[i] = new float4(segment.Position, segment.Time);
					colors[i] = segment.Color;
				}
				_segmentBuffer.SetData(positions);
				_colorBuffer.SetData(colors);
				positions.Dispose();
				colors.Dispose();
			}
			_markerTransforms.Clear();
			foreach (TrailEventMarker marker in markers)
			{
				Quaternion rotation = Quaternion.FromToRotation(Vector3.forward, -marker.Normal);
				float size = settings.EventMarkerSize;
				float3x3 r = new float3x3((quaternion)rotation);
				float4x4 m = default;
				m.c0 = new float4(r.c0.x * size, r.c0.y * size, size * r.c0.z, 0f);
				m.c1 = new float4(r.c1.x * size, r.c1.y * size, size * r.c1.z, 0f);
				m.c2 = new float4(r.c2.x * size, r.c2.y * size, size * r.c2.z, 0f);
				m.c3 = new float4(marker.Position, 1f);
				Matrix4x4 value = m;
				_markerTransforms.Add(in value);
			}
		}"#;

const DRAW_METHOD: &str = r#"		public void Draw(Camera camera, BulletTrailSettings settings, int segmentCount)
		{
			// REBUILT BY HAND (port/REPAIRS.md #044): the list length was read from its UnsafeList (+8)
			RenderParams renderParams;
			if (segmentCount > 1)
			{
				_block.SetFloat("_Lifetime", settings.SegmentLifetime);
				renderParams = new RenderParams(settings.TrailMaterialBack);
				renderParams.layer = 0;
				renderParams.worldBounds = Bounds;
				renderParams.matProps = _block;
				renderParams.camera = camera;
				int vertexCount = (segmentCount << 1) + -2;
				RenderParams rparams = renderParams;
				Graphics.RenderPrimitives(in rparams, MeshTopology.Lines, vertexCount);
				rparams.material = settings.TrailMaterialFront;
				Graphics.RenderPrimitives(in rparams, MeshTopology.Lines, vertexCount);
			}
			else if (_markerTransforms.Length == 0)
			{
				return;
			}
			if (_markerTransforms.Length >= 1)
			{
				renderParams = new RenderParams(settings.EventMaterial);
				renderParams.layer = 0;
				renderParams.worldBounds = Bounds;
				renderParams.camera = camera;
				Graphics.RenderMeshInstanced(renderParams, settings.QuadMesh, 0, _markerTransforms.AsArray());
			}
		}"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("044: missing {REL}"))?
        .to_string();
    if s.contains(MARK) {
        return Ok((0, "044: already applied".into()));
    }
    let s = replace_method(&s, r"public unsafe void UpdateFromECS\(", UPDATE_METHOD)?;
    let s = replace_method(&s, r"public void Draw\(Camera camera", DRAW_METHOD)?;
    tree.set(REL, s);
    Ok((0, "044: TrailRenderData rebuilt".into()))
}
