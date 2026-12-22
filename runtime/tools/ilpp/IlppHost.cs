// IlppHost: run Unity IL post-processors (ILPostProcessor subclasses, e.g. the Burst / Collections / Entities CodeGen
// assemblies of their packages) over a compiled assembly, without the Unity editor.
//
//   IlppHost --in <X.dll> --out <dir> [--pdb <X.pdb>] --ilpp <CodeGen.dll>... --probe <dir>... --ref <dll>... [--refs-file <f>]
//            [--define <D>]... [--defines-file <f>] [--order name|load]
//
// The post-processors run one after another (sorted by type name; --order load keeps load order), each on the output of
// the one before, as Unity's ILPP runner does. Diagnostics are printed; an Error diagnostic makes the exit code 1.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.Loader;
using Unity.CompilationPipeline.Common.Diagnostics;
using Unity.CompilationPipeline.Common.ILPostProcessing;

sealed class Compiled : ICompiledAssembly
{
    public InMemoryAssembly InMemoryAssembly { get; set; }
    public string Name { get; set; }
    public string[] References { get; set; }
    public string[] Defines { get; set; }
}

static class IlppHost
{
    static List<string> Many(List<string> a, string key)
    {
        var r = new List<string>();
        for (int i = 0; i < a.Count - 1; i++) if (a[i] == key) r.Add(a[i + 1]);
        return r;
    }

    static string One(List<string> a, string key) { int i = a.IndexOf(key); return i >= 0 && i + 1 < a.Count ? a[i + 1] : null; }

    static int Main(string[] argv)
    {
        var a = argv.ToList();
        string input = One(a, "--in"), outDir = One(a, "--out"), pdb = One(a, "--pdb");
        if (input == null || outDir == null) { Console.Error.WriteLine("usage: see the header of IlppHost.cs"); return 2; }
        var probe = Many(a, "--probe");
        var refs = Many(a, "--ref");
        var rf = One(a, "--refs-file"); if (rf != null) refs.AddRange(File.ReadAllLines(rf).Where(l => l.Length > 0));
        var defines = Many(a, "--define");
        var df = One(a, "--defines-file"); if (df != null) defines.AddRange(File.ReadAllLines(df).Where(l => l.Length > 0));
        bool byName = One(a, "--order") != "load";

        AssemblyLoadContext.Default.Resolving += (ctx, name) =>
        {
            foreach (var d in probe)
            {
                var p = Path.Combine(d, name.Name + ".dll");
                if (File.Exists(p)) return ctx.LoadFromAssemblyPath(Path.GetFullPath(p));
            }
            return null;
        };

        var processors = new List<ILPostProcessor>();
        foreach (var path in Many(a, "--ilpp"))
        {
            var asm = AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.GetFullPath(path));
            Type[] types;
            try { types = asm.GetTypes(); }
            catch (ReflectionTypeLoadException e) { types = e.Types.Where(t => t != null).ToArray(); foreach (var le in e.LoaderExceptions.Take(3)) Console.Error.WriteLine("load: " + le.Message); }
            foreach (var t in types.Where(t => !t.IsAbstract && typeof(ILPostProcessor).IsAssignableFrom(t)))
            {
                var p = ((ILPostProcessor)Activator.CreateInstance(t, true)).GetInstance();
                processors.Add(p);
            }
        }
        if (byName) processors = processors.OrderBy(p => p.GetType().FullName, StringComparer.Ordinal).ToList();

        var ca = new Compiled
        {
            Name = Path.GetFileNameWithoutExtension(input),
            InMemoryAssembly = new InMemoryAssembly(File.ReadAllBytes(input), pdb != null && File.Exists(pdb) ? File.ReadAllBytes(pdb) : null),
            References = refs.Select(Path.GetFullPath).ToArray(),
            Defines = defines.ToArray(),
        };
        bool error = false;
        foreach (var p in processors)
        {
            string n = p.GetType().FullName;
            bool will;
            try { will = p.WillProcess(ca); }
            catch (Exception e) { Console.WriteLine($"{n}: WillProcess threw {e.GetType().Name}: {e.Message}"); error = true; continue; }
            if (!will) { Console.WriteLine($"{n}: not for this assembly"); continue; }
            ILPostProcessResult res;
            try { res = p.Process(ca); }
            catch (Exception e) { Console.WriteLine($"{n}: Process threw {e}"); error = true; continue; }
            foreach (var d in res?.Diagnostics ?? new List<DiagnosticMessage>())
            {
                Console.WriteLine($"{n}: {d.DiagnosticType} {d.File}({d.Line},{d.Column}): {d.MessageData}");
                if (d.DiagnosticType == DiagnosticType.Error) error = true;
            }
            if (res?.InMemoryAssembly != null)
            {
                ca.InMemoryAssembly = res.InMemoryAssembly;
                Console.WriteLine($"{n}: processed ({res.InMemoryAssembly.PeData.Length} bytes)");
            }
            else Console.WriteLine($"{n}: no change");
        }
        Directory.CreateDirectory(outDir);
        File.WriteAllBytes(Path.Combine(outDir, ca.Name + ".dll"), ca.InMemoryAssembly.PeData);
        if (ca.InMemoryAssembly.PdbData != null) File.WriteAllBytes(Path.Combine(outDir, ca.Name + ".pdb"), ca.InMemoryAssembly.PdbData);
        return error ? 1 : 0;
    }
}
