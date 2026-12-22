use retubed_patch::native::{self, b01_global_early, NativeCtx};
use retubed_patch::SourceTree;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;
use walkdir::WalkDir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap()
}

fn collect_rel_files(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let rel = entry
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel);
        }
    }
    out
}

fn assert_b01_parity(
    patch_file: &str,
    fixtures: &[(&str, &str)],
    extra_patches_files: &[(&str, &str)],
    reports: &[&str],
) {
    let root = repo_root();
    let patch_path = root.join("port").join("patches").join(patch_file);
    let td = tempdir().unwrap();
    let py_src = td.path().join("py_src");
    let rs_src = td.path().join("rs_src");
    let py_reports = td.path().join("py_reports");
    let rs_reports = td.path().join("rs_reports");
    let rs_patches = td.path().join("rs_patches");
    fs::create_dir_all(&py_src).unwrap();
    fs::create_dir_all(&rs_src).unwrap();
    fs::create_dir_all(&py_reports).unwrap();
    fs::create_dir_all(&rs_reports).unwrap();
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
        let mut cmd = Command::new("python");
        cmd.arg(&patch_path)
            .env("PORT_SRC", &py_src)
            .env("PORT_REPORTS", &py_reports)
            .env("PORT_GAME_VERSION", "v200599")
            .env("PYTHONDONTWRITEBYTECODE", "1");
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "python patch {patch_file} failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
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
        game_version: "v200599",
        keep_going: false,
        report_dir: Some(&rs_reports),
        derived_dir: None,
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _log) = nfn(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0, "native patch {patch_file} returned rc={rc}");
    tree.flush_dirty().unwrap();

    if !has_py {
        return;
    }

    // Verify exact same file set (catches adds & deletes as well as edits)
    let py_files = collect_rel_files(&py_src);
    let rs_files = collect_rel_files(&rs_src);
    assert_eq!(
        rs_files, py_files,
        "file set mismatch for {patch_file}\nRS: {rs_files:?}\nPY: {py_files:?}"
    );

    for rel in &py_files {
        let mut py_b = fs::read(py_src.join(rel)).unwrap();
        let rs_b = fs::read(rs_src.join(rel)).unwrap();
        // Python's 027 opens Port.InternalsVisibleTo.cs without newline='', yielding CRLF on Windows.
        if rel.ends_with("/Port.InternalsVisibleTo.cs") {
            py_b = String::from_utf8(py_b)
                .unwrap()
                .replace("\r\n", "\n")
                .into_bytes();
        }
        assert_eq!(
            rs_b,
            py_b,
            "parity mismatch for {patch_file} on {rel}\nRS:\n{}\nPY:\n{}",
            String::from_utf8_lossy(&rs_b),
            String::from_utf8_lossy(&py_b)
        );
    }

    for rep in reports {
        let py_r = fs::read_to_string(py_reports.join(rep))
            .unwrap()
            .replace("\r\n", "\n")
            .replace('\\', "/");
        let rs_r = fs::read_to_string(rs_reports.join(rep))
            .unwrap()
            .replace("\r\n", "\n")
            .replace('\\', "/");
        assert_eq!(
            rs_r, py_r,
            "report mismatch for {patch_file} on {rep}\nRS:\n{rs_r}\nPY:\n{py_r}"
        );
    }
}

#[test]
fn batch01_registers_all_18() {
    assert_eq!(b01_global_early::count_registered(), 18);
    let names = [
        "007_global_lost_this_and_localfunc_access.py",
        "008_global_undo_burst_codegen.py",
        "009_global_fold_inlined_list_add.py",
        "011_global_unity_math_internals.py",
        "012_global_ref_locals_to_engine_statics.py",
        "021_global_entities_sourcegen.py",
        "023_global_raycasthit_copies.py",
        "024_global_shared_generic_calls.py",
        "027_global_widen_inlined_members.py",
        "034_global_entities_accessor_copies.py",
        "037_global_generic_context_and_lambdas.py",
        "038_ContentDefinitions_async_and_iterators.py",
        "039_global_shared_generic_awaiters.py",
        "040_global_ref_local_scope.py",
        "041_global_constrained_dispose.py",
        "042_global_catch_landing_pads.py",
        "046_global_rewind_placeholders_cleanup.py",
        "047_global_lookup_fieldwise_init.py",
    ];
    for n in names {
        assert!(b01_global_early::lookup(n).is_some(), "missing {n}");
        assert!(native::lookup(n).is_some(), "not routed: {n}");
    }
}

#[test]
fn parity_007_lost_this_and_localfunc_access() {
    let base = "class Base { public void Ping() {} }\n";
    let child = concat!(
        "class Child : Base\n",
        "{\n",
        "\tinternal static void CG_Outer_g__Inner_1_0() {}\n",
        "\tpublic void Run()\n",
        "\t{\n",
        "\t\t((Base)null).Ping();\n",
        "\t\tthis.Ping();\n",
        "\t\t((Child)null).Other();\n",
        "\t}\n",
        "\tpublic void Other() {}\n",
        "\tstruct CG_SM_d__1\n",
        "\t{\n",
        "\t\tpublic Child CG__4__this;\n",
        "\t\tpublic void MoveNext()\n",
        "\t\t{\n",
        "\t\t\t__Rewind.Reference<Base>(flag ? 1 : 0).Ping();\n",
        "\t\t}\n",
        "\t}\n",
        "\tpublic static void Stat()\n",
        "\t{\n",
        "\t\t((Child)null).Other();\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "007_global_lost_this_and_localfunc_access.py",
        &[("A/Base.cs", base), ("A/Child.cs", child)],
        &[],
        &["007_unresolved.txt", "007_inferred.txt"],
    );
}

#[test]
fn parity_008_undo_burst_codegen() {
    let src = concat!(
        "class M\n",
        "{\n",
        "\t[MonoPInvokeCallback(typeof(Foo_AABBCCDD_PostfixBurstDelegate))]\n",
        "\tpublic static int Foo(int x)\n",
        "\t{\n",
        "\t\treturn Foo_AABBCCDD_BurstDirectCall.Invoke(x);\n",
        "\t}\n",
        "\tpublic unsafe static int Foo_BurstManaged(int x)\n",
        "\t{\n",
        "\t\treturn x + 1;\n",
        "\t}\n",
        "\tpublic class Foo_AABBCCDD_BurstDirectCall\n",
        "\t{\n",
        "\t\tpublic static int Invoke(int x) { return x; }\n",
        "\t}\n",
        "\tpublic delegate int Foo_AABBCCDD_PostfixBurstDelegate(int x);\n",
        "\tint Caller() { return Foo_AABBCCDD_BurstDirectCall.Invoke(3); }\n",
        "}\n",
    );
    assert_b01_parity(
        "008_global_undo_burst_codegen.py",
        &[
            ("A/M.cs", src),
            ("A/__JobReflectionRegistrationOutput__12345.cs", "class J {}\n"),
            ("A/_BurstDirectCallInitializer.cs", "class B {}\n"),
        ],
        &[],
        &[],
    );
}

#[test]
fn parity_009_fold_inlined_list_add() {
    let src = concat!(
        "class C {\n",
        "\tvoid F(List<int> list, int v) {\n",
        "\t\tlist._version++;\n",
        "\t\tint[] items = list._items;\n",
        "\t\tint size = list._size;\n",
        "\t\tif ((uint)items.Length > (uint)size) {\n",
        "\t\t\tlist._size = size + 1;\n",
        "\t\t\titems[size] = v;\n",
        "\t\t} else {\n",
        "\t\t\tlist.AddWithResize(v);\n",
        "\t\t}\n",
        "\t\tif ((uint)__Rewind.Opaque<int>(\"len\") > (uint)size) {\n",
        "\t\t\t__Rewind.Effect(\"__store4(a)\");\n",
        "\t\t\t__Rewind.Effect(\"__store8(b)\");\n",
        "\t\t} else {\n",
        "\t\t\tlist.AddWithResize(v);\n",
        "\t\t}\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "009_global_fold_inlined_list_add.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_011_unity_math_internals() {
    let src = concat!(
        "class C {\n",
        "\tvoid F(Quaternion a, Quaternion b, float t, Vector3 axis, Vector3 rad, out Vector3 oAxis, out float oRad) {\n",
        "\t\tvar u = Vector3.upVector;\n",
        "\t\tvar s = Quaternion.Internal_Slerp(in ILSpyHelper_AsRefReadOnly(a), in b, t);\n",
        "\t\tvar e1 = Quaternion.Internal_FromEulerRad(new Vector3((float)System.Math.PI / 180f * 45f, 0f, (float)System.Math.PI));\n",
        "\t\tvar e2 = Quaternion.Internal_FromEulerRad(in rad);\n",
        "\t\tQuaternion.Internal_ToAxisAngleRad(in a, out oAxis, out oRad);\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "011_global_unity_math_internals.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_012_ref_locals_to_engine_statics() {
    let src = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\tref float z = ref __Rewind.Unset<float>.Value;\n",
        "\t\tz = ref Vector3.upVector.z;\n",
        "\t\tfloat y = z + Vector3.zeroVector.y;\n",
        "\t\tvar q = Quaternion.identityQuaternion;\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "012_global_ref_locals_to_engine_statics.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_021_entities_sourcegen() {
    let src = concat!(
        "[CompilerGenerated]\n",
        "public struct MySys : ISystem, ISystemCompilerGenerated\n",
        "{\n",
        "\tinternal static unsafe void __codegen__OnCreate(IntPtr self, IntPtr state)\n",
        "\t{\n",
        "\t}\n",
        "\tpublic void OnCreateForCompiler(ref SystemState state)\n",
        "\t{\n",
        "\t}\n",
        "\tpublic void OnCreate(ref SystemState state)\n",
        "\t{\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "021_global_entities_sourcegen.py",
        &[("A/MySys.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_023_raycasthit_copies() {
    let src = concat!(
        "class C {\n",
        "\tvoid F(ref RaycastHit dst, RaycastHit src) {\n",
        "\t\tdst.point = src.point;\n",
        "\t\tdst.normal = src.normal;\n",
        "\t\tdst.m_FaceID = src.m_FaceID;\n",
        "\t\tdst.distance = src.distance;\n",
        "\t\tdst.m_UV = src.m_UV;\n",
        "\t\tdst.m_Collider = src.colliderEntityId;\n",
        "\t\tdst.point = default;\n",
        "\t\tdst.normal = Vector3.zero;\n",
        "\t\tdst.m_FaceID = 0;\n",
        "\t\tdst.distance = 0f;\n",
        "\t\tdst.m_UV = Vector2.zero;\n",
        "\t\tdst.m_Collider = default;\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "023_global_raycasthit_copies.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_024_shared_generic_calls() {
    let src = concat!(
        "class C\n",
        "{\n",
        "\tpublic T Get<T>(out T comp)\n",
        "\t{\n",
        "\t\t__Rewind.Note(\"which instantiation of Foo.TryGet is called was not recovered (its code is shared by every instantiation over classes)\");\n",
        "\t\tif (__Rewind.Opaque<long>(\"__rgctx()\") == 0L)\n",
        "\t\t{\n",
        "\t\t}\n",
        "\t\treturn (T)this.TryGet<object>(out System.Runtime.CompilerServices.Unsafe.As<T, object>(ref comp));\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "024_global_shared_generic_calls.py",
        &[("A/C.cs", src)],
        &[],
        &["024_skipped.txt"],
    );
}

#[test]
fn parity_027_widen_inlined_members() {
    let src = concat!(
        "class AIThinkCallback\n",
        "{\n",
        "\tprivate int _onThink;\n",
        "}\n",
        "class AmbientParticleVolume\n",
        "{\n",
        "\tprotected float priority;\n",
        "}\n",
    );
    assert_b01_parity(
        "027_global_widen_inlined_members.py",
        &[("Footlong/Widget.cs", src), ("Footlong.Damage/D.cs", "class D {}\n")],
        &[],
        &["027_missing.txt"],
    );
}

#[test]
fn parity_034_entities_accessor_copies() {
    let src = concat!(
        "class C {\n",
        "\tunsafe void F(BufferAccessor<int> acc, DynamicBuffer<int> buf, EnabledMask m, RefRO<int> r, Bounds b, Vector3 p) {\n",
        "\t\tbyte* bp = acc.m_BasePointer;\n",
        "\t\tint ln = acc.m_Length;\n",
        "\t\tint st = acc.m_Stride;\n",
        "\t\tvar x = new BufferAccessor<int>(bp, ln, st, acc.m_InternalCapacity);\n",
        "\t\tBufferHeader* bh = buf.m_Buffer;\n",
        "\t\tvar y = new DynamicBuffer<int>(bh, buf.m_InternalCapacity);\n",
        "\t\tulong* ep = m.EnableBit.m_Ptr;\n",
        "\t\tint* ec = m.m_PtrChunkDisabledCount;\n",
        "\t\tvar z = new EnabledMask(new SafeBitRef(ep, m.EnableBit.m_OffsetInBits), ec);\n",
        "\t\tref int v = ref r.ValueRO;\n",
        "\t\tbool ok = b.Internal_Contains(in ILSpyHelper_AsRefReadOnly(p));\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "034_global_entities_accessor_copies.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_037_generic_context_and_lambdas() {
    let root = repo_root();
    let real_item_filter = root
        .join("port")
        .join("src")
        .join("Footlong.Content.Definitions")
        .join("Footlong")
        .join("Content")
        .join("ItemFilter.cs");
    if !real_item_filter.exists() {
        // Real ItemFilter.cs not unpacked; verify registration only
        assert!(native::lookup("037_global_generic_context_and_lambdas.py").is_some());
        return;
    }
    let item_filter_body = fs::read_to_string(&real_item_filter).unwrap();
    let global_fx = concat!(
        "class G\n",
        "{\n",
        "\tpublic Type GetT<T>()\n",
        "\t{\n",
        "\t\tRuntimeTypeHandle h = default;\n",
        "\t\th.value = (nint)__Rewind.Opaque<long>(\"__load8(m0)\");\n",
        "\t\tExternalReference<Room> a = default;\n",
        "\t\tExternalReference<object> b = default;\n",
        "\t\t__Rewind.Reference<Action>(c)..ctor((object)this, (IntPtr)(nint)__ldftn(G.Helper));\n",
        "\t\tvar d = __Rewind.Reference<Action>(c);\n",
        "\t\treturn Type.GetTypeFromHandle(h);\n",
        "\t}\n",
        "\tvoid Helper() {}\n",
        "}\n",
    );
    assert_b01_parity(
        "037_global_generic_context_and_lambdas.py",
        &[
            (
                "Footlong.Content.Definitions/Footlong/Content/ItemFilter.cs",
                &item_filter_body,
            ),
            ("A/G.cs", global_fx),
        ],
        &[],
        &[],
    );
}

#[test]
fn parity_038_content_defs_async_and_iterators() {
    let pie = concat!(
        "class ProjectileImpactEffectDef {\n",
        "\tprivate struct CG_WaitForAllPrefabsAsync_d__53 : IAsyncStateMachine {\n",
        "\t\tpublic void MoveNext() {}\n",
        "\t}\n",
        "\t[AsyncStateMachine(typeof(CG_WaitForAllPrefabsAsync_d__53))]\n",
        "\tpublic Awaitable WaitForAllPrefabsAsync()\n",
        "\t{\n",
        "\t\treturn null;\n",
        "\t}\n",
        "}\n",
    );
    let spw = concat!(
        "class ShaderPrewarmDef {\n",
        "\tprivate struct CG_WaitForWarmupAsync_d__4 : IAsyncStateMachine {\n",
        "\t\tpublic void MoveNext() {}\n",
        "\t}\n",
        "\t[AsyncStateMachine(typeof(CG_WaitForWarmupAsync_d__4))]\n",
        "\tpublic static Awaitable WaitForWarmupAsync()\n",
        "\t{\n",
        "\t\treturn null;\n",
        "\t}\n",
        "}\n",
    );
    let iter = concat!(
        "class It {\n",
        "\tIEnumerator Get() {\n",
        "\t\treturn System.Collections.Generic.IEnumerable<int>.GetEnumerator();\n",
        "\t}\n",
        "\tvoid Clone() {\n",
        "\t\tvar x = new CG_Items_d__1<int>();\n",
        "\t\tx.CG__1__state = 0;\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "038_ContentDefinitions_async_and_iterators.py",
        &[
            (
                "Footlong.Content.Definitions/Footlong/Content/ProjectileImpactEffectDef.cs",
                pie,
            ),
            (
                "Footlong.Content.Definitions/Footlong/Content/ShaderPrewarmDef.cs",
                spw,
            ),
            ("A/It.cs", iter),
        ],
        &[],
        &[],
    );
}

#[test]
fn parity_039_shared_generic_awaiters() {
    let src = concat!(
        "class C\n",
        "{\n",
        "\tpublic void MoveNext()\n",
        "\t{\n",
        "\t\tAwaitable<GameObject> g = default;\n",
        "\t\tAwaitable<object> o = default;\n",
        "\t\ta1._coroutine = (Awaitable<GameObject>)(object)a2._coroutine;\n",
        "\t\tb1._awaitable = b2._awaitable;\n",
        "\t\tb1._op = b2._op;\n",
        "\t\tbuilder.AwaitUnsafeOnCompleted(ref *(Awaitable<GameObject>.Awaiter*)(&a1), ref this);\n",
        "\t\t((Awaitable<GameObject>.Awaiter*)(&aw))->GetResult();\n",
        "\t\tAwaitable<object>.Awaiter aw = default;\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "039_global_shared_generic_awaiters.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_040_ref_local_scope() {
    let src = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\tref MyStruct r = ref __Rewind.Unset<MyStruct>.Value;\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "040_global_ref_local_scope.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_041_constrained_dispose() {
    let src = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\t((IDisposable)e/*cast due to constrained. prefix*/).Dispose();\n",
        "\t\t((System.IDisposable)this.e/*cast due to constrained. prefix*/).Dispose();\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "041_global_constrained_dispose.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}

#[test]
fn parity_042_catch_landing_pads() {
    let src = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\tException ex2 = null;\n",
        "\t\twhile (true)\n",
        "\t\t{\n",
        "\t\t\ttry\n",
        "\t\t\t{\n",
        "\t\t\t\tif (en.MoveNext())\n",
        "\t\t\t\t{\n",
        "\t\t\t\t\tWork(en.Current);\n",
        "\t\t\t\t\tcontinue;\n",
        "\t\t\t\t}\n",
        "\t\t\t}\n",
        "\t\t\tcatch (Exception ex)\n",
        "\t\t\t{\n",
        "\t\t\t\ten.Dispose();\n",
        "\t\t\t\tif (ex == null) { goto END; }\n",
        "\t\t\t\tex2 = ex;\n",
        "\t\t\t\tbreak;\n",
        "\t\t\t}\n",
        "\t\t\ten.Dispose();\n",
        "\t\t\tgoto END;\n",
        "\t\t\tEND:\n",
        "\t\t\treturn;\n",
        "\t\t}\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "042_global_catch_landing_pads.py",
        &[("A/C.cs", src)],
        &[],
        &["042_manual.txt"],
    );
}

#[test]
fn parity_046_rewind_placeholders_cleanup() {
    let src = concat!(
        "using Unity.Burst;\n",
        "class C {\n",
        "\tNativeList<int> items;\n",
        "\tvoid F() {\n",
        "\t\tif (__Rewind.Opaque<long>(\"__rgctx()\") != 0L || __Rewind.Opaque<long>(\"__rgctx()\") == 0L) { }\n",
        "\t\tint n = __Rewind.Opaque<int>(\"__load4((__struct_bits(this.items) + 8L))\");\n",
        "\t}\n",
        "}\n",
    );
    let rw = "internal static class __Rewind { internal static T Opaque<T>(string w) { return default; } }\n";
    assert_b01_parity(
        "046_global_rewind_placeholders_cleanup.py",
        &[("A/C.cs", src), ("A/__Rewind.cs", rw)],
        &[],
        &[],
    );
}

#[test]
fn parity_047_lookup_fieldwise_init() {
    let src = concat!(
        "class C {\n",
        "\tvoid F() {\n",
        "\t\tvar a = __TypeHandle.__Foo_ComponentLookup.m_Access;\n",
        "\t\tvar b = __TypeHandle.__Foo_ComponentLookup.m_Cache;\n",
        "\t\tjob.FooLookup.m_Access = a;\n",
        "\t\tjob.FooLookup.m_Cache = b;\n",
        "\t\tSchedule();\n",
        "\t}\n",
        "}\n",
    );
    assert_b01_parity(
        "047_global_lookup_fieldwise_init.py",
        &[("A/C.cs", src)],
        &[],
        &[],
    );
}
