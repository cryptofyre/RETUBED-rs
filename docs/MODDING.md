# RETUBED: making mods

RETUBED runs two kinds of mods. [BepInEx](https://github.com/BepInEx/BepInEx) 5 plugins are code mods for PC.
Quest mods are `.h3mod` files made for the Quest version of the game, and ready-made `.hdog` content packs. Players
install and manage both on the Mods page. See [Mods](MODS.md).

Making items, guns, or levels, or new to modding? Start with [TubeKit](https://github.com/TimBuckrue/TubeKit), the
modding library for RETUBED. This page is the reference for plain plugins, Quest mods, and the mod manifest.

Mods are unsupported. A mod's problems go to its author, not to RETUBED. Never share the game's files with a mod.
That includes its DLLs, its content files, and anything taken out of them. Every player has their own copy.

Paths below are relative to the RETUBED folder, the one with `RETUBED.exe` in it.

## Before you start

- RETUBED supports one game build per release, build v200609 today. A game update can change anything your mod
  relies on.
- Turn mods on once on the Mods page. This puts BepInEx 5.4.23.6 into `recompdata\mods\BepInEx`. You need its
  `core` folder to build a plugin.
- The game runs on Unity 6000.3 with Mono. [HarmonyX](https://github.com/BepInEx/HarmonyX) comes with BepInEx and
  patches the game's methods.

## BepInEx plugins

### What to reference

- **The game's assemblies.** `recompdata\game\RETUBED_Data\Managed\*.dll`. The game's own code is in
  `Footlong.dll`, `Footlong.*.dll`, `FootlongAI.dll`, and `Assembly-CSharp.dll`.
- **BepInEx and HarmonyX.** `BepInEx.dll` and `0Harmony.dll` in `recompdata\mods\BepInEx\core`.
- **Not an API.** The `PortTest.*` assemblies are RETUBED's own. They change between releases.

Reference these files where they are. Never copy them into your mod or your repository. Rebuild your plugin after
each RETUBED update.

### A minimal plugin

Save this as `HubHello.cs`. It writes a line to the log each time the Hub starts. It uses a Harmony postfix on
`Start` of `Footlong.HubMusicController`.

```csharp
using BepInEx;
using BepInEx.Logging;
using HarmonyLib;

[BepInPlugin("yourname.hubhello", "Hub Hello", "1.0.0")]
public class HubHello : BaseUnityPlugin
{
    internal static ManualLogSource Log;

    void Awake()
    {
        Log = Logger;
        new Harmony("yourname.hubhello").PatchAll(typeof(HubHello).Assembly);
        Logger.LogInfo("Hub Hello loaded.");
    }
}

[HarmonyPatch(typeof(Footlong.HubMusicController), "Start")]
static class HubMusicStartPatch
{
    static void Postfix(Footlong.HubMusicController __instance)
    {
        HubHello.Log.LogInfo("The Hub is loaded: " + __instance.gameObject.scene.name);
    }
}
```

RETUBED's self-test has a plugin that patches the same method. This example follows that tested pattern.

For more, see the [BepInEx plugin tutorial](https://docs.bepinex.dev/articles/dev_guide/plugin_tutorial/index.html),
the [HarmonyX wiki](https://github.com/BepInEx/HarmonyX/wiki), and the
[Harmony documentation](https://harmony.pardeike.net/articles/intro.html).

### Building it

Every release has a C# compiler in `app\tools\roslyn` and a .NET runtime in `app\dotnet`. You need no SDK.

Open PowerShell in the folder with `HubHello.cs`. Change the first line to your RETUBED folder, then paste the whole
script.

```powershell
$R = 'C:\RETUBED'
$managed = "$R\recompdata\game\RETUBED_Data\Managed"
$core = "$R\recompdata\mods\BepInEx\core"
$refs = @(Get-ChildItem "$managed\*.dll") + @(Get-Item "$core\BepInEx.dll", "$core\0Harmony.dll") |
    ForEach-Object { '-r:"' + $_.FullName + '"' }
@('-nologo', '-nostdlib+', '-target:library', '-optimize+', '-langversion:9.0',
  '-nowarn:CS1701,CS1702', '-out:HubHello.dll') + $refs + 'HubHello.cs' | Set-Content HubHello.rsp
$env:DOTNET_ROOT = "$R\app\dotnet"; $env:DOTNET_MULTILEVEL_LOOKUP = '0'; $env:DOTNET_ROLL_FORWARD = 'Major'
& "$R\app\dotnet\dotnet.exe" "$R\app\tools\roslyn\tasks\net6.0\bincore\csc.dll" -noconfig '@HubHello.rsp'
```

It writes `HubHello.dll` beside `HubHello.cs`.

### Building it with a .csproj

With the .NET SDK installed, you can build with `dotnet build` or Visual Studio instead. Save this as
`HubHello.csproj` beside `HubHello.cs`. Change `RetubedDir` to your RETUBED folder.

```xml
<Project Sdk="Microsoft.NET.Sdk">

  <PropertyGroup>
    <TargetFramework>netstandard2.1</TargetFramework>
    <LangVersion>9.0</LangVersion>
    <AssemblyName>HubHello</AssemblyName>
    <Version>1.0.0</Version>
    <Company>yourname</Company>
    <Description>Writes a line to the log each time the Hub starts.</Description>
    <RetubedDir>C:\RETUBED</RetubedDir>
    <GameManaged>$(RetubedDir)\recompdata\game\RETUBED_Data\Managed</GameManaged>
    <BepInExDir>$(RetubedDir)\recompdata\mods\BepInEx</BepInExDir>
  </PropertyGroup>

  <ItemGroup>
    <Reference Include="BepInEx" HintPath="$(BepInExDir)\core\BepInEx.dll" Private="false" />
    <Reference Include="0Harmony" HintPath="$(BepInExDir)\core\0Harmony.dll" Private="false" />
    <Reference Include="UnityEngine" HintPath="$(GameManaged)\UnityEngine.dll" Private="false" />
    <Reference Include="UnityEngine.CoreModule" HintPath="$(GameManaged)\UnityEngine.CoreModule.dll" Private="false" />
    <Reference Include="Footlong" HintPath="$(GameManaged)\Footlong.dll" Private="false" />
  </ItemGroup>

  <Target Name="CopyToPlugins" AfterTargets="Build">
    <Copy SourceFiles="$(TargetPath)" DestinationFolder="$(BepInExDir)\plugins\$(AssemblyName)" />
  </Target>

</Project>
```

Build it with the game closed.

```powershell
dotnet build -c Release
```

- **Target framework.** Use `netstandard2.1`. The game's own assemblies are built against .NET Standard 2.1, and
  `Managed` has the matching `netstandard.dll`. The SDK brings the .NET Standard reference assemblies. Do not reference
  `mscorlib.dll`, `netstandard.dll`, or the `System*.dll` files of `Managed`.
- **References.** Name each DLL your code uses. `UnityEngine.dll` is always needed, because BepInEx's
  `BaseUnityPlugin` refers to `MonoBehaviour` through it. When one is missing, the compiler names it in error CS0012.
  `AssetBundle`, for example, is in `UnityEngine.AssetBundleModule.dll`.
- **`Private="false"`.** The build then leaves the game's DLLs and BepInEx out of your output. Never ship them.
- **Company and Description.** The SDK writes them into the DLL as `AssemblyCompany` and `AssemblyDescription`. The
  Mods page shows them as the author and the description. Do not also write these attributes in your code.
- **CopyToPlugins.** After each build it copies the DLL into `BepInEx\plugins\HubHello`. The Mods page lists it there.
- **Another folder.** Set it for one build with `dotnet build -c Release -p:RetubedDir=D:\Games\RETUBED`.

### Installing and testing it

1. Open the Mods page. Drop `HubHello.dll` on it, or press **Install from PC**.
2. Press **Play** and go to the Hub.
3. Look for `Hub Hello loaded.` and `The Hub is loaded:` in `recompdata\mods\BepInEx\LogOutput.log`. The second
   line ends with the Hub scene's name, a long ID.

While you work, you can also copy the DLL into `recompdata\mods\BepInEx\plugins` with the game closed. The Mods page
lists it too.

### The console window and the logs

With mods on, BepInEx opens its console window when the game starts. It is on by default. The **Console window** box
on the Mods page turns it off.

- **The console.** It shows BepInEx's log as the game runs: BepInEx starting, each plugin it loads, your plugin's
  `Logger` lines, warnings, and errors. It also shows the game's own Unity log lines. It closes with the game. Closing
  it ends the game.
- **The same text on disk.** `recompdata\mods\BepInEx\LogOutput.log`. BepInEx writes it again at each start, so it
  holds the last start only. It leaves out the game's Unity log lines.
- **The game's own log.** `recompdata\logs\game\player_<date>_<time>.log`, one per start. The Unity log lines are
  here.

Both outputs show every level but Debug. For `Logger.LogDebug` lines, close the game and edit
`recompdata\mods\BepInEx\config\BepInEx.cfg`. Change the `LogLevels` line in both sections.

```ini
[Logging.Console]
LogLevels = All

[Logging.Disk]
LogLevels = All
```

`WriteUnityLog = true` under `[Logging.Disk]` puts the game's Unity log lines into `LogOutput.log` too.

RETUBED writes `BepInEx.cfg` once, when mods are first turned on, with the console window and the log file on. After
that it changes only `Enabled` under `[Logging.Console]`, from the **Console window** box. Your other changes stay.

For a freeze or a crash, hold Shift and press **Play (Debug)**. It starts the game with your mods, as **Play** does,
and records more about the game and the PC. Then press **Zip my logs...** on the **Options** page. The zip has
`LogOutput.log` as `mods/LogOutput.log`. Make the zip before the next start, which writes a new `LogOutput.log`.

### Plugin settings

- **Your settings.** `Config.Bind` writes `recompdata\mods\BepInEx\config\<your GUID>.cfg` the first time the game
  starts with your plugin.
- **The Mods page.** Players select your plugin and press **Settings**. They change a value and press **Save** with
  the game closed. **Defaults** puts back each default.
- **Folders.** A string setting whose key ends in `Path`, `Folder`, `Dir`, or `Directory` gets **Browse...**.

### Shaders and asset bundles

A plugin can bring its own shaders, materials, meshes, and prefabs in an AssetBundle. Build the bundle in Unity and
ship it beside your DLL.

These rules come from the game.

- **Unity 6000.3.3f1.** This is the game's Unity version. Use exactly this one.
- **StandaloneWindows64.** Build the bundle for this target.
- **Vulkan.** The game always runs on Vulkan. Unity compiles a bundle's shaders for the graphics APIs in the target's
  Player Settings. The script below puts Vulkan in that list.
- **URP 17.3.0.** The game draws with the Universal Render Pipeline. Write your shaders for URP, with URP's shader
  library. Shaders for Unity's built-in pipeline, such as `Standard` and surface shaders, do not draw. URP runs its
  RenderGraph path. A render pass you add implements `RecordRenderGraph`. URP never calls its `Execute`.
- **No `LightMode` tag.** The project below has no render pipeline asset. Then the Shader Graph package strips every
  variant of a pass that has a `LightMode` tag, `UniversalForward` included, and the shader cannot run. URP draws a
  pass without the tag as `SRPDefaultUnlit`.
- **Keywords.** Use `multi_compile` or `multi_compile_local` for each keyword your code sets. Unity keeps every variant
  of those. It strips `shader_feature` variants that no material in the bundle uses.

Make a new folder for the Unity project, such as `C:\MyModShaders`, with the four files below. Unity makes everything
else when it opens the folder. Do not start from a Unity template. A template assigns a render pipeline asset, and
this recipe was tested without one.

`Packages\manifest.json`:

```json
{
  "dependencies": {
    "com.unity.render-pipelines.core": "17.3.0",
    "com.unity.render-pipelines.universal": "17.3.0",
    "com.unity.modules.assetbundle": "1.0.0",
    "com.unity.modules.imgui": "1.0.0",
    "com.unity.modules.jsonserialize": "1.0.0",
    "com.unity.modules.physics": "1.0.0",
    "com.unity.modules.ui": "1.0.0",
    "com.unity.modules.uielements": "1.0.0",
    "com.unity.modules.vr": "1.0.0",
    "com.unity.modules.xr": "1.0.0"
  }
}
```

`ProjectSettings\ProjectVersion.txt`:

```text
m_EditorVersion: 6000.3.3f1
```

`Assets\MyMod\Glow.shader`, a shader that draws one color. It has no `LightMode` and no `RenderPipeline` tag.

```hlsl
Shader "Hidden/MyMod/Glow"
{
    Properties
    {
        _Color ("Color", Color) = (1, 0.6, 0.1, 1)
    }
    SubShader
    {
        // No RenderPipeline tag and no LightMode tag. URP draws a pass without a LightMode tag.
        Tags { "RenderType" = "Opaque" "Queue" = "Geometry" }
        Pass
        {
            Name "Glow"
            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
            half4 _Color;
            CBUFFER_END

            struct Attributes
            {
                float4 positionOS : POSITION;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                UNITY_VERTEX_OUTPUT_STEREO
            };

            Varyings Vert(Attributes input)
            {
                Varyings output;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_INITIALIZE_VERTEX_OUTPUT_STEREO(output);
                output.positionCS = TransformObjectToHClip(input.positionOS.xyz);
                return output;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                return _Color;
            }
            ENDHLSL
        }
    }
    Fallback Off
}
```

`Assets\Editor\BuildMyBundle.cs`, the build script. It sets Vulkan, builds the bundle into `Bundles`, and counts the
variants of your shaders that survive every stripper.

```csharp
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Rendering;
using UnityEngine;
using UnityEngine.Rendering;

public class BuildMyBundle : IPreprocessShaders
{
    static int kept;

    // Runs after every other stripper and counts what is left of your shaders.
    public int callbackOrder => int.MaxValue;

    public void OnProcessShader(Shader shader, ShaderSnippetData snippet, IList<ShaderCompilerData> data)
    {
        if (shader.name.StartsWith("Hidden/MyMod/"))
            kept += data.Count;
    }

    [MenuItem("Tools/Build my bundle")]
    public static void Build()
    {
        PlayerSettings.SetUseDefaultGraphicsAPIs(BuildTarget.StandaloneWindows64, false);
        PlayerSettings.SetGraphicsAPIs(BuildTarget.StandaloneWindows64, new[] { GraphicsDeviceType.Vulkan });
        Directory.CreateDirectory("Bundles");
        var bundle = new AssetBundleBuild
        {
            assetBundleName = "myshaders.bundle",
            assetNames = new[] { "Assets/MyMod/Glow.shader" },
        };
        kept = 0;
        BuildPipeline.BuildAssetBundles("Bundles", new[] { bundle },
            BuildAssetBundleOptions.ChunkBasedCompression | BuildAssetBundleOptions.StrictMode | BuildAssetBundleOptions.ForceRebuildAssetBundle,
            BuildTarget.StandaloneWindows64);
        if (kept == 0)
            Debug.LogError("MyMod: every shader variant was stripped. The bundle will not work.");
        else
            Debug.Log("MyMod: shader variants kept: " + kept);
        if (Application.isBatchMode)
            EditorApplication.Exit(kept == 0 ? 1 : 0);
    }
}
```

Open the folder in Unity 6000.3.3f1 and choose **Tools** > **Build my bundle**. Or build without the window.

```powershell
& 'C:\Program Files\Unity 6000.3.3f1\Editor\Unity.exe' -batchmode -nographics -quit -projectPath C:\MyModShaders -buildTarget StandaloneWindows64 -executeMethod BuildMyBundle.Build -logFile C:\MyModShaders\build.log
```

Then read the log. Each pass of your shader has a line `After scriptable stripping:` with a number above 0. The
script logs `MyMod: shader variants kept:` with a number above 0. A 0 in either place means the bundle will not work.
In batch mode the script then exits with 1.

The plugin loads the bundle from its own folder and takes the shaders out of it by name.

```csharp
using System.IO;
using BepInEx;
using UnityEngine;

[BepInPlugin("yourname.myshaders", "My Shaders", "1.0.0")]
public class MyShaders : BaseUnityPlugin
{
    internal static AssetBundle Bundle;
    internal static Shader Glow;

    void Awake()
    {
        string path = Path.Combine(Path.GetDirectoryName(Info.Location), "myshaders.bundle");
        Bundle = AssetBundle.LoadFromFile(path);
        if (Bundle == null)
        {
            Logger.LogError("Could not load " + path);
            return;
        }
        foreach (Shader s in Bundle.LoadAllAssets<Shader>())
        {
            if (s.name == "Hidden/MyMod/Glow")
                Glow = s;
        }
        if (Glow == null || !Glow.isSupported)
            Logger.LogError("Hidden/MyMod/Glow is missing or cannot run on this PC.");
    }
}
```

- **`isSupported`.** False means this PC cannot run the shader. A bundle without Vulkan programs gives this.
- **Keep the bundle loaded** while you use what came from it.
- **Ship both files.** Put the DLL and the bundle in one zip. The Mods page installs them into one folder in
  `BepInEx\plugins`.

`Shader.Find` does not find the game's own shaders, not even in the Hub.

- **Null.** `Universal Render Pipeline/Lit`, `Universal Render Pipeline/Unlit`, `Universal Render Pipeline/Simple Lit`,
  `Universal Render Pipeline/Particles/Unlit`, `Shader Graphs/Footlong Standard`, `Skybox/Cubemap`, and `Standard`.
  The game's own shaders are in its content files, not in its build.
- **Found.** `Sprites/Default`, `UI/Default`, `Skybox/Procedural`, `TextMeshPro/Mobile/Distance Field`, and
  `Legacy Shaders/Diffuse`. These are in the game's build.
- **To use a game shader,** take it from a material of an object the game has loaded, with
  `renderer.sharedMaterial.shader`. The game's own code does the same.
- **Your own shaders** come from your bundle, as above. A plugin cannot add shaders to the game's build.

### A larger example

[F45-Redux](https://github.com/TimBuckrue/F45-Redux) is a larger plugin for RETUBED. Its code is MIT licensed. It
adds two sandbox levels, an item in the VendO, and a page in the ConfiguR menu. It builds and loads its own shader
bundle.

- [shaders_project/Assets/Editor/F45BundleBuilder.cs](https://github.com/TimBuckrue/F45-Redux/blob/main/shaders_project/Assets/Editor/F45BundleBuilder.cs)
  builds the bundle in batch mode. Look at the Player Settings it sets and how it counts the variants each pass keeps.
- [src/GameShaders.cs](https://github.com/TimBuckrue/F45-Redux/blob/main/src/GameShaders.cs) finds the game's
  shaders at run time. Look at where it searches when `Shader.Find` finds nothing.
- [tools/package.py](https://github.com/TimBuckrue/F45-Redux/blob/main/tools/package.py) makes the players' zip.
  Look at the zip's name and the `manifest.json` it writes.
- [docs/DEVELOPING.md](https://github.com/TimBuckrue/F45-Redux/blob/main/docs/DEVELOPING.md) says how it builds,
  packages, and tests.

It builds with RETUBED's compiler from a Python script, `tools/build.py`, not from a .csproj.

### Things to know

- The game code is C# recovered from the Quest build and compiled for Windows. Class, method, and field names are
  the game's own.
- Some methods were repaired to work on PC. They are listed in [port/REPAIRS.md](../port/REPAIRS.md). A repaired
  method can differ from the Quest build.
- Online features are off.

## Packaging a plugin

The Mods page installs a `.dll` or a `.zip`. It reads the plugin's attributes from the file. It never loads it.

- **Name, version, and ID.** These come from `[BepInPlugin(GUID, Name, Version)]`. Use a version like `1.2.3`.
  Installing a plugin with the GUID of an installed one replaces it, whatever the version.
- **Description.** It comes from `[assembly: AssemblyDescription]`, unless a manifest gives one.
- **Author.** It comes from `[assembly: AssemblyCompany]`. Without one, the zip's name gives it.
- **Folder.** A `.dll` installs into `BepInEx\plugins\<DLL name>`. A zip named `Author-Name-1.0.0.zip` installs into
  `BepInEx\plugins\Author-Name`. Use no hyphens inside Author or Name. An underscore shows as a space.
- **Dependencies.** Use `[BepInDependency("its.guid", "1.2.0")]` for a library mod your plugin needs, with a minimum
  version if you need one. The page shows a plugin that is missing, turned off, too old, or will not load. A
  `SoftDependency` is never shown as a problem. The library's row shows how many mods use it, and the page asks
  before it is turned off or uninstalled while they are on. BepInEx loads a library before the plugins that need it.
- **Conflicts.** The page shows `[BepInIncompatibility]` as a conflict when both plugins are on.
- **`[BepInProcess]`.** Leave it out, or name `RETUBED.exe`. A plugin made only for other programs is marked "made
  for another game". BepInEx does not load it.
- **The first game.** A DLL that uses H3VR's code (the `FistVR` namespace) is marked "made for H3VR".
- **Order.** Plugins have no order on the Mods page. Only Quest mods do.

A zip can be laid out in either of these ways:

```text
YourName-Hub_Hello-1.0.0.zip    YourName-Hub_Hello-1.0.0.zip
  manifest.json                   manifest.json
  README.md                       plugins\HubHello.dll
  HubHello.dll                    config\yourname.hubhello.cfg
```

A `BepInEx\plugins`, `BepInEx\patchers`, and `BepInEx\config` layout works too. So does a zip with all its files in
one folder. The package goes into a folder of its own in `BepInEx\plugins`. Config files are added only when the
player does not have them yet. Uninstalling keeps them. If the player unchecks **Keep settings**, the plugin's own
`<GUID>.cfg` is removed.

A Thunderstore `manifest.json` is optional. It gives the display name, the description, and the package version.
Underscores in the name show as spaces.

```json
{
  "name": "Hub_Hello",
  "version_number": "1.0.0",
  "website_url": "",
  "description": "Writes a line to the log each time the Hub starts.",
  "dependencies": []
}
```

- When the zip holds one plugin, the plugin's own version wins over `version_number`.
- Manifest dependencies (`Author-Name-1.0.0`) are only compared by name with installed plugins. Declare real
  dependencies with `[BepInDependency]`.
- A zip named `Author-Name-1.0.0.zip` gives the author shown when the DLL has no `AssemblyCompany`. The folder's
  name is `Author-` and the manifest's `name`, when the zip has a manifest.

The Mods page refuses these zips.

- A zip with BepInEx itself in it, its `core` folder, or its Doorstop files.
- A zip that adds a `BepInEx` folder other than `plugins`, `patchers`, or `config`.
- A zip with a file of the game, a link, or a name that would leave the mods folder.
- A password-protected zip.
- A zip with more than 5,000 files, a file over 512 MB, or more than 1 GB in all.

## Updates from GitHub

A BepInEx mod can update itself from its GitHub repository. Add one field to `manifest.json`:

```json
{
  "name": "Hub_Hello",
  "version_number": "1.0.0",
  "description": "Writes a line to the log each time the Hub starts.",
  "dependencies": [],
  "github": "YourName/Hub-Hello"
}
```

`github` is `owner/repo` and nothing else: no address, no `.git`. A mod without it is never looked up. TubeKit's
`tubekit.py package` writes it from `tubekit.json`.

`"retubed": "0.2.17"` is optional, in any mod's manifest: the oldest RETUBED the mod works with. An update from GitHub
that needs a newer RETUBED is not installed, and its row says `update needs RETUBED 0.2.17`. A zip installed by hand
still installs, and the Mods page says that RETUBED needs updating.

### Releasing an update

1. Raise the version in the plugin and the manifest, such as `1.0.1`.
2. Make a GitHub release in that repository, tagged `v1.0.1` (or `1.0.1`). Not a draft, not a prerelease.
3. Attach one zip named `YourName-Hub_Hello-1.0.1.zip`: the same Author and Name as the zip players installed, and
   the tag's version.

That is all. Players with **Check for updates automatically** on see `1.0.1 available` within a day.

### What the Mods page checks

The trust model is plain: an update comes from the repository the installed mod itself named, so the player trusts
the author they already installed from, and nothing else. RETUBED reads
`https://api.github.com/repos/<owner>/<repo>/releases/latest` with a generic User-Agent and nothing about the player,
and then:

- **The tag is the version.** `v1.2.3` or `1.2.3`: three numbers. A tag with a suffix (`v1.2.3-beta`) is never
  offered. Only a higher version than the installed one is offered. Mark test builds as prereleases: they are never
  offered.
- **One zip.** Exactly one asset must be `<Author>-<Name>-<version>.zip` with the installed zip's Author and Name and
  the tag's version. None, or two (names differing only in letter case count as two): nothing is offered.
- **The file.** At most 1 GB, with the SHA-256 checksum GitHub shows for the asset (every asset uploaded since June
  2025 has one), downloaded from the release's own address over HTTPS. Redirects are followed only to GitHub's
  download hosts. The download must match the size and the checksum.
- **The same mod.** The zip goes through every install check above. Then its manifest must name the same `github`
  repository, it must hold exactly the plugin GUIDs the installed mod has, and its manifest version and its plugin's
  version must be the tag's. A release that moves the mod to another repository is refused too, even in its own old
  repository. Players install the version from the new repository by hand once.
- **What it needs.** A `[BepInDependency]` with a minimum version, or a manifest dependency `Author-Name-1.2.3` that
  names an installed mod, and the manifest's `retubed`, must be met. TubeKit counts like any other mod. Otherwise the
  row says `update needs TubeKit 0.5.0`, and the update goes in once that is installed.
- **Settings.** An update replaces only the mod's own folders and keeps it on or off. It adds only config files named
  after its own GUIDs or its folder, and only when the player does not have them. It changes no setting.
- **A renamed or transferred repository** is not followed. The row says the repository moved.
- **Release notes** show as plain text on the Mods page: Markdown's marks and link addresses are taken out.

What this does not protect against: an author's account or repository taken over by someone else. Their release
then passes these checks, as a new zip from that author would. The update is never run by RETUBED, but the plugin
runs with the game like any plugin. Keep your GitHub account safe and use two-factor sign-in.

Quest mods (`.h3mod`, `.hdog`) have no manifest of ours and do not update this way.

## Quest mods

### Making one

A `.h3mod` is a zip with a `mod.json` recipe. It clones items from the game's content, edits their fields, and adds
objects and item bundles. The Quest mod manager project documents the format, an example mod, and the PC tools to
make mods. See [H3VR2-Mod-Manager, Making mods](https://github.com/faulteatscabages/H3VR2-Mod-Manager#making-mods).

RETUBED reads format 2 and the features of the manager's app 1.3. A mod that needs a newer app (`min_app` above 4)
is refused. One `.h3mod` file works on both the Quest and RETUBED. You do not make a PC version.

### What happens on PC

When the player presses **Play** after a change, RETUBED compiles all Quest mods that are on, together, as the Quest
manager does.

- **Works as on the Quest.** Cloned and edited objects, new content names, options, and item bundles.
- **Converted.** Quest textures are re-encoded for PC. That includes raw texture data a mod writes over a game
  texture. Uncompressed texture data is used as it is.
- **Texture Quality.** A Quest mod's world textures follow that setting like the game's.
- **Limits.** A texture can be up to 8192 pixels on a side. The textures converted for one mod can add up to about
  268 million pixels, mip levels included. Texture arrays cannot be converted. All Quest mods together can be up to
  4 GB.
- **NTFS.** Quest mods need the game on an NTFS drive.

### Game versions

A mod does not say which game build it was made for. RETUBED checks its recipe against the player's game. When the
recipe names something this build does not have, the mod shows "wrong game version" and is left out. The other mods
still load.

### Content packs (.hdog)

Ready-made bundles inside a mod and `.hdog` content packs are converted for Windows. A pack's name must be lower
case, with letters, digits, and `_`, in parts separated by dots. Each part starts with a letter. It must not be a name
of the game's own content, such as `footlong.base`. Its parts must not have the same names as the game's.

### Shaders and materials

The conversion re-encodes textures and marks each bundle as a Windows bundle. It does not touch shaders or
materials.

- **No replacement.** RETUBED does not swap a mod's shader for one of the game's, by name or otherwise. The Mods page
  gives no warning about shaders.
- **The game's shaders work.** RETUBED runs the game's own Quest shader programs, the Vulkan ones. A mod whose objects
  use the game's materials and shaders draws as on the Quest. Clones and donor bundles start from the game's own
  objects.
- **A mod's own shaders.** Unity runs a shader only with programs for the graphics API in use, which is Vulkan here.
  A bundle built for Android with only OpenGL ES 3 has no Vulkan programs.
- **For both platforms.** Use the game's materials and shaders where you can. When you need a shader of your own,
  build its bundle for Android with Vulkan in the graphics APIs list. Then test on PC.

### Options, order, and conflicts

- **Options.** They start off, as on the Quest, whatever the file's `default` says. Turning one on also turns on its
  mod. An option is applied after its mod's own recipe.
- **Order.** Mods are applied from the top of the list down. A new mod goes to the bottom.
- **The same field changed by two mods.** The lower one wins. List additions from both apply.
- **The same content name or bundle name added by two mods.** The upper mod keeps it. The lower mod is left out,
  with the reason.
- **A shared content name.** Mark its `container` entry `"shared": true`. The lower mod then uses the upper one's.
  Bundle names cannot be shared.
- **After Play.** The Mods page shows "overridden by" on the losing mod, and any warnings. A warning, such as a
  missing icon, also happens on the Quest. It never stops a mod.

### Testing

1. Install the `.h3mod` on the Mods page.
2. Press **Play**. A mod that cannot be set up is named with the reason. **Play anyway** starts the game with the
   rest.
3. Check your items in the game. Then check the Mods page for warnings and overrides.

### Checking a mod from the command line

RETUBED's Quest mod tool runs without the window, on the Python in the RETUBED folder. Set up the game once first.
Open PowerShell in the folder with your mod, change the first line to your RETUBED folder, and run the commands.

```powershell
$R = 'C:\RETUBED'
$tool = "$R\app\converter\recomp\h3mod.py"
& "$R\app\python\python.exe" -I $tool inspect MyMod.h3mod
& "$R\app\python\python.exe" -I $tool check MyMod.h3mod --content "$R\recompdata\game\Content"
& "$R\app\python\python.exe" -I $tool compile MyMod.h3mod --content "$R\recompdata\game\Content" --out C:\Temp\h3mod_test
```

- **`inspect`** reads the file alone. It gives the mod's ID, name, version, options, and problems.
- **`check`** applies the mod to the game's content in memory. It writes nothing.
- **`compile`** does what **Play** does, into the `--out` folder. It converts the textures and applies every mod you
  name, in that order. Give an option as `MyMod.h3mod::loot`. Use an empty folder of your own. It never writes to the
  game.

Each command prints JSON. It exits with 1 when a mod has a problem. This is `check` on a mod made for another game
build.

```json
[
 {
  "ok": false,
  "fits": false,
  "problems": [
   "Made for another version of the game. This game is build 200599. The game has no SomeField."
  ],
  "game_build": "200599",
  "id": "Mod_MyMod",
  "name": "My Mod",
  "version": "3",
  "kind": "h3mod",
  "file": "MyMod.h3mod",
  "options": []
 }
]
```

`compile` prints its steps first, such as `Adding My Mod ...` and `Done.` Its JSON lists each mod under `per_mod`,
with `ok`, `problems`, and `warnings`, and the clashes between mods under `conflicts`. A warning reads like this.

```text
The inventory icon of Mod_MyItem stays blank. The mod names a picture it does not have. This happens on the Quest too.
```

## Getting on the mod list

The Mods page's **Mod browser** lists the mods in [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods), and
players install them from there with a click. To get yours on it, release it on your own GitHub repository, then add an
entry by pull request or with the repository's Submit a mod form. The entry pins your file by size and SHA-256. To
update, add the new version to your entry. The repository's README has the format and the checks.

## Not supported

- **Mods for the first game, H3VR.** Its plugins do not work in H3VR2. Its Sideloader mods are refused.
- **BepInEx 6 and IL2CPP plugins.**
- **Native Quest mods.** Quest mods are content only.
- **Changes to `recompdata\game`.** A rebuild deletes that folder.

## Reporting problems

Turn mods off and check that the problem still happens before you report it to RETUBED. If it only happens with a
mod, report it to the mod's author. Attach `LogOutput.log` and the game's log.
