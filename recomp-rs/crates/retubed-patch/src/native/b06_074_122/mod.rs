mod p074_pcvr_platform;
mod p077_online_offline;
mod p079_enum_byte_loads;
mod p103_pcg_generate_safe;
mod p104_pcg_grid;
mod p106_pcg_vec2int;
mod p108_level_layout_utils;
mod p109_pcg_prop_points;
mod p111_occlusion_lasers;
mod p112_loot_utils;
mod p113_sosig_entity;
mod p115_grid_storage;
mod p116_hinged_lid;
mod p117_box_grid_renderer;
mod p118_sliding_door;
mod p120_ambient_particles;
mod p121_dotween_core;
mod p122_dotween_manager;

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
        "074_PCVR_platform_and_boot.py" => Some(wrap!(p074_pcvr_platform::run)),
        "077_PC_online_services_offline.py" => Some(wrap!(p077_online_offline::run)),
        "079_global_enum_field_byte_loads.py" => Some(wrap!(p079_enum_byte_loads::run)),
        "103_PCG_generate_safe.py" => Some(wrap!(p103_pcg_generate_safe::run)),
        "104_PCG_grid_multidim_array.py" => Some(wrap!(p104_pcg_grid::run)),
        "106_PCG_vector2int_math.py" => Some(wrap!(p106_pcg_vec2int::run)),
        "108_LevelLayoutUtils_repairs.py" => Some(wrap!(p108_level_layout_utils::run)),
        "109_PCG_prop_points_and_wearables.py" => Some(wrap!(p109_pcg_prop_points::run)),
        "111_Facility_runtime_occlusion_lasers.py" => Some(wrap!(p111_occlusion_lasers::run)),
        "112_LootUtils_shuffle_weighted.py" => Some(wrap!(p112_loot_utils::run)),
        "113_Sosig_entity_and_write.py" => Some(wrap!(p113_sosig_entity::run)),
        "115_GridStorage_repairs.py" => Some(wrap!(p115_grid_storage::run)),
        "116_ContainerHingedLid_thresholds.py" => Some(wrap!(p116_hinged_lid::run)),
        "117_BoxGridRenderer_renderers.py" => Some(wrap!(p117_box_grid_renderer::run)),
        "118_DoorSlidingPhysical_threshold.py" => Some(wrap!(p118_sliding_door::run)),
        "120_AmbientParticles_grid.py" => Some(wrap!(p120_ambient_particles::run)),
        "121_DOTween_core_generics.py" => Some(wrap!(p121_dotween_core::run)),
        "122_DOTween_manager.py" => Some(wrap!(p122_dotween_manager::run)),
        _ => None,
    }
}

pub fn count_registered() -> usize {
    18
}
