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
    fn all_318_patches_registered_and_no_duplicates() {
        assert_eq!(count_registered(), 318);

        let patches_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("port")
            .join("patches");
        if !patches_dir.is_dir() {
            return;
        }
        let discovered = discover_patches(&patches_dir).unwrap();
        assert_eq!(discovered.len(), 318, "expected 318 numbered .py patches");

        let mut missing = Vec::new();
        for p in discovered {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if lookup_entry(&name).is_none() {
                missing.push(name);
            }
        }
        assert!(
            missing.is_empty(),
            "missing native patch registrations: {missing:?}"
        );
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
