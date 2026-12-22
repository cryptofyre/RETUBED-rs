// QuietStubs <in.dll> <out.dll> [<search dir>...] : make a Rewind signature-stub assembly (BrainCloud, Oculus.Platform,
// Oculus.VR ...) inert where Unity itself calls into it (REPAIRS #315; the converter's copy of
// _analysis/tools/cecil/QuietStubs.cs, with no editor folder: pass the player's Managed folder as a search dir).
// Rewind's stub bodies are all `ldnull; throw`. Unity calls some of them without any game code asking:
//   * methods marked [RuntimeInitializeOnLoadMethod]  -> the attribute is removed (Unity no longer calls them);
//   * every static constructor                         -> `ret` (statics keep their defaults);
//   * for types derived from UnityEngine.Object: the parameterless instance constructor -> `ldarg.0; call base; ret`,
//     Unity message methods (Awake, OnEnable, Start, Update ...) -> `ret`.
// Everything else keeps throwing, so a game call into a stub still fails loudly. Prints one line per change.
using System;
using System.Linq;
using Mono.Cecil;
using Mono.Cecil.Cil;

static class QuietStubs
{
    static readonly string[] Messages = { "Awake", "OnEnable", "Start", "Update", "LateUpdate", "FixedUpdate", "OnDisable",
        "OnDestroy", "OnApplicationFocus", "OnApplicationPause", "OnApplicationQuit", "OnValidate", "Reset", "OnGUI",
        "OnRenderObject", "OnPreRender", "OnPostRender", "OnBecameVisible", "OnBecameInvisible" };

    static bool IsUnityObject(TypeDefinition t)
    {
        for (TypeReference b = t.BaseType; b != null;)
        {
            if (b.FullName == "UnityEngine.Object") return true;
            TypeDefinition d;
            try { d = b.Resolve(); } catch { d = null; }
            if (d == null)
                return b.FullName == "UnityEngine.MonoBehaviour" || b.FullName == "UnityEngine.ScriptableObject"
                    || b.FullName == "UnityEngine.Behaviour" || b.FullName == "UnityEngine.Component";
            b = d.BaseType;
        }
        return false;
    }

    static bool Throws(MethodDefinition m) => m.HasBody && m.Body.Instructions.Count == 2
        && m.Body.Instructions[0].OpCode == OpCodes.Ldnull && m.Body.Instructions[1].OpCode == OpCodes.Throw;

    static void Ret(MethodDefinition m)
    {
        m.Body.Instructions.Clear(); m.Body.Variables.Clear(); m.Body.ExceptionHandlers.Clear();
        m.Body.GetILProcessor().Emit(OpCodes.Ret);
    }

    static int Main(string[] a)
    {
        if (a.Length < 2) { Console.Error.WriteLine("usage: QuietStubs <in.dll> <out.dll> [<search dir>...]"); return 2; }
        var resolver = new DefaultAssemblyResolver();
        foreach (var d in a.Skip(2)) resolver.AddSearchDirectory(d);
        resolver.AddSearchDirectory(System.IO.Path.GetDirectoryName(System.IO.Path.GetFullPath(a[0])));
        var asm = AssemblyDefinition.ReadAssembly(a[0], new ReaderParameters { AssemblyResolver = resolver });
        var mod = asm.MainModule;
        int n = 0;
        foreach (var t in mod.GetTypes())
        {
            bool uo = IsUnityObject(t);
            foreach (var m in t.Methods)
            {
                var rio = m.CustomAttributes.Where(c => c.AttributeType.Name == "RuntimeInitializeOnLoadMethodAttribute").ToList();
                foreach (var c in rio) { m.CustomAttributes.Remove(c); Console.WriteLine($"  -[RuntimeInitializeOnLoadMethod] {t.FullName}::{m.Name}"); n++; }
                if (!Throws(m)) continue;
                if (m.IsConstructor && m.IsStatic) { Ret(m); Console.WriteLine($"  .cctor -> ret  {t.FullName}"); n++; continue; }
                if (!uo) continue;
                if (m.IsConstructor && !m.HasParameters && t.BaseType != null)
                {
                    var baseCtor = new MethodReference(".ctor", mod.TypeSystem.Void, t.BaseType) { HasThis = true };
                    m.Body.Instructions.Clear();
                    var il = m.Body.GetILProcessor();
                    il.Emit(OpCodes.Ldarg_0); il.Emit(OpCodes.Call, mod.ImportReference(baseCtor)); il.Emit(OpCodes.Ret);
                    Console.WriteLine($"  .ctor -> base  {t.FullName}"); n++;
                }
                else if (!m.IsStatic && Messages.Contains(m.Name) && m.ReturnType.FullName == "System.Void")
                {
                    Ret(m); Console.WriteLine($"  {m.Name} -> ret  {t.FullName}"); n++;
                }
            }
        }
        asm.Write(a[1]);
        Console.WriteLine($"{System.IO.Path.GetFileName(a[0])}: {n} changes");
        return 0;
    }
}
