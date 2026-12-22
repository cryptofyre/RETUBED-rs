use retubed_formats::{smolv, tiles_clamp};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap()
}

fn hex_to_bytes(s: &str) -> Vec<u8> {
    let s = s.trim();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn smolv_and_tiles_clamp_match_python_byte_for_byte() {
    let root = repo_root();
    let tools = root.join("port").join("unity_test_kit").join("tools");
    let tests_dir = root.join("recomp").join("tests");
    let py = format!(
        r#"
import json, struct, sys, types
sys.path.insert(0, r'{tools}')
sys.path.insert(0, r'{tests_dir}')
if 'lz4.block' not in sys.modules:
    lz4_mod = types.ModuleType('lz4')
    lz4_blk = types.ModuleType('lz4.block')
    lz4_mod.block = lz4_blk
    sys.modules['lz4'] = lz4_mod
    sys.modules['lz4.block'] = lz4_blk
import smolv, tiles_clamp as TC, test_tile_clamp as TTC

cases = []
for name, spv in [
    ('v_int', TTC.vertex_module(stage=0, length=1024, clamped=False, with_glsl=False, index_type='int')),
    ('v_uint', TTC.vertex_module(stage=0, length=1024, clamped=False, with_glsl=True, index_type='uint')),
    ('v_clamped', TTC.vertex_module(stage=0, length=1024, clamped=True, with_glsl=True, index_type='int')),
    ('frag', TTC.vertex_module(stage=4, length=1024, clamped=False, with_glsl=False, index_type='int')),
    ('other_len', TTC.vertex_module(stage=0, length=512, clamped=False, with_glsl=False, index_type='int')),
]:
    enc = smolv.encode(spv)
    dec = smolv.decode(enc)
    assert dec == spv
    patched, reads = TC.clamp_spirv(spv)
    cases.append({{
        'name': name,
        'spv': spv.hex(),
        'enc': enc.hex(),
        'patched': patched.hex(),
        'reads': reads,
    }})

# Build a synthetic Unity Vulkan program blob with 1 vertex stage (int index).
st0 = smolv.encode(TTC.vertex_module(stage=0, length=1024, clamped=False, with_glsl=False, index_type='int'))
header_size = 80 + 16
hdr = bytearray(header_size)
struct.pack_into('<III', hdr, 0, 1 << 24, header_size, len(st0))
block = bytes(hdr) + st0
prog = struct.pack('<IIIIIII', TC.PROGRAM_VERSION, TC.PROGRAM_VULKAN, 0, 0, 0, 0, 0) + struct.pack('<I', len(block)) + block + b'\xaa\xbb\xcc\xdd'
prog_patched, prog_reads = TC.patch_program(prog)

print(json.dumps({{
    'cases': cases,
    'prog': prog.hex(),
    'prog_patched': prog_patched.hex() if prog_patched else '',
    'prog_reads': prog_reads,
}}))
"#,
        tools = tools.display(),
        tests_dir = tests_dir.display()
    );

    let out = Command::new("python").args(["-c", &py]).output().unwrap();
    assert!(
        out.status.success(),
        "python shader fixture failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();

    for c in data["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let spv = hex_to_bytes(c["spv"].as_str().unwrap());
        let py_enc = hex_to_bytes(c["enc"].as_str().unwrap());
        let py_patched = hex_to_bytes(c["patched"].as_str().unwrap());
        let py_reads = c["reads"].as_u64().unwrap() as usize;

        let rs_enc = smolv::encode(&spv).unwrap();
        assert_eq!(rs_enc, py_enc, "smolv encode mismatch on {name}");
        let rs_dec = smolv::decode(&rs_enc).unwrap();
        assert_eq!(rs_dec, spv, "smolv decode mismatch on {name}");

        let (rs_patched, rs_reads) = tiles_clamp::clamp_spirv(&spv).unwrap();
        assert_eq!(rs_reads, py_reads, "clamp reads mismatch on {name}");
        assert_eq!(rs_patched, py_patched, "clamp bytes mismatch on {name}");

        // Second pass must be a no-op.
        let (rs_patched2, rs_reads2) = tiles_clamp::clamp_spirv(&rs_patched).unwrap();
        assert_eq!(rs_reads2, 0, "second pass modified {name}");
        assert_eq!(rs_patched2, rs_patched);
    }

    let prog = hex_to_bytes(data["prog"].as_str().unwrap());
    let py_prog_patched = hex_to_bytes(data["prog_patched"].as_str().unwrap());
    let py_prog_reads = data["prog_reads"].as_u64().unwrap() as usize;

    let (rs_prog_patched, rs_prog_reads) = tiles_clamp::patch_program(&prog).unwrap();
    assert_eq!(rs_prog_reads, py_prog_reads);
    assert_eq!(rs_prog_patched.unwrap(), py_prog_patched);
}
