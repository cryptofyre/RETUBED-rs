mod p282_linked_object_float_int;
mod p283_linked_object_color_array;
mod p285_format_flags_enum_name;
mod p286_work_order_dynamic_desc;
mod p287_story_work_order_matrix;
mod p288_teleport_fall_throw_paths;
mod p289_tippy_terminal_find_loadable;
mod p290_storable_harness;
mod p291_vendos_metadata_class_init;
mod p292_explosions_stack_canary;
mod p293_triangle2_and_blademenu;
mod p294_hand_drop_multigrab_transfer;
mod p295_vendos_currency_fill_modal;
mod p296_iterator_fault_handlers;
mod p297_hit_copies_death_trigger;
mod p298_plunger_mapr_bake_com;
mod p299_ui_small_lifts;
mod p300_mcdrag_base_drag;
mod p301_teleport_arc_buffer_size;
mod p302_scannable_set_def;
mod p310_vault_loadout_load_panel;
mod p311_vault_scene_load_panel;
mod p312_stack_canary_non_footlong;
mod p313_serializable_type_read;
mod p314_loot_table_weighted_pick;
mod p315_graphics_setter_ovr_wait;
mod p316_pcvr_loading_overlay_quad;
mod p317_interactable_multi_grab_guid;
mod p318_spatial_runtime_repairs;
mod p319_main_menu_scale_tween;
mod p320_settings_package_identity;
mod p330_viewfade_colorfade;
mod p350_pcvr_controller_pose;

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
        "282_LinkedObjectMenuField_FloatInt.py" => Some(wrap!(p282_linked_object_float_int::run)),
        "283_LinkedObjectMenuField_ColorArray_UpdateUI.py" => {
            Some(wrap!(p283_linked_object_color_array::run))
        }
        "285_EnglishObjectiveHumanizer_FormatFlagsEnumName.py" => {
            Some(wrap!(p285_format_flags_enum_name::run))
        }
        "286_WorkOrderObjective_GetDynamicDescription.py" => {
            Some(wrap!(p286_work_order_dynamic_desc::run))
        }
        "287_StoryWorkOrderMatrix_and_WorkOrderManager.py" => {
            Some(wrap!(p287_story_work_order_matrix::run))
        }
        "288_RaycastCharacterController_TeleportFall_throw_paths.py" => {
            Some(wrap!(p288_teleport_fall_throw_paths::run))
        }
        "289_TippyTerminal_FindNewLoadable.py" => {
            Some(wrap!(p289_tippy_terminal_find_loadable::run))
        }
        "290_Storable_harness.py" => Some(wrap!(p290_storable_harness::run)),
        "291_VendOS_GetMetadata_class_init_checks.py" => {
            Some(wrap!(p291_vendos_metadata_class_init::run))
        }
        "292_explosions_stack_protector_canary.py" => {
            Some(wrap!(p292_explosions_stack_canary::run))
        }
        "293_Triangle2_ChangeOrientation_and_BladeMenu_ProvideData.py" => {
            Some(wrap!(p293_triangle2_and_blademenu::run))
        }
        "294_hand_drop_into_storage_and_multigrab_transfer.py" => {
            Some(wrap!(p294_hand_drop_multigrab_transfer::run))
        }
        "295_VendOS_currency_and_fill_modal.py" => {
            Some(wrap!(p295_vendos_currency_fill_modal::run))
        }
        "296_iterator_fault_handlers.py" => Some(wrap!(p296_iterator_fault_handlers::run)),
        "297_hit_copies_and_death_trigger.py" => Some(wrap!(p297_hit_copies_death_trigger::run)),
        "298_plunger_mapr_bake_material_center_of_mass.py" => {
            Some(wrap!(p298_plunger_mapr_bake_com::run))
        }
        "299_ui_small_lifts.py" => Some(wrap!(p299_ui_small_lifts::run)),
        "300_McDrag_base_drag_supersonic.py" => Some(wrap!(p300_mcdrag_base_drag::run)),
        "301_TeleportArc_Subdivide_buffer_size.py" => {
            Some(wrap!(p301_teleport_arc_buffer_size::run))
        }
        "302_ScannableSetDef_GetScannables.py" => Some(wrap!(p302_scannable_set_def::run)),
        "310_VaultLoadoutLoadPanel_GetLoadoutData.py" => {
            Some(wrap!(p310_vault_loadout_load_panel::run))
        }
        "311_VaultSceneLoadPanel_ExecuteLoad.py" => {
            Some(wrap!(p311_vault_scene_load_panel::run))
        }
        "312_stack_protector_canary_non_footlong.py" => {
            Some(wrap!(p312_stack_canary_non_footlong::run))
        }
        "313_SerializableTypeUtility_ReadFromString.py" => {
            Some(wrap!(p313_serializable_type_read::run))
        }
        "314_LootTable_weighted_pick_fallback.py" => {
            Some(wrap!(p314_loot_table_weighted_pick::run))
        }
        "315_GraphicsSetter_OVRManager_wait.py" => Some(wrap!(p315_graphics_setter_ovr_wait::run)),
        "316_PCVRPlatform_loading_overlay_quad.py" => {
            Some(wrap!(p316_pcvr_loading_overlay_quad::run))
        }
        "317_Interactable_multi_grab_sound_guid.py" => {
            Some(wrap!(p317_interactable_multi_grab_guid::run))
        }
        "318_atmoky_runtime_repairs.py" => Some(wrap!(p318_spatial_runtime_repairs::run)),
        "319_MainMenuController_scale_tween.py" => Some(wrap!(p319_main_menu_scale_tween::run)),
        "320_Settings_package_identity_on_PC.py" => {
            Some(wrap!(p320_settings_package_identity::run))
        }
        "330_viewfade_colorfade.py" => Some(wrap!(p330_viewfade_colorfade::run)),
        "350_PCVRPlatform_ovr_controller_pose.py" => Some(wrap!(p350_pcvr_controller_pose::run)),
        _ => None,
    }
}

pub fn count_registered() -> usize {
    33
}
