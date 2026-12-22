use retubed_patch::native::{self, NativeCtx};
use retubed_patch::{Diag, MockGate, SourceTree};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap()
}

#[derive(Serialize, Clone)]
struct PyDiag {
    rel: String,
    line: usize,
    col: usize,
    code: String,
    msg: String,
}

fn assert_ugate_patch_parity(
    patch_file: &str,
    order: &[&str],
    fixtures: &[(&str, &str)],
    rounds_diags: &[Vec<(&str, Vec<PyDiag>)>], // per round: [(asm, [diag])]
    extra_check_files: &[&str],
) {
    let root = repo_root();
    let patch_path = root.join("port").join("patches").join(patch_file);
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    fs::create_dir_all(&py_src).unwrap();
    fs::create_dir_all(&rs_src).unwrap();

    for (rel, body) in fixtures {
        let p1 = py_src.join(rel);
        let p2 = rs_src.join(rel);
        fs::create_dir_all(p1.parent().unwrap()).unwrap();
        fs::create_dir_all(p2.parent().unwrap()).unwrap();
        fs::write(&p1, body).unwrap();
        fs::write(&p2, body).unwrap();
    }

    let has_py = patch_path.is_file();
    if has_py {
        // Run real Python patch with fake ugate module & mocked PortT3/Library/Bee check.
        let plan_json = serde_json::to_string(rounds_diags).unwrap();
        let order_json = serde_json::to_string(order).unwrap();
        let driver = format!(
            r#"
import json, os, runpy, sys, types
src = os.environ['PORT_SRC']
order = json.loads({order_json:?})
rounds = json.loads({plan_json:?})
state = {{'idx': 0, 'pass': 0}}
fake = types.ModuleType('ugate')
fake.ORDER = list(order)
fake.dag_dir = lambda: src
def compile_asm(asm, out, dag, ok):
    if asm == order[0] and not ok:
        state['idx'] = state['pass']
        state['pass'] += 1
    rnd = rounds[state['idx']] if state['idx'] < len(rounds) else []
    errs = []
    for a, ds in rnd:
        if a == asm:
            for d in ds:
                fp = os.path.join(src, *d['rel'].split('/'))
                errs.append((fp, str(d['line']), str(d['col']), d['code'], d['msg']))
    return (1 if errs else 0), errs, []
fake.compile_asm = compile_asm
sys.modules['ugate'] = fake
real_isdir = os.path.isdir
bee = os.path.join('unity', 'PortT3', 'Library', 'Bee')
os.path.isdir = lambda p: True if os.path.normpath(os.fspath(p)).endswith(bee) else real_isdir(p)
patch = r'{patch_path}'
sys.path.insert(0, os.path.dirname(patch))
sys.argv = [patch]
runpy.run_path(patch, run_name='__main__')
"#,
            order_json = order_json,
            plan_json = plan_json,
            patch_path = patch_path.display()
        );
        let out = Command::new("python")
            .args(["-c", &driver])
            .env("PORT_SRC", &py_src)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "python {patch_file} failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Run Rust native patch with MockGate feeding identical diagnostics.
    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let rs_root = tree.root.clone();
    let rounds_owned: Vec<Vec<(String, Vec<PyDiag>)>> = rounds_diags
        .iter()
        .map(|r| {
            r.iter()
                .map(|(a, ds)| (a.to_string(), ds.clone()))
                .collect()
        })
        .collect();
    let mut round_cursor = 0usize;
    let first_asm = order[0].to_string();
    let mut gate = MockGate::new(
        order.iter().map(|s| s.to_string()).collect(),
        move |_t, _pass, asm| {
            let idx = round_cursor;
            if asm == order_last(&first_asm) {
                round_cursor += 1;
            }
            let mut diags: Vec<Diag> = Vec::new();
            if let Some(rnd) = rounds_owned.get(idx) {
                for (a, ds) in rnd {
                    if a == asm {
                        for d in ds {
                            let mut fp = rs_root.clone();
                            for seg in d.rel.split('/') {
                                fp.push(seg);
                            }
                            diags.push((
                                fp.to_string_lossy().into_owned(),
                                d.line,
                                d.col,
                                d.code.clone(),
                                d.msg.clone(),
                            ));
                        }
                    }
                }
            }
            let rc = if diags.is_empty() { 0 } else { 1 };
            (rc, diags)
        },
    );
    let entry = native::lookup_entry(patch_file).expect("registered");
    assert!(entry.needs_gate);
    let patches_dir = root.join("port").join("patches");
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: "v200599",
        keep_going: false,
        report_dir: None,
        derived_dir: None,
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: Some(&mut gate),
    };
    let (rc, _log) = (entry.func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0, "rust {patch_file} returned rc={rc}");
    tree.flush_dirty().unwrap();

    if !has_py {
        return;
    }

    let norm_eol = |b: Vec<u8>| -> Vec<u8> { b.into_iter().filter(|&x| x != b'\r').collect() };
    for (rel, _) in fixtures {
        let py_b = norm_eol(fs::read(py_src.join(rel)).unwrap());
        let rs_b = norm_eol(fs::read(rs_src.join(rel)).unwrap());
        assert_eq!(
            rs_b, py_b,
            "parity mismatch for {patch_file} on {rel}\nRS:\n{}\nPY:\n{}",
            String::from_utf8_lossy(&rs_b),
            String::from_utf8_lossy(&py_b)
        );
    }
    for rel in extra_check_files {
        let py_b = norm_eol(fs::read(py_src.join(rel)).unwrap());
        let rs_b = norm_eol(fs::read(rs_src.join(rel)).unwrap());
        assert_eq!(
            rs_b, py_b,
            "extra file mismatch for {patch_file} on {rel}\nRS:\n{}\nPY:\n{}",
            String::from_utf8_lossy(&rs_b),
            String::from_utf8_lossy(&py_b)
        );
    }
}

fn order_last(first: &str) -> &str {
    first
}

#[test]
fn ugate_parity_028_engine_overlays() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(NativeArray<int> arr, List<int> list) {\n",
        "\t\tvar p = arr.m_Buffer;\n",
        "\t\tvar sz = list._size;\n",
        "\t\tlist.AddWithResize(1);\n",
        "\t}\n",
        "}\n",
    );
    let col_buf = "\t\tvar p = arr.".len() + 1;
    let col_sz = "\t\tvar sz = list.".len() + 1;
    assert_ugate_patch_parity(
        "028_cg_engine_struct_overlays.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[
            vec![(
                "TestAsm",
                vec![
                    PyDiag {
                        rel: "TestAsm/C.cs".into(),
                        line: 3,
                        col: col_buf,
                        code: "CS0122".into(),
                        msg: "'NativeArray<int>.m_Buffer' is inaccessible due to its protection level".into(),
                    },
                    PyDiag {
                        rel: "TestAsm/C.cs".into(),
                        line: 4,
                        col: col_sz,
                        code: "CS1061".into(),
                        msg: "'List<int>' does not contain a definition for '_size'".into(),
                    },
                ],
            )],
            vec![],
        ],
        &["TestAsm/Footlong/PortCompat/PortRaw.cs"],
    );
}

#[test]
fn ugate_parity_029_register_struct_bits() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(Entity e, Entity dst) {\n",
        "\t\tdst.Index = (int)e;\n",
        "\t\tdst.Version = e >> 32;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "029_cg_register_struct_bits.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[
            vec![(
                "TestAsm",
                vec![PyDiag {
                    rel: "TestAsm/C.cs".into(),
                    line: 3,
                    col: 15,
                    code: "CS0030".into(),
                    msg: "Cannot convert type 'Unity.Entities.Entity' to 'int'".into(),
                }],
            )],
            vec![],
        ],
        &[],
    );
}

#[test]
fn ugate_parity_030_struct_init_and_time() {
    let fixture = concat!(
        "struct S {\n",
        "\treadonly int a;\n",
        "\tS(int a) {\n",
        "\t\tthis = new S\n",
        "\t\t{\n",
        "\t\t\ta = a\n",
        "\t\t};\n",
        "\t}\n",
        "\tvoid F(ref SystemState state, RaycastCommand cmd) {\n",
        "\t\tvar ps = cmd.CG_physicsScene_k__BackingField;\n",
        "\t\tvar t = state.Time;\n",
        "\t\tr.Item1 = q.Item1;\n",
        "\t\tr.Item2 = q.Item2;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "030_global_struct_init_and_api_moves.py",
        &["TestAsm"],
        &[("TestAsm/S.cs", fixture)],
        &[vec![(
            "TestAsm",
            vec![PyDiag {
                rel: "TestAsm/S.cs".into(),
                line: 10,
                col: 11,
                code: "CS0619".into(),
                msg: "'SystemState.Time' is obsolete".into(),
            }],
        )]],
        &[],
    );
}

#[test]
fn ugate_parity_032_shared_ctors_and_parens() {
    let fixture = concat!(
        "struct Q<T> {\n",
        "\tint _a;\n",
        "\tpublic Q(int a)\n",
        "\t{\n",
        "\t\t__Rewind.Note(\"shared\");\n",
        "\t}\n",
        "\tvoid F(int x, V y) {\n",
        "\t\tu.padding = 0;\n",
        "\t\tbool b = (x < y).val;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "032_global_shared_ctors_and_misc.py",
        &["TestAsm"],
        &[("TestAsm/Q.cs", fixture)],
        &[vec![(
            "TestAsm",
            vec![PyDiag {
                rel: "TestAsm/Q.cs".into(),
                line: 9,
                col: 12,
                code: "CS0019".into(),
                msg: "Operator '<' cannot be applied".into(),
            }],
        )]],
        &[],
    );
}

#[test]
fn ugate_parity_033_ijobentity() {
    let fixture = concat!(
        "[CompilerGenerated]\n",
        "public struct MyJob : IJobEntity, IJobChunk\n",
        "{\n",
        "\tstruct InternalCompilerQueryAndHandleData\n",
        "\t{\n",
        "\t\tpublic struct TypeHandle {}\n",
        "\t}\n",
        "\tprivate InternalCompilerQueryAndHandleData.TypeHandle __TypeHandle;\n",
        "\n",
        "\tpublic void Run()\n",
        "\t{\n",
        "\t}\n",
        "\tpublic void Execute(int i) {}\n",
        "}\n",
        "class Sys {\n",
        "\tvoid Schedule(MyJob job, InternalCompilerQueryAndHandleData.TypeHandle h) {\n",
        "\t\tjob.__TypeHandle = h;\n",
        "\t}\n",
        "}\n",
    );
    // After stripping in global pass, `job.__TypeHandle = h;` moves earlier; verify global strip + setter call parity with line 12 in post-strip tree.
    assert_ugate_patch_parity(
        "033_global_ijobentity_sourcegen.py",
        &["TestAsm"],
        &[("TestAsm/J.cs", fixture)],
        &[vec![(
            "TestAsm",
            vec![PyDiag {
                rel: "TestAsm/J.cs".into(),
                line: 13,
                col: 3,
                code: "CS0122".into(),
                msg: "'MyJob.__TypeHandle' is inaccessible due to its protection level".into(),
            }],
        )]],
        &[],
    );
}

#[test]
fn ugate_parity_035_readonly_struct_writes() {
    let fixture = concat!(
        "readonly struct Ev {\n",
        "\tpublic readonly int A;\n",
        "\tpublic readonly int B;\n",
        "\tpublic Ev(int a, int b) {\n",
        "\t\tA = a;\n",
        "\t\tB = b;\n",
        "\t}\n",
        "}\n",
        "class C {\n",
        "\tvoid F(Ev e) {\n",
        "\t\te.A = 1;\n",
        "\t\te.B = 2;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "035_cg_readonly_struct_field_writes.py",
        &["TestAsm"],
        &[("TestAsm/E.cs", fixture)],
        &[
            vec![(
                "TestAsm",
                vec![PyDiag {
                    rel: "TestAsm/E.cs".into(),
                    line: 11,
                    col: 3,
                    code: "CS0191".into(),
                    msg: "A readonly field cannot be assigned to".into(),
                }],
            )],
            vec![],
        ],
        &[],
    );
}

#[test]
fn ugate_parity_036_engine_statics_and_unsafe() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(Matrix4x4 m, Vector3 a, Vector3 b, Quaternion q) {\n",
        "\t\tvar v = Vector3.upVector;\n",
        "\t\tref var r = ref Vector3.zeroVector;\n",
        "\t\tm = Matrix4x4.Internal_TRS(in a, in q, in b);\n",
        "\t\tint* p = null;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "036_global_engine_statics_and_unsafe.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[vec![(
            "TestAsm",
            vec![PyDiag {
                rel: "TestAsm/C.cs".into(),
                line: 6,
                col: 3,
                code: "CS0214".into(),
                msg: "Pointers and fixed size buffers may only be used in an unsafe context".into(),
            }],
        )]],
        &[],
    );
}

#[test]
fn ugate_parity_054_single_field_reads() {
    let fixture = concat!(
        "class C {\n",
        "\tstruct Wrap\n",
        "\t{\n",
        "\t\tpublic bool flag;\n",
        "\t}\n",
        "\tbyte F(Wrap w) {\n",
        "\t\treturn (byte)w;\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "054_cg_single_field_struct_reads.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[
            vec![(
                "TestAsm",
                vec![PyDiag {
                    rel: "TestAsm/C.cs".into(),
                    line: 7,
                    col: 10,
                    code: "CS0030".into(),
                    msg: "Cannot convert type 'C.Wrap' to 'byte'".into(),
                }],
            )],
            vec![],
        ],
        &[],
    );
}

#[test]
fn ugate_parity_055_shared_generic_locals() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(List<string> xs) {\n",
        "\t\tList<object>.Enumerator e = (List<object>.Enumerator)xs.GetEnumerator();\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "055_cg_shared_generic_locals.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[vec![(
            "TestAsm",
            vec![PyDiag {
                rel: "TestAsm/C.cs".into(),
                line: 3,
                col: 31,
                code: "CS0030".into(),
                msg: "Cannot convert type 'System.Collections.Generic.List<string>.Enumerator' to 'System.Collections.Generic.List<object>.Enumerator'".into(),
            }],
        )]],
        &[],
    );
}

#[test]
fn ugate_parity_056_list_enumerator_copies() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(List<string> xs) {\n",
        "\t\tList<object>.Enumerator e = (List<object>.Enumerator)xs.GetEnumerator();\n",
        "\t}\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "056_cg_list_enumerator_copies.py",
        &["TestAsm"],
        &[("TestAsm/C.cs", fixture)],
        &[vec![]],
        &[],
    );
}

#[test]
fn ugate_parity_058_readonly_field_writes() {
    let fixture = concat!(
        "public readonly struct S\n",
        "{\n",
        "\tpublic readonly int val;\n",
        "\tvoid Set() { val = 1; }\n",
        "}\n",
    );
    assert_ugate_patch_parity(
        "058_cg_readonly_field_writes.py",
        &["TestAsm"],
        &[("TestAsm/S.cs", fixture)],
        &[
            vec![(
                "TestAsm",
                vec![PyDiag {
                    rel: "TestAsm/S.cs".into(),
                    line: 4,
                    col: 15,
                    code: "CS0191".into(),
                    msg: "A readonly field cannot be assigned to".into(),
                }],
            )],
            vec![],
        ],
        &[],
    );
}
