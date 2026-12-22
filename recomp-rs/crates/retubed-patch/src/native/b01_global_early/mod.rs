mod p007_lost_this;
mod p008_undo_burst;
mod p009_fold_list_add;
mod p011_unity_math;
mod p012_ref_locals_statics;
mod p021_entities_sourcegen;
mod p023_raycasthit_copies;
mod p024_shared_generic_calls;
mod p027_widen_members;
mod p034_entities_accessors;
mod p037_generic_context_lambdas;
mod p038_content_defs_async;
mod p039_shared_generic_awaiters;
mod p040_ref_local_scope;
mod p041_constrained_dispose;
mod p042_catch_landing_pads;
mod p046_rewind_placeholders;
mod p047_lookup_fieldwise_init;

use crate::native::{NativeCtx, PatchEntry};
use crate::vfs::SourceTree;
use anyhow::Result;

macro_rules! wrap {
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
        "007_global_lost_this_and_localfunc_access.py" => Some(wrap!(p007_lost_this::run)),
        "008_global_undo_burst_codegen.py" => Some(wrap!(p008_undo_burst::run)),
        "009_global_fold_inlined_list_add.py" => Some(wrap!(p009_fold_list_add::run)),
        "011_global_unity_math_internals.py" => Some(wrap!(p011_unity_math::run)),
        "012_global_ref_locals_to_engine_statics.py" => Some(wrap!(p012_ref_locals_statics::run)),
        "021_global_entities_sourcegen.py" => Some(wrap!(p021_entities_sourcegen::run)),
        "023_global_raycasthit_copies.py" => Some(wrap!(p023_raycasthit_copies::run)),
        "024_global_shared_generic_calls.py" => Some(wrap!(p024_shared_generic_calls::run)),
        "027_global_widen_inlined_members.py" => Some(wrap!(p027_widen_members::run)),
        "034_global_entities_accessor_copies.py" => Some(wrap!(p034_entities_accessors::run)),
        "037_global_generic_context_and_lambdas.py" => {
            Some(wrap!(p037_generic_context_lambdas::run))
        }
        "038_ContentDefinitions_async_and_iterators.py" => {
            Some(wrap!(p038_content_defs_async::run))
        }
        "039_global_shared_generic_awaiters.py" => {
            Some(wrap!(p039_shared_generic_awaiters::run))
        }
        "040_global_ref_local_scope.py" => Some(wrap!(p040_ref_local_scope::run)),
        "041_global_constrained_dispose.py" => Some(wrap!(p041_constrained_dispose::run)),
        "042_global_catch_landing_pads.py" => Some(wrap!(p042_catch_landing_pads::run)),
        "046_global_rewind_placeholders_cleanup.py" => Some(wrap!(p046_rewind_placeholders::run)),
        "047_global_lookup_fieldwise_init.py" => Some(wrap!(p047_lookup_fieldwise_init::run)),
        _ => None,
    }
}

pub fn count_registered() -> usize {
    18
}
