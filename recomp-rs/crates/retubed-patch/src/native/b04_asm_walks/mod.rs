pub mod p057_cortexquery_bodies;
pub mod p101_builtin_resources;
pub mod p102_i2_runtime_repairs;
pub mod p222_builtin_shaders_find;
pub mod p550_recomp_paths;

use crate::native::{NativeCtx, PatchEntry};
use crate::vfs::SourceTree;
use anyhow::Result;

macro_rules! wrap_no_gate {
    ($fn_path:path) => {{
        fn wrapped(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
            $fn_path(tree, ctx)
        }
        PatchEntry {
            func: wrapped,
            needs_gate: false,
        }
    }};
}

pub fn lookup(filename: &str) -> Option<PatchEntry> {
    match filename {
        "057_FootlongAI_cortexquery_bodies.py" => {
            Some(wrap_no_gate!(p057_cortexquery_bodies::run))
        }
        "101_PC_builtin_resources.py" => Some(wrap_no_gate!(p101_builtin_resources::run)),
        "102_I2_runtime_repairs.py" => Some(wrap_no_gate!(p102_i2_runtime_repairs::run)),
        "222_PC_builtin_shaders_find.py" => Some(wrap_no_gate!(p222_builtin_shaders_find::run)),
        "550_PORT_RecompPaths_userdata.py" => Some(wrap_no_gate!(p550_recomp_paths::run)),
        _ => None,
    }
}

pub fn count_registered() -> usize {
    5
}
