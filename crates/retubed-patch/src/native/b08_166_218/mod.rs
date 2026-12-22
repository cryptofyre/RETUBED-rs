mod p166_facility_extract_loot_total;
mod p170_configur_do_initialize;
mod p171_retractable_lever_sound;
mod p172_kiosk_panel_glitch_cancellation;
mod p173_iterator_fault_handlers;
mod p174_bag_world_lock_sound;
mod p175_ai_manager_spawn_sosig_async;
mod p176_sosig_behavior_find_best_weapon;
mod p177_sosig_hands_aim_deocclusion;
mod p178_sosig_body_damage_death;
mod p179_threat_sort_map_neutralized;
mod p182_highlight_gaps;
mod p183_markdown_support_gaps;
mod p190_oculus_haptics_repairs;
mod p191_oculus_haptics_pc_callback;
mod p192_haptic_meta_runtime;
mod p193_player_auto_recenter_ovr_manager;
mod p194_oculus_haptics_callback_as_meta;
mod p200_level_layout_stilts;
mod p201_level_layout_loop;
mod p202_level_layout_bunker_finale;
mod p203_level_layout_bitmap;
mod p204_challenge_selection_button_refresh;
mod p205_async_catch_set_exception;
mod p206_debug_settings_capture_screenshot;
mod p210_hand_grenade_update_cap;
mod p211_weenie_on_update;
mod p212_damage_calculator_hits;
mod p213_sosig_link_take_hit_damage;
mod p214_player_projectile_hit;
mod p215_explosions_and_laser_turret;
mod p216_hit_receivers_and_status_effects;
mod p217_sosig_link_end_cut;
mod p218_sosig_body_muscle_meat_rip;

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
        "166_Facility_ExtractLoot_total.py" => Some(wrap!(p166_facility_extract_loot_total::run)),
        "170_ConfiguR_DoInitialize.py" => Some(wrap!(p170_configur_do_initialize::run)),
        "171_RetractableLever_sound.py" => Some(wrap!(p171_retractable_lever_sound::run)),
        "172_KioskPanelGlitchController_cancellation.py" => {
            Some(wrap!(p172_kiosk_panel_glitch_cancellation::run))
        }
        "173_iterator_fault_handlers.py" => Some(wrap!(p173_iterator_fault_handlers::run)),
        "174_Bag_world_lock_sound.py" => Some(wrap!(p174_bag_world_lock_sound::run)),
        "175_AIManager_SpawnSosigAsync.py" => Some(wrap!(p175_ai_manager_spawn_sosig_async::run)),
        "176_SosigBehavior_FindBestWeapon_receiver.py" => {
            Some(wrap!(p176_sosig_behavior_find_best_weapon::run))
        }
        "177_SosigHands_aim_and_deocclusion.py" => {
            Some(wrap!(p177_sosig_hands_aim_deocclusion::run))
        }
        "178_SosigBody_damage_and_death.py" => Some(wrap!(p178_sosig_body_damage_death::run)),
        "179_ThreatSortMap_neutralized.py" => Some(wrap!(p179_threat_sort_map_neutralized::run)),
        "182_Highlight_gaps.py" => Some(wrap!(p182_highlight_gaps::run)),
        "183_MarkdownSupport_gaps.py" => Some(wrap!(p183_markdown_support_gaps::run)),
        "190_OculusHaptics_repairs.py" => Some(wrap!(p190_oculus_haptics_repairs::run)),
        "191_OculusHaptics_pc_callback.py" => Some(wrap!(p191_oculus_haptics_pc_callback::run)),
        "192_Haptic_meta_runtime.py" => Some(wrap!(p192_haptic_meta_runtime::run)),
        "193_Player_AutoRecenter_OVRManager.py" => {
            Some(wrap!(p193_player_auto_recenter_ovr_manager::run))
        }
        "194_OculusHaptics_callback_as_meta.py" => {
            Some(wrap!(p194_oculus_haptics_callback_as_meta::run))
        }
        "200_LevelLayoutCreatorStilts_CreateLevelLayout.py" => {
            Some(wrap!(p200_level_layout_stilts::run))
        }
        "201_LevelLayoutCreatorLoop_CreateLevelLayout.py" => {
            Some(wrap!(p201_level_layout_loop::run))
        }
        "202_LevelLayoutCreatorBunkerFinale_CreateLevelLayout.py" => {
            Some(wrap!(p202_level_layout_bunker_finale::run))
        }
        "203_LevelLayoutCreatorBitmap.py" => Some(wrap!(p203_level_layout_bitmap::run)),
        "204_ChallengeSelectionButton_Refresh.py" => {
            Some(wrap!(p204_challenge_selection_button_refresh::run))
        }
        "205_async_catch_SetException.py" => Some(wrap!(p205_async_catch_set_exception::run)),
        "206_DebugSettings_CaptureScreenshot.py" => {
            Some(wrap!(p206_debug_settings_capture_screenshot::run))
        }
        "210_HandGrenade_Update_cap.py" => Some(wrap!(p210_hand_grenade_update_cap::run)),
        "211_Weenie_OnUpdate.py" => Some(wrap!(p211_weenie_on_update::run)),
        "212_DamageCalculator_hits.py" => Some(wrap!(p212_damage_calculator_hits::run)),
        "213_SosigLink_TakeHitDamage.py" => Some(wrap!(p213_sosig_link_take_hit_damage::run)),
        "214_Player_ProjectileHit.py" => Some(wrap!(p214_player_projectile_hit::run)),
        "215_explosions_and_laser_turret.py" => {
            Some(wrap!(p215_explosions_and_laser_turret::run))
        }
        "216_hit_receivers_and_status_effects.py" => {
            Some(wrap!(p216_hit_receivers_and_status_effects::run))
        }
        "217_SosigLink_EndCut.py" => Some(wrap!(p217_sosig_link_end_cut::run)),
        "218_SosigBody_muscle_meat_rip.py" => Some(wrap!(p218_sosig_body_muscle_meat_rip::run)),
        _ => None,
    }
}

pub fn count_registered() -> usize {
    34
}
