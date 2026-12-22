// MetaSurface: compare the metadata of .NET assemblies (System.Reflection.Metadata only, no third-party code).
//
//   MetaSurface surface <a.dll> [--all]            one line per type / field / method / property / event
//   MetaSurface diff <a.dll> <b.dll> [--all] [--max N]
//       counts (types, methods, fields, public surface) for both, then the lines only in A and only in B.
//       Default: the public surface (types visible outside the assembly; public / protected members).
//       --all: every member, private and compiler-generated ones included.
//   MetaSurface dirdiff <dirA> <dirB> <Asm1,Asm2,...> [--all] [--max N]   diff for each assembly name, one summary line each
//
// Exit code: 0 when no lines differ in any compared pair, 1 otherwise, 2 on usage errors.
using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;

sealed class Sig : ISignatureTypeProvider<string, object>
{
    readonly MetadataReader md;
    public Sig(MetadataReader md) { this.md = md; }
    public string GetArrayType(string e, ArrayShape s) => e + "[" + new string(',', s.Rank - 1) + "]";
    public string GetByReferenceType(string e) => e + "&";
    public string GetFunctionPointerType(MethodSignature<string> s) => "fnptr(" + string.Join(",", s.ParameterTypes) + ")->" + s.ReturnType;
    public string GetGenericInstantiation(string g, ImmutableArray<string> a) => g + "<" + string.Join(",", a) + ">";
    public string GetGenericMethodParameter(object c, int i) => "!!" + i;
    public string GetGenericTypeParameter(object c, int i) => "!" + i;
    public string GetModifiedType(string m, string u, bool req) => u + (req ? " modreq(" : " modopt(") + m + ")";
    public string GetPinnedType(string e) => e + " pinned";
    public string GetPointerType(string e) => e + "*";
    public string GetPrimitiveType(PrimitiveTypeCode t) => t.ToString();
    public string GetSZArrayType(string e) => e + "[]";
    public string GetTypeFromDefinition(MetadataReader r, TypeDefinitionHandle h, byte k) => Program.TypeName(r, h);
    public string GetTypeFromReference(MetadataReader r, TypeReferenceHandle h, byte k) => Program.RefName(r, h);
    public string GetTypeFromSpecification(MetadataReader r, object c, TypeSpecificationHandle h, byte k) =>
        r.GetTypeSpecification(h).DecodeSignature(this, c);
}

static class Program
{
    public static string TypeName(MetadataReader r, TypeDefinitionHandle h)
    {
        var t = r.GetTypeDefinition(h);
        string n = r.GetString(t.Name);
        if (t.IsNested) return TypeName(r, t.GetDeclaringType()) + "/" + n;
        string ns = r.GetString(t.Namespace);
        return ns.Length > 0 ? ns + "." + n : n;
    }

    // type references are written without their resolution scope (assembly), so a forwarded type (netstandard vs mscorlib)
    // compares equal
    public static string RefName(MetadataReader r, TypeReferenceHandle h)
    {
        var t = r.GetTypeReference(h);
        string n = r.GetString(t.Name);
        if (t.ResolutionScope.Kind == HandleKind.TypeReference) return RefName(r, (TypeReferenceHandle)t.ResolutionScope) + "/" + n;
        string ns = r.GetString(t.Namespace);
        return ns.Length > 0 ? ns + "." + n : n;
    }

    static string EntName(MetadataReader r, EntityHandle h) => h.IsNil ? "-" : h.Kind switch
    {
        HandleKind.TypeDefinition => TypeName(r, (TypeDefinitionHandle)h),
        HandleKind.TypeReference => RefName(r, (TypeReferenceHandle)h),
        HandleKind.TypeSpecification => r.GetTypeSpecification((TypeSpecificationHandle)h).DecodeSignature(new Sig(r), null),
        _ => h.Kind.ToString()
    };

    static bool TypeVisible(MetadataReader r, TypeDefinition t)
    {
        var v = t.Attributes & TypeAttributes.VisibilityMask;
        if (!t.IsNested) return v == TypeAttributes.Public;
        if (v != TypeAttributes.NestedPublic && v != TypeAttributes.NestedFamily && v != TypeAttributes.NestedFamORAssem) return false;
        return TypeVisible(r, r.GetTypeDefinition(t.GetDeclaringType()));
    }

    static bool MemberVisible(MethodAttributes a)
    {
        var v = a & MethodAttributes.MemberAccessMask;
        return v == MethodAttributes.Public || v == MethodAttributes.Family || v == MethodAttributes.FamORAssem;
    }

    static bool FieldVisible(FieldAttributes a)
    {
        var v = a & FieldAttributes.FieldAccessMask;
        return v == FieldAttributes.Public || v == FieldAttributes.Family || v == FieldAttributes.FamORAssem;
    }

    public sealed class Surface
    {
        public int Types, Methods, Fields, PublicTypes, PublicMethods, Bodies; public long IlBytes;
        public HashSet<string> Lines = new HashSet<string>();
        public Dictionary<string, int> MethodsPerType = new Dictionary<string, int>();
    }

    static string Gp(MetadataReader r, GenericParameterHandleCollection g) => g.Count == 0 ? "" : "`" + g.Count;

    public static Surface Read(string path, bool all)
    {
        using var fs = File.OpenRead(path);
        using var pe = new PEReader(fs);
        var r = pe.GetMetadataReader();
        var sig = new Sig(r);
        var s = new Surface();
        foreach (var th in r.TypeDefinitions)
        {
            var t = r.GetTypeDefinition(th);
            string tn = TypeName(r, th);
            if (tn == "<Module>") continue;
            s.Types++;
            bool tv = TypeVisible(r, t);
            if (tv) s.PublicTypes++;
            int mc = 0;
            bool showType = all || tv;
            string kind = (t.Attributes & TypeAttributes.Interface) != 0 ? "interface" : "type";
            if (showType)
            {
                string flags = (t.Attributes & (TypeAttributes.VisibilityMask | TypeAttributes.Abstract | TypeAttributes.Sealed | TypeAttributes.Interface)).ToString();
                s.Lines.Add($"{kind} {tn}{Gp(r, t.GetGenericParameters())} : {EntName(r, t.BaseType)} [{flags}]");
                foreach (var ih in t.GetInterfaceImplementations())
                    s.Lines.Add($"{tn} implements {EntName(r, r.GetInterfaceImplementation(ih).Interface)}");
            }
            foreach (var fh in t.GetFields())
            {
                var f = r.GetFieldDefinition(fh);
                s.Fields++;
                if (!(all || (tv && FieldVisible(f.Attributes)))) continue;
                string st = (f.Attributes & FieldAttributes.Static) != 0 ? "static " : "";
                s.Lines.Add($"{tn} field {st}{f.DecodeSignature(sig, null)} {r.GetString(f.Name)}");
            }
            foreach (var mh in t.GetMethods())
            {
                var m = r.GetMethodDefinition(mh);
                s.Methods++; mc++;
                if (m.RelativeVirtualAddress != 0)
                {
                    s.Bodies++;
                    s.IlBytes += pe.GetMethodBody(m.RelativeVirtualAddress).Size;
                }
                bool mv = tv && MemberVisible(m.Attributes);
                if (mv) s.PublicMethods++;
                if (!(all || mv)) continue;
                var ms = m.DecodeSignature(sig, null);
                string st = (m.Attributes & MethodAttributes.Static) != 0 ? "static " : "";
                string virt = (m.Attributes & MethodAttributes.Virtual) != 0 ? "virtual " : "";
                s.Lines.Add($"{tn} method {st}{virt}{ms.ReturnType} {r.GetString(m.Name)}{Gp(r, m.GetGenericParameters())}({string.Join(", ", ms.ParameterTypes)})");
            }
            foreach (var ph in t.GetProperties())
            {
                var p = r.GetPropertyDefinition(ph);
                var acc = p.GetAccessors();
                var g = acc.Getter.IsNil ? (MethodDefinitionHandle?)null : acc.Getter;
                var se = acc.Setter.IsNil ? (MethodDefinitionHandle?)null : acc.Setter;
                bool pv = tv && ((g.HasValue && MemberVisible(r.GetMethodDefinition(g.Value).Attributes)) || (se.HasValue && MemberVisible(r.GetMethodDefinition(se.Value).Attributes)));
                if (!(all || pv)) continue;
                s.Lines.Add($"{tn} property {p.DecodeSignature(sig, null).ReturnType} {r.GetString(p.Name)}");
            }
            foreach (var eh in t.GetEvents())
            {
                var e = r.GetEventDefinition(eh);
                var add = e.GetAccessors().Adder;
                bool ev = tv && !add.IsNil && MemberVisible(r.GetMethodDefinition(add).Attributes);
                if (!(all || ev)) continue;
                s.Lines.Add($"{tn} event {EntName(r, e.Type)} {r.GetString(e.Name)}");
            }
            s.MethodsPerType[tn] = mc;
        }
        return s;
    }

    static string Counts(Surface s) =>
        $"types {s.Types} (public {s.PublicTypes}), methods {s.Methods} (public {s.PublicMethods}, with IL {s.Bodies}, IL bytes {s.IlBytes}), fields {s.Fields}, surface lines {s.Lines.Count}";

    static int Diff(string a, string b, bool all, int max, bool brief, string label)
    {
        var A = Read(a, all); var B = Read(b, all);
        var onlyA = A.Lines.Except(B.Lines).OrderBy(x => x, StringComparer.Ordinal).ToList();
        var onlyB = B.Lines.Except(A.Lines).OrderBy(x => x, StringComparer.Ordinal).ToList();
        var mcount = A.MethodsPerType.Keys.Union(B.MethodsPerType.Keys)
            .Where(k => { A.MethodsPerType.TryGetValue(k, out var x); B.MethodsPerType.TryGetValue(k, out var y); return x != y; })
            .OrderBy(k => k, StringComparer.Ordinal).ToList();
        bool same = onlyA.Count == 0 && onlyB.Count == 0;
        if (brief)
        {
            Console.WriteLine($"{label,-40} {(same ? "SAME" : "DIFF")}  surface A {A.Lines.Count} B {B.Lines.Count}  onlyA {onlyA.Count} onlyB {onlyB.Count}  methods A {A.Methods} B {B.Methods}  types-with-other-method-count {mcount.Count}");
        }
        else
        {
            Console.WriteLine("A: " + a); Console.WriteLine("   " + Counts(A));
            Console.WriteLine("B: " + b); Console.WriteLine("   " + Counts(B));
        }
        if (!same || !brief)
        {
            Console.WriteLine($"--- only in A ({onlyA.Count})"); foreach (var x in onlyA.Take(max)) Console.WriteLine("  " + x);
            Console.WriteLine($"--- only in B ({onlyB.Count})"); foreach (var x in onlyB.Take(max)) Console.WriteLine("  " + x);
        }
        if (mcount.Count > 0)
        {
            Console.WriteLine($"--- types whose method count differs ({mcount.Count})");
            foreach (var k in mcount.Take(max))
            {
                A.MethodsPerType.TryGetValue(k, out var x); B.MethodsPerType.TryGetValue(k, out var y);
                Console.WriteLine($"  {k}: A {x}, B {y}");
            }
        }
        return same ? 0 : 1;
    }

    static int Main(string[] args)
    {
        Console.OutputEncoding = new System.Text.UTF8Encoding(false);   // names can be non-ASCII; callers read UTF-8
        var a = args.ToList();
        bool all = a.Remove("--all");
        int max = 200;
        int mi = a.IndexOf("--max");
        if (mi >= 0) { max = int.Parse(a[mi + 1]); a.RemoveRange(mi, 2); }
        if (a.Count >= 2 && a[0] == "surface")
        {
            var s = Read(a[1], all);
            Console.WriteLine(Counts(s));
            foreach (var x in s.Lines.OrderBy(x => x, StringComparer.Ordinal)) Console.WriteLine(x);
            return 0;
        }
        if (a.Count >= 3 && a[0] == "diff") return Diff(a[1], a[2], all, max, false, null);
        if (a.Count >= 4 && a[0] == "dirdiff")
        {
            int rc = 0;
            foreach (var n in a[3].Split(',', StringSplitOptions.RemoveEmptyEntries))
            {
                string pa = Path.Combine(a[1], n + ".dll"), pb = Path.Combine(a[2], n + ".dll");
                if (!File.Exists(pa) || !File.Exists(pb)) { Console.WriteLine($"{n,-40} MISSING {(File.Exists(pa) ? "" : "A ")}{(File.Exists(pb) ? "" : "B")}"); rc = 1; continue; }
                rc |= Diff(pa, pb, all, max, true, n);
            }
            return rc;
        }
        Console.Error.WriteLine("usage: MetaSurface surface <dll> [--all] | diff <a> <b> [--all] [--max N] | dirdiff <dirA> <dirB> <Asm,...> [--all] [--max N]");
        return 2;
    }
}
