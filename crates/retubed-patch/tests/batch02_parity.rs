use retubed_patch::native::{b02_global_late, NativeCtx};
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

fn run_py_patch(patch_path: &Path, src_dir: &Path) {
    let out = Command::new("python")
        .arg(patch_path)
        .env("PORT_SRC", src_dir)
        .env("PORT_GAME_VERSION", "v200599")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "python patch {} failed:\n{}\n{}",
        patch_path.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn collect_cs_files(root: &Path) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.ends_with(".cs") {
            set.insert(rel);
        }
    }
    set
}

fn assert_b02_parity(patch_file: &str, fixtures: &[(&str, &str)]) {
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
        run_py_patch(&patch_path, &py_src);
    }

    let mut tree = SourceTree::load_from_disk(&rs_src).unwrap();
    let patches_dir = root.join("port").join("patches");
    let entry = b02_global_late::lookup(patch_file).expect("batch02 patch registered");
    let mut ctx = NativeCtx {
        patches_dir: &patches_dir,
        game_version: "v200599",
        keep_going: false,
        report_dir: None,
        derived_dir: None,
        libil2cpp_path: None,
        rewrite_pcvr: false,
        gate: None,
    };
    let (rc, _out) = (entry.func)(&mut tree, &mut ctx).unwrap();
    assert_eq!(rc, 0, "native patch {patch_file} returned rc={rc}");
    tree.flush_dirty().unwrap();

    if !has_py {
        return;
    }

    let py_files = collect_cs_files(&py_src);
    let rs_files = collect_cs_files(&rs_src);
    assert_eq!(
        rs_files, py_files,
        "file set mismatch for {patch_file}\nRS: {rs_files:?}\nPY: {py_files:?}"
    );

    for rel in py_files {
        let py_b = fs::read(py_src.join(&rel)).unwrap();
        let rs_b = fs::read(rs_src.join(&rel)).unwrap();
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
fn b02_count_registered() {
    assert_eq!(b02_global_late::count_registered(), 26);
}

#[test]
fn parity_051_shared_generic_pointer_calls() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tList<object>.Enumerator e = default;\n",
        "\t\t((List<Foo>.Enumerator*)(&e))->MoveNext();\n",
        "\t\tUse(ref *(List<Foo>.Enumerator*)(&e));\n",
        "\t\tList<Bar>.Enumerator e2 = default;\n",
        "\t\t((List<Bar>.Enumerator*)(&e2))->MoveNext();\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "051_global_shared_generic_pointer_calls.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_052_object_new_ctor_splits() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tFoo f = (Foo)FormatterServices.GetUninitializedObject(typeof(Foo));\n",
        "\t\tf.x = 1;\n",
        "\t\t((Base)f)..ctor(10, 20);\n",
        "\t\tlong h = __Rewind.Opaque<long>(\"__ObjectNew(0x10)\");\n",
        "\t\t__Rewind.Reference<Bar>(h)..ctor(3);\n",
        "\t\tlong h2 = 0L;\n",
        "\t\th2 = h;\n",
        "\t\t__Rewind.Reference<Bar>(h2).Run();\n",
        "\t\t__Rewind.Reference<object>(h).ToString();\n",
        "\t\th = 0L;\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "052_global_object_new_ctor_splits.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_060_footlong_one_offs_1() {
    let global = concat!(
        "class C\n",
        "{\n",
        "\tvoid F(string text, ref char r, int n)\n",
        "\t{\n",
        "\t\tReadOnlySpan<char> sp = default;\n",
        "\t\tSpan<char> sp2 = default;\n",
        "\t\tref char p = ref text.GetRawStringData();\n",
        "\t\tsp._pointer._value = (nint)System.Runtime.CompilerServices.Unsafe.AsPointer(ref r);\n",
        "\t\tsp._length = n;\n",
        "\t\tsp2._pointer._value = (nint)System.Runtime.CompilerServices.Unsafe.AsPointer(ref r);\n",
        "\t\tsp2._length = n;\n",
        "\t\ta._awaitable = b._awaitable;\n",
        "\t\ta._op = (MyOp)(object)b._op;\n",
        "\t}\n",
        "}\n",
    );
    let slot = "class W { bool F() { return Footlong.IWearableMenuSlot.Occupied; } bool IWearableMenuSlot.Occupied => false; }\n";
    let mag = "class M { Quaternion F(Quaternion a, Quaternion b, float t) => ((QuaternionTweenableVariable)null).Lerp(a, b, t); }\n";
    let car = "class S { Vector2 F() => sr.m_Velocity; }\n";
    let rb = "class R { void F() { __Rewind.Reference<FirearmModule>(Get(1)).PlaySound(2); } }\n";
    assert_b02_parity(
        "060_Footlong_one_offs_1.py",
        &[
            ("AsmA/C.cs", global),
            ("Footlong/Footlong/WearableMenuSlot.cs", slot),
            ("Footlong/Footlong/MagazinePalming.cs", mag),
            ("Footlong/Footlong/SharedUI/CarouselScrollRect.cs", car),
            ("Footlong/Footlong/FirearmModules/RollingBlock.cs", rb),
        ],
    );
}

#[test]
fn parity_061_inlined_math_round() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F(double x)\n",
        "\t{\n",
        "\t\tdouble num1 = x;\n",
        "\t\tdouble num2 = System.Math.Truncate(num1);\n",
        "\t\tHit slot = (Hit)num2;\n",
        "\t\tdouble num3 = ((!double.IsInfinity(num1)) ? (num1 - num2) : (0.0 / num1));\n",
        "\t\tdouble num4;\n",
        "\t\tif (!(0 <= x))\n",
        "\t\t{\n",
        "\t\t\tif (num3 == -0.5)\n",
        "\t\t\t{\n",
        "\t\t\t\tgoto IL_0099;\n",
        "\t\t\t}\n",
        "\t\t\tnum4 = System.Math.Ceiling(x - 0.5);\n",
        "\t\t}\n",
        "\t\telse\n",
        "\t\t{\n",
        "\t\t\tif (num3 == 0.5)\n",
        "\t\t\t{\n",
        "\t\t\t\tgoto IL_0099;\n",
        "\t\t\t}\n",
        "\t\t\tnum4 = System.Math.Floor(x + 0.5);\n",
        "\t\t}\n",
        "\t\tIL_0099:\n",
        "\t\tdouble z = BitConverter.Int64BitsToDouble((long)num2);\n",
        "\t\tgoto IL_00AA;\n",
        "\t\tIL_00AA:\n",
        "\t\tUse(num4);\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("061_global_inlined_math_round.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_062_ldftn_register_stores() {
    let fixture = "\t\tnum5 = (nint)__ldftn(Foo.MoveNext);\n\t\tnum6 = (nint)__ldftn(Bar.Run);\n";
    assert_b02_parity(
        "062_global_ldftn_register_stores.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_063_finisher_ctor_type() {
    // Without the original preimage line matching the anchor hash, both Python and Rust leave the file untouched.
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tSortedMap<XSortMap> finisher = default;\n",
        "\t\tfinisher = new SortedBy(order);\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("063_global_finisher_ctor_type.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_065_burst_exception_registers() {
    let fixture = concat!(
        "[BurstCompile]\n",
        "public struct MyJob\n",
        "{\n",
        "\tpublic void Execute()\n",
        "\t{\n",
        "\t\tException ex2;\n",
        "\t\tex2 = null;\n",
        "\t\tif (ex2 == null)\n",
        "\t\t{\n",
        "\t\t\treturn;\n",
        "\t\t}\n",
        "\t\tthrow ex2;\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("065_burst_exception_registers.py", &[("AsmA/J.cs", fixture)]);
}

#[test]
fn parity_066_audio_try_get_event() {
    // Without the original preimage line matching the anchor hash, both Python and Rust leave the file untouched.
    let fixture = "class A { bool F() { return FMODUnity.RuntimeManager.TryGetEventDescription(r, out d); } }\n";
    assert_b02_parity(
        "066_global_fmod_try_get_event_description.py",
        &[("AsmA/A.cs", fixture)],
    );
}

#[test]
fn parity_067_explicit_isystem_oncreate_setup() {
    let call = "__PortOnCreateForCompiler(ref state); // REPAIRED (port/REPAIRS.md #021): recovered generator set-up, was OnCreateForCompiler";
    let fixture = format!(
        "struct Sys : ISystem\n{{\n\tpublic void OnCreate(ref SystemState state)\n\t{{\n\t\t{call}\n\t}}\n\n\tvoid ISystem.OnCreate(ref SystemState state)\n\t{{\n\t\tDoInit();\n\t}}\n}}\n"
    );
    assert_b02_parity(
        "067_explicit_isystem_oncreate_setup.py",
        &[("AsmA/Sys.cs", &fixture)],
    );
}

#[test]
fn parity_070_list_view_runtime_offsets() {
    let fixture = concat!(
        "namespace Footlong.PortCompat\n",
        "{\n",
        "\tinternal static class PortRaw_A\n",
        "\t{\n",
        "\t\t// BCL collections (Unity's Mono corlib field lists, old comment)\n",
        "\t\tpublic sealed class ListRaw<T>\n",
        "\t\t{\n",
        "\t\t\tpublic T[] _items;\n",
        "\t\t\tpublic int _size;\n",
        "\t\t\tpublic int _version;\n",
        "\t\t}\n",
        "\t\tpublic static ListRaw<T> Of<T>(System.Collections.Generic.List<T> x) => Unsafe.As<ListRaw<T>>(x);\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "070_global_list_view_runtime_offsets.py",
        &[("AsmA/PortCompat/PortRaw.cs", fixture)],
    );
}

#[test]
fn parity_071_ife_enumerator_state_copy() {
    let fixture = concat!(
        "struct S\n",
        "{\n",
        "\tstruct Enumerator\n",
        "\t{\n",
        "\t\tprivate InternalEntityQueryEnumerator _entityQueryEnumerator;\n",
        "\t\tprivate TypeHandle _typeHandle;\n",
        "\t\tprivate int _endEntityIndex;\n",
        "\t}\n",
        "\tvoid OnUpdate()\n",
        "\t{\n",
        "\t\tIFE_123_0.Enumerator e = new IFE_123_0.Enumerator(q);\n",
        "\t\t__Rewind.Effect(\"__Memcpy(__frame(), __frame(), 64L)\");\n",
        "\t\tenumq.MoveNextEntityRange(out var chunk);\n",
        "\t\trc = th.Resolve(chunk);\n",
        "\t\tint nxt = idx + 1;\n",
        "\t\tend = entityEndIndex;\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "071_global_ife_enumerator_state_copy.py",
        &[
            ("AsmA/S.cs", fixture),
            (
                "Footlong.Ballistics/Footlong/Ballistics/GatherAllNewEvents.cs",
                "class G {}\n",
            ),
        ],
    );
}

#[test]
fn parity_075_null_receiver_self_calls() {
    let fixture = concat!(
        "class Player\n",
        "{\n",
        "\tpublic void Foo()\n",
        "\t{\n",
        "\t\t((Player)null).Bar();\n",
        "\t\t__Rewind.Opaque<Player>(\"__klass()\").Baz();\n",
        "\t\t((Other)null).Qux();\n",
        "\t}\n",
        "\tpublic static void Stat()\n",
        "\t{\n",
        "\t\t((Player)null).Bar();\n",
        "\t}\n",
        "\tclass Nested\n",
        "\t{\n",
        "\t\tpublic Player CG__4__this;\n",
        "\t\tpublic void MoveNext()\n",
        "\t\t{\n",
        "\t\t\t((Player)null).Bar();\n",
        "\t\t}\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("075_global_null_receiver_self_calls.py", &[("AsmA/P.cs", fixture)]);
}

#[test]
fn parity_076_hashmap_enumerator_frame_refs() {
    let fixture = "bool ok = MoveNextSearch(ref *(int*)(__Rewind.Opaque<long>(\"__frame()\") | 0xCL), ref myEnum.m_Enumerator.m_NextIndex, out *(int*)(__Rewind.Opaque<long>(\"__frame()\") | 8L));\n";
    assert_b02_parity(
        "076_global_hashmap_enumerator_frame_refs.py",
        &[("AsmA/H.cs", fixture)],
    );
}

#[test]
fn parity_078_rgctx_preambles() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tif (__Rewind.Opaque<long>(\"__rgctx()\") == 0L)\n",
        "\t\t{\n",
        "\t\t\tlong num1 = __Rewind.Opaque<long>(\"__rgctx()\");\n",
        "\t\t}\n",
        "\t\telse\n",
        "\t\t{\n",
        "\t\t\tlong num2 = __Rewind.Opaque<long>(\"__rgctx()\");\n",
        "\t\t}\n",
        "\t\tKeepMe();\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("078_global_rgctx_preambles.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_080_struct_return_default() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tpublic Pose MakePose()\n",
        "\t{\n",
        "\t\tPose p = new Pose(1, 2);\n",
        "\t\treturn default;\n",
        "\t}\n",
        "\tpublic Pose MakePose2()\n",
        "\t{\n",
        "\t\tPose p = default;\n",
        "\t\tp = new Pose(3, 4);\n",
        "\t\treturn default;\n",
        "\t}\n",
        "\tpublic int Wrong()\n",
        "\t{\n",
        "\t\tPose p = new Pose(1, 2);\n",
        "\t\treturn default;\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("080_global_struct_return_default.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_081_query_element_locals() {
    let fixture = concat!(
        "class S\n",
        "{\n",
        "\t\tvoid OnUpdate()\n",
        "\t\t{\n",
        "\t\t\tRefRO<Foo> item = default;\n",
        "\t\t\tRefRO<Foo> roLocal = default;\n",
        "\t\t\tresolvedChunk.Get(index).Deconstruct(out item);\n",
        "\t\t\tUse(roLocal.ValueRO);\n",
        "\t\t}\n",
        "}\n",
    );
    assert_b02_parity("081_global_query_element_locals.py", &[("AsmA/S.cs", fixture)]);
}

#[test]
fn parity_083_audio_guid_data4() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tdst.Guid.Data1 = src.Guid.Data1;\n",
        "\t\tdst.Guid.Data4 = (int)((uint)tmp >> 32);\n",
        "\t\tint d1 = other.Guid.Data1;\n",
        "\t\tdst2.Guid.Data1 = d1;\n",
        "\t\tdst2.Guid.Data4 = (int)((uint)tmp2 >> 32);\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("083_global_fmod_guid_data4.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_084_frame_zero_stores() {
    let fixture = "\t\t__Rewind.Effect(\"__store8(__frame(), 0L)\");\n\t\tKeep();\n";
    assert_b02_parity("084_global_frame_zero_stores.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_085_interface_dispatch_calls() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F()\n",
        "\t{\n",
        "\t\tIEnumerator<int> en = list.GetEnumerator();\n",
        "\t\tlong a = __Rewind.Opaque<long>(\"__load8(__undefined())\");\n",
        "\t\tlong b = __Rewind.Opaque<long>(\"__call_indirect(t1, t2, __load8((__undefined() + 8L)), en)\");\n",
        "\t\tif (((int)b & 1) != 0) {}\n",
        "\t\tIList<string> lst = GetList();\n",
        "\t\tlong c = __Rewind.Opaque<long>(\"__load8(__undefined())\");\n",
        "\t\tlong d = __Rewind.Opaque<long>(\"__call_indirect(t1, t2, __load8((__undefined() + 8L)), lst)\");\n",
        "\t\tif (i < (int)d) {}\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "085_global_interface_dispatch_calls.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_086_nullable_has_value() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F(int? seed, float? opt)\n",
        "\t{\n",
        "\t\tif ((__Rewind.Opaque<long>(\"__struct_bits(seed)\") & 0xFFL) != 0L) {}\n",
        "\t\tif ((__Rewind.Opaque<int>(\"__struct_bits(t9)\") & 0xFF) != 0) { Use(opt.GetValueOrDefault()); }\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("086_global_nullable_has_value.py", &[("AsmA/C.cs", fixture)]);
}

#[test]
fn parity_087_save_scope_components() {
    let comp_file = "namespace Game.Save\n{\n\tclass MyProfileSaveData : VersionedJsonSaveComponent {}\n}\n";
    let user_file = concat!(
        "class Loader\n",
        "{\n",
        "\tpublic MyProfileSaveData Load(ISaveDataScope scope)\n",
        "\t{\n",
        "\t\tstring ns = loc.Namespace;\n",
        "\t\tstring nm = loc.Name;\n",
        "\t\tif (__Rewind.Opaque<long>(\"__undefined()\") == 0L) { }\n",
        "\t\tlong slow = __Rewind.Opaque<long>(\"__InterfaceInvokeDataSlow(1, 2)\");\n",
        "\t\tlong m1 = __Rewind.Opaque<long>(\"__GetGenericVirtualMethod(__load8((m0 + 8L)), &ISaveDataScope.GetOrCreateComponent)\");\n",
        "\t\tlong m2 = __Rewind.Opaque<long>(\"__load8((t1 + 8L))\");\n",
        "\t\tlong r1 = __Rewind.Opaque<long>(\"__call_indirect(t1, t2, t3, t4, t5)\");\n",
        "\t\treturn __Rewind.Reference<MyProfileSaveData>(r1);\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "087_global_save_scope_components.py",
        &[
            ("AsmA/MyProfileSaveData.cs", comp_file),
            ("AsmA/Loader.cs", user_file),
        ],
    );
}

#[test]
fn parity_100_object_cast_self_receivers() {
    let fixture = concat!(
        "class Spawner\n",
        "{\n",
        "\tpublic void Init()\n",
        "\t{\n",
        "\t\t((Spawner)(object)x).Setup();\n",
        "\t\t((Other)(object)x).Setup();\n",
        "\t}\n",
        "\tpublic static void Stat()\n",
        "\t{\n",
        "\t\t((Spawner)(object)x).Setup();\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity(
        "100_global_object_cast_self_receivers.py",
        &[("AsmA/Spawner.cs", fixture)],
    );
}

#[test]
fn parity_105_struct_bits_named() {
    let fixture = concat!(
        "class C\n",
        "{\n",
        "\tvoid F(Vector2Int pos, float* p)\n",
        "\t{\n",
        "\t\tlong a = __Rewind.Opaque<long>(\"__struct_bits(pos)\");\n",
        "\t\tint b = __Rewind.Opaque<int>(\"__struct_bits(this.min)\");\n",
        "\t\tfloat c = __Rewind.Opaque<float>(\"__struct_bits(*p)\");\n",
        "\t\tlong d = __Rewind.Opaque<long>(\"__struct_bits(t12)\");\n",
        "\t}\n",
        "}\n",
    );
    assert_b02_parity("105_global_struct_bits_named.py", &[("Game.Core/C.cs", fixture)]);
}

#[test]
fn parity_107_unused_absolute_loads() {
    let fixture = "\t\t__Rewind.Effect(\"__load8(173720328L)\");\n\t\t__Rewind.Effect(\"__load4(12345L)\");\n";
    assert_b02_parity(
        "107_global_unused_absolute_loads.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_110_enumerator_landing_pad_staging() {
    let fixture = concat!(
        "\t\tglobal::Footlong.PortCompat.PortRaw_A.Of(ref e)._list = null;\n",
        "\t\tglobal::Footlong.PortCompat.PortRaw_A.Of(ref e)._index = (int)__Rewind.Opaque<long>(\"__frame()\");\n",
        "\t\tglobal::Footlong.PortCompat.PortRaw_A.Of(ref e)._version = (int)((ulong)__Rewind.Opaque<long>(\"__frame()\") >> 32);\n",
        "\t\tex = (Exception)(object)(global::Footlong.PortCompat.PortRaw_A.Of(ref e)._list = (List<Foo>)(object)caught);\n",
    );
    assert_b02_parity(
        "110_global_enumerator_landing_pad_staging.py",
        &[("AsmA/C.cs", fixture)],
    );
}

#[test]
fn parity_114_rgctx_init_guards() {
    let fixture = concat!(
        "\t\tif ((__Rewind.Opaque<int>(\"__undefined()\") & 1) == 0)\n",
        "\t\t{\n",
        "\t\t}\n",
        "\t\tif ((__Rewind.Opaque<int>(\"__undefined()\") & 1) == 0)\n",
        "\t\t{\n",
        "\t\t\tlong num1 = __Rewind.Opaque<long>(\"__rgctx()\");\n",
        "\t\t}\n",
        "\t\telse\n",
        "\t\t{\n",
        "\t\t\tlong num1 = __Rewind.Opaque<long>(\"__rgctx()\");\n",
        "\t\t}\n",
        "\t\tKeep();\n",
    );
    assert_b02_parity("114_global_rgctx_init_guards.py", &[("AsmA/C.cs", fixture)]);
}
