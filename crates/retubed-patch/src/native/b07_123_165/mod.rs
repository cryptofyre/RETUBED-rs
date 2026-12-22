pub mod p123_dotween_plugins;
pub mod p124_dotween_extensions;
pub mod p125_dotween_core_misc;
pub mod p126_dotween_remaining;
pub mod p127_handcollider_velocity_limit;
pub mod p128_pc_fixed_step_fallback;
pub mod p129_dotween_ease_inoutcubic;
pub mod p130_procclusion_world_relift;
pub mod p131_procclusion_view_projection;
pub mod p132_sirenix_syntax;
pub mod p133_sirenix_compile;
pub mod p136_sirenix_constructors;
pub mod p139_workorder_matrix_ctor;
pub mod p140_sirenix_attributes;
pub mod p141_sirenix_utilities_extensions;
pub mod p142_sirenix_utilities_misc;
pub mod p143_story_workorder_manager_matrix;
pub mod p144_onboarding_quest_receiver;
pub mod p160_hub_player_state_saver_relift;
pub mod p161_auto_store_loose_items_relift;
pub mod p162_versioned_json_save_component_migrate;
pub mod p163_object_serialization_restore_eh;
pub mod p164_facility_run_save_data;
pub mod p165_challenge_manager_save_data;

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
        "123_DOTween_plugins.py" => Some(wrap!(p123_dotween_plugins::run)),
        "124_DOTween_extensions.py" => Some(wrap!(p124_dotween_extensions::run)),
        "125_DOTween_core_misc.py" => Some(wrap!(p125_dotween_core_misc::run)),
        "126_DOTween_remaining.py" => Some(wrap!(p126_dotween_remaining::run)),
        "127_HandCollider_velocity_limit.py" => {
            Some(wrap!(p127_handcollider_velocity_limit::run))
        }
        "128_PC_fixed_step_fallback.py" => Some(wrap!(p128_pc_fixed_step_fallback::run)),
        "129_DOTween_ease_inoutcubic.py" => Some(wrap!(p129_dotween_ease_inoutcubic::run)),
        "130_PROcclusionWorld_relift.py" => Some(wrap!(p130_procclusion_world_relift::run)),
        "131_PROcclusion_view_projection.py" => {
            Some(wrap!(p131_procclusion_view_projection::run))
        }
        "132_Sirenix_syntax.py" => Some(wrap!(p132_sirenix_syntax::run)),
        "133_Sirenix_compile.py" => Some(wrap!(p133_sirenix_compile::run)),
        "136_Sirenix_constructors.py" => Some(wrap!(p136_sirenix_constructors::run)),
        "139_WorkOrderMatrix_ctor.py" => Some(wrap!(p139_workorder_matrix_ctor::run)),
        "140_Sirenix_attributes.py" => Some(wrap!(p140_sirenix_attributes::run)),
        "141_Sirenix_utilities_extensions.py" => {
            Some(wrap!(p141_sirenix_utilities_extensions::run))
        }
        "142_Sirenix_utilities_misc.py" => Some(wrap!(p142_sirenix_utilities_misc::run)),
        "143_StoryWorkOrderManager_matrix.py" => {
            Some(wrap!(p143_story_workorder_manager_matrix::run))
        }
        "144_OnboardingQuest_receiver.py" => Some(wrap!(p144_onboarding_quest_receiver::run)),
        "160_HubPlayerStateSaver_relift.py" => {
            Some(wrap!(p160_hub_player_state_saver_relift::run))
        }
        "161_AutoStoreLooseItems_relift.py" => {
            Some(wrap!(p161_auto_store_loose_items_relift::run))
        }
        "162_VersionedJsonSaveComponent_migrate.py" => {
            Some(wrap!(p162_versioned_json_save_component_migrate::run))
        }
        "163_ObjectSerialization_restore_eh.py" => {
            Some(wrap!(p163_object_serialization_restore_eh::run))
        }
        "164_Facility_run_save_data.py" => Some(wrap!(p164_facility_run_save_data::run)),
        "165_Challenge_Manager_save_data.py" => {
            Some(wrap!(p165_challenge_manager_save_data::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    24
}
