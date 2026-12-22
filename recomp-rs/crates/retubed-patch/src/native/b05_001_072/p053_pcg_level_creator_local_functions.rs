use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::{Captures, Regex};

const PREFIX: &str = "Footlong/Footlong/PCG/";
const MARK: &str = "// Port (port/REPAIRS.md #053)";
const LEGACY_VERSION: &str = "v200551";

fn hall_async(n: usize) -> String {
    format!(
        r#"
			{MARK}: dropped by the source writer, decompiled from Rewind's rebuilt Footlong.dll
			internal async Awaitable CG_CreateLevelLayout_g__CreateHall_{n}(LevelLayout.Layer layer, RoomPlan roomA, RoomPlan roomB, HallwayTileset tileset)
			{{
				LevelLayoutUtils.HallwayCost costFunction = new LevelLayoutUtils.HallwayCost(layer.grid, CG__4__this.hallShaping.condensatino, tileset);
				if (LevelLayoutUtils.CreateHallway(layer, roomA, roomB, tileset, overwriteTileset: false, out List<Vector2Int> path, costFunction, CG__4__this.hallShaping.straightness))
				{{
					RoomPlan startRoom = CG__4__this.startRoom;
					if (roomA != startRoom && roomB != startRoom)
					{{
						CG__4__this.patrolHalls.Add(new LevelLayoutUtils.PatrolHall(layer, path));
					}}
				}}
				if (debugStep)
				{{
					await Awaitable.NextFrameAsync(); // inferred: IL2CPP-internal native call returning an Awaitable
				}}
			}}
"#
    )
}

fn habs_members() -> String {
    format!(
        "{}\n\t\t\t{MARK}\n\t\t\tinternal RoomPlan CG_CreateLevelLayout_g__CreateVerticalConnectorRoom_0(Vector2 position, LevelLayout.Layer layer)\n\t\t\t{{\n\t\t\t\tRoomPool asset = CG__4__this.verticalRoomPool.GetAsset();\n\t\t\t\tRoomProfile profile = asset.GetRoomLessRepetition(random.Int, CG__4__this.layout.rooms);\n\t\t\t\tint verticalPosition = LevelLayoutUtils.FindGoodVerticalPosForRoom(profile, new int[2]\n\t\t\t\t{{\n\t\t\t\t\tlayer.verticalPosition,\n\t\t\t\t\tlayer.verticalPosition - CG__4__this.layerSpacing\n\t\t\t\t}}, random.Int);\n\t\t\t\tLevelProfile level = CG__4__this.profile;\n\t\t\t\tRoomPlan roomPlan = LevelLayoutUtils.CreateRoomPlan(profile, position, level, verticalPosition, random.Range(0, 4));\n\t\t\t\tCG__4__this.layout.rooms.Add(roomPlan);\n\t\t\t\treturn roomPlan;\n\t\t\t}}\n",
        hall_async(1)
    )
}

const SIMPLE_BRANCH_LEGACY: &str = r#"
			// Port (port/REPAIRS.md #053)
			internal void CG_CreateLevelLayout_g__CreateHall_0(RoomPlan roomA, RoomPlan roomB, bool isStartHall)
			{
				HallwayTileset tileset = CG__4__this.halls.defaultTileset;
				if (LevelLayoutUtils.CreateHallway(mainLayer, roomA, roomB, tileset, overwriteTileset: true, out List<Vector2Int> path, hallCost, CG__4__this.hallShaping.straightness))
				{
					if (isStartHall)
					{
						CG__4__this.startHallCoords.AddRange(path);
						return;
					}
					CG__4__this.patrolHalls.Add(new LevelLayoutUtils.PatrolHall(mainLayer, path));
				}
			}
"#;

const SIMPLE_BRANCH_MODERN: &str = r#"
			// Port (port/REPAIRS.md #053)
			internal void CG_CreateLevelLayout_g__CreateHall_0(RoomPlan roomA, RoomPlan roomB, bool isStartHall)
			{
				HallwayTileset tileset = CG__4__this.halls.defaultTileset;
				if (!LevelLayoutUtils.CreateHallway(mainLayer, roomA, roomB, tileset, overwriteTileset: true, out List<Vector2Int> path, hallCost, CG__4__this.hallShaping.straightness))
				{
					return;
				}
				if (isStartHall)
				{
					CG__4__this.startHallCoords.AddRange(path);
					if (CG__4__this.noHallEnemiesNearStart)
					{
						return;
					}
				}
				CG__4__this.patrolHalls.Add(new LevelLayoutUtils.PatrolHall(mainLayer, path));
			}
"#;

const LINEAR_2_LAYER_MEMBERS: &str = r#"
			// Port (port/REPAIRS.md #053)
			internal void CG_CreateLevelLayout_g__CreateLinearRooms_0(RoomPool pool, LevelLayout.Layer layer, List<RoomPlan> roomPlans)
			{
				for (int i = 0; CG__4__this.linearRoomCount > i; i++)
				{
					float linearLateralRandom = CG__4__this.linearLateralRandom;
					float x = random.Range(linearLateralRandom * -0.5f, linearLateralRandom * 0.5f);
					float roomSpacing = CG__4__this.roomSpacing;
					RoomProfile profile = pool.GetRoomLessRepetition(random.Int, CG__4__this.layout.rooms);
					LevelProfile level = CG__4__this.profile;
					RoomPlan item = LevelLayoutUtils.CreateRoomPlan(profile, new Vector2(x, roomSpacing * (float)i), level, layer.verticalPosition, random.Range(0, 4));
					roomPlans.Add(item);
					CG__4__this.layout.rooms.Add(item);
				}
			}

			// Port (port/REPAIRS.md #053)
			internal RoomPlan CG_CreateLevelLayout_g__CreateLayerConnectionRoom_1(int linearIndex, int direction)
			{
				if (linearIndex >= 0 && CG__4__this.linearRoomCount > linearIndex)
				{
					Vector2Int position = CG__4__this.upperRooms[linearIndex].position;
					Vector2 vector = LevelLayoutUtils.GridCoordToWorldPos2D(position, CG__4__this.layout.cellSize);
					Vector2Int offset = LevelLayoutUtils.DirectionToOffset(direction);
					Vector2 insideUnitCircle = random.InsideUnitCircle;
					float roomSpacing = CG__4__this.roomSpacing;
					RoomPool asset = CG__4__this.levelConnectRoomPool.GetAsset();
					RoomProfile profile = asset.GetRoomLessRepetition(random.Int, CG__4__this.layout.rooms);
					int[] array = new int[2];
					array[1] = CG__4__this.lowerLayerHeight;
					int verticalPosition = LevelLayoutUtils.FindGoodVerticalPosForRoom(profile, array, random.Int);
					Vector2 worldPosition = new Vector2(vector.x + (insideUnitCircle.x * 0.25f + (float)offset.x) * roomSpacing, vector.y + (insideUnitCircle.y * 0.25f + (float)offset.y) * roomSpacing);
					RoomPlan roomPlan = LevelLayoutUtils.CreateRoomPlan(profile, worldPosition, levelProfile, verticalPosition, random.Range(0, 4));
					CG__4__this.layout.rooms.Add(roomPlan);
					return roomPlan;
				}
				throw new ArgumentOutOfRangeException("linearIndex");
			}

			// Port (port/REPAIRS.md #053)
			internal void CG_CreateLevelLayout_g__CreateHall_2(LevelLayout.Layer layer, RoomPlan roomA, RoomPlan roomB, HallwayTileset tileset)
			{
				LevelLayoutUtils.HallwayCost costFunction = new LevelLayoutUtils.HallwayCost(layer.grid, CG__4__this.hallShaping.condensatino, tileset);
				if (LevelLayoutUtils.CreateHallway(layer, roomA, roomB, tileset, overwriteTileset: false, out List<Vector2Int> path, costFunction, CG__4__this.hallShaping.straightness))
				{
					RoomPlan startRoom = CG__4__this.startRoom;
					if (startRoom != roomA && startRoom != roomB)
					{
						CG__4__this.patrolHalls.Add(new LevelLayoutUtils.PatrolHall(layer, path));
					}
				}
			}
"#;

fn fancy_replace_count(re: &FancyRegex, text: &str, replacement: &str) -> Result<(String, usize)> {
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let mut pos = 0usize;
    let mut count = 0usize;
    while let Some(m) = re.find_from_pos(text, pos)? {
        out.push_str(&text[last..m.start()]);
        out.push_str(replacement);
        last = m.end();
        pos = m.end().max(pos + 1);
        count += 1;
    }
    out.push_str(&text[last..]);
    Ok((out, count))
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let is_legacy = ctx.game_version == LEGACY_VERSION;
    let (sb_dc, sb_members) = if is_legacy {
        ("CG__c__DisplayClass31_0", SIMPLE_BRANCH_LEGACY)
    } else {
        ("CG__c__DisplayClass33_0", SIMPLE_BRANCH_MODERN)
    };

    let habs = habs_members();
    let stilts = hall_async(0);

    let items: Vec<(&str, &str, &str, Vec<(&str, &str)>)> = vec![
        (
            "LevelLayoutCreatorHabs.cs",
            "CG__c__DisplayClass35_0",
            &habs,
            vec![
                ("CreateHall", "CG_CreateLevelLayout_g__CreateHall_1"),
                (
                    "CreateVerticalConnectorRoom",
                    "CG_CreateLevelLayout_g__CreateVerticalConnectorRoom_0",
                ),
            ],
        ),
        (
            "LevelLayoutCreatorStilts.cs",
            "CG__c__DisplayClass35_0",
            &stilts,
            vec![("CreateHall", "CG_CreateLevelLayout_g__CreateHall_0")],
        ),
        (
            "LevelLayoutCreatorSimpleBranch.cs",
            sb_dc,
            sb_members,
            vec![("CreateHall", "CG_CreateLevelLayout_g__CreateHall_0")],
        ),
        (
            "LevelLayoutCreatorLinear2Layer.cs",
            "CG__c__DisplayClass44_0",
            LINEAR_2_LAYER_MEMBERS,
            vec![
                ("CreateHall", "CG_CreateLevelLayout_g__CreateHall_2"),
                (
                    "CreateLinearRooms",
                    "CG_CreateLevelLayout_g__CreateLinearRooms_0",
                ),
                (
                    "CreateLayerConnectionRoom",
                    "CG_CreateLevelLayout_g__CreateLayerConnectionRoom_1",
                ),
            ],
        ),
    ];

    let label_re = Regex::new(r"(?m)^([ \t]*\w+:)\n([ \t]*\})")?;
    let mut n = 0usize;

    for (fn_name, dc, members, calls) in items {
        let path = format!("{PREFIX}{fn_name}");
        let mut s = tree
            .get(&path)
            .with_context(|| format!("053: missing {path}"))?
            .to_string();
        if s.contains(MARK) {
            continue;
        }

        // 1. drop the re-inlined local function definitions
        for (name, _) in &calls {
            let def_re = Regex::new(&format!(
                r"(?m)^[ \t]*(?:\[[^\n]*\]\s*)*(?:void|RoomPlan|Awaitable) {name}\([^\n]*\)\s*\n[ \t]*\{{"
            ))?;
            while let Some(m) = def_re.find(&s) {
                let mut line0 = s[..m.start()].rfind('\n').map_or(0, |i| i + 1);
                while line0 > 0 {
                    let prev_end = line0 - 1;
                    let prev_start = s[..prev_end].rfind('\n').map_or(0, |i| i + 1);
                    if s[prev_start..line0].trim().starts_with('[') {
                        line0 = prev_start;
                    } else {
                        break;
                    }
                }
                let mut end = block_end(&s, m.end() - 1)?;
                if s[end..].starts_with('\n') {
                    end += 1;
                }
                s = format!("{}{}", &s[..line0], &s[end..]);
                s = label_re
                    .replace_all(&s, |caps: &Captures<'_>| {
                        format!("{};\n{}", &caps[1], &caps[2])
                    })
                    .into_owned();
            }
        }

        // 2. bare calls -> through the closure field
        for (name, target) in &calls {
            let call_re = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){name}\("))?;
            let repl = format!("CG__8__1.{target}(");
            let (next, k) = fancy_replace_count(&call_re, &s, &repl)?;
            s = next;
            n += k;
        }

        // 3. the closure methods
        let dc_re = Regex::new(&format!(r"private sealed class {dc}\s*\{{"))?;
        let Some(m) = dc_re.find(&s) else {
            bail!("053: {fn_name}: closure class {dc} not found (renumbered in this game build?)");
        };
        let end = block_end(&s, m.end() - 1)?;
        s = format!(
            "{}{}\n\t\t}}{}",
            s[..end - 1].trim_end_matches('\t'),
            members.trim_start_matches('\n').trim_end(),
            &s[end..]
        );
        tree.set(path, s);
    }

    Ok((0, format!("053: {n} calls redirected")))
}
