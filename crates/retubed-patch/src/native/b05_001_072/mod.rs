mod p001_content_load_manager_init;
mod p002_content_load_manager_async_trio;
mod p003_content_load_manager_get_assets_of_type;
mod p014_audio_load_bank_internal;
mod p015_settings_load_settings;
mod p016_audio_callbacks;
mod p017_settings_reset_settings;
mod p018_graphics_setter_coroutine;
mod p020_audio_reload_banks;
mod p025_content_system_compile_repairs;
mod p026_footlong_ai_cortexquery_generics;
mod p031_footlong_ai_hand_repairs;
mod p043_resolve_hits_job_rebuild;
mod p044_trail_render_data_rebuild;
mod p045_ballistics_hand_repairs;
mod p048_sensor_cortex_update_database_rebuild;
mod p053_pcg_level_creator_local_functions;
mod p059_platforms_meta_hand_repairs;
mod p068_audio_keep_callbacks;
mod p072_ballistics_info_trail_render_callback;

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
        "001_ContentLoadManager_InitializeInternalAsync.py" => {
            Some(wrap!(p001_content_load_manager_init::run))
        }
        "002_ContentLoadManager_async_trio.py" => {
            Some(wrap!(p002_content_load_manager_async_trio::run))
        }
        "003_ContentLoadManager_GetAssetsOfType.py" => {
            Some(wrap!(p003_content_load_manager_get_assets_of_type::run))
        }
        "014_Audio_LoadBankInternal.py" => Some(wrap!(p014_audio_load_bank_internal::run)),
        "015_Settings_LoadSettings.py" => Some(wrap!(p015_settings_load_settings::run)),
        "016_Audio_fmod_callbacks.py" => Some(wrap!(p016_audio_callbacks::run)),
        "017_Settings_ResetSettings.py" => Some(wrap!(p017_settings_reset_settings::run)),
        "018_GraphicsSetter_coroutine.py" => Some(wrap!(p018_graphics_setter_coroutine::run)),
        "020_Audio_ReloadBanks.py" => Some(wrap!(p020_audio_reload_banks::run)),
        "025_ContentSystem_compile_repairs.py" => {
            Some(wrap!(p025_content_system_compile_repairs::run))
        }
        "026_FootlongAI_cortexquery_generics.py" => {
            Some(wrap!(p026_footlong_ai_cortexquery_generics::run))
        }
        "031_FootlongAI_hand_repairs.py" => Some(wrap!(p031_footlong_ai_hand_repairs::run)),
        "043_ResolveHitsJob_rebuild.py" => Some(wrap!(p043_resolve_hits_job_rebuild::run)),
        "044_TrailRenderData_rebuild.py" => Some(wrap!(p044_trail_render_data_rebuild::run)),
        "045_Ballistics_hand_repairs.py" => Some(wrap!(p045_ballistics_hand_repairs::run)),
        "048_SensorCortex_UpdateDatabase_rebuild.py" => {
            Some(wrap!(p048_sensor_cortex_update_database_rebuild::run))
        }
        "053_PCG_level_creator_local_functions.py" => {
            Some(wrap!(p053_pcg_level_creator_local_functions::run))
        }
        "059_PlatformsMeta_hand_repairs.py" => Some(wrap!(p059_platforms_meta_hand_repairs::run)),
        "068_Audio_keep_fmod_file_callbacks_alive.py" => Some(wrap!(p068_audio_keep_callbacks::run)),
        "072_Ballistics_info_trail_render_callback.py" => {
            Some(wrap!(p072_ballistics_info_trail_render_callback::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    20
}
