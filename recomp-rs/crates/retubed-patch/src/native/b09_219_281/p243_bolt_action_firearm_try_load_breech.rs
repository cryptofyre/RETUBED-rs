use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/BoltActionFirearm.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #243)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "243: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "243: already applied".into()));
    }

    let start = resolve_or_literal(
        &s,
        "A1:687:6:0:116:4c2d9f9f36dabfc4:9fe0775e91b4bc9c0b03a0cd:a910d9798f754cccc9aab437",
    )?;
    let end = "\t\t\t\t\tif (num9 != 0L)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\t__Rewind.Reference<BoltAction.BoltActionBreech>(num9).LoadRound(round, __Rewind.Opaque<int>(\"__load4((m10 + 40L))\") == 0);\n\
\t\t\t\t\t\tgoto IL_0363;\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n";

    let c_start = s.matches(&start).count();
    let c_end = s.matches(end).count();
    if c_start != 1 || c_end != 1 {
        bail!("243: breech branch x{c_start}/{c_end}");
    }
    let i = s.find(&start).unwrap();
    let j = s[i..]
        .find(end)
        .map(|off| i + off + end.len())
        .ok_or_else(|| anyhow::anyhow!("243: breech branch end not found"))?;

    let replacement = format!(
        "\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tBoltAction.BoltActionBreech breech = null; {TAG}: x22\n\
\t\t\t\t\tfloat num8 = 3.4028235E+38f; {TAG}: s11\n\
\t\t\t\t\tfor (int num10 = 0; num10 < this.boltAction.breeches.Length; num10++) {TAG}: breeches re-read each step\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tif (!this.boltAction.breeches[num10].CanHoldRound(round))\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tif (roundTransform == null)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tbreech = this.boltAction.breeches[num10]; {TAG}: no break, the last eligible breech wins\n\
\t\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tVector3 position3 = roundTransform.position;\n\
\t\t\t\t\t\tVector3 position4 = this.boltAction.breeches[num10].BreechTransform.position;\n\
\t\t\t\t\t\tfloat num12 = position3.x - position4.x;\n\
\t\t\t\t\t\tfloat num13 = position3.y - position4.y;\n\
\t\t\t\t\t\tfloat num14 = position3.z - position4.z;\n\
\t\t\t\t\t\tfloat num15 = num14 * num14 + (num12 * num12 + num13 * num13);\n\
\t\t\t\t\t\tif (num15 < num8)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tnum8 = num15;\n\
\t\t\t\t\t\t\tbreech = this.boltAction.breeches[num10]; {TAG}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif (breech != null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tbreech.LoadRound(round, breech.ejectorType == BoltAction.BoltActionBreech.EjectorType.Fixed); {TAG}: [x22+0x28] == 0\n\
\t\t\t\t\t\tgoto IL_0363;\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n"
    );

    let mut out = format!("{}{}{}", &s[..i], replacement, &s[j..]);
    let old_hdr = resolve_or_literal(
        &out,
        "A1:617:3:0:268:e1be72116f3d3976:e22ea8d98192d90725324467:6c2ce0d3c116d3ca41b91048",
    )?;
    out = out.replace(
        &old_hdr,
        "\t\t\tif (this.manualLoadType != ManualLoadType.None && this.boltAction.FullyOpen)\n",
    );

    tree.set(P, out);
    Ok((0, "243: BoltActionFirearm.TryLoad breech branch".into()))
}
