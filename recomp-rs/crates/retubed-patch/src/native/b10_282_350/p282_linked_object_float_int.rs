use crate::lib_helpers::{replace_method, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/LinkedObjectMenuField_FloatInt.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #282)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "282: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "282: already applied".into()));
    }
    let mut s = orig.to_string();

    // OnSliderValueChanged
    s = replace_once(
        &s,
        "A1:104:2:1:187:56769a4fd30bfebb:f4c925010f6bfbdc766c89b1:9e02fa2fbc969dce203be9b5",
        &format!(
            "\t\t\t\tstring text = floatData2.Value.ToString(formatString, CultureInfo.CurrentCulture) + ((_floatData.Value == 1f) ? value.Item1 : value.Item2); {TAG}: csel Item1 / Item2 on Value == 1f\n"
        ),
        "282: value changed suffix",
    )?;
    s = replace_once(
        &s,
        "A1:84:2:0:177:91f9f7dadf73a7ac:48340132f9e8c66aa18a2ab5:dce56f14d4406eb57cad2cb8",
        "",
        "282: value changed note",
    )?;

    // OnSliderIndexChanged
    let new_method = format!(
        "\t\tprivate void OnSliderIndexChanged(int newIndex)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from 0x4D5BB24 (suffix select, IMenuLinkableObject.OnDataUpdated through the interface)\n\
\t\t\t(string, string) value = default;\n\
\t\t\t(string, string) value2 = default;\n\
\t\t\tIMenuLinkableObject.IntData intData = _intData;\n\
\t\t\tif (intData != null)\n\
\t\t\t{{\n\
\t\t\t\tint increment = intData.Increment;\n\
\t\t\t\tintData.Value = ((1 >= increment) ? 1 : increment) * newIndex;\n\
\t\t\t\tif (!IMenuLinkableObject.SuffixDict.TryGetValue(_intData.Unit, out value))\n\
\t\t\t\t{{\n\
\t\t\t\t\tvalue = (\"\", \"\");\n\
\t\t\t\t}}\n\
\t\t\t\tTMP_Text valueLabel = _valueLabel;\n\
\t\t\t\tvalueLabel.text = _intData.Value.ToString(CultureInfo.CurrentCulture) + ((_intData.Value == 1) ? value.Item1 : value.Item2);\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tIMenuLinkableObject.FloatData floatData = _floatData;\n\
\t\t\t\tif (floatData == null)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_valueLabel.text = \"N/A\";\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n\
\t\t\t\tfloat increment2 = floatData.Increment;\n\
\t\t\t\tif (!(0f < increment2))\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n\
\t\t\t\tfloatData.Value = increment2 * (float)newIndex;\n\
\t\t\t\tif (!IMenuLinkableObject.SuffixDict.TryGetValue(_floatData.Unit, out value2))\n\
\t\t\t\t{{\n\
\t\t\t\t\tvalue2 = (\"\", \"\");\n\
\t\t\t\t}}\n\
\t\t\t\tIMenuLinkableObject.FloatData floatData2 = _floatData;\n\
\t\t\t\tTMP_Text valueLabel2 = _valueLabel;\n\
\t\t\t\tstring formatString = floatData2.FormatString;\n\
\t\t\t\tvalueLabel2.text = floatData2.Value.ToString(formatString, CultureInfo.CurrentCulture) + ((_floatData.Value == 1f) ? value2.Item1 : value2.Item2);\n\
\t\t\t}}\n\
\t\t\tIMenuLinkableObject linkedObject = _linkedObject;\n\
\t\t\tif (linkedObject != null)\n\
\t\t\t{{\n\
\t\t\t\tlinkedObject.OnDataUpdated(_linkedObjectFieldIndex); {TAG}: IMenuLinkableObject slot 4, w1 = +0x40\n\
\t\t\t}}\n\
\t\t}}"
    );
    s = replace_method(
        &s,
        r"private void OnSliderIndexChanged\(int newIndex\)",
        &new_method,
    )?;

    // UpdateLabel
    s = replace_once(
        &s,
        "A1:266:4:0:65:327bd61e98e99204:f12fe9c121e67377ed823b15:f7e1e37a4b3aae0a9af288f4",
        &format!(
            "\t\t\tTMP_Text valueLabel;\n\
\t\t\tstring text2;\n\
\t\t\tstring suffix; {TAG}\n\
\t\t\tif (intData != null)\n"
        ),
        "282: UpdateLabel suffix decl",
    )?;
    s = replace_once(
        &s,
        "A1:276:2:0:114:a7d143f3d4353d00:14e70e62dc927ef70e7d448e:7f23ea63b607782b9ab72fc7",
        &format!(
            "\t\t\t\tsuffix = ((_intData.Value == 1) ? value.Item1 : value.Item2); {TAG}: csel on _value == 1 (0x4D5C074)\n"
        ),
        "282: UpdateLabel int suffix",
    )?;
    s = replace_once(
        &s,
        "A1:296:2:0:117:93efef1e8cdc6317:835cbf51e8a0ff595576e3e9:32b02d92853731ac7ffa4c14",
        &format!(
            "\t\t\t\tsuffix = ((_floatData.Value == 1f) ? value2.Item1 : value2.Item2); {TAG}: csel on _value == 1f (0x4D5C144)\n"
        ),
        "282: UpdateLabel float suffix",
    )?;
    s = replace_once(
        &s,
        "A1:299:2:0:66:a4bb558fc07dc642:8e1a7ecf3b57e4236a9643c1:ab09f1d5e38d33885e2d8847",
        &format!("\t\t\tstring text4 = text2 + suffix; {TAG}\n"),
        "282: UpdateLabel concat",
    )?;
    s = replace_once(
        &s,
        "A1:262:2:0:212:3f2fd7d692c906a7:57c2b8c407a288f1e56b4132:8e2652830b71d06ed3b9a2b2",
        "",
        "282: UpdateLabel note",
    )?;

    tree.set(P, s);
    Ok((0,
        "282: LinkedObjectMenuField_FloatInt suffixes, OnSliderIndexChanged".into(),
    ))
}
