pub mod p050_string_literal_slots;
pub mod p064_string_literal_loads;
pub mod p073_awaitable_wait_calls;
pub mod p134_sirenix_assembly_attributes;
pub mod p135_sirenix_reference_bodies;
pub mod p137_sirenix_hand_repairs;
pub mod p138_sirenix_utilities;
pub mod p150_technie_compile;
pub mod p151_technie_silent_defects;
pub mod p180_loopscrollrect_source;
pub mod p181_markdig_source;
pub mod p184_markdig_assembly_attributes;
pub mod p185_highlight_default_definitions;
pub mod p284_humanizer_literals;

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
        "050_global_string_literal_slots.py" => Some(wrap_no_gate!(p050_string_literal_slots::run)),
        "064_global_string_literal_loads.py" => Some(wrap_no_gate!(p064_string_literal_loads::run)),
        "073_global_awaitable_wait_calls.py" => Some(wrap_no_gate!(p073_awaitable_wait_calls::run)),
        "134_Sirenix_assembly_attributes.py" => {
            Some(wrap_no_gate!(p134_sirenix_assembly_attributes::run))
        }
        "135_Sirenix_reference_bodies.py" => {
            Some(wrap_no_gate!(p135_sirenix_reference_bodies::run))
        }
        "137_Sirenix_hand_repairs.py" => Some(wrap_no_gate!(p137_sirenix_hand_repairs::run)),
        "138_Sirenix_utilities.py" => Some(wrap_no_gate!(p138_sirenix_utilities::run)),
        "150_Technie_compile.py" => Some(wrap_no_gate!(p150_technie_compile::run)),
        "151_Technie_silent_defects.py" => Some(wrap_no_gate!(p151_technie_silent_defects::run)),
        "180_LoopScrollRect_reference_source.py" => {
            Some(wrap_no_gate!(p180_loopscrollrect_source::run))
        }
        "181_Markdig_reference_source.py" => Some(wrap_no_gate!(p181_markdig_source::run)),
        "184_Markdig_assembly_attributes.py" => {
            Some(wrap_no_gate!(p184_markdig_assembly_attributes::run))
        }
        "185_Highlight_default_definitions.py" => {
            Some(wrap_no_gate!(p185_highlight_default_definitions::run))
        }
        "284_EnglishObjectiveHumanizer_literals.py" => {
            Some(wrap_no_gate!(p284_humanizer_literals::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    14
}
