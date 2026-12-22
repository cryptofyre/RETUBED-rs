mod p351_haptic_impulse_zero_duration;
mod p352_oculus_haptics_kit_trace;
mod p353_pcvr_controller_profiles;
mod p354_input_controller_profiles;
mod p370_sosig_threat_can_see;
mod p371_sosig_blunt_hit_sound;
mod p372_sosig_update_cut_slice_pos;
mod p373_player_melee_hit_cooldown;
mod p374_background_fader;
mod p375_challenge_bullseyes;
mod p376_sl_manager_lesson_id;
mod p377_sl_lesson_foreach_finally;
mod p378_reflector_probe_ambient;
mod p379_ballistics_test_target_hits;
mod p380_small_placeholder_sites;
mod p381_grab_point_align_shape_offset;
mod p382_i2_hindi_fixer_nukta;
mod p383_wearable_slot_open_bag;
mod p390_onboarding_wo_script_iterators;
mod p391_spawnr_prefill_round_state;
mod p392_ballistics_turret_stack_guard;
mod p393_port_tmp_fonts;
mod p400_configur_port_pages_hook;
mod p401_port_game_events;
mod p402_configur_port_rows_active;
mod p420_i2_init_update_sources;
mod p421_pc_i2_languages_table;
mod p430_sosig_start_cut_blade_guid;
mod p440_grab_point_hold_pose_offset;
mod p460_port_inject_room_fast;
mod p470_freeplay_buttons_base_call;
mod p490_resource_extraction_meat_int;
mod p491_resource_pooper_min_x;
mod p500_header_resource_bar_meat_int;
mod p501_grid_storage_y_clamp_signed;
mod p502_nav_mesh_link_drop_direction;
mod p503_grab_point_box_get_edge_z;
mod p504_cyclic_bolt_mass;
mod p505_fire_control_range_limit;
mod p506_stripper_clip_pos_prev;
mod p507_vfx_trail_bounds_center_y;
mod p508_civilian_spawner_attempt;
mod p509_collider_bounds_cache_rebuild;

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
        "351_Haptic_impulse_zero_duration.py" => {
            Some(wrap!(p351_haptic_impulse_zero_duration::run))
        }
        "352_OculusHaptics_kit_trace.py" => Some(wrap!(p352_oculus_haptics_kit_trace::run)),
        "353_PCVRPlatform_controller_profiles.py" => {
            Some(wrap!(p353_pcvr_controller_profiles::run))
        }
        "354_Input_controller_profiles.py" => Some(wrap!(p354_input_controller_profiles::run)),
        "370_SosigBehavior_threat_position_canSee.py" => {
            Some(wrap!(p370_sosig_threat_can_see::run))
        }
        "371_SosigLink_BluntHit_sound.py" => Some(wrap!(p371_sosig_blunt_hit_sound::run)),
        "372_SosigLink_UpdateCut_slice_position.py" => {
            Some(wrap!(p372_sosig_update_cut_slice_pos::run))
        }
        "373_Player_MeleeHit_sound_cooldown.py" => {
            Some(wrap!(p373_player_melee_hit_cooldown::run))
        }
        "374_BackgroundFader_DoFadeBackgrounds.py" => Some(wrap!(p374_background_fader::run)),
        "375_Challenge_Manager_ApplyProgrammaticBullseyes.py" => {
            Some(wrap!(p375_challenge_bullseyes::run))
        }
        "376_SL_Manager_UpdateUI_lesson_id.py" => Some(wrap!(p376_sl_manager_lesson_id::run)),
        "377_SL_Lesson_Update_foreach_finally.py" => {
            Some(wrap!(p377_sl_lesson_foreach_finally::run))
        }
        "378_ReflectorProbe_RefreshOvertime_ambient.py" => {
            Some(wrap!(p378_reflector_probe_ambient::run))
        }
        "379_BallisticsTestTarget_hits.py" => Some(wrap!(p379_ballistics_test_target_hits::run)),
        "380_small_placeholder_sites.py" => Some(wrap!(p380_small_placeholder_sites::run)),
        "381_GrabPoint_AlignShapeOffset_rotation.py" => {
            Some(wrap!(p381_grab_point_align_shape_offset::run))
        }
        "382_I2_HindiFixer_nukta.py" => Some(wrap!(p382_i2_hindi_fixer_nukta::run)),
        "383_WearableSlot_Grabbed_open_bag.py" => Some(wrap!(p383_wearable_slot_open_bag::run)),
        "390_onboarding_woScript_iterators.py" => {
            Some(wrap!(p390_onboarding_wo_script_iterators::run))
        }
        "391_spawnr_prefill_round_state_round_property_text.py" => {
            Some(wrap!(p391_spawnr_prefill_round_state::run))
        }
        "392_ballistics_turret_stack_protector_canary.py" => {
            Some(wrap!(p392_ballistics_turret_stack_guard::run))
        }
        "393_PortTmpFonts_font_tag_lookup.py" => Some(wrap!(p393_port_tmp_fonts::run)),
        "400_ConfiguR_port_pages_hook.py" => Some(wrap!(p400_configur_port_pages_hook::run)),
        "401_port_game_events_shots_explosions.py" => Some(wrap!(p401_port_game_events::run)),
        "402_ConfiguR_port_rows_set_up_active.py" => {
            Some(wrap!(p402_configur_port_rows_active::run))
        }
        "420_I2_InitializeIfNeeded_UpdateSources.py" => {
            Some(wrap!(p420_i2_init_update_sources::run))
        }
        "421_PC_I2Languages_table.py" => Some(wrap!(p421_pc_i2_languages_table::run)),
        "430_SosigLink_StartCut_blade_sound_guid.py" => {
            Some(wrap!(p430_sosig_start_cut_blade_guid::run))
        }
        "440_GrabPoint_GetHoldPoseOffset_local_function.py" => {
            Some(wrap!(p440_grab_point_hold_pose_offset::run))
        }
        "460_PORT_InjectRoom_fast_unreachable_hallway.py" => {
            Some(wrap!(p460_port_inject_room_fast::run))
        }
        "470_Freeplay_buttons_OnClick_base_call.py" => {
            Some(wrap!(p470_freeplay_buttons_base_call::run))
        }
        "490_ResourceExtraction_meat_threshold_int.py" => {
            Some(wrap!(p490_resource_extraction_meat_int::run))
        }
        "491_ResourcePooper_TryAdvanceCursor_minX.py" => {
            Some(wrap!(p491_resource_pooper_min_x::run))
        }
        "500_HeaderResourceBar_meat_compare_int.py" => {
            Some(wrap!(p500_header_resource_bar_meat_int::run))
        }
        "501_GridStorage_WorldToGrid_y_clamp_signed.py" => {
            Some(wrap!(p501_grid_storage_y_clamp_signed::run))
        }
        "502_NavMeshLink_TraverseDrop_direction.py" => {
            Some(wrap!(p502_nav_mesh_link_drop_direction::run))
        }
        "503_GrabPoint_BoxUtil_GetEdge_z.py" => Some(wrap!(p503_grab_point_box_get_edge_z::run)),
        "504_CyclicBoltHandle_InertialCycle_bolt_mass.py" => {
            Some(wrap!(p504_cyclic_bolt_mass::run))
        }
        "505_FireControlGroup_RangeLimit_blocked.py" => {
            Some(wrap!(p505_fire_control_range_limit::run))
        }
        "506_StripperClipSocket_posPrev.py" => Some(wrap!(p506_stripper_clip_pos_prev::run)),
        "507_VfxTrailRenderSystem_bounds_center_y.py" => {
            Some(wrap!(p507_vfx_trail_bounds_center_y::run))
        }
        "508_CivilianSpawner_SpawnGroup_attempt_counter.py" => {
            Some(wrap!(p508_civilian_spawner_attempt::run))
        }
        "509_ColliderBoundsCache_Rebuild_stores_LocalBounds.py" => {
            Some(wrap!(p509_collider_bounds_cache_rebuild::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    43
}
