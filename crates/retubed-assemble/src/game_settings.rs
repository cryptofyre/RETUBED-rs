use anyhow::{bail, Context, Result};
use retubed_formats::typetree::{TValue, TypeTreeSFile};
use retubed_formats::unityfs::{relayout_v22, SerializedFile};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const TEXTURE_GROUPS: &[&str] = &["RecompWorld"];

/// Ensure every group name in `groups` exists in `QualitySettings.m_TextureMipmapLimitGroupNames`,
/// and every quality level's `textureMipmapLimitSettings` is padded with `{limitBiasMode: 0, limitBias: 0}`.
/// Returns `true` if any change was made.
pub fn ensure_texture_groups(q: &mut TValue, groups: &[&str]) -> Result<bool> {
    if groups.is_empty() {
        return Ok(false);
    }
    let mut changed = false;

    let names = match q.field_mut("m_TextureMipmapLimitGroupNames") {
        Some(TValue::Array(a)) => a,
        _ => bail!("QualitySettings missing m_TextureMipmapLimitGroupNames array"),
    };
    for &g in groups {
        let exists = names.iter().any(|v| v.as_str() == Some(g));
        if !exists {
            names.push(TValue::Str(g.to_string()));
            changed = true;
        }
    }
    let target_len = names.len();

    if let Some(TValue::Array(levels)) = q.field_mut("m_QualitySettings") {
        for lv in levels {
            if let Some(TValue::Array(lst)) = lv.field_mut("textureMipmapLimitSettings") {
                while lst.len() < target_len {
                    lst.push(TValue::Struct(vec![
                        ("limitBiasMode".to_string(), TValue::I32(0)),
                        ("limitBias".to_string(), TValue::I32(0)),
                    ]));
                    changed = true;
                }
            }
        }
    }
    Ok(changed)
}

fn pstr(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(4 + b.len());
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
    out
}

/// Replace Unity `PlayerSettings.bundleVersion` in-place when padded lengths match.
pub fn patch_player_version_in_place(raw: &[u8], cur: &str, new_ver: &str) -> Result<Vec<u8>> {
    if cur == new_ver {
        return Ok(raw.to_vec());
    }
    let old_b = pstr(cur);
    let new_b = pstr(new_ver);
    let pad = |n: usize| (n + 3) & !3;
    let hits: Vec<usize> = raw
        .windows(old_b.len())
        .enumerate()
        .filter_map(|(i, w)| (w == old_b.as_slice()).then_some(i))
        .collect();
    if hits.len() != 1 {
        bail!(
            "PlayerSettings: version string {cur:?} found {} times (expected 1)",
            hits.len()
        );
    }
    let old_pad = pad(old_b.len());
    let new_pad = pad(new_b.len());
    if old_pad != new_pad {
        bail!(
            "PlayerSettings: version {new_ver:?} does not fit placeholder {cur:?} (padded {new_pad} != {old_pad})"
        );
    }
    let i = hits[0];
    let mut out = Vec::with_capacity(raw.len());
    out.extend_from_slice(&raw[..i]);
    out.extend_from_slice(&new_b);
    out.resize(out.len() + (new_pad - new_b.len()), 0);
    out.extend_from_slice(&raw[i + old_pad..]);
    Ok(out)
}

/// Apply `TEXTURE_GROUPS` natively when `globalgamemanagers` carries TypeTrees.
/// Returns `Ok(Some(changed))` when handled natively, or `Ok(None)` if TypeTrees are stripped.
pub fn try_apply_typetree_texture_groups(data_dir: &Path, groups: &[&str]) -> Result<Option<Vec<String>>> {
    let p = data_dir.join("globalgamemanagers");
    let raw = fs::read(&p).with_context(|| format!("read {}", p.display()))?;
    let mut sf = match TypeTreeSFile::parse(raw.clone()) {
        Ok(sf) => sf,
        Err(_) => return Ok(None),
    };
    let mut changed = Vec::new();
    let pids: Vec<i64> = sf.order.clone();
    for pid in pids {
        // QualitySettings class ID is 47.
        if sf.class_id(pid) == Some(47) {
            let mut tv = sf.read_tree(pid, true)?;
            if ensure_texture_groups(&mut tv, groups)? {
                sf.write_tree(pid, &tv)?;
                changed.push("QualitySettings".to_string());
            }
        }
    }
    if !changed.is_empty() {
        let parsed = SerializedFile::parse("globalgamemanagers".into(), raw.clone())?;
        let mut new_raw = BTreeMap::new();
        for pid in &sf.order {
            if let Some(d) = sf.raw_data(*pid) {
                new_raw.insert(*pid, d.to_vec());
            }
        }
        let out = relayout_v22(&raw, &parsed, &new_raw)?;
        fs::write(&p, out)?;
    }
    Ok(Some(changed))
}

/// Apply game settings from APK into `<data_dir>/globalgamemanagers`.
/// Uses native `TypeTreeSFile` + `relayout_v22` when TypeTrees are present, and falls back
/// cleanly to `recomp/player/game_settings.py` when Unity 6000.3 strips player TypeTrees.
pub fn apply_game_settings_from_apk(
    data_dir: &Path,
    apk_path: &Path,
    repo_root: &Path,
    python_exe: &str,
) -> Result<Vec<String>> {
    let player_dir = retubed_core::util::runtime_dir(repo_root).join("player");
    let py = "import sys, json; sys.path.insert(0, sys.argv[1]); import game_settings; print(json.dumps(game_settings.apply(sys.argv[2], game_settings.read_apk(sys.argv[3]), keep_orig=False)))";
    let o = Command::new(python_exe)
        .args([
            "-c",
            py,
            &player_dir.to_string_lossy(),
            &data_dir.to_string_lossy(),
            &apk_path.to_string_lossy(),
        ])
        .output()
        .context("invoke game_settings.py")?;
    if !o.status.success() {
        bail!(
            "game_settings.py failed:\n{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
    }
    let s = String::from_utf8_lossy(&o.stdout);
    if let Some(last) = s.trim().lines().last() {
        Ok(serde_json::from_str(last).unwrap_or_default())
    } else {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quality(levels: usize, names: &[&str], entries: &[(i32, i32)]) -> TValue {
        let lv: Vec<TValue> = (0..levels)
            .map(|i| {
                let es = entries
                    .iter()
                    .map(|&(m, b)| {
                        TValue::Struct(vec![
                            ("limitBiasMode".into(), TValue::I32(m)),
                            ("limitBias".into(), TValue::I32(b)),
                        ])
                    })
                    .collect();
                TValue::Struct(vec![
                    ("name".into(), TValue::Str(format!("L{i}"))),
                    ("globalTextureMipmapLimit".into(), TValue::I32(0)),
                    ("textureMipmapLimitSettings".into(), TValue::Array(es)),
                ])
            })
            .collect();
        TValue::Struct(vec![
            ("m_CurrentQuality".into(), TValue::I32(0)),
            ("m_QualitySettings".into(), TValue::Array(lv)),
            (
                "m_TextureMipmapLimitGroupNames".into(),
                TValue::Array(names.iter().map(|s| TValue::Str((*s).into())).collect()),
            ),
            ("m_StrippedMaximumLODLevel".into(), TValue::I32(0)),
        ])
    }

    #[test]
    fn adds_group_with_zero_offset_and_is_idempotent() {
        let mut q = quality(3, &[], &[]);
        assert!(ensure_texture_groups(&mut q, TEXTURE_GROUPS).unwrap());
        let names = q.field("m_TextureMipmapLimitGroupNames").unwrap().as_array().unwrap();
        assert_eq!(names, &[TValue::Str("RecompWorld".into())]);
        for lv in q.field("m_QualitySettings").unwrap().as_array().unwrap() {
            let es = lv.field("textureMipmapLimitSettings").unwrap().as_array().unwrap();
            assert_eq!(es.len(), 1);
            assert_eq!(es[0].field("limitBiasMode").unwrap().as_i32(), Some(0));
            assert_eq!(es[0].field("limitBias").unwrap().as_i32(), Some(0));
        }
        assert!(!ensure_texture_groups(&mut q, TEXTURE_GROUPS).unwrap());
    }

    #[test]
    fn keeps_existing_group_and_settings() {
        let mut q = quality(1, &["Characters"], &[(1, 2)]);
        assert!(ensure_texture_groups(&mut q, TEXTURE_GROUPS).unwrap());
        let names = q.field("m_TextureMipmapLimitGroupNames").unwrap().as_array().unwrap();
        assert_eq!(
            names,
            &[TValue::Str("Characters".into()), TValue::Str("RecompWorld".into())]
        );
        let es = q.field("m_QualitySettings").unwrap().as_array().unwrap()[0]
            .field("textureMipmapLimitSettings")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(es.len(), 2);
        assert_eq!(es[0].field("limitBiasMode").unwrap().as_i32(), Some(1));
        assert_eq!(es[0].field("limitBias").unwrap().as_i32(), Some(2));
        assert_eq!(es[1].field("limitBiasMode").unwrap().as_i32(), Some(0));
        assert_eq!(es[1].field("limitBias").unwrap().as_i32(), Some(0));
    }

    #[test]
    fn no_groups_changes_nothing() {
        let mut q = quality(1, &[], &[]);
        assert!(!ensure_texture_groups(&mut q, &[]).unwrap());
    }

    #[test]
    fn patches_player_version_in_place() {
        let mut raw = vec![0xAAu8; 4];
        raw.extend_from_slice(&pstr("000000000"));
        raw.extend_from_slice(&[0u8; 3]); // pad 13 -> 16
        raw.extend_from_slice(&[0xBBu8; 4]);
        let patched = patch_player_version_in_place(&raw, "000000000", "20261215C").unwrap();
        assert_eq!(patched.len(), raw.len());
        assert_eq!(&patched[0..4], &[0xAAu8; 4]);
        assert_eq!(&patched[4..8], &9u32.to_le_bytes());
        assert_eq!(&patched[8..17], b"20261215C");
        assert_eq!(&patched[17..20], &[0u8; 3]);
        assert_eq!(&patched[20..24], &[0xBBu8; 4]);
    }
}
