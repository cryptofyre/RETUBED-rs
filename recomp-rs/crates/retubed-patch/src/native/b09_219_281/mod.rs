mod p219_throwable_multigrab_drop_one;
mod p220_level_layout_creator_habs;
mod p221_grid_level_generator_generate_async_catch;
mod p223_loot_point_try_fit_item_foreach;
mod p224_generated_level_get_prop_points_fault;
mod p225_loot_point_are_items_intersecting;
mod p226_grid_level_generator_fix_hall_transitions;
mod p227_generic_loot_spawner_report_numbers;
mod p230_magazine_mag_release_receiver;
mod p231_magazine_palming_mag_release_receiver;
mod p232_stripper_clip_fixed_update_step;
mod p233_magazine_well_hinge_compound_insert;
mod p234_magazine_palming_insert_poses_initiate;
mod p235_firearm_aiming_two_hand_offset_cache;
mod p236_qd_muzzle_interaction_thread_tables;
mod p237_stripper_clip_socket_ejection_insert;
mod p238_barrel_update_muzzles;
mod p239_optic_animated_component_update_position;
mod p240_magazine_update_button_remove_store;
mod p241_revolver_keyframe_animation_get_value;
mod p242_magazine_carrier_lifter_read_animation;
mod p243_bolt_action_firearm_try_load_breech;
mod p244_attachment_threading_and_align;
mod p245_fire_stack_protector_throw_paths;
mod p246_optic_menus_reticles_and_zero_ranges;
mod p247_cyclic_bolt_get_bolt_pose_tilting_travel;
mod p248_base_zero_data_begin_calculate_zero_shape;
mod p250_sosig_body_despawn_coroutine;
mod p251_iterator_fault_handlers_ai;
mod p252_iterator_fault_handlers_ui;
mod p253_object_finder_update_sample;
mod p255_grid_level_generator_generate_safe;
mod p260_online_services_offline_leaderboard_submit;
mod p261_challenge_score_panel_update_scores;
mod p262_facility_menu_page_load_daily_high_scores;
mod p280_melee_weapon_on_collision_enter_pooled_list;
mod p281_linked_object_menu_field_float_int_array;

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
        "219_Throwable_multigrab_drop_one.py" => Some(wrap!(p219_throwable_multigrab_drop_one::run)),
        "220_LevelLayoutCreatorHabs_CreateLevelLayout.py" => {
            Some(wrap!(p220_level_layout_creator_habs::run))
        }
        "221_GridLevelGenerator_GenerateAsync_catch.py" => {
            Some(wrap!(p221_grid_level_generator_generate_async_catch::run))
        }
        "223_LootPoint_TryFitItem_foreach.py" => Some(wrap!(p223_loot_point_try_fit_item_foreach::run)),
        "224_GeneratedLevel_GetPropPoints_fault.py" => {
            Some(wrap!(p224_generated_level_get_prop_points_fault::run))
        }
        "225_LootPoint_AreItemsIntersecting.py" => {
            Some(wrap!(p225_loot_point_are_items_intersecting::run))
        }
        "226_GridLevelGenerator_FixHallTransitions.py" => {
            Some(wrap!(p226_grid_level_generator_fix_hall_transitions::run))
        }
        "227_GenericLootSpawner_report_numbers.py" => {
            Some(wrap!(p227_generic_loot_spawner_report_numbers::run))
        }
        "230_Magazine_MagazineReleaseInteraction_receiver.py" => {
            Some(wrap!(p230_magazine_mag_release_receiver::run))
        }
        "231_MagazinePalming_MagReleaseInteraction_receiver.py" => {
            Some(wrap!(p231_magazine_palming_mag_release_receiver::run))
        }
        "232_StripperClip_FixedUpdate_step.py" => {
            Some(wrap!(p232_stripper_clip_fixed_update_step::run))
        }
        "233_MagazineWell_hinge_pose_and_compound_insert.py" => {
            Some(wrap!(p233_magazine_well_hinge_compound_insert::run))
        }
        "234_MagazinePalming_insert_poses_and_initiate.py" => {
            Some(wrap!(p234_magazine_palming_insert_poses_initiate::run))
        }
        "235_FirearmAiming_two_hand_offset_cache.py" => {
            Some(wrap!(p235_firearm_aiming_two_hand_offset_cache::run))
        }
        "236_QDMuzzleInteraction_thread_tables.py" => {
            Some(wrap!(p236_qd_muzzle_interaction_thread_tables::run))
        }
        "237_StripperClipSocket_ejection_and_insert.py" => {
            Some(wrap!(p237_stripper_clip_socket_ejection_insert::run))
        }
        "238_Barrel_UpdateMuzzles.py" => Some(wrap!(p238_barrel_update_muzzles::run)),
        "239_OpticAnimatedComponent_UpdatePosition.py" => {
            Some(wrap!(p239_optic_animated_component_update_position::run))
        }
        "240_Magazine_UpdateButtonRemove_store.py" => {
            Some(wrap!(p240_magazine_update_button_remove_store::run))
        }
        "241_Revolver_KeyframeAnimation_GetValue.py" => {
            Some(wrap!(p241_revolver_keyframe_animation_get_value::run))
        }
        "242_MagazineCarrierLifter_ReadAnimation.py" => {
            Some(wrap!(p242_magazine_carrier_lifter_read_animation::run))
        }
        "243_BoltActionFirearm_TryLoad_breech.py" => {
            Some(wrap!(p243_bolt_action_firearm_try_load_breech::run))
        }
        "244_Attachment_threading_and_align.py" => {
            Some(wrap!(p244_attachment_threading_and_align::run))
        }
        "245_Fire_stack_protector_throw_paths.py" => {
            Some(wrap!(p245_fire_stack_protector_throw_paths::run))
        }
        "246_optic_menus_reticles_and_zero_ranges.py" => {
            Some(wrap!(p246_optic_menus_reticles_and_zero_ranges::run))
        }
        "247_CyclicBolt_GetBoltPose_tilting_travel.py" => {
            Some(wrap!(p247_cyclic_bolt_get_bolt_pose_tilting_travel::run))
        }
        "248_BaseZeroData_BeginCalculateZero_shape.py" => {
            Some(wrap!(p248_base_zero_data_begin_calculate_zero_shape::run))
        }
        "250_SosigBody_DespawnCoroutine.py" => Some(wrap!(p250_sosig_body_despawn_coroutine::run)),
        "251_iterator_fault_handlers_AI.py" => Some(wrap!(p251_iterator_fault_handlers_ai::run)),
        "252_iterator_fault_handlers_UI.py" => Some(wrap!(p252_iterator_fault_handlers_ui::run)),
        "253_ObjectFinder_Update_sample.py" => Some(wrap!(p253_object_finder_update_sample::run)),
        "255_GridLevelGenerator_GenerateSafe_as_compiled.py" => {
            Some(wrap!(p255_grid_level_generator_generate_safe::run))
        }
        "260_OnlineServices_offline_leaderboard_submit.py" => {
            Some(wrap!(p260_online_services_offline_leaderboard_submit::run))
        }
        "261_ChallengeScorePanel_UpdateScores.py" => {
            Some(wrap!(p261_challenge_score_panel_update_scores::run))
        }
        "262_FacilityMenuPage_LoadDailyHighScores_receiver.py" => {
            Some(wrap!(p262_facility_menu_page_load_daily_high_scores::run))
        }
        "280_MeleeWeapon_OnCollisionEnter_pooled_list.py" => {
            Some(wrap!(p280_melee_weapon_on_collision_enter_pooled_list::run))
        }
        "281_LinkedObjectMenuField_FloatIntArray.py" => {
            Some(wrap!(p281_linked_object_menu_field_float_int_array::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    37
}
