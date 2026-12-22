use retubed_patch::native::{self, NativeCtx};
use retubed_patch::py_worker::PyWorker;
use retubed_patch::SourceTree;
use std::collections::BTreeMap;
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

fn run_py_patch(patch_path: &Path, src_dir: &Path, extra_env: &[(&str, &str)]) {
    let mut cmd = Command::new("python");
    cmd.arg(patch_path)
        .env("PORT_SRC", src_dir)
        .env("PYTHONDONTWRITEBYTECODE", "1");
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "python patch {} failed:\n{}\n{}",
        patch_path.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn assert_patch_parity(
    patch_file: &str,
    fixtures: &[(&str, &str)],
    game_version: &str,
    extra_patches_files: &[(&str, &str)],
) {
    let root = repo_root();
    let patch_path = root.join("port").join("patches").join(patch_file);
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let rs_patches = td.path().join("rs_patches");
    fs::create_dir_all(&py_src).unwrap();
    fs::create_dir_all(&rs_src).unwrap();
    fs::create_dir_all(&rs_patches).unwrap();

    for (rel, body) in fixtures {
        let p1 = py_src.join(rel);
        let p2 = rs_src.join(rel);
        fs::create_dir_all(p1.parent().unwrap()).unwrap();
        fs::create_dir_all(p2.parent().unwrap()).unwrap();
        fs::write(&p1, body).unwrap();
        fs::write(&p2, body).unwrap();
    }
    for (fname, body) in extra_patches_files {
        fs::write(rs_patches.join(fname), body).unwrap();
    }

    let has_py = patch_path.is_file();
    if has_py {
        run_py_patch(&patch_path, &py_src, &[("PORT_GAME_VERSION", game_version)]);
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let patches_dir = if extra_patches_files.is_empty() {
        root.join("port").join("patches")
    } else {
        rs_patches
    };
    let nfn = native::lookup(patch_file).expect("native patch registered");
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version,
        keep_going: false,
        report_dir: None,
        derived_dir: None,
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _out) = nfn(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0, "native patch {patch_file} returned rc={rc}");
    tree.flush_dirty().unwrap();

    if !has_py {
        return;
    }

    for (rel, _) in fixtures {
        let py_b = fs::read(py_src.join(rel)).unwrap();
        let rs_b = fs::read(rs_src.join(rel)).unwrap();
        assert_eq!(
            rs_b,
            py_b,
            "parity mismatch for {patch_file} on {rel}\nRS:\n{}\nPY:\n{}",
            String::from_utf8_lossy(&rs_b),
            String::from_utf8_lossy(&py_b)
        );
    }
}

#[test]
fn parity_000_build_map() {
    // Test legacy no-op path
    assert_patch_parity(
        "000_global_build_map.py",
        &[(
            "A/Test.cs",
            "class T { void F() { __native_0xDEADBEEF(); long x = 199999999L; } }\n",
        )],
        "v200551",
        &[],
    );
}

#[test]
fn parity_000_build_map_renumbers_v200599() {
    let root = repo_root();
    let bm = fs::read_to_string(root.join("port").join("patches").join("000_build_map.v200599.tsv")).unwrap();
    let first_native = bm.lines().find(|l| l.starts_with("native\t")).unwrap();
    let parts_n: Vec<&str> = first_native.split('\t').collect();
    let first_slot = bm.lines().find(|l| l.starts_with("slot\t")).unwrap();
    let parts_s: Vec<&str> = first_slot.split('\t').collect();
    let slot_hex = format!("{:X}", parts_s[1].parse::<u64>().unwrap());
    let fixture = format!(
        "class T {{\n\tvoid F() {{\n\t\t__native_0x{}();\n\t\tlong a = {}L;\n\t\t// note 0x{} and 0x{}\n\t\t__native_0xDEADBEEF();\n\t}}\n}}\n",
        parts_n[1], parts_s[1], parts_n[1], slot_hex
    );
    assert_patch_parity(
        "000_global_build_map.py",
        &[("A/Map.cs", &fixture)],
        "v200599",
        &[],
    );
}

#[test]
fn parity_004_awaitable() {
    let fixture = concat!(
        "struct CG_Foo_d__1 : IAsyncStateMachine {\n",
        "\tpublic Awaitable.AwaitableAsyncMethodBuilder CG__t__builder;\n",
        "\tvoid MoveNext() {\n",
        "\t\ttry {\n",
        "\t\t\t__Rewind.Effect(\"__native_0x4BDFB20(&this.<>t__builder, 0)\");\n",
        "\t\t}\n",
        "\t\tcatch (Exception) {\n",
        "\t\t\t__Rewind.Effect(\"__native_0x4BDFA50(&this.<>t__builder, 0d, e1)\");\n",
        "\t\t}\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("004_global_awaitable_builder_completion.py", &[("A/M.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_005_split_ctor() {
    let fixture = concat!(
        "class C {\n",
        "\tC() {\n",
        "\t\tbase..ctor();\n",
        "\t\t((MonoBehaviour)this)..ctor();\n",
        "\t\tFoo f = (Foo)FormatterServices.GetUninitializedObject(typeof(Foo));\n",
        "\t\tf..ctor(1, 2);\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("005_global_split_constructor_calls.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_006_inlined_engine() {
    let fixture = concat!(
        "class C {\n",
        "\tProfilerMarker m;\n",
        "\tvoid F(Awaitable.Awaiter a) {\n",
        "\t\tif (a._awaited != null) {}\n",
        "\t\tif (a._awaited == null) {}\n",
        "\t\tProfilerMarker tmp = default;\n",
        "\t\ttmp.m_Ptr = ProfilerUnsafeUtility.CreateMarker(\"Test\", 1, MarkerFlags.Default, 0);\n",
        "\t\tm = tmp;\n",
        "\t\tvar m2 = new ProfilerMarker { m_Ptr = ProfilerUnsafeUtility.CreateMarker(\"T2\", 1, MarkerFlags.Default, 0) };\n",
        "\t}\n",
        "\tstruct CG_Run_d__1 : IAsyncStateMachine {\n",
        "\t\tpublic int CG__1__state;\n",
        "\t\tpublic Awaitable.AwaitableAsyncMethodBuilder<int> CG__t__builder;\n",
        "\t\tpublic C CG__4__this;\n",
        "\t\tpublic int x;\n",
        "\t\tpublic void MoveNext() {}\n",
        "\t}\n",
        "\t[AsyncStateMachine(typeof(CG_Run_d__1))]\n",
        "\tAwaitable<int> Run(int x)\n",
        "\t{\n",
        "\t\tvar b = _stateMachineBox;\n",
        "\t\treturn null;\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("006_global_inlined_engine_internals.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_010_external_ref() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(ExternalReference<Room> src) {\n",
        "\t\tExternalReference<object> tmp = new ExternalReference<object>(src.RefId, src._moduleName, src._objectPath, (object)src._cachedAsset);\n",
        "\t\tUse((ExternalReference<Room>)tmp);\n",
        "\t\tUse2(new ExternalReference<object>(src.RefId, src._moduleName, src._objectPath, (object)src._cachedAsset));\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("010_global_externalreference_copies.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_013_struct_ptr() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F(MyStruct s, long addr) {\n",
        "\t\tvar a = ((EventReference*)(nint)s.Press)->Guid.Data1;\n",
        "\t\tvar b = ((EventReference*)(nint)addr)->Guid.Data1;\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("013_global_struct_value_as_pointer.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_019_debug_alias() {
    let fixture = concat!(
        "using System.Diagnostics;\n",
        "using UnityEngine;\n",
        "class C { void F() { Debug.Log(\"hi\"); } }\n",
    );
    assert_patch_parity("019_global_debug_alias.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_022_unmanaged() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F<T, U>(NativeList<T> a, NativeArray<U> b) where T : struct where U : struct {}\n",
        "\tunsafe void G<P>(P* p) where P : struct {}\n",
        "}\n",
    );
    assert_patch_parity("022_global_unmanaged_constraint.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn parity_082_method_init() {
    let fixture = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\tif (__Rewind.Opaque<byte>(\"__load1(174290376L)\") == 0)\n",
        "\t\t{\n",
        "\t\t\t__Rewind.Effect(\"__store1(174290376L, 1)\");\n",
        "\t\t}\n",
        "\t\tbyte b = __Rewind.Opaque<byte>(\"__load1(174290999L)\");\n",
        "\t\t__Rewind.Effect(\"__store1(174290999L, 1)\");\n",
        "\t}\n",
        "}\n",
    );
    assert_patch_parity("082_global_method_init_flags.py", &[("A/C.cs", fixture)], "v200599", &[]);
}

#[test]
fn handedits_apply_with_anchor() {
    use retubed_patch::handedits::apply_to_tree;
    use retubed_patch::lib_helpers::make_anchor;

    let td = tempdir().unwrap();
    let src = td.path().join("src");
    fs::create_dir_all(src.join("A")).unwrap();
    let orig = "class A {\n\tint x = 1;\n\tint y = 2;\n}\n";
    fs::write(src.join("A").join("A.cs"), orig).unwrap();

    let pos = orig.find("\tint x = 1;\n").unwrap();
    let anc = make_anchor(orig, pos, "\tint x = 1;\n".len());
    let patch_txt = format!(
        "### FILE: A/A.cs\n<<<<<<< OLD-ANCHOR {anc}\n=======\n\tint x = 42;\n>>>>>>> NEW\n"
    );
    let pfile = td.path().join("edits.txt");
    fs::write(&pfile, patch_txt).unwrap();

    let mut tree = SourceTree::load_from_disk(&src).unwrap();
    let (rc, _) = apply_to_tree(&mut tree, &pfile, "test", false, None).unwrap();
    assert_eq!(rc, 0);
    assert_eq!(
        tree.get("A/A.cs").unwrap(),
        "class A {\n\tint x = 42;\n\tint y = 2;\n}\n"
    );

    // Re-running is idempotent
    let (rc2, out2) = apply_to_tree(&mut tree, &pfile, "test", false, None).unwrap();
    assert_eq!(rc2, 0);
    assert!(out2.contains("1 already present"));
}

#[test]
fn py_worker_runs_multiple_patches_and_keeps_shim() {
    let root = repo_root();
    let td = tempdir().unwrap();
    let port = td.path().join("port");
    let patches = port.join("patches");
    fs::create_dir_all(&patches).unwrap();
    fs::write(
        port.join("gamever.py"),
        "VERSION='v0'\nLIBIL2CPP='x'\nMETADATA='y'\nREWIND_OUT='z'\nGAME_BIN='w'\n",
    )
    .unwrap();
    let p1 = patches.join("001_a.py");
    let p2 = patches.join("002_b.py");
    fs::write(&p1, "import sys, ugate, json\nprint(json.dumps(['p1', len(ugate.ORDER)]))\n").unwrap();
    fs::write(&p2, "import sys\nprint('p2 ok')\nraise SystemExit(0)\n").unwrap();

    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("RECOMP_UGATE".into(), "shim".into());
    env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
    env.insert("PORT_SRC".into(), td.path().to_string_lossy().into_owned());

    let worker_script = retubed_core::util::runtime_dir(&root).join("recomplib").join("patch_worker.py");
    let mut w = PyWorker::spawn("python", &worker_script, &port, &root, &env).unwrap();
    let (rc1, out1) = w.run_patch(&p1).unwrap();
    assert_eq!(rc1, 0, "p1 stderr/out: {out1}");
    assert!(out1.contains("16"), "expected 16 guided assemblies, got: {out1}");

    let (rc2, out2) = w.run_patch(&p2).unwrap();
    assert_eq!(rc2, 0, "p2 stderr/out: {out2}");
    assert!(out2.contains("p2 ok"));

    w.shutdown().unwrap();
}
