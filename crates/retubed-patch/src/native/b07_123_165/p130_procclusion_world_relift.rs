use crate::lib_helpers::{replace_exact, replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong/Footlong/PROcclusion/PROcclusionWorld.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #130)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("130: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "130: already applied".to_string()));
    }

    let s = replace_method_anchored(
        &s,
        "A1:136:1:3:44:4964344c09a5403a:4964344c09a5403a8b179dcc:7e135ae86864e731bbc01733",
        &format!(
            "\t\t\tpublic bool Contains(int room, float3 point)\n\
\t\t\t{{\n\
\t\t\t\t{TAG}\n\
\t\t\t\tRoom r = rooms[room];\n\
\t\t\t\treturn math.all((r.min <= point) & (point <= r.max));\n\
\t\t\t}}\n"
        ),
        "130: RoomGraph.Contains",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:153:1:3:36:37f9dd53081ac596:37f9dd53081ac596200b4316:9fa1ae2c00881bbf68ebc49a",
        &format!(
            "\t\t\tpublic int PortalAt(int room, int i)\n\
\t\t\t{{\n\
\t\t\t\t{TAG}\n\
\t\t\t\treturn roomPortals[rooms[room].portalStart + i];\n\
\t\t\t}}\n"
        ),
        "130: RoomGraph.PortalAt",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:159:1:3:42:37d358f8e8c75a39:37d358f8e8c75a39b121503b:099a3c272b7344e832b38d5e",
        &format!(
            "\t\t\tpublic int OtherRoom(int portal, int room)\n\
\t\t\t{{\n\
\t\t\t\t{TAG}\n\
\t\t\t\tPortal p = portals[portal];\n\
\t\t\t\treturn (p.roomA == room) ? p.roomB : p.roomA;\n\
\t\t\t}}\n"
        ),
        "130: RoomGraph.OtherRoom",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:341:1:3:44:93e721f83506bd27:93e721f83506bd2762bf72e7:076a04f8fb703d0ab188533f",
        &format!(
            "\t\t\tpublic ViewportRect Clip(ViewportRect other)\n\
\t\t\t{{\n\
\t\t\t\t{TAG}\n\
\t\t\t\tViewportRect result = default;\n\
\t\t\t\tresult.min = math.max(math.min(other.min, max), min);\n\
\t\t\t\tresult.max = math.min(math.max(other.max, result.min), max);\n\
\t\t\t\treturn result;\n\
\t\t\t}}\n"
        ),
        "130: ViewportRect.Clip",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1753:1:2:120:0e656a9a2d5c71a2:0e656a9a2d5c71a25d16d7f2:0890c33345bb65d0dfe1eda6",
        &format!(
            "\t\tprivate static void Traverse(ref RoomGraph graph, int start, in View view, bool forcePortalsOpen, Bitset visible)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4FF0D34)\n\
\t\t\tvisible[start] = true;\n\
\t\t\tBitset onStack = new Bitset(graph.rooms.Length, Allocator.Temp);\n\
\t\t\tNativeList<Frame> stack = new NativeList<Frame>(16, Allocator.Temp);\n\
\t\t\tonStack[start] = true;\n\
\t\t\tFixedList128Bytes<float3> clipped = default;\n\
\t\t\tFrame first = default;\n\
\t\t\tfirst.room = start;\n\
\t\t\tfirst.prevPortal = -1;\n\
\t\t\tfirst.frustum.max = new float2(1f);\n\
\t\t\tstack.Add(in first);\n\
\t\t\twhile (stack.Length > 0)\n\
\t\t\t{{\n\
\t\t\t\tint top = stack.Length - 1;\n\
\t\t\t\tFrame frame = stack[top];\n\
\t\t\t\tif (frame.cursor < graph.rooms[frame.room].portalCount)\n\
\t\t\t\t{{\n\
\t\t\t\t\tint portalIndex = graph.PortalAt(frame.room, frame.cursor);\n\
\t\t\t\t\tframe.cursor++;\n\
\t\t\t\t\tstack[top] = frame;\n\
\t\t\t\t\tif (portalIndex == frame.prevPortal || (graph.portals[portalIndex].closed && !forcePortalsOpen))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tint other = graph.OtherRoom(portalIndex, frame.room);\n\
\t\t\t\t\tif (other < 0 || onStack[other])\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tPortal portal = graph.portals[portalIndex];\n\
\t\t\t\t\tClipPolygon(in portal, in view, ref clipped);\n\
\t\t\t\t\tViewportRect frustum = frame.frustum.Clip(ScreenBound(in view, in clipped));\n\
\t\t\t\t\tif (frustum.HasArea)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tvisible[other] = true;\n\
\t\t\t\t\t\tonStack[other] = true;\n\
\t\t\t\t\t\tFrame next = default;\n\
\t\t\t\t\t\tnext.room = other;\n\
\t\t\t\t\t\tnext.prevPortal = portalIndex;\n\
\t\t\t\t\t\tnext.frustum = frustum;\n\
\t\t\t\t\t\tstack.Add(in next);\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tonStack[frame.room] = false;\n\
\t\t\t\t\tstack.RemoveAt(top);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "130: CullJob.Traverse",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:586:1:2:80:2e6d8ca2bd8facc3:2e6d8ca2bd8facc3f1c28cbe:c7795804ce0124592094545d",
        &format!(
            "\t\tpublic static void Cull(PROcclusionCamera occlusionCamera, Camera camera)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4FEBB38)\n\
\t\t\tif (PROcclusionRoom.rooms.Count == 0)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tusing (_cullMarker.Auto())\n\
\t\t\t{{\n\
\t\t\t\tif (!graph.IsCreated)\n\
\t\t\t\t{{\n\
\t\t\t\t\tgraph = RoomGraph.Create();\n\
\t\t\t\t\tdynamics = DynamicOccludables.Create();\n\
\t\t\t\t\tgraphDirty = true;\n\
\t\t\t\t\tPROcclusionRoom.OnRoomsChanged = (Action)Delegate.Combine(PROcclusionRoom.OnRoomsChanged, new Action(OnGraphChanged));\n\
\t\t\t\t\tPROcclusionPortal.OnPortalsChanged = (Action)Delegate.Combine(PROcclusionPortal.OnPortalsChanged, new Action(OnGraphChanged));\n\
\t\t\t\t\tApplication.quitting += Dispose;\n\
\t\t\t\t}}\n\
\t\t\t\tUpdateGraphInputs();\n\
\t\t\t\tusing (_dynamicMarker.Auto())\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (dynamics.version != PROccludable.allVersion)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tdynamics.version = PROccludable.allVersion;\n\
\t\t\t\t\t\tdynamics.occludables.Clear();\n\
\t\t\t\t\t\tdynamics.positions.Clear();\n\
\t\t\t\t\t\tforeach (PROccludable occludable in PROccludable.All)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tif (occludable.dynamic)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tdynamics.occludables.Add(occludable);\n\
\t\t\t\t\t\t\t\tfloat3 lastPos = occludable.lastPos;\n\
\t\t\t\t\t\t\t\tdynamics.positions.Add(in lastPos);\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tdynamics.transforms.SetTransforms(dynamics.occludables.ConvertAll((PROccludable o) => o.transform).ToArray());\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tNativeArray<bool> moved = new NativeArray<bool>(dynamics.occludables.Count, Allocator.TempJob);\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tDynamicMovedJob movedJob = default;\n\
\t\t\t\t\t\tmovedJob.lastPositions = dynamics.positions.AsArray();\n\
\t\t\t\t\t\tmovedJob.moved = moved;\n\
\t\t\t\t\t\tmovedJob.RunReadOnly(dynamics.transforms);\n\
\t\t\t\t\t\tfor (int i = 0; i < dynamics.occludables.Count; i++)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tif (moved[i])\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tdynamics.occludables[i].lastPos = dynamics.positions[i];\n\
\t\t\t\t\t\t\t\tdynamics.occludables[i].CalculateInRooms();\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tfinally\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tmoved.Dispose();\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tList<PROccludable> all = PROccludable.All;\n\
\t\t\t\tList<PROccludableReflectionProbe> probes = PROccludableReflectionProbe.occludables;\n\
\t\t\t\tint count = probes.Count + all.Count;\n\
\t\t\t\tNativeArray<ulong> occludeeWords = new NativeArray<ulong>(graph.roomWords * count, Allocator.TempJob);\n\
\t\t\t\ttry\n\
\t\t\t\t{{\n\
\t\t\t\t\tint roomWords = graph.roomWords;\n\
\t\t\t\t\tfor (int i = 0; i < count; i++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tList<PROcclusionRoom> inRooms = (i < all.Count) ? all[i].inRooms : probes[i - all.Count].inRooms;\n\
\t\t\t\t\t\tif (inRooms == null)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tfor (int j = 0; j < inRooms.Count; j++)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tPROcclusionRoom room = inRooms[j];\n\
\t\t\t\t\t\t\tif ((object)room != null && room.index >= 0)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tint word = i * roomWords + (int)((uint)room.index >> 6);\n\
\t\t\t\t\t\t\t\toccludeeWords[word] = occludeeWords[word] | (1UL << room.index);\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tfor (int p = 0; p < portalRefs.Count; p++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tPortal portal = graph.portals[p];\n\
\t\t\t\t\t\tportal.closed = portalRefs[p] != null && portalRefs[p].closed;\n\
\t\t\t\t\t\tgraph.portals[p] = portal;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tNativeArray<ulong> visibleRoomWords = new NativeArray<ulong>(graph.roomWords, Allocator.TempJob);\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tNativeArray<bool> visible = new NativeArray<bool>(count, Allocator.TempJob);\n\
\t\t\t\t\t\ttry\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tNativeArray<bool> superOccluded = new NativeArray<bool>(count, Allocator.TempJob);\n\
\t\t\t\t\t\t\ttry\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tNativeReference<int> cameraRoom = new NativeReference<int>(Allocator.TempJob);\n\
\t\t\t\t\t\t\t\ttry\n\
\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\tint visibleWords = graph.roomWords;\n\
\t\t\t\t\t\t\t\t\tView view = new View(new PROcclusion.View(camera));\n\
\t\t\t\t\t\t\t\t\tint prevRoom = occlusionCamera.currentRoom ? occlusionCamera.currentRoom.index : -1;\n\
\t\t\t\t\t\t\t\t\tCullJob cullJob = default;\n\
\t\t\t\t\t\t\t\t\tcullJob.graph = graph;\n\
\t\t\t\t\t\t\t\t\tcullJob.view = view;\n\
\t\t\t\t\t\t\t\t\tcullJob.prevRoom = prevRoom;\n\
\t\t\t\t\t\t\t\t\tcullJob.cameraRoom = cameraRoom;\n\
\t\t\t\t\t\t\t\t\tcullJob.occludeeRooms.words = occludeeWords;\n\
\t\t\t\t\t\t\t\t\tcullJob.occludeeRooms.roomWords = roomWords;\n\
\t\t\t\t\t\t\t\t\tcullJob.visible = visible;\n\
\t\t\t\t\t\t\t\t\tcullJob.superOccluded = superOccluded;\n\
\t\t\t\t\t\t\t\t\tcullJob.visibleRooms = new Bitset(visibleRoomWords, 0, visibleWords);\n\
\t\t\t\t\t\t\t\t\tcullJob.Run();\n\
\t\t\t\t\t\t\t\t\tocclusionCamera.currentRoom = (cameraRoom.Value >= 0) ? roomRefs[cameraRoom.Value] : null;\n\
\t\t\t\t\t\t\t\t\tif (cameraRoom.Value >= 0)\n\
\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\tfor (int r = 0; r < roomRefs.Count; r++)\n\
\t\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\t\tif (roomRefs[r] != null)\n\
\t\t\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\t\t\troomRefs[r].visible = ((visibleRoomWords[(int)((uint)r >> 6)] >> r) & 1UL) != 0;\n\
\t\t\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t\t\tfor (int i = 0; i < all.Count; i++)\n\
\t\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\t\tall[i].CullRenderers(visible[i], superOccluded[i]);\n\
\t\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t\t\tfor (int i = 0; i < probes.Count; i++)\n\
\t\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\t\tprobes[i].Cull(visible[i + all.Count]);\n\
\t\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\tfinally\n\
\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\tcameraRoom.Dispose();\n\
\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\tfinally\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tsuperOccluded.Dispose();\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tfinally\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\tvisible.Dispose();\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tfinally\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tvisibleRoomWords.Dispose();\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tfinally\n\
\t\t\t\t{{\n\
\t\t\t\t\toccludeeWords.Dispose();\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "130: CullJob.Cull",
    )?;

    // UpdateGraphInputs
    let s = replace_exact(
        &s,
        r#"__Rewind.Opaque<int>("__load4((__struct_bits(PROcclusionWorld.graph.roomPortals) + 8L))")"#,
        "graph.roomPortals.Length",
        2,
        "130: roomPortals length reads",
    )?;
    let s = replace_once(
        &s,
        "A1:1609:2:0:108:2b45b746ad2ae4e5:fb347ad9449c3763bda7c5da:fb347ad9449c3763bda7c5da",
        &format!("\t\t\t\t\t\t\t\t\t\t\t\tvalue4.view = new View(portalView); {TAG}: the 88-byte view copy"),
        "130: PVS view copy not found",
    )?;
    let re_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("7 part\(s\) of this method were not recovered: load: address without a typed base; Unity\.Collections\.NativeList<int> used as a number[^\n]*"#,
    )?;
    let s = re_note.replace_all(&s, NoExpand("")).into_owned();
    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let left = re_left.find_iter(&s).count();
    tree.set(P, s);

    Ok((
        0,
        format!(
            "130: PROcclusionWorld re-lifted (Contains, PortalAt, OtherRoom, Clip, Traverse, Cull, UpdateGraphInputs); placeholders left: {left}"
        ),
    ))
}
