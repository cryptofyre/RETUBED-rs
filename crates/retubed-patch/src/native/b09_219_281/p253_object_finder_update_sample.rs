use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/AI/ObjectFinder_1.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #253)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "253: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "253: already applied".into()));
    }

    let edits: [(&str, String); 4] = [
        (
            "A1:257:1:4:146:763a016558c3bd85:763a016558c3bd85afd32cea:6b010c3c1b403e7fb655dd28",
            format!(
                "if (NavMesh.SamplePosition(position, out sample, 3f, -1)) {TAG}: x0 = &sample, the class static (0x7425500)"
            ),
        ),
        (
            "A1:241:1:5:140:9bd0d206fe4f066e:9bd0d206fe4f066e6c1228cd:f096fb9c5f3fc2b05023ba48",
            format!("{TAG}: class-initialization check (klass +0x135) dropped"),
        ),
        (
            "A1:245:1:5:19:a433c4f7002c3457:a433c4f7002c3457e839014a:6f12cdfce0d4b664d2a838b5",
            format!("{TAG}: (unused)"),
        ),
        (
            "A1:249:1:5:48:1cd76ffbbbe0f633:1cd76ffbbbe0f6335762eac4:781a111f7c0e459e10d251e6",
            format!("{TAG}: class-initialization check dropped"),
        ),
    ];

    for (old, new) in edits {
        s = replace_once(&s, old, &new, &format!("253: {}", &old[..old.len().min(60)]))?;
    }

    tree.set(P, s);
    Ok((0,
        "253: ObjectFinder<T>.Update samples the target into the static NavMeshHit".into(),
    ))
}
