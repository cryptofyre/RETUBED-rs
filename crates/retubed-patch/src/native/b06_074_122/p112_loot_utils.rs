use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong.Content.Definitions/Footlong/Content/LootUtils.cs";

const ANCHOR_SHUFFLE: &str =
    "A1:162:1:2:99:0095a12c0958b85c:0095a12c0958b85c339585eb:211d46c8c4e21d6f09c1d65a";
const ANCHOR_SELECT: &str =
    "A1:126:1:2:121:1e73ba277385f485:1e73ba277385f485d164f368:0a2d5e3418bc84c604363294";

const SHUFFLE_METHOD: &str = "\
\t\tpublic static T[] ShuffleArrayWeighted<T>(List<WeightedItem<T>> items, Random random = null)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #112): generic-context placeholders; control flow as recovered\n\
\t\t\tRandom random2 = random ?? new Random();\n\
\t\t\tT[] array = new T[items.Count];\n\
\t\t\tfor (long num = 0L; num < array.Length; num++)\n\
\t\t\t{\n\
\t\t\t\tFunc<WeightedItem<T>, float> selector = CG__c__2<T>.CG__9__2_0;\n\
\t\t\t\tif (selector == null)\n\
\t\t\t\t{\n\
\t\t\t\t\tselector = new Func<WeightedItem<T>, float>(CG__c__2<T>.CG__9.CG_ShuffleArrayWeighted_b__2_0);\n\
\t\t\t\t\tCG__c__2<T>.CG__9__2_0 = selector;\n\
\t\t\t\t}\n\
\t\t\t\tfloat num3 = items.Sum(selector);\n\
\t\t\t\tdouble num4 = random2.NextDouble();\n\
\t\t\t\tif (items.Count >= 1)\n\
\t\t\t\t{\n\
\t\t\t\t\tfloat num5 = num3 * (float)num4;\n\
\t\t\t\t\tint num6 = 0;\n\
\t\t\t\t\twhile (true)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tfloat num7 = num5 - items[num6].Weight;\n\
\t\t\t\t\t\tint num8;\n\
\t\t\t\t\t\tif (0f <= num7 && num6 != items.Count + -1)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tnum8 = items.Count;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\telse\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tarray[num] = items[num6].Item;\n\
\t\t\t\t\t\t\titems.RemoveAt(num6);\n\
\t\t\t\t\t\t\tnum8 = items.Count;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tint num9 = num6 + 1;\n\
\t\t\t\t\t\tif (num9 >= num8)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tnum5 = num7;\n\
\t\t\t\t\t\tnum6 = num9;\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\treturn array;\n\
\t\t}\n";

const SELECT_METHOD: &str = "\
\t\tpublic static T SelectRandomWeighted<T>(IEnumerable<T> poolSource, Random random = null) where T : ItemDefProperty\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #112): generic-context placeholders (the cached lambda's allocation, rgctx loads)\n\
\t\t\tFunc<T, ItemDef> selector = CG__c__1<T>.CG__9__1_0;\n\
\t\t\tif (selector == null)\n\
\t\t\t{\n\
\t\t\t\tselector = new Func<T, ItemDef>(CG__c__1<T>.CG__9.CG_SelectRandomWeighted_b__1_0);\n\
\t\t\t\tCG__c__1<T>.CG__9__1_0 = selector;\n\
\t\t\t}\n\
\t\t\tItemDef itemDef = SelectRandomWeighted(poolSource.Select(selector), random);\n\
\t\t\tif (itemDef == null)\n\
\t\t\t{\n\
\t\t\t\treturn null;\n\
\t\t\t}\n\
\t\t\treturn itemDef.GetProperty<T>();\n\
\t\t}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("112: missing {P}"))?
        .to_string();
    let s = replace_method_anchored(&s, ANCHOR_SHUFFLE, SHUFFLE_METHOD, "112: ShuffleArrayWeighted")?;
    let s = replace_method_anchored(&s, ANCHOR_SELECT, SELECT_METHOD, "112: SelectRandomWeighted")?;
    tree.set(P, s);
    Ok((0,
        "112: LootUtils.ShuffleArrayWeighted, SelectRandomWeighted<T> re-lifted".to_string(),
    ))
}
