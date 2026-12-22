use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #460)";
const P: &str = "Footlong/Footlong/LevelLayoutUtils.cs";
const NEW: &str = "Footlong/Footlong/PortCompat/PortLevelGen.cs";

const SHIM: &str = "// Port-added (port/REPAIRS.md #460) - NOT recovered code. PORT, default OFF.\n\
// A result-identical shortcut for LevelLayoutUtils.InjectRoom's hallway tries: see port/patches/460_*.py.\n\
using Footlong.PCG;\n\
using System.Collections.Generic;\n\
using UnityEngine;\n\
\n\
namespace Footlong.PortCompat\n\
{\n\
\tpublic static class PortLevelGen\n\
\t{\n\
\t\t// PORT switch, default ON (user decision 2026-12-08): identical result and log, without the game's minutes-long stall on a walled-in layout.\n\
\t\t// Off (the game's own timing): `-port-no-fast-inject-room` on the command line.\n\
\t\tpublic static bool FastInjectRoomHallwayCheck = !HasArg(\"-port-no-fast-inject-room\");\n\
\n\
\t\tprivate static bool HasArg(string name)\n\
\t\t{\n\
\t\t\ttry\n\
\t\t\t{\n\
\t\t\t\tforeach (string a in System.Environment.GetCommandLineArgs())\n\
\t\t\t\t{\n\
\t\t\t\t\tif (a == name)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\treturn true;\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tcatch\n\
\t\t\t{\n\
\t\t\t}\n\
\t\t\treturn false;\n\
\t\t}\n\
\n\
\t\t// Whether LevelLayoutUtils.Pathfind(grid, start, end, cost, straightness, useConnectivity: false) can return\n\
\t\t// true: a path of finite-cost cells through the same neighbors and bounds. (Pathfind's A* expands every\n\
\t\t// finite-key node before an infinite one and never re-parents, so it succeeds exactly when one exists.)\n\
\t\t// Call only with start != end and both coordinates in the grid's bounds.\n\
\t\tpublic static bool FiniteCostPathExists(Grid<Cell> grid, Vector2Int start, Vector2Int end, LevelLayoutUtils.IPathfindCost cost)\n\
\t\t{\n\
\t\t\tif (float.IsPositiveInfinity(cost.GetCost(start)) || float.IsPositiveInfinity(cost.GetCost(end)))\n\
\t\t\t{\n\
\t\t\t\treturn false;\n\
\t\t\t}\n\
\t\t\tint n = grid.size.y * grid.size.x;\n\
\t\t\tint startId = grid.CoordToID(start);\n\
\t\t\tint endId = grid.CoordToID(end);\n\
\t\t\tif (startId < 0 || startId >= n || endId < 0 || endId >= n)\n\
\t\t\t{\n\
\t\t\t\treturn true;\n\
\t\t\t}\n\
\t\t\tbool[] seen = new bool[n];\n\
\t\t\tQueue<Vector2Int> queue = new Queue<Vector2Int>();\n\
\t\t\tseen[startId] = true;\n\
\t\t\tqueue.Enqueue(start);\n\
\t\t\tVector2Int[] dirs = VectorExtensions.AdjacentDirections;\n\
\t\t\twhile (queue.Count > 0)\n\
\t\t\t{\n\
\t\t\t\tVector2Int c = queue.Dequeue();\n\
\t\t\t\tfor (int i = 0; i < dirs.Length; i++)\n\
\t\t\t\t{\n\
\t\t\t\t\tVector2Int next = new Vector2Int(c.x + dirs[i].x, c.y + dirs[i].y);\n\
\t\t\t\t\tint id = grid.CoordToID(next);\n\
\t\t\t\t\tif (id < 0 || id >= n || seen[id])\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tseen[id] = true;\n\
\t\t\t\t\tif (float.IsPositiveInfinity(cost.GetCost(next)))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tif (id == endId)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\treturn true;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tqueue.Enqueue(next);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\treturn false;\n\
\t\t}\n\
\t}\n\
}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((
            0,
            "460: no Footlong in the tree - nothing to do".to_string(),
        ));
    };
    if !s.contains(TAG) {
        let old =
            "A1:4938:6:0:213:6e6abbc2d34d596c:c6ac6a678099aa13f2a92116:d3d15dcf6a6cdccebe17a694";
        let new_call = format!(
            "\t\t\t\t\t\tDefaultHallwayCost costFunction = new DefaultHallwayCost(grid3);\n\
\t\t\t\t\t\tif (global::Footlong.PortCompat.PortLevelGen.FastInjectRoomHallwayCheck && entranceCoord != nearestCoord && grid2.IsCoordInBounds(entranceCoord) && grid2.IsCoordInBounds(nearestCoord) && !global::Footlong.PortCompat.PortLevelGen.FiniteCostPathExists(grid2, entranceCoord, nearestCoord, costFunction)) {TAG}: PORT, default off - no finite-cost path, so CreateHallway would fail\n\
\t\t\t\t\t\t{{ {TAG}\n\
\t\t\t\t\t\t\tobject arg = entranceCoord; {TAG}\n\
\t\t\t\t\t\t\tDebug.LogWarning($\"Failed to create hallway from {{arg}} to {{nearestCoord}}\"); {TAG}: CreateHallway's own warning\n\
\t\t\t\t\t\t}} {TAG}\n\
\t\t\t\t\t\telse if (CreateHallway(grid2, entranceCoord, nearestCoord, hall, overwriteTileset: false, costFunction, 0.5f)) {TAG}: else\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}}\n"
        );
        let out = replace_once(s, old, &new_call, "460: InjectRoom CreateHallway anchor")?;
        tree.set(P.to_string(), out);
    }

    if tree.get(NEW) != Some(SHIM) {
        tree.set(NEW.to_string(), SHIM.to_string());
    }
    Ok((
        0,
        "460: InjectRoom: fast unreachable-hallway check (PortLevelGen.cs)".to_string(),
    ))
}
