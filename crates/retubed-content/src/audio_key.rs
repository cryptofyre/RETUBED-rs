//! Verify that the audio bank decryption key can be derived in memory from the player's own
//! APK and content container. The key itself is never returned, printed, or written to disk.

use anyhow::{bail, Context, Result};
use retubed_formats::hdog::{read_entry, read_manifest};
use retubed_formats::unityfs::{read_bundle, SerializedFile};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const DATA_UNITY3D: &str = "assets/bin/Data/data.unity3d";
const CLASS_MONO_BEHAVIOUR: i32 = 114;

const fn build_rev_table() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        t[i] = (i as u8).reverse_bits();
        i += 1;
    }
    t
}

const REV: [u8; 256] = build_rev_table();

fn first_bank_fsb(container: &Path) -> Result<Vec<u8>> {
    let entries = read_manifest(container)?;
    for e in entries {
        if &e.fourcc != b"FMBK" || e.size < 4096 {
            continue;
        }
        let bank = read_entry(container, e.off, e.size)?;
        let Some(j) = bank.windows(4).position(|w| w == b"SND ") else {
            continue;
        };
        if j + 8 > bank.len() {
            continue;
        }
        let chunk_len = u32::from_le_bytes([bank[j + 4], bank[j + 5], bank[j + 6], bank[j + 7]])
            as usize;
        let start = j + 8;
        let end = start.saturating_add(chunk_len).min(bank.len());
        let body = &bank[start..end];
        let mut k = 0usize;
        while k < body.len() && body[k] == 0 {
            k += 1;
        }
        let slice_end = (k + 64).min(body.len());
        return Ok(body[k..slice_end].to_vec());
    }
    bail!("no bank with sample data found")
}

fn read_data_unity3d(apk_or_dir: &Path) -> Result<Vec<u8>> {
    if apk_or_dir.is_dir() {
        let p = apk_or_dir.join(DATA_UNITY3D);
        return fs::read(&p).with_context(|| format!("read {}", p.display()));
    }
    let file = File::open(apk_or_dir).with_context(|| format!("open {}", apk_or_dir.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("open zip {}", apk_or_dir.display()))?;
    let mut entry = zip
        .by_name(DATA_UNITY3D)
        .with_context(|| format!("{DATA_UNITY3D} not found in {}", apk_or_dir.display()))?;
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf)?;
    Ok(buf)
}

fn find_subslice(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from >= haystack.len() || needle.is_empty() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|pos| from + pos)
}

/// Derive and verify the audio bank encryption key strictly in memory.
/// Returns the verified key length on success; never prints, logs, or writes the key.
pub fn verify_audio_key(apk_or_dir: &Path, container: &Path) -> Result<usize> {
    let enc = first_bank_fsb(container)?;
    if enc.len() < 0x3C {
        bail!("audio bank sample header too short ({} bytes)", enc.len());
    }
    let magic = b"FSB5";
    let prefix: [u8; 4] = [
        REV[enc[0] as usize] ^ magic[0],
        REV[enc[1] as usize] ^ magic[1],
        REV[enc[2] as usize] ^ magic[2],
        REV[enc[3] as usize] ^ magic[3],
    ];

    let data = read_data_unity3d(apk_or_dir)?;
    let nodes = read_bundle(&data).context("read data.unity3d bundle")?;

    for (name, node_data) in nodes {
        if name.ends_with(".resS") || name.ends_with(".resource") {
            continue;
        }
        let Ok(sf) = SerializedFile::parse(name, node_data) else {
            continue;
        };
        for obj in &sf.objects {
            if obj.class_id != CLASS_MONO_BEHAVIOUR {
                continue;
            }
            let Some(raw) = sf.raw(obj.path_id) else {
                continue;
            };
            let mut search_from = 4usize;
            while let Some(i) = find_subslice(raw, &prefix, search_from) {
                let n = u32::from_le_bytes([raw[i - 4], raw[i - 3], raw[i - 2], raw[i - 1]])
                    as usize;
                if (4..=256).contains(&n) && i + n <= raw.len() {
                    let key = &raw[i..i + n];
                    let mut head = [0u8; 0x3C];
                    for j in 0..0x3C {
                        head[j] = REV[enc[j] as usize] ^ key[j % n];
                    }
                    let ver = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
                    if &head[0..4] == b"FSB5" && ver == 1 {
                        return Ok(n);
                    }
                }
                search_from = i + 1;
            }
        }
    }

    bail!("audio bank key not found")
}
