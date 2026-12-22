use super::NativeCtx;
use crate::handedits;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let p = ctx
        .patches_dir
        .join(format!("069_hand_edits.{}.txt", ctx.game_version));
    if !p.exists() {
        bail!(
            "069: no hand edits for this game build ({}); see _analysis/tools/handedits/make_base.py",
            p.display()
        );
    }
    handedits::apply_to_tree(tree, &p, "069", ctx.keep_going, ctx.report_dir)
}
