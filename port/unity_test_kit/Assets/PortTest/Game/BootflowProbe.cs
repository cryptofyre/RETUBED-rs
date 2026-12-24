using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using DG.Tweening;
using Footlong;
using UnityEngine;
using UnityEngine.SceneManagement;
using UnityEngine.UI;

namespace PortTest
{
    // -porttest-bootflow (with -porttest-boot and NO -porttest-scene-ref): the Quest opening, end to end, driven the way a
    // player drives it (Button.onClick of the scene's own buttons, Toggle.isOn).
    //   1. Splash (level0 "Loading Screen", built by GameBoot / QuestLoadingScene from the shipped data): the three screens
    //      appear in order 0 -> 1 -> 2 with the gaps of StartupLoadingScreen.LoadingSequence (machine code 0x4D1CF58:
    //      WaitForSecondsAsync 2.0, wait Platform, 2.0, screen 1, content, 2.0, screen 2, 1.0, scene); each shows the
    //      logos level0 has (sprite names read from level0 with tools/level0_dump.py, listed in Expected below - not from
    //      the JSON the kit builds the scene with); the voxel grid has its 27 planes; no placeholder screen exists.
    //   2. Main menu (StartScreen content scene): MainMenuController active; the version label is Application.version and
    //      is the Quest build's "20261218C" (globalgamemanagers PlayerSettings.bundleVersion); the logo shown is `logo`,
    //      not `logo (1)`: on a genuine install Settings.EnglishLocale() is false (0x4D1B864) and Player.IsDetected() is
    //      false off Android, so Start (0x4CEEF38) leaves the scene's state (REPAIRS #320).
    //   3. Save selector: three slot cards, "Slot 1..3"; a card says "New game" exactly when the profile folder on disk has
    //      no PlayStats file (<persistentDataPath>/SaveData/Profile<n>/footlong.base/PlayStats.*: read with File IO, not
    //      the save code), otherwise "XP: ..., Level: ..., Certifications: ..., Work Orders: ..., Playtime: ..." (the
    //      literals of SaveSlotButtonNew.Redraw, 0x4CEF4F8), and the delete button is shown exactly for used slots.
    //   4. Selecting a slot (the card's Button.onClick -> SaveSlotButtonNew.LoadSlot): SaveManager.CurrentProfileIndex is
    //      the slot; one scale tween on the menu (0x4CEF2FC makes one; REPAIRS #319); within 1 s the menu is hidden and
    //      "startup options" shown (the onComplete lambda 0x4CF01A8).
    //   5. Startup options: the locomotion and difficulty groups are shown exactly for a new game; for a new game the probe
    //      picks standing + smooth + normal, Continue must become interactable; the Continue button's onClick runs
    //      StartupOptions.Continue. New game: smoothLocomotion on, playerDamage 1 and npcDamage 1 (0x4D2C304 / 0x4D2C33C,
    //      the Normal branch). A returning profile goes through Settings.ExitRequested: the game must NOT ask to quit
    //      (Application.wantsToQuit is watched and refused during this step only; REPAIRS #320).
    //   6. The Hub (or the Facility when a run is in progress) loads: HubPlayerStateSaver (Hub only) or Facility exists,
    //      and the profile is still the selected one.
    // Slot: -porttest-bootflow-slot <0..2>; default the first "New game" slot, else 0. The run CHANGES that profile
    // (settings, the Hub's first save): use tools/run_bootflow.py, which backs SaveData up and restores it after the run.
    // The game's pause on focus loss is blocked while the probe runs (Pause.BlockPauseUnpause, re-asserted every frame
    // because scene transitions reset it). Logs "[PortTest] bootflow: PASS|FAIL <check> | <detail>" and a summary.
    public sealed class BootflowProbe : MonoBehaviour
    {
        const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
        const string QuestVersion = "20261218C";

        // level0: StartupLoadingScreen.screens = [Layout (1), Layout (2), Layout]; the logos each one shows (active Image
        // children), from _analysis/work/bootflow/tools/level0_dump.py
        static readonly string[][] Expected =
        {
            new[] { "FMOD Logo White - Transparent Background", "Logo_T1_MadeWith_White_RGB" },
            new[] { "CREATURE+Logos+Final_White+(1)" },
            new[] { "logo_stacked_darkBackground", "rust_logo" },
        };

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            var args = Environment.GetCommandLineArgs();
            if (Array.IndexOf(args, "-porttest-bootflow") < 0) return;
            var go = new GameObject("PortTest.BootflowProbe");
            DontDestroyOnLoad(go);
            var p = go.AddComponent<BootflowProbe>();
            int i = Array.IndexOf(args, "-porttest-bootflow-slot");
            if (i >= 0 && i + 1 < args.Length && int.TryParse(args[i + 1], out var s)) p.forcedSlot = s;
            if (Array.IndexOf(args, "-porttest-scene-ref") >= 0)
                Log("NOTE: -porttest-scene-ref is set; the game will not open on the main menu");
        }

        int passed, failed, forcedSlot = -1;
        bool running = true, refuseQuit, quitAsked;

        static void Log(string s) => Debug.Log("[PortTest] bootflow: " + s);
        void Check(string what, bool ok, string detail = "")
        {
            if (ok) passed++; else failed++;
            Debug.Log($"[PortTest] bootflow: {(ok ? "PASS" : "FAIL")} {what}" + (detail.Length > 0 ? " | " + detail : ""));
        }

        static object F(object o, string name)
        {
            for (var t = o.GetType(); t != null; t = t.BaseType)
            {
                var f = t.GetField(name, Any | BindingFlags.DeclaredOnly);
                if (f != null) return f.GetValue(o);
            }
            throw new MissingFieldException(o.GetType().Name, name);
        }
        static string TmpText(object tmp) => tmp == null ? null : (string)tmp.GetType().GetProperty("text", BindingFlags.Public | BindingFlags.Instance).GetValue(tmp);

        void Awake()
        {
            Application.wantsToQuit += WantsToQuit;
        }
        bool WantsToQuit()
        {
            if (!refuseQuit) return true;
            quitAsked = true;
            Log("the game asked to quit during Continue (refused by the probe)");
            return false;
        }

        void Update()
        {
            if (!running) return;
            try { Pause.BlockPauseUnpause = true; } catch (Exception) { }
        }

        IEnumerator Start()
        {
            try { if (Pause.IsPaused) Pause.ForceUnpauseGame(); } catch (Exception) { }
            yield return Splash();
            MainMenuController menu = null;
            yield return WaitFor(() => (menu = FindFirstObjectByType<MainMenuController>()) != null && menu.isActiveAndEnabled, 120f);
            if (menu == null) { Check("main menu shown (StartScreen)", false, "no active MainMenuController within 120 s"); Finish(); yield break; }
            for (int i = 0; i < 10; i++) yield return null;      // Start, Redraw, the first layout pass
            bool ok = true;
            try { Menu(menu); } catch (Exception e) { Check("main menu", false, "threw " + e); ok = false; }
            int slot = -1; bool newGame = false;
            if (ok) { try { (slot, newGame) = Slots(menu); } catch (Exception e) { Check("save selector", false, "threw " + e); ok = false; } }
            if (ok) yield return Centering();
            if (ok) yield return Select(menu, slot, newGame);
            Finish();
        }

        // The save slot screen centers itself on the player once, at the first tracked frame, and again only when the
        // head is over 0.5 m off (the game's KeepPlayerCentered). On PC the tracking space can turn after that, with the
        // head still within 0.5 m: the slots are then beside or behind the player. RecompTrackingGuard calls the game's
        // centering once more after a tracking space change and when the game gets the focus.
        // Here: the head gets a place of its own (so the game's first centering is over), the player's rig is turned 100
        // degrees (the slots are now to the side, as after such a change), the game by itself leaves it so, and the
        // guard's call puts the slots in front again.
        IEnumerator Centering()
        {
            var keep = FindFirstObjectByType<KeepPlayerCentered>();
            Player p = null;
            try { p = Singleton<Player>.I; } catch (Exception) { }
            if (keep == null || p == null || p.Head == null) { Check("centering: the save slot screen has the game's KeepPlayerCentered and a player", false, $"KeepPlayerCentered {(keep != null)}, player {(p != null)}"); yield break; }
            float Off()
            {
                Vector3 f = p.Head.forward, t = keep.transform.forward;
                f.y = 0f; t.y = 0f;
                return Vector3.Angle(f, t);
            }
            Vector3 headWas = p.Head.localPosition;
            Quaternion rigWas = p.transform.rotation;
            Vector3 rigAt = p.transform.position;
            p.Head.localPosition = new Vector3(0.05f, 1.6f, 0.04f);
            for (int i = 0; i < 6; i++) yield return null;           // the game's own first centering, with a head that has a place
            float start = Off();
            p.transform.rotation = Quaternion.Euler(0f, 100f, 0f) * p.transform.rotation;
            // the turn is about the rig's origin: put the head back over the scene's center, so only the facing is off
            Vector3 d = keep.transform.position - p.Head.position;
            d.y = 0f;
            p.transform.position += d;
            for (int i = 0; i < 6; i++) yield return null;
            float left = Off();
            int before = RecompTrackingGuard.MenuRecenters;
            RecompTrackingGuard.SimulateMenuRecenter("self-test: the tracking space turned");
            for (int i = 0; i < 6; i++) yield return null;
            float after = Off();
            Check("centering: after the tracking space turns, the save slots are in front of the player again",
                start < 2f && left > 90f && RecompTrackingGuard.MenuRecenters == before + 1 && after < 2f,
                $"facing off by {start:0.0} degrees at first, {left:0.0} after the turn (the game alone leaves it), {after:0.0} after the guard's call; calls {RecompTrackingGuard.MenuRecenters - before}: {RecompTrackingGuard.LastMenuRecenter}");
            p.Head.localPosition = headWas;
            for (int i = 0; i < 3; i++) yield return null;
            Log($"centering: clean-up: head back at {headWas}, rig was at {rigAt} / {rigWas.eulerAngles}, now {p.transform.position} / {p.transform.rotation.eulerAngles}");
        }

        void Finish()
        {
            running = false; refuseQuit = false;
            try { Pause.BlockPauseUnpause = false; } catch (Exception) { }
            Log($"{passed} passed, {failed} failed");
        }

        static IEnumerator WaitFor(Func<bool> cond, float seconds)
        {
            float t0 = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - t0 < seconds)
            {
                bool done;
                try { done = cond(); } catch (Exception) { done = false; }
                if (done) yield break;
                yield return null;
            }
        }

        // ---------------------------------------------------------------- 1. splash
        IEnumerator Splash()
        {
            StartupLoadingScreen sls = null;
            yield return WaitFor(() => (sls = FindFirstObjectByType<StartupLoadingScreen>(FindObjectsInactive.Include)) != null, 10f);
            if (sls == null) { Check("splash: StartupLoadingScreen exists", false); yield break; }
            var screens = (GameObject[])F(sls, "screens");
            Check("splash: three screens", screens != null && screens.Length == 3, screens == null ? "null" : screens.Length.ToString());
            Check("splash: level0's Loading Screen, not the kit's placeholder", sls.gameObject.name == "Loading Screen" && sls.GetComponent<Canvas>() != null
                  && GameObject.Find("Screen0") == null, sls.gameObject.name);
            var voxel = GameObject.Find("voxelEnvGrid Startup");
            int planes = voxel != null ? voxel.GetComponentsInChildren<MeshRenderer>(true).Length : 0;
            bool shaderOk = voxel != null && voxel.GetComponentsInChildren<MeshRenderer>(true).All(r => r.sharedMaterial != null && r.sharedMaterial.shader != null && r.sharedMaterial.shader.isSupported);
            Check("splash: voxel grid, 27 planes with a supported shader", planes == 27 && shaderOk, $"{planes} planes, shader {(planes > 0 ? voxel.GetComponentInChildren<MeshRenderer>(true).sharedMaterial?.shader?.name : "-")}");
            if (screens == null || screens.Length != 3) yield break;
            var seen = new float[3] { -1, -1, -1 };
            var logos = new string[3][];
            float t0 = Time.realtimeSinceStartup;
            float gone = -1;
            while (Time.realtimeSinceStartup - t0 < 180f)
            {
                if (sls == null) { gone = Time.realtimeSinceStartup; break; }     // destroyed with the scene
                for (int i = 0; i < 3; i++)
                    if (seen[i] < 0 && screens[i] != null && screens[i].activeInHierarchy)
                    {
                        seen[i] = Time.realtimeSinceStartup;
                        logos[i] = screens[i].GetComponentsInChildren<Image>(false).Where(im => im.enabled && im.sprite != null).Select(im => im.sprite.name).OrderBy(n => n).ToArray();
                        Log($"screen {i} shown at {seen[i] - t0:F2} s: {string.Join(", ", logos[i])}");
                    }
                yield return null;
            }
            Check("splash: screens shown in order 0, 1, 2", seen[0] >= 0 && seen[1] > seen[0] && seen[2] > seen[1],
                  $"{seen[0] - t0:F2} / {seen[1] - t0:F2} / {seen[2] - t0:F2} s");
            // 2 s + Platform + 2 s before screen 1; content + 2 s before screen 2; 1 s before the scene transition
            Check("splash: screen 1 >= 4 s after screen 0", seen[1] - seen[0] >= 3.9f, $"{seen[1] - seen[0]:F2} s");
            Check("splash: screen 2 >= 2 s after screen 1", seen[2] - seen[1] >= 1.9f, $"{seen[2] - seen[1]:F2} s");
            if (gone > 0) Check("splash: shown >= 1 s before the scene changes", gone - seen[2] >= 0.9f, $"{gone - seen[2]:F2} s");
            for (int i = 0; i < 3; i++)
            {
                var want = Expected[i].OrderBy(n => n).ToArray();
                Check($"splash: screen {i} logos as level0", logos[i] != null && want.SequenceEqual(logos[i]),
                      $"shown [{(logos[i] == null ? "-" : string.Join(", ", logos[i]))}], level0 [{string.Join(", ", want)}]");
            }
        }

        // ---------------------------------------------------------------- 2. menu
        void Menu(MainMenuController menu)
        {
            Check("main menu shown (StartScreen)", menu.isActiveAndEnabled, SceneManager.GetActiveScene().name);
            var label = TmpText(F(menu, "_versionLabel"));
            Check("version label is Application.version", label == Application.version, $"'{label}' vs '{Application.version}'");
            Check("version label is the Quest build's " + QuestVersion, label == QuestVersion,
                  label == QuestVersion ? "" : "PortRun PlayerSettings.bundleVersion must be " + QuestVersion);
            var logo = (GameObject)F(menu, "logo"); var logo2 = (GameObject)F(menu, "logo2");
            Check("menu logo is `logo` (genuine install), not `logo (1)`", logo != null && logo2 != null && logo.activeSelf && !logo2.activeSelf,
                  $"logo {logo?.activeSelf}, logo (1) {logo2?.activeSelf}; EnglishLocale() {Singleton<Settings>.I?.EnglishLocale()}");
        }

        // ---------------------------------------------------------------- 3. slots
        (int, bool) Slots(MainMenuController menu)
        {
            var buttons = ((IEnumerable)F(menu, "_buttons")).Cast<SaveSlotButtonNew>().ToList();
            Check("save selector lists three slots", buttons.Count == 3, buttons.Count.ToString());
            var used = new bool[3];
            for (int i = 0; i < buttons.Count && i < 3; i++)
            {
                var b = buttons[i];
                var dir = Path.Combine(RecompPaths.PersistentDataPath, "SaveData", "Profile" + i, "footlong.base");
                used[i] = Directory.Exists(dir) && Directory.GetFiles(dir, "PlayStats.*").Length > 0;
                var title = TmpText(F(b, "_titleLabel"));
                var stats = TmpText(F(b, "_statsLabel")) ?? "";
                var del = (GameObject)F(b, "_deleteButtonObj");
                Check($"slot {i}: title", title == $"Slot {i + 1}", title);
                bool statsOk = used[i]
                    ? stats.StartsWith("XP: ") && stats.Contains("\nLevel: ") && stats.Contains("\nCertifications: ") && stats.Contains("\nWork Orders: ") && stats.Contains("\nPlaytime: ")
                    : stats == "New game";
                Check($"slot {i}: card matches the disk ({(used[i] ? "used" : "no PlayStats file")})", statsOk, stats.Replace("\n", " | "));
                Check($"slot {i}: delete button shown exactly for a used slot", del != null && del.activeSelf == used[i], $"{del?.activeSelf}");
                Check($"slot {i}: the card's button runs SaveSlotButtonNew.LoadSlot", b.GetComponent<Button>() != null
                      && b.GetComponent<Button>().onClick.GetPersistentEventCount() > 0 && b.GetComponent<Button>().onClick.GetPersistentMethodName(0) == "LoadSlot",
                      b.GetComponent<Button>() == null ? "no Button" : b.GetComponent<Button>().onClick.GetPersistentMethodName(0));
            }
            int slot = forcedSlot >= 0 && forcedSlot < 3 ? forcedSlot : Array.IndexOf(used, false);
            if (slot < 0) slot = 0;
            Log($"selecting slot {slot} ({(used[slot] ? "returning player" : "new game")}); persistentDataPath {RecompPaths.PersistentDataPath}");
            return (slot, !used[slot]);
        }

        // ---------------------------------------------------------------- 4-6. select, options, continue
        IEnumerator Select(MainMenuController menu, int slot, bool newGame)
        {
            var buttons = ((IEnumerable)F(menu, "_buttons")).Cast<SaveSlotButtonNew>().ToList();
            var optionsObj = (GameObject)F(menu, "_startupOptionsObj");
            var options = (StartupOptions)F(menu, "_startupOptions");
            var startScene = SceneManager.GetActiveScene();
            try { buttons[slot].GetComponent<Button>().onClick.Invoke(); }
            catch (Exception e) { Check("select slot", false, "threw " + e); yield break; }
            Check("selecting a slot makes it the active profile", SaveManager.CurrentProfileIndex == slot, SaveManager.CurrentProfileIndex.ToString());
            int tweens = DOTween.TweensByTarget(menu.transform)?.Count ?? 0;
            Check("one scale tween on the menu (REPAIRS #319)", tweens == 1, tweens.ToString());
            yield return WaitFor(() => !menu.gameObject.activeSelf && optionsObj.activeInHierarchy, 2f);
            Check("menu hides and startup options show", !menu.gameObject.activeSelf && optionsObj.activeInHierarchy,
                  $"menu {menu.gameObject.activeSelf}, options {optionsObj.activeInHierarchy}");
            if (!optionsObj.activeInHierarchy) yield break;
            for (int i = 0; i < 15; i++) yield return null;            // waitForInit 0.1 s, DelayInitUI
            yield return new WaitForSecondsRealtime(0.25f);

            bool isNew = (bool)F(options, "isNewGame");
            Check("startup options: new game exactly when the slot had no PlayStats", isNew == newGame, $"isNewGame {isNew}");
            var loco = (ToggleGroup)F(options, "locomotionGroup"); var diff = (ToggleGroup)F(options, "difficultyGroup");
            Check("startup options: locomotion and difficulty shown exactly for a new game",
                  loco.gameObject.activeSelf == isNew && diff.gameObject.activeSelf == isNew, $"{loco.gameObject.activeSelf}/{diff.gameObject.activeSelf}");
            var cont = (CanvasGroup)F(options, "continueButton");
            if (isNew)
            {
                ((Toggle)F(options, "standingToggle")).isOn = true;
                ((Toggle)F(options, "smoothToggle")).isOn = true;
                ((Toggle)F(options, "diffNormalToggle")).isOn = true;
            }
            yield return WaitFor(() => cont.interactable, 3f);
            Check("startup options: Continue becomes available", cont.interactable, isNew ? "after standing + smooth + normal" : "returning profile");
            if (!cont.interactable) yield break;
            yield return new WaitForSecondsRealtime(0.6f);              // the 0.5 s fade-in
            var btn = cont.GetComponent<Button>();
            Check("Continue button runs StartupOptions.Continue", btn != null && btn.onClick.GetPersistentEventCount() > 0 && btn.onClick.GetPersistentMethodName(0) == "Continue",
                  btn == null ? "no Button" : btn.onClick.GetPersistentMethodName(0));
            bool runInProgress = false;
            try { runInProgress = Facility.IsRunInProgress(out FacilityRun _); } catch (Exception e) { Log("IsRunInProgress threw " + e.Message); }
            var headY = Singleton<Player>.I != null ? Singleton<Player>.I.Head.localPosition.y : float.NaN;
            refuseQuit = true;
            try { btn.onClick.Invoke(); }
            catch (Exception e) { Check("Continue", false, "threw " + e); }
            var s = Singleton<Settings>.I.settings;
            Check("Continue: seatedMode = the seated toggle", s["seatedMode"].boolValue == ((Toggle)F(options, "seatedToggle")).isOn, s["seatedMode"].boolValue.ToString());
            Check("Continue: calibratedHeight = head height", Mathf.Abs(s["calibratedHeight"].floatValue - headY) < 1e-4f, $"{s["calibratedHeight"].floatValue} vs {headY}");
            if (isNew)
            {
                Check("Continue (new game): smooth locomotion on", s["smoothLocomotion"].boolValue);
                Check("Continue (new game): Normal difficulty = playerDamage 1, npcDamage 1",
                      (int)s["playerDamage"].playerDamageValue == 1 && (int)s["npcDamage"].npcDamageValue == 1,
                      $"{(int)s["playerDamage"].playerDamageValue}/{(int)s["npcDamage"].npcDamageValue}");
            }
            yield return WaitFor(() => SceneManager.GetActiveScene() != startScene &&
                                       (runInProgress ? Singleton<Facility>.I != null : Singleton<HubPlayerStateSaver>.I != null), 120f);
            refuseQuit = false;
            Check("Continue does not ask to quit (Settings.ExitRequested, REPAIRS #320)", !quitAsked);
            bool arrived = SceneManager.GetActiveScene() != startScene && (runInProgress ? Singleton<Facility>.I != null : Singleton<HubPlayerStateSaver>.I != null);
            Check(runInProgress ? "the Facility run resumes" : "the Hub loads", arrived, SceneManager.GetActiveScene().name);
            Check("the selected profile is still active", SaveManager.CurrentProfileIndex == slot, SaveManager.CurrentProfileIndex.ToString());
        }
    }
}
