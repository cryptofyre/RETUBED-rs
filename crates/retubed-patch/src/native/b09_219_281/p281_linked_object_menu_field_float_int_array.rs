use crate::lib_helpers::{replace_method, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/LinkedObjectMenuField_FloatIntArray.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #281)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "281: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "281: already applied".into()));
    }

    let new_method = format!(
        "\t\tprivate void OnSliderIndexChanged(int newIndex)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from 0x4D5C9E4 (suffix select, IMenuLinkableObject.OnDataUpdated through the interface)\n\
\t\t\t(string, string) value = default;\n\
\t\t\t(string, string) value2 = default;\n\
\t\t\tIMenuLinkableObject.IntArrayData intData = _intData;\n\
\t\t\tif (intData != null)\n\
\t\t\t{{\n\
\t\t\t\tIMenuLinkableObject.IntArrayData intArrayData;\n\
\t\t\t\tif (intData.Index != newIndex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tAction onValueChanged = intData.OnValueChanged;\n\
\t\t\t\t\tintData._index = newIndex;\n\
\t\t\t\t\tif (onValueChanged != null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tonValueChanged();\n\
\t\t\t\t\t\tintArrayData = _intData;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tintArrayData = intData;\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tintArrayData = intData;\n\
\t\t\t\t}}\n\
\t\t\t\tstring[] valueLabels = intArrayData.ValueLabels;\n\
\t\t\t\tif (valueLabels != null && valueLabels.Length > newIndex)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_valueLabel.text = valueLabels[newIndex];\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (!IMenuLinkableObject.SuffixDict.TryGetValue(intArrayData.Unit, out value))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tvalue = (\"\", \"\");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tTMP_Text valueLabel = _valueLabel;\n\
\t\t\t\t\tstring text = _intData.Value.ToString(CultureInfo.CurrentCulture);\n\
\t\t\t\t\tvalueLabel.text = text + ((_intData.Value == 1) ? value.Item1 : value.Item2); {TAG}: csel sp+0x20 / sp+0x28 on Value == 1\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tIMenuLinkableObject.FloatArrayData floatData = _floatData;\n\
\t\t\t\tif (floatData == null)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_valueLabel.text = \"N/A\";\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n\
\t\t\t\tIMenuLinkableObject.FloatArrayData floatArrayData;\n\
\t\t\t\tif (floatData.Index != newIndex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tAction onValueChanged2 = floatData.OnValueChanged;\n\
\t\t\t\t\tfloatData._index = newIndex;\n\
\t\t\t\t\tif (onValueChanged2 != null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tonValueChanged2();\n\
\t\t\t\t\t\tfloatArrayData = _floatData;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tfloatArrayData = floatData;\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tfloatArrayData = floatData;\n\
\t\t\t\t}}\n\
\t\t\t\tstring[] valueLabels2 = floatArrayData.ValueLabels;\n\
\t\t\t\tif (valueLabels2 != null && valueLabels2.Length > newIndex)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_valueLabel.text = valueLabels2[newIndex];\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (!IMenuLinkableObject.SuffixDict.TryGetValue(floatArrayData.Unit, out value2))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tvalue2 = (\"\", \"\");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tTMP_Text valueLabel2 = _valueLabel;\n\
\t\t\t\t\tfloat num = _floatData.Value;\n\
\t\t\t\t\tstring text2 = num.ToString(_floatData.FormatString, CultureInfo.CurrentCulture);\n\
\t\t\t\t\tvalueLabel2.text = text2 + ((_floatData.Value == 1f) ? value2.Item1 : value2.Item2); {TAG}: csel on Value == 1f\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tIMenuLinkableObject linkedObject = _linkedObject;\n\
\t\t\tif (linkedObject != null)\n\
\t\t\t{{\n\
\t\t\t\tlinkedObject.OnDataUpdated(_linkedObjectFieldIndex); {TAG}: IMenuLinkableObject slot 4, w1 = +0x48\n\
\t\t\t}}\n\
\t\t}}"
    );

    let mut s = replace_method(
        &s,
        r"private void OnSliderIndexChanged\(int newIndex\)",
        &new_method,
    )?;
    s = replace_once(
        &s,
        "A1:375:2:0:112:52b73f6858bb07d5:37b527ec10ff6b953c161995:23ba01f7121ec63161ee5744",
        &format!(
            "\t\t\tint num2 = ((_floatData != null) ? _floatData.Values.Length : _intData.Values.Length); {TAG}: [[data + 0x28] + 0x18], data re-read (+0x50 / +0x58)\n"
        ),
        "281: UpdateUI count",
    )?;
    s = replace_once(
        &s,
        "A1:337:2:0:282:207926e5c35f3ff9:d93fef2d5701987a6859343f:c97aad44fabd4740f7a3f97f",
        "",
        "281: UpdateUI note",
    )?;

    tree.set(P, s);
    Ok((0,
        "281: LinkedObjectMenuField_FloatIntArray OnSliderIndexChanged / UpdateUI".into(),
    ))
}
