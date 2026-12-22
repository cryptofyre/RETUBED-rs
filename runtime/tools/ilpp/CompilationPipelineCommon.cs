// Stand-in for Unity.CompilationPipeline.Common (the small interface assembly Unity's IL post-processors are written
// against), so that recomp/tools/ilpp/IlppHost.cs can run those post-processors without the Unity editor.
// Written from the public API names only (types, properties, constructors); compiled as Unity.CompilationPipeline.Common.dll.
using System.Collections.Generic;

namespace Unity.CompilationPipeline.Common
{
    public enum CodeOptimization { None = 0, Debug = 1, Release = 2 }

    public class AssemblyInfo
    {
        public string Name { get; set; }
        public string[] Files { get; set; }
        public string[] References { get; set; }
        public string[] Defines { get; set; }
        public string OutputDirectory { get; set; }
        public bool AllowUnsafeCode { get; set; }
        public CodeOptimization CodeOptimization { get; set; }
    }
}

namespace Unity.CompilationPipeline.Common.Diagnostics
{
    public enum DiagnosticType { Error = 1, Warning = 2 }

    public class DiagnosticMessage
    {
        public string File { get; set; }
        public int Line { get; set; }
        public int Column { get; set; }
        public string MessageData { get; set; }
        public DiagnosticType DiagnosticType { get; set; }
    }
}

namespace Unity.CompilationPipeline.Common.ILPostProcessing
{
    using Unity.CompilationPipeline.Common.Diagnostics;

    public class InMemoryAssembly
    {
        public InMemoryAssembly(byte[] peData, byte[] pdbData) { PeData = peData; PdbData = pdbData; }
        public byte[] PeData { get; set; }
        public byte[] PdbData { get; set; }
    }

    public interface ICompiledAssembly
    {
        InMemoryAssembly InMemoryAssembly { get; }
        string Name { get; }
        string[] References { get; }
        string[] Defines { get; }
    }

    public class ILPostProcessResult
    {
        public ILPostProcessResult(InMemoryAssembly inMemoryAssembly) { InMemoryAssembly = inMemoryAssembly; Diagnostics = new List<DiagnosticMessage>(); }
        public ILPostProcessResult(InMemoryAssembly inMemoryAssembly, List<DiagnosticMessage> diagnostics) { InMemoryAssembly = inMemoryAssembly; Diagnostics = diagnostics; }
        public InMemoryAssembly InMemoryAssembly { get; set; }
        public List<DiagnosticMessage> Diagnostics { get; set; }
    }

    public abstract class ILPostProcessor
    {
        public abstract ILPostProcessor GetInstance();
        public abstract bool WillProcess(ICompiledAssembly compiledAssembly);
        public abstract ILPostProcessResult Process(ICompiledAssembly compiledAssembly);
    }
}
