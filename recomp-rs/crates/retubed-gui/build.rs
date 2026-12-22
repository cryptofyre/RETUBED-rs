use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir
        .join("..")
        .join("..")
        .join("installer")
        .join("retubed.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());

    let manifest_path = manifest_dir.join("retubed.manifest");
    println!("cargo:rerun-if-changed={}", manifest_path.display());

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        if manifest_path.is_file() {
            println!("cargo:rustc-link-arg-bin=retubed-gui=/MANIFEST:EMBED");
            println!(
                "cargo:rustc-link-arg-bin=retubed-gui=/MANIFESTINPUT:{}",
                manifest_path.display()
            );
        }
        if ico_path.is_file() {
            let res_path = out_dir.join("retubed.res");
            let ico_bytes = fs::read(&ico_path).expect("failed to read retubed.ico");
            let res_bytes = build_win32_icon_res(&ico_bytes).expect("failed to parse retubed.ico");
            fs::write(&res_path, res_bytes).expect("failed to write retubed.res");
            println!("cargo:rustc-link-arg-bin=retubed-gui={}", res_path.display());
        }
    } else if target_env == "gnu" && ico_path.is_file() {
        embed_with_windres(&ico_path, &out_dir);
    }
}

fn embed_with_windres(ico_path: &Path, out_dir: &Path) {
    let rc_path = out_dir.join("retubed.rc");
    let obj_path = out_dir.join("retubed_res.o");
    let escaped = ico_path.display().to_string().replace('\\', "/");
    if fs::write(&rc_path, format!("1 ICON \"{escaped}\"\n")).is_err() {
        return;
    }
    let ok = Command::new("windres")
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj_path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bin=retubed-gui={}", obj_path.display());
    }
}

fn write_res_header(out: &mut Vec<u8>, data_size: u32, res_type: u16, res_id: u16, mem_flags: u16) {
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Type: ordinal 0xFFFF, res_type
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // Name: ordinal 0xFFFF, res_id
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    // DataVersion, MemoryFlags, LanguageId (en-US 0x0409), Version, Characteristics
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&mem_flags.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn pad4(out: &mut Vec<u8>) {
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_win32_icon_res(ico: &[u8]) -> Result<Vec<u8>, &'static str> {
    if ico.len() < 6 {
        return Err("ICO too short");
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let icon_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    if reserved != 0 || icon_type != 1 || count == 0 {
        return Err("invalid ICO header");
    }
    let table_end = 6usize + (count as usize) * 16;
    if ico.len() < table_end {
        return Err("truncated ICO directory");
    }

    let mut out = Vec::with_capacity(ico.len() + 1024);
    // Mandatory empty 32-byte RES header record.
    write_res_header(&mut out, 0, 0, 0, 0);

    let mut grp = Vec::with_capacity(6 + (count as usize) * 14);
    grp.extend_from_slice(&0u16.to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.extend_from_slice(&count.to_le_bytes());

    for idx in 0..count {
        let off = 6 + (idx as usize) * 16;
        let entry = &ico[off..off + 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let img_offset =
            u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        if img_offset.checked_add(size).map_or(true, |end| end > ico.len()) {
            return Err("ICO entry out of bounds");
        }
        let icon_id = idx + 1;
        // RT_ICON = 3, MemoryFlags = 0x1010 (MOVEABLE | PURE)
        write_res_header(&mut out, size as u32, 3, icon_id, 0x1010);
        out.extend_from_slice(&ico[img_offset..img_offset + size]);
        pad4(&mut out);

        grp.extend_from_slice(&entry[0..12]);
        grp.extend_from_slice(&icon_id.to_le_bytes());
    }

    // RT_GROUP_ICON = 14, Name = 1, MemoryFlags = 0x1030 (MOVEABLE | PURE | DISCARDABLE)
    write_res_header(&mut out, grp.len() as u32, 14, 1, 0x1030);
    out.extend_from_slice(&grp);
    pad4(&mut out);

    Ok(out)
}
