use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let manifest_path = manifest_dir
        .join("..")
        .join("retubed-gui")
        .join("retubed.manifest");
    println!("cargo:rerun-if-changed={}", manifest_path.display());

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" && manifest_path.is_file() {
        println!("cargo:rustc-link-arg-bin=retubed-recomp=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=retubed-recomp=/MANIFESTINPUT:{}",
            manifest_path.display()
        );
    }
}
