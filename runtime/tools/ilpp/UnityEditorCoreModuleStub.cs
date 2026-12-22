// Stand-in for UnityEditor.CoreModule when Unity's IL post-processors run outside the editor (recomp/tools/ilpp/IlppHost):
// the Collections and Entities post-processors only name this one editor type (typeof), to tell editor-only methods
// apart. Compiled as UnityEditor.CoreModule.dll; never shipped in a player.
namespace UnityEditor
{
    [System.AttributeUsage(System.AttributeTargets.Method)]
    public class InitializeOnLoadMethodAttribute : System.Attribute { }
}
