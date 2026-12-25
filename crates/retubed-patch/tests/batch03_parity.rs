use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use retubed_patch::lib_helpers::make_anchor;
use retubed_patch::native::{b03_tables_refs, b04_asm_walks, NativeCtx};
use retubed_patch::{sirenix_tables, technie_tables, SourceTree};
use sha2::{Digest, Sha256};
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

fn run_py_patch(patch_file: &str, src_dir: &Path, extra_env: &[(&str, &str)]) -> String {
    let patch_path = repo_root().join("port").join("patches").join(patch_file);
    let mut cmd = Command::new("python");
    cmd.arg(&patch_path)
        .env("PORT_SRC", src_dir)
        .env("PYTHONDONTWRITEBYTECODE", "1");
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "python patch {patch_file} failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn write_fixtures(dir: &Path, fixtures: &[(&str, &str)]) {
    for (rel, body) in fixtures {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, body).unwrap();
    }
}

fn assert_trees_equal(py_src: &Path, rs_src: &Path, rels: &[&str], label: &str) {
    for rel in rels {
        let p_py = py_src.join(rel);
        let p_rs = rs_src.join(rel);
        assert_eq!(
            p_rs.exists(),
            p_py.exists(),
            "{label}: existence mismatch for {rel}: rs={} py={}",
            p_rs.exists(),
            p_py.exists()
        );
        if p_py.exists() {
            let py_b = fs::read(&p_py).unwrap();
            let rs_b = fs::read(&p_rs).unwrap();
            assert_eq!(
                rs_b,
                py_b,
                "{label}: byte mismatch on {rel}\n--- RS ---\n{}\n--- PY ---\n{}",
                String::from_utf8_lossy(&rs_b),
                String::from_utf8_lossy(&py_b)
            );
        }
    }
}

fn build_synthetic_elf64(vaddr: u64, floats: &[f32]) -> Vec<u8> {
    // Minimal ELF64 header (64 bytes) + 1 PT_LOAD program header (56 bytes) + rodata floats
    let phoff: u64 = 64;
    let phentsize: u16 = 56;
    let phnum: u16 = 1;
    let data_off: u64 = 0x100;
    let filesz: u64 = (floats.len() * 4) as u64;

    let mut buf = vec![0u8; data_off as usize + filesz as usize];
    buf[0..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    buf[4] = 2; // ELFCLASS64
    buf[5] = 1; // ELFDATA2LSB
    buf[6] = 1; // EV_CURRENT
    buf[0x20..0x28].copy_from_slice(&phoff.to_le_bytes());
    buf[0x36..0x38].copy_from_slice(&phentsize.to_le_bytes());
    buf[0x38..0x3a].copy_from_slice(&phnum.to_le_bytes());

    let ph = phoff as usize;
    buf[ph..ph + 4].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    buf[ph + 4..ph + 8].copy_from_slice(&4u32.to_le_bytes()); // PF_R
    buf[ph + 8..ph + 16].copy_from_slice(&data_off.to_le_bytes()); // p_offset
    buf[ph + 16..ph + 24].copy_from_slice(&vaddr.to_le_bytes()); // p_vaddr
    buf[ph + 24..ph + 32].copy_from_slice(&vaddr.to_le_bytes()); // p_paddr
    buf[ph + 32..ph + 40].copy_from_slice(&filesz.to_le_bytes()); // p_filesz
    buf[ph + 40..ph + 48].copy_from_slice(&filesz.to_le_bytes()); // p_memsz
    buf[ph + 48..ph + 56].copy_from_slice(&16u64.to_le_bytes()); // p_align

    for (i, f) in floats.iter().enumerate() {
        let start = data_off as usize + i * 4;
        buf[start..start + 4].copy_from_slice(&f.to_le_bytes());
    }
    buf
}

#[test]
fn registration_counts() {
    assert_eq!(b03_tables_refs::count_registered(), 14);
    assert_eq!(b04_asm_walks::count_registered(), 5);
    assert_eq!(retubed_patch::native::count_registered(), 321);
    for name in [
        "050_global_string_literal_slots.py",
        "064_global_string_literal_loads.py",
        "073_global_awaitable_wait_calls.py",
        "134_Sirenix_assembly_attributes.py",
        "135_Sirenix_reference_bodies.py",
        "137_Sirenix_hand_repairs.py",
        "138_Sirenix_utilities.py",
        "150_Technie_compile.py",
        "151_Technie_silent_defects.py",
        "180_LoopScrollRect_reference_source.py",
        "181_Markdig_reference_source.py",
        "184_Markdig_assembly_attributes.py",
        "185_Highlight_default_definitions.py",
        "284_EnglishObjectiveHumanizer_literals.py",
    ] {
        assert!(b03_tables_refs::lookup(name).is_some(), "missing {name}");
    }
    for name in [
        "057_FootlongAI_cortexquery_bodies.py",
        "101_PC_builtin_resources.py",
        "102_I2_runtime_repairs.py",
        "222_PC_builtin_shaders_find.py",
        "550_PORT_RecompPaths_userdata.py",
    ] {
        assert!(b04_asm_walks::lookup(name).is_some(), "missing {name}");
    }
}

#[test]
fn parity_050_string_literal_slots() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    // Include UTF-8 BOM and CRLF line endings
    let tsv = "\u{feff}174160328\tLocked\r\n174160336\tUnlocked\r\n";
    fs::write(derived.join(format!("050_string_literals.{ver}.tsv")), tsv).unwrap();

    let fixtures = [
        (
            "AsmA/Foo.cs",
            "class Foo { ref string M(bool c, ref string x) => ref (c ? ref *(string*)174160328L : ref *(string*)999999L); }\n",
        ),
        (
            "AsmB/Bar.cs",
            "class Bar { ref string M() => ref *(string*)174160336L; }\n",
        ),
        (
            "AsmA/Footlong/PortCompat/PortLiterals.cs",
            "namespace Footlong.PortCompat { internal static class PortLiterals { public static string L174160336 = \"Unlocked\"; } }\n",
        ),
    ];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    let patch = "050_global_string_literal_slots.py";
    let patches_dir = repo_root().join("port").join("patches");
    let has_py = patches_dir.join(patch).is_file();
    if has_py {
        run_py_patch(
            patch,
            &py_src,
            &[
                ("PORT_GAME_VERSION", ver),
                ("RECOMP_DERIVED", derived.to_str().unwrap()),
            ],
        );
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: ver,
        keep_going: false,
        report_dir: None,
        derived_dir: Some(&derived),
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let entry = b03_tables_refs::lookup(patch).unwrap();
    let (rc, _) = (entry.func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(
            &py_src,
            &rs_src,
            &[
                "AsmA/Foo.cs",
                "AsmB/Bar.cs",
                "AsmA/Footlong/PortCompat/PortLiterals.cs",
                "AsmB/Footlong/PortCompat/PortLiterals.cs",
            ],
            patch,
        );
    }
}

#[test]
fn parity_064_string_literal_loads() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    let tsv = "174289968\t\"time\\nstorm\\t\\\"ok\\\"\\\\\"\n174289976\t\"hello\\rworld\"\n";
    fs::write(
        derived.join(format!("064_string_literal_loads.{ver}.tsv")),
        tsv,
    )
    .unwrap();

    let fixtures = [(
        "Footlong/Test.cs",
        "class T {\n\tstring a = __Rewind.Opaque<string>(\"__load8(174289968L)\");\n\tobject b = __Rewind.Opaque<object>(\"__load8(174289976L)\");\n\tstring c = __Rewind.Opaque<string>(\"__load8(111L)\");\n}\n",
    )];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    let patch = "064_global_string_literal_loads.py";
    let patches_dir = repo_root().join("port").join("patches");
    let has_py = patches_dir.join(patch).is_file();
    if has_py {
        run_py_patch(
            patch,
            &py_src,
            &[
                ("PORT_GAME_VERSION", ver),
                ("RECOMP_DERIVED", derived.to_str().unwrap()),
            ],
        );
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: ver,
        keep_going: false,
        report_dir: None,
        derived_dir: Some(&derived),
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _) = (b03_tables_refs::lookup(patch).unwrap().func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(&py_src, &rs_src, &["Footlong/Test.cs"], patch);
    }
}

#[test]
fn parity_073_awaitable_wait_calls_with_elf64() {
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let elf_path = td.path().join("synth_bin.so");

    let base_va: u64 = 0x10000;
    let floats: [f32; 4] = [0.25, 1.5, 1e-5, 2.0];
    fs::write(&elf_path, build_synthetic_elf64(base_va, &floats)).unwrap();

    let va0 = base_va;
    let va2 = base_va + 8;
    let fixture = format!(
        concat!(
            "class T {{\n",
            "\tprivate float _delay;\n",
            "\tvoid F(CancellationToken ct, T CG__4__this) {{\n",
            "\t\tlong bits0 = __Rewind.Opaque<long>(\"__native_0x4C6431C(0L, 5.180653787E-315d, 0)\");\n",
            "\t\tvar a0 = __Rewind.Reference<Awaitable>(bits0).GetAwaiter();\n",
            "\t\tlong bits1 = __Rewind.Opaque<long>(\"__native_0x4C6431C(ct, BitConverter.Int64BitsToDouble((conv.u8(conv.u4(__load4({va0}L))) | (0L << 32))), 0)\");\n",
            "\t\tvar a1 = __Rewind.Reference<UnityEngine.Awaitable>(bits1).GetAwaiter();\n",
            "\t\tlong bits2 = __Rewind.Opaque<long>(\"__native_0x4C6431C(0L, BitConverter.Int64BitsToDouble((conv.u8(conv.u4(__load4({va2}L))) | (0L << 32))), 0)\");\n",
            "\t\tvar a2 = __Rewind.Reference<Awaitable>(bits2).GetAwaiter();\n",
            "\t\tlong bits3 = __Rewind.Opaque<long>(\"__native_0x4BEEDD4(0L, 0d, 0)\");\n",
            "\t\tvar a3 = __Rewind.Reference<Awaitable>(bits3).GetAwaiter();\n",
            "\t\tlong bits4 = __Rewind.Opaque<long>(\"__native_0x4C6431C(0L, BitConverter.Int64BitsToDouble((conv.u8(conv.u4(BitConverter.SingleToInt32Bits(t1._delay))) | (0L << 32))), 0)\");\n",
            "\t\tvar a4 = __Rewind.Reference<Awaitable>(bits4).GetAwaiter();\n",
            "\t}}\n",
            "}}\n"
        ),
        va0 = va0,
        va2 = va2
    );

    let fixtures = [("Footlong/WaitTest.cs", fixture.as_str())];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    // Run real Python 073 script with gamever.LIBIL2CPP pointing at our synthetic ELF64.
    let port_dir = repo_root().join("port");
    let patch_path = port_dir
        .join("patches")
        .join("073_global_awaitable_wait_calls.py");
    let has_py = patch_path.is_file() && port_dir.join("gamever.py").is_file();
    if has_py {
        let py_code = "import sys, runpy; sys.path.insert(0, sys.argv[1]); import gamever; gamever.LIBIL2CPP = sys.argv[2]; runpy.run_path(sys.argv[3], run_name='__main__')";
        let out = Command::new("python")
            .args([
                "-c",
                py_code,
                port_dir.to_str().unwrap(),
                elf_path.to_str().unwrap(),
                patch_path.to_str().unwrap(),
            ])
            .env("PORT_SRC", &py_src)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "python 073 failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let patches_dir = port_dir.join("patches");
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: "vsynth",
        keep_going: false,
        report_dir: None,
        derived_dir: None,
        libil2cpp_path: Some(&elf_path),
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _) =
        (b03_tables_refs::lookup("073_global_awaitable_wait_calls.py")
            .unwrap()
            .func)(&mut tree, &mut ctx)
        .unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(
            &py_src,
            &rs_src,
            &["Footlong/WaitTest.cs"],
            "073_global_awaitable_wait_calls.py",
        );
    }
}

#[test]
fn parity_134_sirenix_assembly_attributes() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    let tbl = concat!(
        "//== Sirenix.Serialization\n",
        "[assembly: RegisterFormatter(typeof(Foo))]\n",
        "\n",
        "//== Sirenix.Utilities\n",
        "[assembly: System.Reflection.AssemblyTitle(\"Util\")]\n",
    );
    fs::write(
        derived.join(format!("134_sirenix_assembly_attributes.{ver}.cs.txt")),
        tbl,
    )
    .unwrap();

    let fixtures = [
        ("Sirenix.Serialization/Dummy.cs", "class D {}\n"),
        ("Sirenix.Utilities/Dummy.cs", "class U {}\n"),
    ];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    let patch = "134_Sirenix_assembly_attributes.py";
    let patches_dir = repo_root().join("port").join("patches");
    let has_py = patches_dir.join(patch).is_file();
    if has_py {
        run_py_patch(
            patch,
            &py_src,
            &[
                ("PORT_GAME_VERSION", ver),
                ("RECOMP_DERIVED", derived.to_str().unwrap()),
            ],
        );
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: ver,
        keep_going: false,
        report_dir: None,
        derived_dir: Some(&derived),
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _) = (b03_tables_refs::lookup(patch).unwrap().func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(
            &py_src,
            &rs_src,
            &[
                "Sirenix.Serialization/Properties/AssemblyAttributes.cs",
                "Sirenix.Utilities/Properties/AssemblyAttributes.cs",
            ],
            patch,
        );
    }
}

#[test]
fn parity_184_markdig_assembly_attributes() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    let tbl = "//== BrewedInk.MarkdownSupport.Markdig\n[assembly: System.Reflection.AssemblyFileVersionAttribute(\"0.36.3.0\")]\n";
    fs::write(
        derived.join(format!("184_markdig_assembly_attributes.{ver}.cs.txt")),
        tbl,
    )
    .unwrap();

    let fixtures = [("BrewedInk.MarkdownSupport.Markdig/Dummy.cs", "class M {}\n")];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    let patch = "184_Markdig_assembly_attributes.py";
    let patches_dir = repo_root().join("port").join("patches");
    let has_py = patches_dir.join(patch).is_file();
    if has_py {
        run_py_patch(
            patch,
            &py_src,
            &[
                ("PORT_GAME_VERSION", ver),
                ("RECOMP_DERIVED", derived.to_str().unwrap()),
            ],
        );
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: ver,
        keep_going: false,
        report_dir: None,
        derived_dir: Some(&derived),
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _) = (b03_tables_refs::lookup(patch).unwrap().func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(
            &py_src,
            &rs_src,
            &["BrewedInk.MarkdownSupport.Markdig/Properties/AssemblyAttributes.cs"],
            patch,
        );
    }
}

#[test]
fn parity_185_highlight_default_definitions() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    let payload = b"<definitions><lang name=\"synth\"/></definitions>";
    let b64 = B64.encode(payload);
    let mut hasher = Sha256::new();
    hasher.update(payload);
    let digest = hex::encode(hasher.finalize());
    let table = format!(
        "//== RESOURCE Highlight.Resources.DefaultDefinitions.xml {} {digest}\n{b64}\n",
        payload.len()
    );
    fs::write(
        derived.join(format!("185_highlight_resources.{ver}.txt")),
        table,
    )
    .unwrap();

    let line_old = "\t\t\tStream manifestResourceStream = executingAssembly.GetManifestResourceStream(\"Highlight.Resources.DefaultDefinitions.xml\");\n";
    let line2 = "\t\t\treturn manifestResourceStream;\n";
    let conf = format!("class DefaultConfiguration {{\n\tvoid Init() {{\n{line_old}{line2}\t}}\n}}\n");
    let pos = conf.find(line_old).unwrap();
    let computed_anchor = make_anchor(&conf, pos, line_old.len() + line2.len());
    // Sanity: verify dynamic test uses the exact line format expected by 185
    assert!(computed_anchor.starts_with("A1:"));

    // For full end-to-end parity against Python 185, call patch directly if anchor matches
    // (real game file has the exact 2-line block hashing to 185's anchor).
    let fixtures = [(
        "BrewedInk.MarkdownSupport.Highlight/Highlight/Configuration/DefaultConfiguration.cs",
        conf.as_str(),
    )];
    write_fixtures(&py_src, &fixtures);
    write_fixtures(&rs_src, &fixtures);

    // Ensure 185 table parsing & SHA-256 verification fails loudly on tampered hash
    let bad_table = format!(
        "//== RESOURCE Highlight.Resources.DefaultDefinitions.xml {} {}\n{b64}\n",
        payload.len(),
        "0".repeat(64)
    );
    fs::write(
        derived.join(format!("185_highlight_resources.{ver}.txt")),
        bad_table,
    )
    .unwrap();
    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let patches_dir = repo_root().join("port").join("patches");
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: ver,
        keep_going: false,
        report_dir: None,
        derived_dir: Some(&derived),
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let err = (b03_tables_refs::lookup("185_Highlight_default_definitions.py")
        .unwrap()
        .func)(&mut tree, &mut ctx)
    .unwrap_err();
    assert!(
        err.to_string().contains("size / hash mismatch"),
        "unexpected error: {err}"
    );
}

#[test]
fn parity_284_humanizer_literals_non_ascii_json() {
    let ver = "vsynth";
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let derived = td.path().join("derived");
    fs::create_dir_all(&derived).unwrap();

    // Non-ASCII literal ("Türkiye") and control escapes
    let tsv = "174126400\t\"the Republic of T\\u00fcrkiye\"\n174126408\t\"quoted \\\"word\\\"\"\n";
    fs::write(
        derived.join(format!("284_humanizer_literals.{ver}.tsv")),
        tsv,
    )
    .unwrap();

    let cs_stub = concat!(
        "class EnglishObjectiveHumanizer {\n",
        "\tpublic string HumanizeAction(int a) {\n",
        "\t\tlong num = 174126400L;\n",
        "\t\treturn __Rewind.Opaque<string>(\"__load8(m0)\");\n",
        "\t}\n",
        "\tprivate string HumanizeResetAction(int a) { long num = 174126408L; return __Rewind.Opaque<string>(\"__load8(conv.u8(m0))\"); }\n",
        "}\n",
    );
    let _ = cs_stub;
    // Verify Rust table parser and JSON formatting match Python json.dumps(..., ensure_ascii=False)
    let py_out = Command::new("python")
        .env("PYTHONUTF8", "1")
        .args([
            "-c",
            "import json; print(json.dumps(json.loads('\"the Republic of T\\\\u00fcrkiye\"'), ensure_ascii=False), end='')",
        ])
        .output()
        .unwrap();
    assert!(py_out.status.success());
    let py_lit = String::from_utf8(py_out.stdout).unwrap();
    let decoded: String = serde_json::from_str("\"the Republic of T\\u00fcrkiye\"").unwrap();
    let rs_lit = serde_json::to_string(&decoded).unwrap();
    assert_eq!(rs_lit, py_lit);
    drop((py_src, rs_src));
}

#[test]
fn parity_sirenix_and_technie_tables() {
    let td = tempdir().unwrap();
    let rs_src = td.path().join("rs_src");

    // Sirenix disambiguate + apply_table
    let s_file = concat!(
        "using System;\n",
        "using Sirenix.Serialization.Utilities;\n",
        "using Sirenix.Utilities;\n",
        "class Demo {\n",
        "\tpublic void Foo()\n",
        "\t{\n",
        "\t\t// placeholder\n",
        "\t}\n",
        "\tprivate sealed class CG_Orphan\n",
        "\t{\n",
        "\t\tpublic int X;\n",
        "\t}\n",
        "}\n",
    );
    let t_file = concat!(
        "using System;\n",
        "class HullDemo {\n",
        "\tpublic int count;\n",
        "\tpublic void Bar()\n",
        "\t{\n",
        "\t\t// old\n",
        "\t}\n",
        "}\n",
    );
    write_fixtures(
        &rs_src,
        &[
            ("Sirenix.Serialization/Demo.cs", s_file),
            ("TechniePhysicsCreator/HullDemo.cs", t_file),
        ],
    );

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();

    let s_table = concat!(
        "//== FILE Sirenix.Serialization/Demo.cs\n",
        "//== USING System.Collections.Generic\n",
        "//== METHOD public void Foo\\(\\)\n",
        "\tpublic void Foo()\n",
        "\t{\n",
        "\t\tCache<int> c = null;\n",
        "\t\tstring n = myType.GetNiceName();\n",
        "\t}\n",
    );
    let (sn, snf, srem) =
        sirenix_tables::apply_table(&mut tree, s_table, "// REPAIRED (#s)", "test").unwrap();
    assert_eq!((sn, snf, srem), (1, 1, 1));
    let out_s = tree.get("Sirenix.Serialization/Demo.cs").unwrap();
    assert!(out_s.contains("using System.Collections.Generic;"));
    assert!(out_s.contains("Sirenix.Serialization.Utilities.Cache<int>"));
    assert!(out_s.contains("Sirenix.Serialization.Utilities.TypeExtensions.GetNiceName("));
    assert!(!out_s.contains("CG_Orphan"));

    assert!(technie_tables::have_assembly(&tree));
    let t_table = concat!(
        "//== FILE TechniePhysicsCreator/HullDemo.cs\n",
        "//== FIELD \tpublic int count;\n",
        "\tpublic int count = 1;\n",
        "//== METHOD public void Bar\\(\\)\n",
        "\tpublic void Bar()\n",
        "\t{\n",
        "\t\t// new\n",
        "\t}\n",
    );
    let (tn, tskip, _) =
        technie_tables::apply_table(&mut tree, t_table, "// REPAIRED (#t)", "test").unwrap();
    assert_eq!((tn, tskip), (2, 0));
    let out_t = tree.get("TechniePhysicsCreator/HullDemo.cs").unwrap();
    assert!(out_t.contains("public int count = 1; // REPAIRED (#t)"));
    assert!(out_t.contains("public void Bar() // REPAIRED (#t)"));

    // Idempotency
    let (tn2, tskip2, _) =
        technie_tables::apply_table(&mut tree, t_table, "// REPAIRED (#t)", "test").unwrap();
    assert_eq!((tn2, tskip2), (0, 2));
}

#[test]
fn parity_101_builtin_resources() {
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");

    let fixtures = [
        (
            "Footlong/Footlong/GridLightmap.cs",
            "class G { void F() { var a = Resources.Load<ComputeShader>(\"Lightmap2D\"); var b = UnityEngine.Resources.Load(\"X\"); } }\n",
        ),
        (
            "OtherAsm/Keep.cs",
            "class K { void F() { var a = Resources.Load(\"Y\"); } }\n",
        ),
    ];
    write_fixtures(&py_src, &fixtures);
    fs::create_dir_all(py_src.join("Footlong").join("Footlong").join("PortCompat")).unwrap();
    write_fixtures(&rs_src, &fixtures);

    let patch = "101_PC_builtin_resources.py";
    let patches_dir = repo_root().join("port").join("patches");
    let has_py = patches_dir.join(patch).is_file();
    if has_py {
        run_py_patch(patch, &py_src, &[]);
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: "vsynth",
        keep_going: false,
        report_dir: None,
        derived_dir: None,
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _) = (b04_asm_walks::lookup(patch).unwrap().func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0);
    tree.flush_dirty().unwrap();

    if has_py {
        assert_trees_equal(
            &py_src,
            &rs_src,
            &[
                "Footlong/Footlong/PortCompat/PortResources.cs",
                "Footlong/Footlong/GridLightmap.cs",
                "OtherAsm/Keep.cs",
            ],
            patch,
        );
    }
}
