mod p540_resource_pooper_do_pooping_try_finally;
mod p541_pneumatic_station_create_container_catch;
mod p551_collider_bounds_cache_matrix;
mod p552_sosig_brain_threat_perception_has_value;
mod p553_player_ai_write_armed_flags;
mod p554_grid_storage_add_to_stack_null_callback;
mod p555_pcvr_platform_finger_curl;
mod p556_port_death_trigger_feet_in_pit;
mod p557_float_constants_kept_as_int_values;
mod p558_score_sync_await_inert;
mod p560_grid_level_generator_light_probe_cage;
mod p561_distance_compare_rounded;
mod p562_content_files_opened_shared;
mod p563_scope_magnification_wheel_deadzone_masks;
mod p564_challenge_start_group_target_types;
mod p565_spawn_squad_spawn_point;
mod p567_relay_box_one_socket;
mod p568_hallway_contents_light_color;
mod p569_glitchy_map_display_one_vertex;
mod p570_compound_chains_one_handler_at_a_time;
mod p571_haptic_clip_envelope_hook;
mod p572_muzzle_vfx_profile_release_without_handle;
mod p573_muzzle_flash_manager_no_muzzle_flash;
mod p580_time_manager_physics_rate_cap;
mod p583_pause_no_focus_pause;
mod p587_ar_stock_friction_lock_foreach;
mod p588_meatmas_gift_spawner_save_data;
mod p589_facility_grinder_scoring_catch_spills;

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
        "540_ResourcePooper_DoPooping_try_finally.py" => {
            Some(wrap!(p540_resource_pooper_do_pooping_try_finally::run))
        }
        "541_PneumaticStation_CreateContainer_catch.py" => {
            Some(wrap!(p541_pneumatic_station_create_container_catch::run))
        }
        "551_ColliderBoundsCache_CalculateLocalBounds_matrix.py" => {
            Some(wrap!(p551_collider_bounds_cache_matrix::run))
        }
        "552_SosigBrain_ThreatPerception_hasValue.py" => {
            Some(wrap!(p552_sosig_brain_threat_perception_has_value::run))
        }
        "553_Player_AIWrite_armed_flags.py" => Some(wrap!(p553_player_ai_write_armed_flags::run)),
        "554_GridStorage_AddToStack_null_callback.py" => {
            Some(wrap!(p554_grid_storage_add_to_stack_null_callback::run))
        }
        "555_PCVRPlatform_finger_curl.py" => Some(wrap!(p555_pcvr_platform_finger_curl::run)),
        "556_PORT_DeathTrigger_feet_in_pit.py" => {
            Some(wrap!(p556_port_death_trigger_feet_in_pit::run))
        }
        "557_float_constants_kept_as_int_values.py" => {
            Some(wrap!(p557_float_constants_kept_as_int_values::run))
        }
        "558_ScoreSync_Await_inert.py" => Some(wrap!(p558_score_sync_await_inert::run)),
        "560_GridLevelGenerator_light_probe_cage.py" => {
            Some(wrap!(p560_grid_level_generator_light_probe_cage::run))
        }
        "561_distance_compare_rounded.py" => Some(wrap!(p561_distance_compare_rounded::run)),
        "562_content_files_opened_shared.py" => {
            Some(wrap!(p562_content_files_opened_shared::run))
        }
        "563_ScopeMagnificationWheel_deadzone_masks.py" => {
            Some(wrap!(p563_scope_magnification_wheel_deadzone_masks::run))
        }
        "564_Challenge_StartGroup_target_types.py" => {
            Some(wrap!(p564_challenge_start_group_target_types::run))
        }
        "565_SpawnSquad_spawn_point.py" => Some(wrap!(p565_spawn_squad_spawn_point::run)),
        "567_RelayBox_one_socket.py" => Some(wrap!(p567_relay_box_one_socket::run)),
        "568_HallwayContents_light_color.py" => {
            Some(wrap!(p568_hallway_contents_light_color::run))
        }
        "569_GlitchyMapDisplay_one_vertex.py" => {
            Some(wrap!(p569_glitchy_map_display_one_vertex::run))
        }
        "570_compound_chains_one_handler_at_a_time.py" => {
            Some(wrap!(p570_compound_chains_one_handler_at_a_time::run))
        }
        "571_Haptic_clip_envelope_hook.py" => Some(wrap!(p571_haptic_clip_envelope_hook::run)),
        "572_MuzzleVFXProfile_release_without_handle.py" => {
            Some(wrap!(p572_muzzle_vfx_profile_release_without_handle::run))
        }
        "573_MuzzleFlashManager_no_muzzle_flash.py" => {
            Some(wrap!(p573_muzzle_flash_manager_no_muzzle_flash::run))
        }
        "580_TimeManager_physics_rate_cap.py" => {
            Some(wrap!(p580_time_manager_physics_rate_cap::run))
        }
        "583_Pause_no_focus_pause.py" => Some(wrap!(p583_pause_no_focus_pause::run)),
        "587_ARStockFrictionLock_Update_foreach_finally.py" => {
            Some(wrap!(p587_ar_stock_friction_lock_foreach::run))
        }
        "588_MeatmasGiftSpawner_save_data.py" => {
            Some(wrap!(p588_meatmas_gift_spawner_save_data::run))
        }
        "589_Facility_grinder_scoring_catch_spills.py" => {
            Some(wrap!(p589_facility_grinder_scoring_catch_spills::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    28
}
