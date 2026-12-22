use crate::lib_helpers::{replace_method, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #390)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let bodies = [
        (
            "Footlong/Footlong/ShootYourWayOutV2.cs",
            format!(
                "\t\tpublic override IEnumerator woScript() {TAG}: re-lifted from <woScript>d__3.MoveNext (0x4EC88E4)\n\
\t\t{{\n\
\t\t\tif (!turnoff.activeInHierarchy)\n\
\t\t\t{{\n\
\t\t\t\tturnoff.SetActive(value: true);\n\
\t\t\t}}\n\
\t\t\tif (!turnoff2.activeInHierarchy)\n\
\t\t\t{{\n\
\t\t\t\tturnoff2.SetActive(value: true);\n\
\t\t\t}}\n\
\t\t\tSingleton<Player>.I.LocomotionController.disableAllMovement.Reset();\n\
\t\t\tyield return PlayAudioAndWait(\"onboard/SQuest_onboard_sys_04\", (Transform)null);\n\
\t\t\twhile (naniteCube != null)\n\
\t\t\t{{\n\
\t\t\t\tyield return new WaitForEndOfFrame();\n\
\t\t\t}}\n\
\t\t\tturnoff.SetActive(value: false);\n\
\t\t\tPlayAudioAndWait(\"onboard/SQuest_onboard_sys_05\", (Transform)null); {TAG}: as compiled, the iterator is created and never run\n\
\t\t\tFinishWorkOrder();\n\
\t\t}}"
            ),
        ),
        (
            "Footlong/Footlong/GetOutofHere.cs",
            format!(
                "\t\tpublic override IEnumerator woScript() {TAG}: re-lifted from <woScript>d__7.MoveNext (0x4EC251C)\n\
\t\t{{\n\
\t\t\tyield return foremeatController.npc.SpeakCoroutine(\"/VO_Tutorial\", \"onboard/SQuest_onboard_fm_06d\");\n\
\t\t\twhile (!relayBox.IsReady())\n\
\t\t\t{{\n\
\t\t\t\tyield return new WaitForSeconds(0.5f);\n\
\t\t\t}}\n\
\t\t\tExitDoor();\n\
\t\t\tFinishWorkOrder();\n\
\t\t}}"
            ),
        ),
        (
            "Footlong/Footlong/PasswordEntry.cs",
            format!(
                "\t\tpublic override IEnumerator woScript() {TAG}: re-lifted from <woScript>d__4.MoveNext (0x4EC517C)\n\
\t\t{{\n\
\t\t\tyield return foremeatController.npc.SpeakCoroutine(\"/VO_Tutorial\", \"onboard/SQuest_onboard_fm_07\");\n\
\t\t\twhile (!passwordEntered)\n\
\t\t\t{{\n\
\t\t\t\tyield return new WaitForSeconds(0.5f);\n\
\t\t\t}}\n\
\t\t\tFinishWorkOrder();\n\
\t\t}}"
            ),
        ),
    ];

    let mut done = 0usize;
    for (rel, body) in bodies {
        let Some(s) = tree.get(rel) else {
            continue;
        };
        if s.contains(TAG) {
            continue;
        }
        let a1 = resolve_or_literal(
            s,
            "A1:25:1:3:19:3748fcdb62de4d8d:3748fcdb62de4d8d3dae500c:891e28ad6974b92a24473b3d",
        )?;
        let a2 = resolve_or_literal(
            s,
            "A1:28:1:4:15:d3cf21979767a530:d3cf21979767a530504d0088:684eb258d14c39c821dc163f",
        )?;
        if s.matches(&a1).count() != 1 || s.matches(&a2).count() != 1 {
            bail!("390: {rel}: expected the broken state local once");
        }
        let out = replace_method(s, r"public override IEnumerator woScript\(\)", &body)?;
        tree.set(rel.to_string(), out);
        done += 1;
    }
    Ok((0, format!("390: {done} onboarding woScript re-lifted")))
}
