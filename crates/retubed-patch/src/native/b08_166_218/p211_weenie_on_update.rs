use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Weenie.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #211)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "211: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "211: already applied".into()));
    }
    let new_method = format!(
        "\t\tpublic void OnUpdate()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from 0x4D9ED40; the two inlined IPlayingSound dispatches are _flyingSound?.Stop() (interface slot 2)\n\
\t\t\tif ((bool)_occludable && _occludable.SuperOccluded)\n\
\t\t\t{{\n\
\t\t\t\t_flyingSound?.Stop();\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tStabilityUpdate();\n\
\t\t\tAIUpdate();\n\
\t\t\tSweepUpdate();\n\
\t\t\tFlightUpdate();\n\
\t\t\tfloat chaffBlindnessTime = _chaffBlindnessTime;\n\
\t\t\tif (0f < chaffBlindnessTime && (_chaffBlindnessTime = chaffBlindnessTime - Time.deltaTime) <= 0f)\n\
\t\t\t{{\n\
\t\t\t\tParticleSystem chaffVFX = _chaffVFX;\n\
\t\t\t\t_chaffBlindnessTime = 0f;\n\
\t\t\t\tif (chaffVFX != null)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_chaffVFX.Stop(withChildren: true, ParticleSystemStopBehavior.StopEmitting);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tfloat eMPedTime = _EMPedTime;\n\
\t\t\tif (0f < eMPedTime)\n\
\t\t\t{{\n\
\t\t\t\tif ((_EMPedTime = eMPedTime - Time.deltaTime) <= 0f)\n\
\t\t\t\t{{\n\
\t\t\t\t\tParticleSystem eMPVFX = _EMPVFX;\n\
\t\t\t\t\t_EMPedTime = 0f;\n\
\t\t\t\t\tif (eMPVFX != null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_EMPVFX.Stop(withChildren: true, ParticleSystemStopBehavior.StopEmitting);\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tif (_nextEMPSound <= Time.timeAsDouble)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_nextEMPSound = Time.timeAsDouble + (double)UnityEngine.Random.Range(_EMPSoundInterval.x, _EMPSoundInterval.y);\n\
\t\t\t\t\tAudio audio = Singleton<Audio>.I;\n\
\t\t\t\t\tSoundParams empParams = new SoundParams();\n\
\t\t\t\t\tempParams.Transform = transform;\n\
\t\t\t\t\tempParams.OcclusionGroup = AudioOcclusionGroup.Mid;\n\
\t\t\t\t\taudio.PlaySound(_EMPSound, empParams);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tif (_audioFlyingLoop.IsNull)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tif (_isDisrupted || _isDestabilized || _isDestroyed || 0f < _EMPedTime)\n\
\t\t\t{{\n\
\t\t\t\t_flyingSound?.Stop();\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tif (_flyingSound != null)\n\
\t\t\t{{\n\
\t\t\t\tif (_flyingSound.State != SoundState.Finished && _flyingSound.State != SoundState.Paused)\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n\
\t\t\t\t_flyingSound?.Stop();\n\
\t\t\t}}\n\
\t\t\tAudio audio2 = Singleton<Audio>.I;\n\
\t\t\tSoundParams loopParams = new SoundParams();\n\
\t\t\tloopParams.Transform = transform;\n\
\t\t\tloopParams.OcclusionGroup = AudioOcclusionGroup.Near;\n\
\t\t\t_flyingSound = audio2.PlaySound(_audioFlyingLoop, loopParams);\n\
\t\t}}\n"
    );
    let out = replace_method(&s, r"public void OnUpdate\(\)", &new_method)?;
    tree.set(P, out);
    Ok((0, "211: Weenie.OnUpdate re-lifted".into()))
}
