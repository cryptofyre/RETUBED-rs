use retubed_formats::{smolv, tiles_clamp};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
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
    let py = format!(
        r#"
import json, struct, sys, types
sys.path.insert(0, r'{tools}')
if 'lz4.block' not in sys.modules:
    lz4_mod = types.ModuleType('lz4')
    lz4_blk = types.ModuleType('lz4.block')
    lz4_mod.block = lz4_blk
    sys.modules['lz4'] = lz4_mod
    sys.modules['lz4.block'] = lz4_blk
import smolv, tiles_clamp as TC

def ins(op, *args):
    return struct.pack('<' + 'I' * (1 + len(args)), ((1 + len(args)) << 16) | op, *args)

def vertex_module(stage=0, length=1024, clamped=False, with_glsl=False, index_type='int'):
    # Minimal valid SPIR-V module exercising tiles_clamp uniform float4[1024] indexing.
    t_void, t_fn, t_float, t_vec4, t_int, t_uint = 1, 2, 3, 4, 5, 6
    t_arr, t_block, t_ptr_b, t_ptr_e, t_var, t_main = 7, 8, 9, 10, 11, 12
    c_len, c_zero, c_1023, t_gl = 13, 14, 15, 16
    c_idx, idx_val, ac, loaded = 17, 18, 19, 20
    words = [0x07230203, 0x00010000, 0, 32, 0]
    body = [ins(17, 1)]
    if with_glsl:
        name = b'GLSL.std.450\x00'
        name += b'\x00' * ((-len(name)) % 4)
        body.append(ins(11, t_gl, *struct.unpack(f'<{{len(name)//4}}I', name)))
    body += [
        ins(14, 0, 1),
        ins(15, stage, t_main, 0),
        ins(71, t_arr, 6, 16),
        ins(71, t_block, 2),
        ins(72, t_block, 0, 35, 0),
        ins(71, t_var, 34, 0),
        ins(71, t_var, 33, 0),
        ins(19, t_void),
        ins(33, t_fn, t_void),
        ins(22, t_float, 32),
        ins(23, t_vec4, t_float, 4),
        ins(21, t_int, 32, 1),
        ins(21, t_uint, 32, 0),
        ins(43, t_uint, c_len, length),
        ins(43, t_int, c_zero, 0),
        ins(43, t_int, c_1023, 1023),
        ins(43, t_int if index_type == 'int' else t_uint, c_idx, 5),
        ins(28, t_arr, t_vec4, c_len),
        ins(30, t_block, t_arr),
        ins(32, t_ptr_b, 2, t_block),
        ins(32, t_ptr_e, 2, t_vec4),
        ins(59, t_ptr_b, t_var, 2),
        ins(54, t_void, t_main, 0, t_fn),
        ins(248, 25),
    ]
    if clamped and with_glsl:
        body.append(ins(12, t_uint, idx_val, t_gl, 39, c_idx, c_1023))
    else:
        body.append(ins(205, t_int if index_type == 'int' else t_uint, idx_val, c_idx))
    body += [
        ins(65, t_ptr_e, ac, t_var, c_zero, idx_val),
        ins(61, t_vec4, loaded, ac),
        ins(253),
        ins(56),
    ]
    return struct.pack('<5I', *words) + b''.join(body)

cases = []
for name, spv in [
    ('v_int', vertex_module(stage=0, length=1024, clamped=False, with_glsl=False, index_type='int')),
    ('v_uint', vertex_module(stage=0, length=1024, clamped=False, with_glsl=True, index_type='uint')),
    ('v_clamped', vertex_module(stage=0, length=1024, clamped=True, with_glsl=True, index_type='int')),
    ('frag', vertex_module(stage=4, length=1024, clamped=False, with_glsl=False, index_type='int')),
    ('other_len', vertex_module(stage=0, length=512, clamped=False, with_glsl=False, index_type='int')),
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
st0 = smolv.encode(vertex_module(stage=0, length=1024, clamped=False, with_glsl=False, index_type='int'))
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
        tools = tools.display()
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
