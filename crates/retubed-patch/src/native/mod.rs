pub mod b01_global_early;
pub mod b02_global_late;
pub mod b03_tables_refs;
pub mod b04_asm_walks;
pub mod b05_001_072;
pub mod b06_074_122;
pub mod b07_123_165;
pub mod b08_166_218;
pub mod b09_219_281;
pub mod b10_282_350;
pub mod b11_351_509;
pub mod b12_540_580;
pub mod p000_build_map;
pub mod p004_awaitable;
pub mod p005_split_ctor;
pub mod p006_inlined_engine;
pub mod p010_external_ref;
pub mod p013_struct_ptr;
pub mod p019_debug_alias;
pub mod p022_unmanaged;
pub mod p028_engine_overlays;
pub mod p029_register_struct_bits;
pub mod p030_struct_init_api;
pub mod p032_shared_ctors;
pub mod p033_ijobentity;
pub mod p035_readonly_struct_writes;
pub mod p036_engine_statics_unsafe;
pub mod p054_single_field_reads;
pub mod p055_shared_generic_locals;
pub mod p056_list_enumerator_copies;
pub mod p058_readonly_field_writes;
pub mod p082_method_init;
pub mod p099_hand_edits;

use crate::ugate::GateBackend;
use crate::vfs::SourceTree;
use anyhow::Result;
use std::path::Path;

pub struct NativeCtx<'a> {
    pub patches_dir: &'a Path,
    pub game_version: &'a str,
    pub keep_going: bool,
    pub report_dir: Option<&'a Path>,
    pub derived_dir: Option<&'a Path>,
    pub libil2cpp_path: Option<&'a Path>,
    pub rewrite_pcvr: bool,
    pub gate: Option<&'a mut dyn GateBackend>,
}

pub type NativePatchFn = fn(&mut SourceTree, &mut NativeCtx<'_>) -> Result<(i32, String)>;

pub struct PatchEntry {
    pub func: NativePatchFn,
    pub needs_gate: bool,
}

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

macro_rules! wrap_gate {
    ($fn_path:path) => {{
        PatchEntry {
            func: $fn_path,
            needs_gate: true,
        }
    }};
}

/// Canonical sorted list of all 321 patches registered in native Rust.
pub const ALL_PATCH_NAMES: &[&str] = &[
    "000_global_build_map.py",
    "001_ContentLoadManager_InitializeInternalAsync.py",
    "002_ContentLoadManager_async_trio.py",
    "003_ContentLoadManager_GetAssetsOfType.py",
    "004_global_awaitable_builder_completion.py",
    "005_global_split_constructor_calls.py",
    "006_global_inlined_engine_internals.py",
    "007_global_lost_this_and_localfunc_access.py",
    "008_global_undo_burst_codegen.py",
    "009_global_fold_inlined_list_add.py",
    "010_global_externalreference_copies.py",
    "011_global_unity_math_internals.py",
    "012_global_ref_locals_to_engine_statics.py",
    "013_global_struct_value_as_pointer.py",
    "014_Audio_LoadBankInternal.py",
    "015_Settings_LoadSettings.py",
    "016_Audio_fmod_callbacks.py",
    "017_Settings_ResetSettings.py",
    "018_GraphicsSetter_coroutine.py",
    "019_global_debug_alias.py",
    "020_Audio_ReloadBanks.py",
    "021_global_entities_sourcegen.py",
    "022_global_unmanaged_constraint.py",
    "023_global_raycasthit_copies.py",
    "024_global_shared_generic_calls.py",
    "025_ContentSystem_compile_repairs.py",
    "026_FootlongAI_cortexquery_generics.py",
    "027_global_widen_inlined_members.py",
    "028_cg_engine_struct_overlays.py",
    "029_cg_register_struct_bits.py",
    "030_global_struct_init_and_api_moves.py",
    "031_FootlongAI_hand_repairs.py",
    "032_global_shared_ctors_and_misc.py",
    "033_global_ijobentity_sourcegen.py",
    "034_global_entities_accessor_copies.py",
    "035_cg_readonly_struct_field_writes.py",
    "036_global_engine_statics_and_unsafe.py",
    "037_global_generic_context_and_lambdas.py",
    "038_ContentDefinitions_async_and_iterators.py",
    "039_global_shared_generic_awaiters.py",
    "040_global_ref_local_scope.py",
    "041_global_constrained_dispose.py",
    "042_global_catch_landing_pads.py",
    "043_ResolveHitsJob_rebuild.py",
    "044_TrailRenderData_rebuild.py",
    "045_Ballistics_hand_repairs.py",
    "046_global_rewind_placeholders_cleanup.py",
    "047_global_lookup_fieldwise_init.py",
    "048_SensorCortex_UpdateDatabase_rebuild.py",
    "050_global_string_literal_slots.py",
    "051_global_shared_generic_pointer_calls.py",
    "052_global_object_new_ctor_splits.py",
    "053_PCG_level_creator_local_functions.py",
    "054_cg_single_field_struct_reads.py",
    "055_cg_shared_generic_locals.py",
    "056_cg_list_enumerator_copies.py",
    "057_FootlongAI_cortexquery_bodies.py",
    "058_cg_readonly_field_writes.py",
    "059_PlatformsMeta_hand_repairs.py",
    "060_Footlong_one_offs_1.py",
    "061_global_inlined_math_round.py",
    "062_global_ldftn_register_stores.py",
    "063_global_finisher_ctor_type.py",
    "064_global_string_literal_loads.py",
    "065_burst_exception_registers.py",
    "066_global_fmod_try_get_event_description.py",
    "067_explicit_isystem_oncreate_setup.py",
    "068_Audio_keep_fmod_file_callbacks_alive.py",
    "070_global_list_view_runtime_offsets.py",
    "071_global_ife_enumerator_state_copy.py",
    "072_Ballistics_info_trail_render_callback.py",
    "073_global_awaitable_wait_calls.py",
    "074_PCVR_platform_and_boot.py",
    "075_global_null_receiver_self_calls.py",
    "076_global_hashmap_enumerator_frame_refs.py",
    "077_PC_online_services_offline.py",
    "078_global_rgctx_preambles.py",
    "079_global_enum_field_byte_loads.py",
    "080_global_struct_return_default.py",
    "081_global_query_element_locals.py",
    "082_global_method_init_flags.py",
    "083_global_fmod_guid_data4.py",
    "084_global_frame_zero_stores.py",
    "085_global_interface_dispatch_calls.py",
    "086_global_nullable_has_value.py",
    "087_global_save_scope_components.py",
    "099_Footlong_hand_edits.py",
    "100_global_object_cast_self_receivers.py",
    "101_PC_builtin_resources.py",
    "102_I2_runtime_repairs.py",
    "103_PCG_generate_safe.py",
    "104_PCG_grid_multidim_array.py",
    "105_global_struct_bits_named.py",
    "106_PCG_vector2int_math.py",
    "107_global_unused_absolute_loads.py",
    "108_LevelLayoutUtils_repairs.py",
    "109_PCG_prop_points_and_wearables.py",
    "110_global_enumerator_landing_pad_staging.py",
    "111_Facility_runtime_occlusion_lasers.py",
    "112_LootUtils_shuffle_weighted.py",
    "113_Sosig_entity_and_write.py",
    "114_global_rgctx_init_guards.py",
    "115_GridStorage_repairs.py",
    "116_ContainerHingedLid_thresholds.py",
    "117_BoxGridRenderer_renderers.py",
    "118_DoorSlidingPhysical_threshold.py",
    "120_AmbientParticles_grid.py",
    "121_DOTween_core_generics.py",
    "122_DOTween_manager.py",
    "123_DOTween_plugins.py",
    "124_DOTween_extensions.py",
    "125_DOTween_core_misc.py",
    "126_DOTween_remaining.py",
    "127_HandCollider_velocity_limit.py",
    "128_PC_fixed_step_fallback.py",
    "129_DOTween_ease_inoutcubic.py",
    "130_PROcclusionWorld_relift.py",
    "131_PROcclusion_view_projection.py",
    "132_Sirenix_syntax.py",
    "133_Sirenix_compile.py",
    "134_Sirenix_assembly_attributes.py",
    "135_Sirenix_reference_bodies.py",
    "136_Sirenix_constructors.py",
    "137_Sirenix_hand_repairs.py",
    "138_Sirenix_utilities.py",
    "139_WorkOrderMatrix_ctor.py",
    "140_Sirenix_attributes.py",
    "141_Sirenix_utilities_extensions.py",
    "142_Sirenix_utilities_misc.py",
    "143_StoryWorkOrderManager_matrix.py",
    "144_OnboardingQuest_receiver.py",
    "150_Technie_compile.py",
    "151_Technie_silent_defects.py",
    "160_HubPlayerStateSaver_relift.py",
    "161_AutoStoreLooseItems_relift.py",
    "162_VersionedJsonSaveComponent_migrate.py",
    "163_ObjectSerialization_restore_eh.py",
    "164_Facility_run_save_data.py",
    "165_Challenge_Manager_save_data.py",
    "166_Facility_ExtractLoot_total.py",
    "170_ConfiguR_DoInitialize.py",
    "171_RetractableLever_sound.py",
    "172_KioskPanelGlitchController_cancellation.py",
    "173_iterator_fault_handlers.py",
    "174_Bag_world_lock_sound.py",
    "175_AIManager_SpawnSosigAsync.py",
    "176_SosigBehavior_FindBestWeapon_receiver.py",
    "177_SosigHands_aim_and_deocclusion.py",
    "178_SosigBody_damage_and_death.py",
    "179_ThreatSortMap_neutralized.py",
    "180_LoopScrollRect_reference_source.py",
    "181_Markdig_reference_source.py",
    "182_Highlight_gaps.py",
    "183_MarkdownSupport_gaps.py",
    "184_Markdig_assembly_attributes.py",
    "185_Highlight_default_definitions.py",
    "190_OculusHaptics_repairs.py",
    "191_OculusHaptics_pc_callback.py",
    "192_Haptic_meta_runtime.py",
    "193_Player_AutoRecenter_OVRManager.py",
    "194_OculusHaptics_callback_as_meta.py",
    "200_LevelLayoutCreatorStilts_CreateLevelLayout.py",
    "201_LevelLayoutCreatorLoop_CreateLevelLayout.py",
    "202_LevelLayoutCreatorBunkerFinale_CreateLevelLayout.py",
    "203_LevelLayoutCreatorBitmap.py",
    "204_ChallengeSelectionButton_Refresh.py",
    "205_async_catch_SetException.py",
    "206_DebugSettings_CaptureScreenshot.py",
    "210_HandGrenade_Update_cap.py",
    "211_Weenie_OnUpdate.py",
    "212_DamageCalculator_hits.py",
    "213_SosigLink_TakeHitDamage.py",
    "214_Player_ProjectileHit.py",
    "215_explosions_and_laser_turret.py",
    "216_hit_receivers_and_status_effects.py",
    "217_SosigLink_EndCut.py",
    "218_SosigBody_muscle_meat_rip.py",
    "219_Throwable_multigrab_drop_one.py",
    "220_LevelLayoutCreatorHabs_CreateLevelLayout.py",
    "221_GridLevelGenerator_GenerateAsync_catch.py",
    "222_PC_builtin_shaders_find.py",
    "223_LootPoint_TryFitItem_foreach.py",
    "224_GeneratedLevel_GetPropPoints_fault.py",
    "225_LootPoint_AreItemsIntersecting.py",
    "226_GridLevelGenerator_FixHallTransitions.py",
    "227_GenericLootSpawner_report_numbers.py",
    "230_Magazine_MagazineReleaseInteraction_receiver.py",
    "231_MagazinePalming_MagReleaseInteraction_receiver.py",
    "232_StripperClip_FixedUpdate_step.py",
    "233_MagazineWell_hinge_pose_and_compound_insert.py",
    "234_MagazinePalming_insert_poses_and_initiate.py",
    "235_FirearmAiming_two_hand_offset_cache.py",
    "236_QDMuzzleInteraction_thread_tables.py",
    "237_StripperClipSocket_ejection_and_insert.py",
    "238_Barrel_UpdateMuzzles.py",
    "239_OpticAnimatedComponent_UpdatePosition.py",
    "240_Magazine_UpdateButtonRemove_store.py",
    "241_Revolver_KeyframeAnimation_GetValue.py",
    "242_MagazineCarrierLifter_ReadAnimation.py",
    "243_BoltActionFirearm_TryLoad_breech.py",
    "244_Attachment_threading_and_align.py",
    "245_Fire_stack_protector_throw_paths.py",
    "246_optic_menus_reticles_and_zero_ranges.py",
    "247_CyclicBolt_GetBoltPose_tilting_travel.py",
    "248_BaseZeroData_BeginCalculateZero_shape.py",
    "250_SosigBody_DespawnCoroutine.py",
    "251_iterator_fault_handlers_AI.py",
    "252_iterator_fault_handlers_UI.py",
    "253_ObjectFinder_Update_sample.py",
    "255_GridLevelGenerator_GenerateSafe_as_compiled.py",
    "260_OnlineServices_offline_leaderboard_submit.py",
    "261_ChallengeScorePanel_UpdateScores.py",
    "262_FacilityMenuPage_LoadDailyHighScores_receiver.py",
    "280_MeleeWeapon_OnCollisionEnter_pooled_list.py",
    "281_LinkedObjectMenuField_FloatIntArray.py",
    "282_LinkedObjectMenuField_FloatInt.py",
    "283_LinkedObjectMenuField_ColorArray_UpdateUI.py",
    "284_EnglishObjectiveHumanizer_literals.py",
    "285_EnglishObjectiveHumanizer_FormatFlagsEnumName.py",
    "286_WorkOrderObjective_GetDynamicDescription.py",
    "287_StoryWorkOrderMatrix_and_WorkOrderManager.py",
    "288_RaycastCharacterController_TeleportFall_throw_paths.py",
    "289_TippyTerminal_FindNewLoadable.py",
    "290_Storable_harness.py",
    "291_VendOS_GetMetadata_class_init_checks.py",
    "292_explosions_stack_protector_canary.py",
    "293_Triangle2_ChangeOrientation_and_BladeMenu_ProvideData.py",
    "294_hand_drop_into_storage_and_multigrab_transfer.py",
    "295_VendOS_currency_and_fill_modal.py",
    "296_iterator_fault_handlers.py",
    "297_hit_copies_and_death_trigger.py",
    "298_plunger_mapr_bake_material_center_of_mass.py",
    "299_ui_small_lifts.py",
    "300_McDrag_base_drag_supersonic.py",
    "301_TeleportArc_Subdivide_buffer_size.py",
    "302_ScannableSetDef_GetScannables.py",
    "310_VaultLoadoutLoadPanel_GetLoadoutData.py",
    "311_VaultSceneLoadPanel_ExecuteLoad.py",
    "312_stack_protector_canary_non_footlong.py",
    "313_SerializableTypeUtility_ReadFromString.py",
    "314_LootTable_weighted_pick_fallback.py",
    "315_GraphicsSetter_OVRManager_wait.py",
    "316_PCVRPlatform_loading_overlay_quad.py",
    "317_Interactable_multi_grab_sound_guid.py",
    "318_atmoky_runtime_repairs.py",
    "319_MainMenuController_scale_tween.py",
    "320_Settings_package_identity_on_PC.py",
    "330_viewfade_colorfade.py",
    "350_PCVRPlatform_ovr_controller_pose.py",
    "351_Haptic_impulse_zero_duration.py",
    "352_OculusHaptics_kit_trace.py",
    "353_PCVRPlatform_controller_profiles.py",
    "354_Input_controller_profiles.py",
    "370_SosigBehavior_threat_position_canSee.py",
    "371_SosigLink_BluntHit_sound.py",
    "372_SosigLink_UpdateCut_slice_position.py",
    "373_Player_MeleeHit_sound_cooldown.py",
    "374_BackgroundFader_DoFadeBackgrounds.py",
    "375_Challenge_Manager_ApplyProgrammaticBullseyes.py",
    "376_SL_Manager_UpdateUI_lesson_id.py",
    "377_SL_Lesson_Update_foreach_finally.py",
    "378_ReflectorProbe_RefreshOvertime_ambient.py",
    "379_BallisticsTestTarget_hits.py",
    "380_small_placeholder_sites.py",
    "381_GrabPoint_AlignShapeOffset_rotation.py",
    "382_I2_HindiFixer_nukta.py",
    "383_WearableSlot_Grabbed_open_bag.py",
    "390_onboarding_woScript_iterators.py",
    "391_spawnr_prefill_round_state_round_property_text.py",
    "392_ballistics_turret_stack_protector_canary.py",
    "393_PortTmpFonts_font_tag_lookup.py",
    "400_ConfiguR_port_pages_hook.py",
    "401_port_game_events_shots_explosions.py",
    "402_ConfiguR_port_rows_set_up_active.py",
    "420_I2_InitializeIfNeeded_UpdateSources.py",
    "421_PC_I2Languages_table.py",
    "430_SosigLink_StartCut_blade_sound_guid.py",
    "440_GrabPoint_GetHoldPoseOffset_local_function.py",
    "460_PORT_InjectRoom_fast_unreachable_hallway.py",
    "470_Freeplay_buttons_OnClick_base_call.py",
    "490_ResourceExtraction_meat_threshold_int.py",
    "491_ResourcePooper_TryAdvanceCursor_minX.py",
    "500_HeaderResourceBar_meat_compare_int.py",
    "501_GridStorage_WorldToGrid_y_clamp_signed.py",
    "502_NavMeshLink_TraverseDrop_direction.py",
    "503_GrabPoint_BoxUtil_GetEdge_z.py",
    "504_CyclicBoltHandle_InertialCycle_bolt_mass.py",
    "505_FireControlGroup_RangeLimit_blocked.py",
    "506_StripperClipSocket_posPrev.py",
    "507_VfxTrailRenderSystem_bounds_center_y.py",
    "508_CivilianSpawner_SpawnGroup_attempt_counter.py",
    "509_ColliderBoundsCache_Rebuild_stores_LocalBounds.py",
    "540_ResourcePooper_DoPooping_try_finally.py",
    "541_PneumaticStation_CreateContainer_catch.py",
    "550_PORT_RecompPaths_userdata.py",
    "551_ColliderBoundsCache_CalculateLocalBounds_matrix.py",
    "552_SosigBrain_ThreatPerception_hasValue.py",
    "553_Player_AIWrite_armed_flags.py",
    "554_GridStorage_AddToStack_null_callback.py",
    "555_PCVRPlatform_finger_curl.py",
    "556_PORT_DeathTrigger_feet_in_pit.py",
    "557_float_constants_kept_as_int_values.py",
    "558_ScoreSync_Await_inert.py",
    "560_GridLevelGenerator_light_probe_cage.py",
    "561_distance_compare_rounded.py",
    "562_content_files_opened_shared.py",
    "563_ScopeMagnificationWheel_deadzone_masks.py",
    "564_Challenge_StartGroup_target_types.py",
    "565_SpawnSquad_spawn_point.py",
    "567_RelayBox_one_socket.py",
    "568_HallwayContents_light_color.py",
    "569_GlitchyMapDisplay_one_vertex.py",
    "570_compound_chains_one_handler_at_a_time.py",
    "571_Haptic_clip_envelope_hook.py",
    "572_MuzzleVFXProfile_release_without_handle.py",
    "573_MuzzleFlashManager_no_muzzle_flash.py",
    "580_TimeManager_physics_rate_cap.py",
    "583_Pause_no_focus_pause.py",
    "587_ARStockFrictionLock_Update_foreach_finally.py",
    "588_MeatmasGiftSpawner_save_data.py",
    "589_Facility_grinder_scoring_catch_spills.py",
];

/// Lookup a native Rust implementation for a patch script by filename.
pub fn lookup_entry(filename: &str) -> Option<PatchEntry> {
    match filename {
        "000_global_build_map.py" => Some(wrap_no_gate!(p000_build_map::run)),
        "004_global_awaitable_builder_completion.py" => Some(wrap_no_gate!(p004_awaitable::run)),
        "005_global_split_constructor_calls.py" => Some(wrap_no_gate!(p005_split_ctor::run)),
        "006_global_inlined_engine_internals.py" => Some(wrap_no_gate!(p006_inlined_engine::run)),
        "010_global_externalreference_copies.py" => Some(wrap_no_gate!(p010_external_ref::run)),
        "013_global_struct_value_as_pointer.py" => Some(wrap_no_gate!(p013_struct_ptr::run)),
        "019_global_debug_alias.py" => Some(wrap_no_gate!(p019_debug_alias::run)),
        "022_global_unmanaged_constraint.py" => Some(wrap_no_gate!(p022_unmanaged::run)),
        "028_cg_engine_struct_overlays.py" => Some(wrap_gate!(p028_engine_overlays::run)),
        "029_cg_register_struct_bits.py" => Some(wrap_gate!(p029_register_struct_bits::run)),
        "030_global_struct_init_and_api_moves.py" => Some(wrap_gate!(p030_struct_init_api::run)),
        "032_global_shared_ctors_and_misc.py" => Some(wrap_gate!(p032_shared_ctors::run)),
        "033_global_ijobentity_sourcegen.py" => Some(wrap_gate!(p033_ijobentity::run)),
        "035_cg_readonly_struct_field_writes.py" => Some(wrap_gate!(p035_readonly_struct_writes::run)),
        "036_global_engine_statics_and_unsafe.py" => Some(wrap_gate!(p036_engine_statics_unsafe::run)),
        "054_cg_single_field_struct_reads.py" => Some(wrap_gate!(p054_single_field_reads::run)),
        "055_cg_shared_generic_locals.py" => Some(wrap_gate!(p055_shared_generic_locals::run)),
        "056_cg_list_enumerator_copies.py" => Some(wrap_gate!(p056_list_enumerator_copies::run)),
        "058_cg_readonly_field_writes.py" => Some(wrap_gate!(p058_readonly_field_writes::run)),
        "082_global_method_init_flags.py" => Some(wrap_no_gate!(p082_method_init::run)),
        "099_Footlong_hand_edits.py" => Some(wrap_no_gate!(p099_hand_edits::run)),
        _ => b01_global_early::lookup(filename)
            .or_else(|| b02_global_late::lookup(filename))
            .or_else(|| b03_tables_refs::lookup(filename))
            .or_else(|| b04_asm_walks::lookup(filename))
            .or_else(|| b05_001_072::lookup(filename))
            .or_else(|| b06_074_122::lookup(filename))
            .or_else(|| b07_123_165::lookup(filename))
            .or_else(|| b08_166_218::lookup(filename))
            .or_else(|| b09_219_281::lookup(filename))
            .or_else(|| b10_282_350::lookup(filename))
            .or_else(|| b11_351_509::lookup(filename))
            .or_else(|| b12_540_580::lookup(filename)),
    }
}

pub fn lookup(filename: &str) -> Option<NativePatchFn> {
    lookup_entry(filename).map(|e| e.func)
}

pub fn count_registered() -> usize {
    21 + b01_global_early::count_registered()
        + b02_global_late::count_registered()
        + b03_tables_refs::count_registered()
        + b04_asm_walks::count_registered()
        + b05_001_072::count_registered()
        + b06_074_122::count_registered()
        + b07_123_165::count_registered()
        + b08_166_218::count_registered()
        + b09_219_281::count_registered()
        + b10_282_350::count_registered()
        + b11_351_509::count_registered()
        + b12_540_580::count_registered()
}

/// Helper: resolve a diagnostic file path to a key in `SourceTree`.
pub(crate) fn diag_rel_path(tree: &SourceTree, file: &str) -> Option<String> {
    let p = Path::new(file);
    if !p.is_absolute() {
        let rel = file.replace('\\', "/");
        return tree.exists(&rel).then_some(rel);
    }
    let rel = tree.abs_to_rel(p)?;
    tree.exists(&rel).then_some(rel)
}

/// Helper: safe byte offset for 1-based column (ASCII C# tokens).
pub(crate) fn col_idx(line: &str, col_1based: usize) -> Option<usize> {
    if col_1based == 0 {
        return Some(0);
    }
    let ci = col_1based - 1;
    line.char_indices().nth(ci).map(|(b, _)| b)
}

/// Helper: qualify compiler-reported namespace names with `global::`.
pub(crate) fn qualify_global(t: &str, prefixes: &[&str]) -> String {
    let alts = prefixes.join("|");
    let pat = format!(r"(?<![\w.:])(?=(?:{alts})\.)");
    let re = crate::lib_helpers::compile_fancy(&pat).unwrap();
    re.replace_all(t, "global::").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::discover_patches;
    use std::path::PathBuf;

    #[test]
    fn all_321_patches_registered_and_no_duplicates() {
        assert_eq!(ALL_PATCH_NAMES.len(), 321);
        assert_eq!(count_registered(), 321);

        for pair in ALL_PATCH_NAMES.windows(2) {
            assert!(
                pair[0] < pair[1],
                "ALL_PATCH_NAMES not strictly sorted/unique at {:?} >= {:?}",
                pair[0],
                pair[1]
            );
        }

        let mut missing = Vec::new();
        for &name in ALL_PATCH_NAMES {
            if lookup_entry(name).is_none() {
                missing.push(name.to_string());
            }
        }
        assert!(
            missing.is_empty(),
            "missing native patch registrations: {missing:?}"
        );

        let patches_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("port")
            .join("patches");
        if !patches_dir.is_dir() {
            return;
        }
        let discovered = discover_patches(&patches_dir).unwrap();
        for p in discovered {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                lookup_entry(&name).is_some(),
                "unregistered patch script on disk: {name}"
            );
        }
    }

    #[test]
    fn dynamic_sidecar_and_walk_helpers_work() {
        let mut tree = SourceTree::load_from_disk(
            &tempfile::tempdir().unwrap().path().to_path_buf(),
        )
        .unwrap();
        tree.set("Asm/Sub/PROcclusionRoom.cs", "class PROcclusionRoom {}".into());
        assert_eq!(
            tree.find_by_filename("PROcclusionRoom.cs").as_deref(),
            Some("Asm/Sub/PROcclusionRoom.cs")
        );
        assert_eq!(tree.find_by_filename("DoesNotExist.cs"), None);
    }
}
