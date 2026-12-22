use crate::backend::LaunchEnv;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE_NAME: &str = "recomp_settings.json";
pub const BOOT_GUARD_FILE: &str = "recomp_graphics_boot.pending";
pub const CURRENT_VERSION: i32 = 1;

pub const LOD_SCALES: &[f32] = &[1.0, 1.5, 2.0, 3.0, 4.0, 8.0];
pub const LOD_LABELS: &[&str] = &["Quest (1x)", "1.5x", "2x", "3x", "4x", "8x"];

// 0.0 represents "Quest (1.0x)" (engine untouched) in RecompSettings.cs
pub const RENDER_SCALES: &[f32] = &[0.8, 0.0, 1.2, 1.4, 1.6, 1.8, 2.0];
pub const RENDER_SCALE_LABELS: &[&str] = &[
    "0.8x",
    "Quest (1.0x)",
    "1.2x",
    "1.4x",
    "1.6x",
    "1.8x",
    "2.0x",
];

// 1 = Off, 0 = Quest (2x MSAA), 4 = 4x, 8 = 8x
pub const MSAA_OPTIONS: &[i32] = &[1, 0, 4, 8];
pub const MSAA_LABELS: &[&str] = &["Off", "Quest 2x", "4x", "8x"];

pub const TEXTURE_QUALITY_LABELS: &[&str] = &["Full", "Half", "Quarter", "Eighth"];
pub const ANISOTROPIC_LABELS: &[&str] = &["Quest", "Forced 16x"];
pub const FOVEATION_LABELS: &[&str] = &["Off", "Low", "Medium", "High"];
pub const HDR_LABELS: &[&str] = &["Quest 32-bit", "64-bit"];
pub const COLOR_LUT_LABELS: &[&str] = &["Quest 32", "64"];

pub const MESH_LOD_THRESHOLDS: &[f32] = &[1.0, 0.5, 0.25, 0.0];
pub const MESH_LOD_LABELS: &[&str] = &["Quest", "High", "Ultra", "Max"];

pub const ADDITIONAL_LIGHT_OPTIONS: &[i32] = &[0, 6, 8];
pub const ADDITIONAL_LIGHT_LABELS: &[&str] = &["Quest 4", "6", "8"];

pub const WEAPON_VFX_LABELS: &[&str] = &["Off", "Standard", "Rich"];
pub const MUZZLE_LIGHTING_LABELS: &[&str] = &["Off", "Standard", "High"];

pub const WINDOW_MODE_LABELS: &[&str] = &["Full Screen", "Borderless", "Windowed"];
pub const MIRROR_EYE_LABELS: &[&str] = &["Default", "Left", "Right"];
pub const EYE_LABELS: &[&str] = &["Left", "Centered", "Right"];
pub const LENS_LABELS: &[&str] = &["Rectilinear", "Barrel"];
pub const MOTION_BLUR_LABELS: &[&str] = &["Off", "Low", "High"];
pub const CAMERA_SHAKE_LABELS: &[&str] = &["Off", "Low", "High"];

pub const FRAME_CAP_OPTIONS: &[i32] = &[30, 60, 72, 90, 120, 144, 0];
pub const FRAME_CAP_LABELS: &[&str] = &[
    "30 FPS",
    "60 FPS",
    "72 FPS",
    "90 FPS",
    "120 FPS",
    "144 FPS",
    "Unlimited",
];

pub const SPECTATOR_RESOLUTION_OPTIONS: &[i32] = &[720, 1080, 1440, 2160, 0];
pub const SPECTATOR_RESOLUTION_LABELS: &[&str] = &["720p", "1080p", "1440p", "4K", "Native"];
pub const SPECTATOR_MSAA_OPTIONS: &[i32] = &[1, 2, 0];
pub const SPECTATOR_MSAA_LABELS: &[&str] = &["Off", "2x", "Match VR"];

pub const HAPTIC_RENDER_MODE_LABELS: &[&str] = &["Auto", "Amp", "Freq", "PCM"];
pub const HAPTIC_UPDATE_MODE_LABELS: &[&str] = &["Frame", "Hold"];
pub const FINGER_TRACKING_LABELS: &[&str] = &["Off", "Auto", "Index"];

pub const PHYSICS_RATE_CAP_OPTIONS: &[i32] = &[0, 72, 90, 120];
pub const PHYSICS_RATE_CAP_LABELS: &[&str] = &["Display", "72 Hz", "90 Hz", "120 Hz"];
pub const PHYSICS_QUALITY_LABELS: &[&str] = &["Quest", "High", "Ultra"];
pub const PROP_CARRY_LABELS: &[&str] = &["Off", "Balanced", "Strong"];
pub const CONTACT_COMPLIANCE_LABELS: &[&str] = &["Off", "Balanced", "Soft"];
pub const JOB_WORKER_OPTIONS: &[i32] = &[0, -1, 4, 6, 8, 12];
pub const JOB_WORKER_LABELS: &[&str] = &["Auto", "Physical", "4", "6", "8", "12"];

pub const SMOOTHNESS_MIN: f32 = 0.0;
pub const SMOOTHNESS_MAX: f32 = 100.0;
pub const FOV_MIN: f32 = 50.0;
pub const FOV_MAX: f32 = 120.0;
pub const BARREL_MIN: f32 = 0.0;
pub const BARREL_MAX: f32 = 100.0;
pub const HAPTIC_GAIN_MIN: f32 = 0.0;
pub const HAPTIC_GAIN_MAX: f32 = 150.0;
pub const HAPTIC_GAIN_STEP: f32 = 5.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuRisk {
    Normal,
    High(String),
    Extreme(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecompSettings {
    // Graphics
    pub lod_bias_scale: f32,
    pub render_scale: f32,
    pub msaa: i32,
    pub anisotropic: i32,
    pub texture_quality: i32,
    pub foveation: i32,
    pub foveation_eye_tracking: bool,
    pub hdr_64_bit: bool,
    pub color_lut_64: bool,
    pub mesh_lod_threshold: f32,
    pub max_additional_lights: i32,
    pub soft_particles: bool,
    pub realtime_reflection_probes: bool,
    pub weapon_vfx_mode: i32,
    pub muzzle_lighting_mode: i32,

    // Display & Spectator
    pub window_mode: i32,
    pub mirror_eye: i32,
    pub vsync: bool,
    pub spectator: bool,
    pub smoothness: f32,
    pub fov: f32,
    pub eye: i32,
    pub lens: i32,
    pub barrel_strength: f32,
    pub spectator_frame_cap: i32,
    pub spectator_resolution: i32,
    pub spectator_msaa: i32,
    pub motion_blur_level: i32,
    pub bloom: bool,
    pub chromatic_aberration: bool,
    pub film_grain: bool,
    pub depth_of_field: bool,
    pub camera_shake_level: i32,
    pub screen_effects: bool,

    // Haptics & Physics
    pub mechanical_haptics: bool,
    pub trigger_clicks: bool,
    pub haptic_gain: f32,
    pub haptic_render_mode: i32,
    pub haptic_update_mode: i32,
    pub finger_tracking: i32,
    pub physics_rate_cap: i32,
    pub physics_solver_quality: i32,
    pub prop_carry_mode: i32,
    pub contact_compliance_mode: i32,
    pub fast_loading: bool,
    pub job_worker_count: i32,
}

impl Default for RecompSettings {
    fn default() -> Self {
        Self {
            lod_bias_scale: 1.0,
            render_scale: 0.0,
            msaa: 0,
            anisotropic: 0,
            texture_quality: 0,
            foveation: 0,
            foveation_eye_tracking: true,
            hdr_64_bit: false,
            color_lut_64: false,
            mesh_lod_threshold: 1.0,
            max_additional_lights: 0,
            soft_particles: false,
            realtime_reflection_probes: false,
            weapon_vfx_mode: 1,
            muzzle_lighting_mode: 1,

            window_mode: 1, // Borderless Windowed
            mirror_eye: -1, // Default
            vsync: true,
            spectator: false,
            smoothness: 30.0,
            fov: 75.0,
            eye: 2,  // Right
            lens: 1, // Barrel
            barrel_strength: 5.0,
            spectator_frame_cap: 60,
            spectator_resolution: 1080,
            spectator_msaa: 1,
            motion_blur_level: 0,
            bloom: false,
            chromatic_aberration: false,
            film_grain: false,
            depth_of_field: false,
            camera_shake_level: 0,
            screen_effects: true,

            mechanical_haptics: true,
            trigger_clicks: true,
            haptic_gain: 100.0,
            haptic_render_mode: 0,
            haptic_update_mode: 0,
            finger_tracking: 1,
            physics_rate_cap: 0,
            physics_solver_quality: 1,
            prop_carry_mode: 1,
            contact_compliance_mode: 1,
            fast_loading: true,
            job_worker_count: 0,
        }
    }
}

impl RecompSettings {
    pub fn sanitize(&mut self) {
        self.lod_bias_scale = snap_f32(self.lod_bias_scale, LOD_SCALES, 1.0, 0.01);
        self.render_scale = normalize_render_scale(self.render_scale);
        self.msaa = match self.msaa {
            1 | 4 | 8 => self.msaa,
            0 | 2 => 0,
            _ => 0,
        };
        if self.anisotropic != 0 && self.anisotropic != 1 {
            self.anisotropic = 0;
        }
        self.texture_quality = self.texture_quality.clamp(0, 3);
        self.foveation = self.foveation.clamp(0, 3);
        self.mesh_lod_threshold = snap_f32(self.mesh_lod_threshold, MESH_LOD_THRESHOLDS, 1.0, 0.01);
        self.max_additional_lights = match self.max_additional_lights {
            6 | 8 => self.max_additional_lights,
            0 | 4 => 0,
            _ => 0,
        };
        if !(0..=2).contains(&self.weapon_vfx_mode) {
            self.weapon_vfx_mode = 1;
        }
        if !(0..=2).contains(&self.muzzle_lighting_mode) {
            self.muzzle_lighting_mode = 1;
        }

        if !(0..=2).contains(&self.window_mode) {
            self.window_mode = 1;
        }
        if !(-1..=1).contains(&self.mirror_eye) {
            self.mirror_eye = -1;
        }
        self.smoothness = clamp_round(self.smoothness, SMOOTHNESS_MIN, SMOOTHNESS_MAX, 30.0);
        self.fov = clamp_round(self.fov, FOV_MIN, FOV_MAX, 75.0);
        if !(0..=2).contains(&self.eye) {
            self.eye = 2;
        }
        if self.lens != 0 && self.lens != 1 {
            self.lens = 1;
        }
        self.barrel_strength = clamp_round(self.barrel_strength, BARREL_MIN, BARREL_MAX, 5.0);
        if !FRAME_CAP_OPTIONS.contains(&self.spectator_frame_cap) {
            self.spectator_frame_cap = 60;
        }
        if !SPECTATOR_RESOLUTION_OPTIONS.contains(&self.spectator_resolution) {
            self.spectator_resolution = 1080;
        }
        if !SPECTATOR_MSAA_OPTIONS.contains(&self.spectator_msaa) {
            self.spectator_msaa = 1;
        }
        self.motion_blur_level = self.motion_blur_level.clamp(0, 2);
        self.camera_shake_level = self.camera_shake_level.clamp(0, 2);

        let g = if self.haptic_gain.is_finite() {
            self.haptic_gain
        } else {
            100.0
        };
        self.haptic_gain =
            ((g.clamp(HAPTIC_GAIN_MIN, HAPTIC_GAIN_MAX) / HAPTIC_GAIN_STEP).round())
                * HAPTIC_GAIN_STEP;
        self.haptic_render_mode = self.haptic_render_mode.clamp(0, 3);
        self.haptic_update_mode = self.haptic_update_mode.clamp(0, 1);
        if !(0..=2).contains(&self.finger_tracking) {
            self.finger_tracking = 1;
        }
        if !PHYSICS_RATE_CAP_OPTIONS.contains(&self.physics_rate_cap) {
            self.physics_rate_cap = 0;
        }
        if !(0..=2).contains(&self.physics_solver_quality) {
            self.physics_solver_quality = 1;
        }
        if !(0..=2).contains(&self.prop_carry_mode) {
            self.prop_carry_mode = 1;
        }
        if !(0..=2).contains(&self.contact_compliance_mode) {
            self.contact_compliance_mode = 1;
        }
        if !JOB_WORKER_OPTIONS.contains(&self.job_worker_count) {
            self.job_worker_count = 0;
        }
    }

    pub fn reset_graphics(&mut self) {
        let d = Self::default();
        self.lod_bias_scale = d.lod_bias_scale;
        self.render_scale = d.render_scale;
        self.msaa = d.msaa;
        self.anisotropic = d.anisotropic;
        self.texture_quality = d.texture_quality;
        self.foveation = d.foveation;
        self.foveation_eye_tracking = d.foveation_eye_tracking;
        self.hdr_64_bit = d.hdr_64_bit;
        self.color_lut_64 = d.color_lut_64;
        self.mesh_lod_threshold = d.mesh_lod_threshold;
        self.max_additional_lights = d.max_additional_lights;
        self.soft_particles = d.soft_particles;
        self.realtime_reflection_probes = d.realtime_reflection_probes;
        self.weapon_vfx_mode = d.weapon_vfx_mode;
        self.muzzle_lighting_mode = d.muzzle_lighting_mode;
    }

    pub fn graphics_are_default(&self) -> bool {
        (self.lod_bias_scale - 1.0).abs() < 0.01
            && self.render_scale == 0.0
            && self.msaa == 0
            && self.anisotropic == 0
            && self.texture_quality == 0
            && self.foveation == 0
            && !self.hdr_64_bit
            && !self.color_lut_64
            && (self.mesh_lod_threshold - 1.0).abs() < 0.01
            && self.max_additional_lights == 0
            && !self.soft_particles
            && !self.realtime_reflection_probes
            && self.weapon_vfx_mode == 1
            && self.muzzle_lighting_mode == 1
    }

    pub fn has_custom_graphics_or_display(&self) -> bool {
        !self.graphics_are_default() || self.spectator || self.window_mode == 0
    }

    pub fn estimated_framebuffer_load(&self) -> f32 {
        let scale = if self.render_scale > 0.0 {
            self.render_scale
        } else {
            1.0
        };
        let msaa_samples = if self.msaa > 0 { self.msaa } else { 2 };
        scale
            * scale
            * (msaa_samples as f32 / 2.0)
            * if self.hdr_64_bit { 1.5 } else { 1.0 }
    }

    pub fn gpu_risk(&self) -> GpuRisk {
        let load = self.estimated_framebuffer_load();
        if load >= 4.0 {
            GpuRisk::Extreme(format!(
                "Very high GPU / VRAM load (~{load:.1}x Quest framebuffer). May freeze or crash on boot if your GPU runs out of memory."
            ))
        } else if load >= 2.5 || self.lod_bias_scale >= 4.0 || self.realtime_reflection_probes {
            GpuRisk::High(
                "High GPU load — if the game stutters or fails to start, use Reset graphics or Play (Safe Graphics)."
                    .to_string(),
            )
        } else {
            GpuRisk::Normal
        }
    }

    pub fn graphics_summary(&self) -> String {
        if self.graphics_are_default() {
            return "Quest defaults".to_string();
        }
        let mut parts = Vec::new();
        if self.render_scale > 0.0 {
            parts.push(format!("{:.1}x scale", self.render_scale));
        }
        if self.msaa == 1 {
            parts.push("AA off".to_string());
        } else if self.msaa > 0 {
            parts.push(format!("{}x MSAA", self.msaa));
        }
        if self.texture_quality > 0 {
            let idx = (self.texture_quality as usize).min(TEXTURE_QUALITY_LABELS.len() - 1);
            parts.push(format!("{} textures", TEXTURE_QUALITY_LABELS[idx]));
        }
        if (self.lod_bias_scale - 1.0).abs() >= 0.01 {
            parts.push(format!("{:.1}x LOD", self.lod_bias_scale));
        }
        if self.foveation > 0 {
            let idx = (self.foveation as usize).min(FOVEATION_LABELS.len() - 1);
            parts.push(format!("{} foveation", FOVEATION_LABELS[idx]));
        }
        if self.hdr_64_bit {
            parts.push("64-bit HDR".to_string());
        }
        if self.color_lut_64 {
            parts.push("64 LUT".to_string());
        }
        if (self.mesh_lod_threshold - 1.0).abs() >= 0.01 {
            let idx = index_of_f32(MESH_LOD_THRESHOLDS, self.mesh_lod_threshold, 0);
            parts.push(format!("{} mesh", MESH_LOD_LABELS[idx]));
        }
        if self.max_additional_lights > 0 {
            parts.push(format!("{} lights", self.max_additional_lights));
        }
        if self.anisotropic == 1 {
            parts.push("16x aniso".to_string());
        }
        if self.soft_particles {
            parts.push("soft particles".to_string());
        }
        if self.realtime_reflection_probes {
            parts.push("RT reflections".to_string());
        }
        if self.weapon_vfx_mode != 1 {
            let idx = (self.weapon_vfx_mode as usize).min(WEAPON_VFX_LABELS.len() - 1);
            parts.push(format!("VFX {}", WEAPON_VFX_LABELS[idx]));
        }
        if self.muzzle_lighting_mode != 1 {
            let idx = (self.muzzle_lighting_mode as usize).min(MUZZLE_LIGHTING_LABELS.len() - 1);
            parts.push(format!("muzzle {}", MUZZLE_LIGHTING_LABELS[idx]));
        }
        if parts.is_empty() {
            "Quest defaults".to_string()
        } else {
            parts.join(", ")
        }
    }

    fn from_map(map: &Map<String, Value>) -> Self {
        let d = Self::default();
        let mb_mode = get_i32(map, "motionBlurMode", 0);
        let mb_bool = get_bool(map, "motionBlur", false);
        let mb_strength = get_f32(map, "motionBlurStrength", 1.0);
        let effective_mb_mode = if mb_bool && mb_mode == 0 { 1 } else { mb_mode };
        let motion_blur_level = if effective_mb_mode == 0 {
            0
        } else if mb_strength < 0.75 {
            1
        } else {
            2
        };

        let shake = get_bool(map, "cameraShake", false);
        let shake_strength = get_f32(map, "cameraShakeStrength", 1.0);
        let camera_shake_level = if !shake {
            0
        } else if shake_strength >= 1.5 {
            2
        } else {
            1
        };

        let mut s = Self {
            lod_bias_scale: get_f32(map, "lodBiasScale", d.lod_bias_scale),
            render_scale: get_f32(map, "renderScale", d.render_scale),
            msaa: get_i32(map, "msaa", d.msaa),
            anisotropic: get_i32(map, "anisotropic", d.anisotropic),
            texture_quality: get_i32(map, "textureQuality", d.texture_quality),
            foveation: get_i32(map, "foveation", d.foveation),
            foveation_eye_tracking: get_bool(
                map,
                "foveationEyeTracking",
                d.foveation_eye_tracking,
            ),
            hdr_64_bit: get_bool(map, "hdr64Bit", d.hdr_64_bit),
            color_lut_64: get_bool(map, "colorLut64", d.color_lut_64),
            mesh_lod_threshold: get_f32(map, "meshLodThreshold", d.mesh_lod_threshold),
            max_additional_lights: get_i32(map, "maxAdditionalLights", d.max_additional_lights),
            soft_particles: get_bool(map, "softParticles", d.soft_particles),
            realtime_reflection_probes: get_bool(
                map,
                "realtimeReflectionProbes",
                d.realtime_reflection_probes,
            ),
            weapon_vfx_mode: get_i32(map, "weaponVfxMode", d.weapon_vfx_mode),
            muzzle_lighting_mode: get_i32(map, "muzzleLightingMode", d.muzzle_lighting_mode),

            window_mode: get_i32(map, "windowMode", d.window_mode),
            mirror_eye: get_i32(map, "mirrorEye", d.mirror_eye),
            vsync: get_bool(map, "vsync", d.vsync),
            spectator: get_bool(map, "spectator", d.spectator),
            smoothness: get_f32(map, "smoothness", d.smoothness),
            fov: get_f32(map, "fov", d.fov),
            eye: get_i32(map, "eye", d.eye),
            lens: get_i32(map, "lens", d.lens),
            barrel_strength: get_f32(map, "barrelStrength", d.barrel_strength),
            spectator_frame_cap: get_i32(map, "spectatorFrameCap", d.spectator_frame_cap),
            spectator_resolution: get_i32(map, "spectatorResolution", d.spectator_resolution),
            spectator_msaa: get_i32(map, "spectatorMsaa", d.spectator_msaa),
            motion_blur_level,
            bloom: get_bool(map, "bloom", d.bloom),
            chromatic_aberration: get_bool(map, "chromaticAberration", d.chromatic_aberration),
            film_grain: get_bool(map, "filmGrain", d.film_grain),
            depth_of_field: get_bool(map, "depthOfField", d.depth_of_field),
            camera_shake_level,
            screen_effects: get_bool(map, "screenEffects", d.screen_effects),

            mechanical_haptics: get_bool(map, "mechanicalHaptics", d.mechanical_haptics),
            trigger_clicks: get_bool(map, "triggerClicks", d.trigger_clicks),
            haptic_gain: get_f32(map, "hapticGain", d.haptic_gain),
            haptic_render_mode: get_i32(map, "hapticRenderMode", d.haptic_render_mode),
            haptic_update_mode: get_i32(map, "hapticUpdateMode", d.haptic_update_mode),
            finger_tracking: get_i32(map, "fingerTracking", d.finger_tracking),
            physics_rate_cap: get_i32(map, "physicsRateCap", d.physics_rate_cap),
            physics_solver_quality: get_i32(map, "physicsSolverQuality", d.physics_solver_quality),
            prop_carry_mode: get_i32(map, "propCarryMode", d.prop_carry_mode),
            contact_compliance_mode: get_i32(
                map,
                "contactComplianceMode",
                d.contact_compliance_mode,
            ),
            fast_loading: get_bool(map, "fastLoading", d.fast_loading),
            job_worker_count: get_i32(map, "jobWorkerCount", d.job_worker_count),
        };
        s.sanitize();
        s
    }

    fn write_into_map(&self, map: &mut Map<String, Value>) {
        let mut s = self.clone();
        s.sanitize();

        set_i32(map, "version", CURRENT_VERSION);

        // Graphics
        set_f32(map, "lodBiasScale", s.lod_bias_scale);
        set_f32(map, "renderScale", s.render_scale);
        set_i32(map, "msaa", s.msaa);
        set_i32(map, "anisotropic", s.anisotropic);
        set_i32(map, "textureQuality", s.texture_quality);
        set_i32(map, "foveation", s.foveation);
        set_bool(map, "foveationEyeTracking", s.foveation_eye_tracking);
        set_bool(map, "hdr64Bit", s.hdr_64_bit);
        set_bool(map, "colorLut64", s.color_lut_64);
        set_f32(map, "meshLodThreshold", s.mesh_lod_threshold);
        set_i32(map, "maxAdditionalLights", s.max_additional_lights);
        set_bool(map, "softParticles", s.soft_particles);
        set_bool(map, "realtimeReflectionProbes", s.realtime_reflection_probes);
        set_i32(map, "weaponVfxMode", s.weapon_vfx_mode);
        set_i32(map, "muzzleLightingMode", s.muzzle_lighting_mode);

        // Display & Spectator
        set_i32(map, "windowMode", s.window_mode);
        set_i32(map, "mirrorEye", s.mirror_eye);
        set_bool(map, "vsync", s.vsync);
        set_bool(map, "spectator", s.spectator);
        set_f32(map, "smoothness", s.smoothness);
        set_f32(map, "fov", s.fov);
        set_i32(map, "eye", s.eye);
        set_i32(map, "lens", s.lens);
        set_f32(map, "barrelStrength", s.barrel_strength);
        set_i32(map, "spectatorFrameCap", s.spectator_frame_cap);
        set_i32(map, "spectatorResolution", s.spectator_resolution);
        set_i32(map, "spectatorMsaa", s.spectator_msaa);

        // Mirror RecompSettings.cs MotionBlurLevel / CameraShakeLevel properties
        set_bool(map, "motionBlur", false);
        if s.motion_blur_level <= 0 {
            set_i32(map, "motionBlurMode", 0);
            set_f32(map, "motionBlurStrength", 1.0);
        } else {
            set_i32(map, "motionBlurMode", 2);
            set_f32(
                map,
                "motionBlurStrength",
                if s.motion_blur_level == 1 { 0.5 } else { 1.0 },
            );
        }
        set_bool(map, "bloom", s.bloom);
        set_bool(map, "chromaticAberration", s.chromatic_aberration);
        set_bool(map, "filmGrain", s.film_grain);
        set_bool(map, "depthOfField", s.depth_of_field);
        set_bool(map, "cameraShake", s.camera_shake_level > 0);
        set_f32(
            map,
            "cameraShakeStrength",
            if s.camera_shake_level >= 2 { 2.0 } else { 1.0 },
        );
        set_bool(map, "screenEffects", s.screen_effects);

        // Haptics & Physics
        set_bool(map, "mechanicalHaptics", s.mechanical_haptics);
        set_bool(map, "triggerClicks", s.trigger_clicks);
        set_f32(map, "hapticGain", s.haptic_gain);
        set_i32(map, "hapticRenderMode", s.haptic_render_mode);
        set_i32(map, "hapticUpdateMode", s.haptic_update_mode);
        set_i32(map, "fingerTracking", s.finger_tracking);
        set_i32(map, "physicsRateCap", s.physics_rate_cap);
        set_i32(map, "physicsSolverQuality", s.physics_solver_quality);
        set_i32(map, "propCarryMode", s.prop_carry_mode);
        set_i32(map, "contactComplianceMode", s.contact_compliance_mode);
        set_bool(map, "fastLoading", s.fast_loading);
        set_i32(map, "jobWorkerCount", s.job_worker_count);
    }

    fn default_full_map() -> Map<String, Value> {
        let mut map = Map::new();
        let d = Self::default();
        d.write_into_map(&mut map);
        set_i32(&mut map, "width", 0);
        set_i32(&mut map, "height", 0);
        set_i32(&mut map, "refreshNumerator", 0);
        set_i32(&mut map, "refreshDenominator", 0);
        set_i32(&mut map, "windowedWidth", 1280);
        set_i32(&mut map, "windowedHeight", 720);
        set_bool(&mut map, "foveationFlipVertical", false);
        set_bool(&mut map, "psvr2Triggers", true);
        set_f32(&mut map, "psvr2TriggerStrength", 75.0);
        set_bool(&mut map, "psvr2Rumble", true);
        set_f32(&mut map, "psvr2RumbleStrength", 75.0);
        map
    }
}

#[derive(Debug, Clone)]
pub struct RecompSettingsDoc {
    raw: Map<String, Value>,
    pub settings: RecompSettings,
    pub dir: PathBuf,
    pub path: PathBuf,
    pub exists: bool,
    pub corrupt_error: Option<String>,
}

impl Default for RecompSettingsDoc {
    fn default() -> Self {
        let dir = default_locallow_dir();
        let path = dir.join(SETTINGS_FILE_NAME);
        Self {
            raw: Map::new(),
            settings: RecompSettings::default(),
            dir,
            path,
            exists: false,
            corrupt_error: None,
        }
    }
}

impl RecompSettingsDoc {
    pub fn load(env: &LaunchEnv) -> Self {
        let dir = resolve_userdata_dir(env);
        Self::load_from_dir(dir)
    }

    pub fn load_from_dir(dir: PathBuf) -> Self {
        let path = dir.join(SETTINGS_FILE_NAME);
        if !path.is_file() {
            return Self {
                raw: Map::new(),
                settings: RecompSettings::default(),
                dir,
                path,
                exists: false,
                corrupt_error: None,
            };
        }
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(map)) => {
                    let settings = RecompSettings::from_map(&map);
                    Self {
                        raw: map,
                        settings,
                        dir,
                        path,
                        exists: true,
                        corrupt_error: None,
                    }
                }
                Ok(_) => Self {
                    raw: Map::new(),
                    settings: RecompSettings::default(),
                    dir,
                    path,
                    exists: true,
                    corrupt_error: Some("recomp_settings.json is not a JSON object.".into()),
                },
                Err(e) => Self {
                    raw: Map::new(),
                    settings: RecompSettings::default(),
                    dir,
                    path,
                    exists: true,
                    corrupt_error: Some(format!("recomp_settings.json could not be parsed: {e}")),
                },
            },
            Err(e) => Self {
                raw: Map::new(),
                settings: RecompSettings::default(),
                dir,
                path,
                exists: true,
                corrupt_error: Some(format!("recomp_settings.json could not be read: {e}")),
            },
        }
    }

    pub fn has_pending_boot_crash(&self) -> bool {
        self.dir.join(BOOT_GUARD_FILE).is_file()
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.settings.sanitize();
        self.settings.write_into_map(&mut self.raw);
        let json = serde_json::to_string_pretty(&Value::Object(self.raw.clone()))
            .map_err(|e| format!("Could not serialize settings: {e}"))?;

        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Could not create settings folder: {e}"))?;
        let tmp = self.dir.join(format!("{SETTINGS_FILE_NAME}.tmp"));
        fs::write(&tmp, json).map_err(|e| format!("Could not write temporary settings file: {e}"))?;
        if let Err(rename_err) = fs::rename(&tmp, &self.path) {
            if self.path.exists() {
                fs::remove_file(&self.path)
                    .map_err(|e| format!("Could not replace settings file: {e} ({rename_err})"))?;
                fs::rename(&tmp, &self.path)
                    .map_err(|e| format!("Could not finalize settings file: {e}"))?;
            } else {
                let _ = fs::remove_file(&tmp);
                return Err(format!("Could not finalize settings file: {rename_err}"));
            }
        }
        let guard = self.dir.join(BOOT_GUARD_FILE);
        if guard.exists() {
            let _ = fs::remove_file(&guard);
        }
        self.exists = true;
        self.corrupt_error = None;
        Ok(())
    }

    pub fn reset_graphics_and_save(&mut self) -> Result<(), String> {
        self.settings.reset_graphics();
        self.corrupt_error = None;
        self.save()
    }

    pub fn reset_safe_recovery_and_save(&mut self) -> Result<(), String> {
        self.settings.reset_graphics();
        self.settings.spectator = false;
        self.settings.window_mode = 1; // Borderless Windowed
        set_i32(&mut self.raw, "width", 0);
        set_i32(&mut self.raw, "height", 0);
        set_i32(&mut self.raw, "refreshNumerator", 0);
        set_i32(&mut self.raw, "refreshDenominator", 0);
        self.corrupt_error = None;
        self.save()
    }

    pub fn reset_all_and_save(&mut self) -> Result<(), String> {
        self.raw = RecompSettings::default_full_map();
        self.settings = RecompSettings::default();
        self.corrupt_error = None;
        self.save()
    }
}

pub fn resolve_userdata_dir(env: &LaunchEnv) -> PathBuf {
    let rl_env = std::env::var("RECOMPLAUNCHER_DATA").ok();
    resolve_userdata_dir_with(
        env.saves_dest.as_deref(),
        rl_env.as_deref(),
        &env.data,
        default_locallow_dir(),
    )
}

pub fn resolve_userdata_dir_with(
    saves_dest: Option<&Path>,
    env_rl_data: Option<&str>,
    launcher_data: &Path,
    default_locallow: PathBuf,
) -> PathBuf {
    if let Some(d) = saves_dest {
        if !d.as_os_str().is_empty() {
            return d.to_path_buf();
        }
    }
    if let Some(rl) = env_rl_data.map(str::trim).filter(|s| !s.is_empty()) {
        return PathBuf::from(rl).join("userdata");
    }
    let ud = launcher_data.join("userdata");
    if ud.is_dir() {
        return ud;
    }
    default_locallow
}

pub fn default_locallow_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(profile)
                .join("AppData")
                .join("LocalLow")
                .join("RETUBED")
                .join("RETUBED");
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            let mut p = PathBuf::from(local);
            p.pop();
            return p.join("LocalLow").join("RETUBED").join("RETUBED");
        }
        PathBuf::from("AppData")
            .join("LocalLow")
            .join("RETUBED")
            .join("RETUBED")
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join(".config")
            .join("unity3d")
            .join("RETUBED")
            .join("RETUBED")
    }
}

pub fn index_of_f32(table: &[f32], value: f32, default: usize) -> usize {
    table
        .iter()
        .position(|&x| (x - value).abs() < 0.01)
        .unwrap_or(default)
}

pub fn index_of_i32(table: &[i32], value: i32, default: usize) -> usize {
    table.iter().position(|&x| x == value).unwrap_or(default)
}

fn normalize_render_scale(val: f32) -> f32 {
    if !val.is_finite() || val == 0.0 {
        return 0.0;
    }
    if (val - 1.0).abs() < 0.01 {
        return 0.0;
    }
    if !(0.5..=2.0).contains(&val) {
        return 0.0;
    }
    for &step in RENDER_SCALES {
        if step > 0.0 && (val - step).abs() < 0.01 {
            return step;
        }
    }
    val
}

fn snap_f32(val: f32, table: &[f32], default: f32, eps: f32) -> f32 {
    if !val.is_finite() {
        return default;
    }
    for &entry in table {
        if (val - entry).abs() < eps {
            return entry;
        }
    }
    default
}

fn clamp_round(val: f32, min: f32, max: f32, default: f32) -> f32 {
    if !val.is_finite() {
        return default;
    }
    val.clamp(min, max).round()
}

fn get_f32(map: &Map<String, Value>, key: &str, default: f32) -> f32 {
    map.get(key)
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn get_i32(map: &Map<String, Value>, key: &str, default: i32) -> i32 {
    if let Some(v) = map.get(key) {
        if let Some(i) = v.as_i64() {
            return i as i32;
        }
        if let Some(f) = v.as_f64() {
            if f.is_finite() {
                return f.round() as i32;
            }
        }
    }
    default
}

fn get_bool(map: &Map<String, Value>, key: &str, default: bool) -> bool {
    map.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn set_i32(map: &mut Map<String, Value>, key: &str, val: i32) {
    map.insert(key.to_string(), Value::from(val as i64));
}

fn set_f32(map: &mut Map<String, Value>, key: &str, val: f32) {
    // Round to 4 decimals so 1.4_f32 serializes cleanly as 1.4 instead of 1.399999976158142
    let clean = ((val as f64) * 10_000.0).round() / 10_000.0;
    if let Some(n) = serde_json::Number::from_f64(clean) {
        map.insert(key.to_string(), Value::Number(n));
    }
}

fn set_bool(map: &mut Map<String, Value>, key: &str, val: bool) {
    map.insert(key.to_string(), Value::Bool(val));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = format!(
            "retubed_settings_test_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unity_float_precision_and_int_types_round_trip() {
        let dir = temp_dir("roundtrip");
        let raw = r#"{
            "version": 1,
            "renderScale": 1.399999976158142,
            "lodBiasScale": 2.000000238418579,
            "msaa": 2,
            "maxAdditionalLights": 4,
            "meshLodThreshold": 0.2500001,
            "motionBlur": false,
            "motionBlurMode": 2,
            "motionBlurStrength": 0.5,
            "cameraShake": true,
            "cameraShakeStrength": 2.0,
            "windowedWidth": 1600,
            "windowedHeight": 900,
            "psvr2TriggerStrength": 80.0,
            "foveationFlipVertical": true,
            "futureUnknownFlag": "keep-me"
        }"#;
        fs::write(dir.join(SETTINGS_FILE_NAME), raw).unwrap();

        let mut doc = RecompSettingsDoc::load_from_dir(dir.clone());
        assert!(doc.exists);
        assert!(doc.corrupt_error.is_none());
        assert!((doc.settings.render_scale - 1.4).abs() < 0.001);
        assert!((doc.settings.lod_bias_scale - 2.0).abs() < 0.001);
        assert_eq!(doc.settings.msaa, 0); // 2 -> Quest 2x
        assert_eq!(doc.settings.max_additional_lights, 0); // 4 -> Quest 4
        assert!((doc.settings.mesh_lod_threshold - 0.25).abs() < 0.001);
        assert_eq!(doc.settings.motion_blur_level, 1);
        assert_eq!(doc.settings.camera_shake_level, 2);
        assert_eq!(doc.settings.spectator_resolution, 1080); // default on legacy JSON
        assert_eq!(doc.settings.spectator_msaa, 1); // Off default on legacy JSON

        doc.settings.msaa = 4;
        doc.settings.spectator_resolution = 1440;
        doc.settings.spectator_msaa = 2;
        doc.save().unwrap();

        let saved_text = fs::read_to_string(dir.join(SETTINGS_FILE_NAME)).unwrap();
        let saved: Value = serde_json::from_str(&saved_text).unwrap();
        assert_eq!(saved["msaa"], Value::from(4));
        assert!(saved["msaa"].is_i64());
        assert_eq!(saved["spectatorResolution"], Value::from(1440));
        assert!(saved["spectatorResolution"].is_i64());
        assert_eq!(saved["spectatorMsaa"], Value::from(2));
        assert!(saved["spectatorMsaa"].is_i64());
        assert!(saved["renderScale"].as_f64().unwrap() == 1.4);
        assert_eq!(saved["windowedWidth"], Value::from(1600));
        assert_eq!(saved["windowedHeight"], Value::from(900));
        assert_eq!(saved["psvr2TriggerStrength"].as_f64(), Some(80.0));
        assert_eq!(saved["foveationFlipVertical"], Value::Bool(true));
        assert_eq!(saved["futureUnknownFlag"], Value::String("keep-me".into()));
        assert_eq!(saved["motionBlur"], Value::Bool(false));
        assert_eq!(saved["motionBlurMode"], Value::from(2));
        assert_eq!(saved["motionBlurStrength"].as_f64(), Some(0.5));
        assert_eq!(saved["cameraShake"], Value::Bool(true));
        assert_eq!(saved["cameraShakeStrength"].as_f64(), Some(2.0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resets_never_touch_saves_and_clear_boot_guard() {
        let dir = temp_dir("resets");
        let save_file = dir.join("SaveData").join("Profile0").join("test.json.gz");
        fs::create_dir_all(save_file.parent().unwrap()).unwrap();
        fs::write(&save_file, b"precious-save-bytes").unwrap();
        fs::write(dir.join(BOOT_GUARD_FILE), b"2").unwrap();

        let mut doc = RecompSettingsDoc::load_from_dir(dir.clone());
        doc.settings.render_scale = 2.0;
        doc.settings.msaa = 8;
        doc.settings.hdr_64_bit = true;
        doc.settings.spectator = true;
        doc.settings.window_mode = 0;
        doc.settings.haptic_gain = 45.0;
        doc.raw
            .insert("foveationFlipVertical".into(), Value::Bool(true));
        doc.raw.insert("width".into(), Value::from(3840));
        doc.raw.insert("height".into(), Value::from(2160));
        doc.save().unwrap();

        // Re-create guard to test reset clears it
        fs::write(dir.join(BOOT_GUARD_FILE), b"2").unwrap();
        assert!(doc.has_pending_boot_crash());

        doc.reset_graphics_and_save().unwrap();
        assert!(doc.settings.graphics_are_default());
        assert!(doc.settings.spectator); // untouched by graphics-only reset
        assert_eq!(doc.settings.haptic_gain, 45.0);
        assert!(!doc.has_pending_boot_crash());
        assert_eq!(fs::read(&save_file).unwrap(), b"precious-save-bytes");

        // Safe recovery also disables spectator & fullscreen
        doc.settings.render_scale = 1.8;
        doc.settings.spectator = true;
        doc.settings.window_mode = 0;
        doc.raw.insert("width".into(), Value::from(3840));
        doc.reset_safe_recovery_and_save().unwrap();
        assert!(doc.settings.graphics_are_default());
        assert!(!doc.settings.spectator);
        assert_eq!(doc.settings.window_mode, 1);
        assert_eq!(doc.raw.get("width").and_then(Value::as_i64), Some(0));
        assert_eq!(doc.settings.haptic_gain, 45.0);
        assert_eq!(doc.raw.get("foveationFlipVertical"), Some(&Value::Bool(true)));
        assert_eq!(fs::read(&save_file).unwrap(), b"precious-save-bytes");

        // Reset all resets settings file cleanly, still leaving saves intact
        doc.reset_all_and_save().unwrap();
        assert_eq!(doc.settings.haptic_gain, 100.0);
        assert_eq!(
            doc.raw.get("foveationFlipVertical"),
            Some(&Value::Bool(false))
        );
        assert_eq!(fs::read(&save_file).unwrap(), b"precious-save-bytes");

        // Verify contactComplianceMode round-trip & sanitization
        doc.settings.contact_compliance_mode = 2;
        doc.save().unwrap();
        let reloaded_cc = RecompSettingsDoc::load_from_dir(dir.clone());
        assert_eq!(reloaded_cc.settings.contact_compliance_mode, 2);
        let mut bad_cc = reloaded_cc.settings.clone();
        bad_cc.contact_compliance_mode = 9;
        bad_cc.sanitize();
        assert_eq!(bad_cc.contact_compliance_mode, 1);

        // Verify fastLoading & jobWorkerCount round-trip & sanitization
        doc.settings.fast_loading = false;
        doc.settings.job_worker_count = -1;
        doc.save().unwrap();
        let reloaded_lb = RecompSettingsDoc::load_from_dir(dir.clone());
        assert!(!reloaded_lb.settings.fast_loading);
        assert_eq!(reloaded_lb.settings.job_worker_count, -1);
        let mut bad_jw = reloaded_lb.settings.clone();
        bad_jw.job_worker_count = 99;
        bad_jw.sanitize();
        assert_eq!(bad_jw.job_worker_count, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_json_recovers_cleanly_without_touching_saves() {
        let dir = temp_dir("corrupt");
        let save_file = dir.join("SaveData").join("Profile0").join("keep.json.gz");
        fs::create_dir_all(save_file.parent().unwrap()).unwrap();
        fs::write(&save_file, b"keep").unwrap();
        fs::write(dir.join(SETTINGS_FILE_NAME), "{not valid json!!!").unwrap();

        let mut doc = RecompSettingsDoc::load_from_dir(dir.clone());
        assert!(doc.corrupt_error.is_some());
        assert!(doc.exists);

        doc.reset_safe_recovery_and_save().unwrap();
        assert!(doc.corrupt_error.is_none());
        let reloaded = RecompSettingsDoc::load_from_dir(dir.clone());
        assert!(reloaded.corrupt_error.is_none());
        assert!(reloaded.settings.graphics_are_default());
        assert_eq!(fs::read(&save_file).unwrap(), b"keep");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gpu_risk_classifies_normal_high_and_extreme() {
        let mut s = RecompSettings::default();
        assert_eq!(s.gpu_risk(), GpuRisk::Normal);

        s.render_scale = 1.4;
        s.msaa = 4;
        // 1.4^2 * (4/2) = 3.92
        assert!(matches!(s.gpu_risk(), GpuRisk::High(_)));

        s.hdr_64_bit = true;
        // 3.92 * 1.5 = 5.88
        assert!(matches!(s.gpu_risk(), GpuRisk::Extreme(_)));

        s.reset_graphics();
        assert_eq!(s.gpu_risk(), GpuRisk::Normal);
        assert_eq!(s.graphics_summary(), "Quest defaults");

        s.realtime_reflection_probes = true;
        assert!(matches!(s.gpu_risk(), GpuRisk::High(_)));
        assert!(s.graphics_summary().contains("RT reflections"));
    }

    #[test]
    fn resolve_userdata_dir_precedence() {
        let base = temp_dir("paths");
        let launcher_data = base.join("recompdata");
        let locallow = base.join("locallow");
        let override_dest = base.join("override");
        let env_dir = base.join("rldata");

        // Default to locallow when nothing else exists
        assert_eq!(
            resolve_userdata_dir_with(None, None, &launcher_data, locallow.clone()),
            locallow
        );

        // Launcher userdata dir wins once it exists
        let ud = launcher_data.join("userdata");
        fs::create_dir_all(&ud).unwrap();
        assert_eq!(
            resolve_userdata_dir_with(None, None, &launcher_data, locallow.clone()),
            ud
        );

        // RECOMPLAUNCHER_DATA wins over launcher_data/userdata
        assert_eq!(
            resolve_userdata_dir_with(
                None,
                Some(env_dir.to_str().unwrap()),
                &launcher_data,
                locallow.clone()
            ),
            env_dir.join("userdata")
        );

        // Explicit --saves-dest wins over everything
        assert_eq!(
            resolve_userdata_dir_with(
                Some(&override_dest),
                Some(env_dir.to_str().unwrap()),
                &launcher_data,
                locallow
            ),
            override_dest
        );

        let _ = fs::remove_dir_all(&base);
    }
}
