use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/FirearmModules/Barrel.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #238)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "238: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "238: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:467:2:0:149:3740917db0e2222a:4debb4040f042b353c9dfb78:c557e6c1b38c3c6ddcaf0aae",
        &format!(
            "\t\t\t\t\tarray2[(int)(num4 + num)] = list[(int)num4].MuzzleProperties; {TAG}: index (num << 32 + i << 32) >> 32, value [list[i] + 0x40]\n"
        ),
        "238: properties store",
    )?;
    s = replace_once(
        &s,
        "A1:620:4:0:320:68fcf93a4619d3b2:938863582f41c3e70780dd11:24bd8213937477eb7a5d6957",
        &format!(
            "\t\t\t\t\tMuzzleDevice lastMuzzle = array4[array4.Length - 1]; {TAG}: attachedMuzzles[Length - 1] (the loop exits with num16 = array4.Length)\n\
\t\t\t\t\tTransform transform = lastMuzzle.transform; {TAG}\n\
\t\t\t\t\tVector3 position3 = lastMuzzle.MuzzleTransform.position; {TAG}: [x20 + 0x20]\n"
        ),
        "238: last muzzle",
    )?;
    s = replace_once(
        &s,
        "A1:626:3:0:196:cea892193ef5656a:9ffc30ee01b94f6076df5c33:b9b4e2f04d0ee46a09361bbe",
        &format!(
            "\t\t\t\t\tQuaternion quaternion6 = Quaternion.Inverse(lastMuzzle.transform.rotation); {TAG}\n\
\t\t\t\t\tQuaternion rotation3 = lastMuzzle.MuzzleTransform.rotation; {TAG}\n"
        ),
        "238: last muzzle rotation",
    )?;
    s = replace_once(
        &s,
        "A1:410:2:0:283:14cebd87bc66f632:b88470412d64eaeb3291b829:467deb66f35c815efa77ccf3",
        "",
        "238: note",
    )?;

    tree.set(P, s);
    Ok((0,
        "238: Barrel.UpdateMuzzles muzzle properties and last muzzle point".into(),
    ))
}
