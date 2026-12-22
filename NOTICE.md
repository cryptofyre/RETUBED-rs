# Notices

RETUBED is an unofficial fan project, not affiliated with or endorsed by RUST LTD, Meta, or Unity Technologies.
Hot Dogs, Horseshoes & Hand Grenades is a trademark of RUST LTD.

RETUBED's own files are under the MIT license (`LICENSE` at the root). The pieces below are by others and keep
their own licenses.

## Carried in this repository

| Component | Where | License | Text |
|---|---|---|---|
| Odin Serializer (Sirenix), revision ba19025 | method bodies in `port/patches/135_*`, `137_*`, `138_*` tables | Apache-2.0 | `LICENSES/OdinSerializer-Apache-2.0.txt` |
| Markdig (Alexandre Mutel), commit 8e22754 | `port/patches/181_markdig_source.*` (down-leveled to C# 9) | BSD-2-Clause | `LICENSES/Markdig-BSD-2-Clause.txt` |
| LoopScrollRect, commit cb18906 | `port/patches/180_loopscrollrect_source.*` | MIT | `LICENSES/LoopScrollRect-MIT.txt` |
| H3VR2 Mod Manager (the Quest mod format and its compiler, ported to Python), https://github.com/faulteatscabages/H3VR2-Mod-Manager, commit 9b7bf48 | `recomp/h3mod.py` | MIT | `LICENSES/H3VR2-Mod-Manager-MIT.txt` |

Repair 194 writes one short method body that follows `Runtime/Haptics.cs` of the headset vendor's Unity package
`com.vendor.xr.sdk.haptics` 83.0.4 (the SDK's license agreement).

## In the Windows release zip (not in this repository)

The release zip (built by `recomp/release/build_release.py`) carries these, each with its license text in the zip's
`THIRD_PARTY/` folder (`THIRD_PARTY/FILES.tsv` names the license of every file):

| Component | License |
|---|---|
| Python 3.12 (embeddable package) and the content conversion's packages (UnityPy, astc-encoder-py, Pillow, ...) | PSF-2.0; per package (MIT, BSD, MIT-CMU, Apache-2.0) |
| .NET runtime 10 | MIT |
| Rewind 0.1.240 (decompiler) | Apache-2.0 (its NOTICE kept) |
| Roslyn 4.3.1, NETStandard.Library.Ref 2.1.0 | MIT |
| com.unity.entities, com.unity.collections, com.unity.nuget.mono-cecil (the parts the code generation uses) | Unity Companion License; Mono.Cecil: MIT |
| The empty PC player (Unity runtime and packages) | Unity terms of service and the Unity Companion License |
| The audio-engine and spatial-audio libraries the game needs (third-party, proprietary) | Their owners' licenses; not covered by this project's license |

## Used but not carried (fetched or downloaded on the player's machine)

| Component | License |
|---|---|
| Rewind 0.1.240 (decompiler) | Apache-2.0 |
| Roslyn (Microsoft.Net.Compilers.Toolset), NETStandard.Library.Ref | MIT |
| Unity packages com.unity.entities, com.unity.collections, com.unity.burst, com.unity.render-pipelines.universal, com.unity.nuget.mono-cecil (code generation, IL post-processing) | Unity Companion License, https://unity.com/legal/licenses/unity-companion-license (Mono.Cecil itself: MIT) |
| Unity runtime and packages inside the empty PC player | Unity terms of service and the Unity Companion License |
| the haptics SDK 83.0.4 (`haptics_sdk.dll`, optional) | the SDK's license agreement (fetched from the vendor's public package registry) |
| BepInEx 5.4.23.6 (optional: downloaded from its own release page when the player turns mods on), https://github.com/BepInEx/BepInEx | MIT |
| UnityDoorstop (`winhttp.dll`, in the BepInEx download), https://github.com/NeighTools/UnityDoorstop | LGPL-2.1 |
| HarmonyX, https://github.com/BepInEx/HarmonyX; MonoMod, https://github.com/MonoMod/MonoMod; Mono.Cecil, https://github.com/jbevain/cecil (in the BepInEx download) | MIT |
