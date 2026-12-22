using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Footlong;
using Footlong.VendOS.UI;
using UnityEngine;
using UnityEngine.Rendering.Universal;
using UnityEngine.UI;
using UnityEngine.XR;
using ConfiguRApp = Footlong.VendOS.ConfiguR.ConfiguR;
using VendOSApp = Footlong.VendOS.VendOS;

namespace PortTest
{
    // -porttest-recomp: the PC "Recomp" page of the VendOS Configure app (wp-recomp, port/REPAIRS.md #400; RecompPage,
    // RecompSettings, RecompRuntime, RecompSpectatorCamera). Start in a content scene with a Vendo (the Hub). Works with
    // no headset. The user's recomp_settings.json is never written: while the probe runs, the settings file is
    // <-porttest-content dir>/porttest_recomp_settings.json; at the end the user's file is loaded again.
    //  1 Configure opens (VendOS.NavigateAppState(ConfiguR, null)) and initializes; the Recomp page was built.
    //  2 a tab labeled "Recomp" exists and is the LAST tab (last active child of the tab list, one more tab than
    //    Settings.settingsCatogories).
    //  3 the page opens (NavigateAppState(ConfiguR, SettingsAppState("recomp")), as its tab button does): current tab
    //    "recomp", its 8 rows shown, no row of another tab shown.
    //  4 the rows exist in order with the right widget type and label: Spectator Camera (VendOSToggle), Smoothness, FOV
    //    (FreeVendOSSlider), Eye, Mirror Eye, Window Mode (FixedVendOSSlider), Resolution, Refresh Rate (FreeVendOSSlider
    //    in whole steps over the list, its value read-out showing only the current entry: "2560 x 1440", "144 Hz").
    //  5 defaults on the widgets (settings reset to defaults first): spectator off, smoothness 50, FOV 75, Eye = Right
    //    Eye, Mirror Eye = Right Eye and not stored (user, 2026-12-15; also when not measured; only where the provider
    //    does not honor LeftEye / RightEye the eye the build's mirror shows), Window Mode = Borderless Windowed,
    //    Resolution = the display's native size, Refresh Rate = the highest.
    //  6 row states at defaults: Smoothness / FOV / Eye off (spectator off), Mirror Eye on, Resolution / Refresh off.
    //  7 spectator on (VendOSToggle.ToggleOn, what the On button does): RecompSpectatorCamera present; its camera is
    //    non-XR (stereoTargetEye None, allowXRRendering off), renders to the display (no target texture), after the
    //    Head camera (depth), with the Head's culling mask, post-processing flag and volume mask, FOV 75; Smoothness /
    //    FOV / Eye rows on, Mirror Eye off; XR mirror blit mode None (skipped with no XR display).
    //  8 eye and FOV follow the rows (Smoothness 0 first): Right Eye = +x of the head by 20-45 mm (head space), Left
    //    Eye = -x, Centered = 0; FOV row to 100 -> camera fieldOfView 100.
    //  9 spectator off (ToggleOff): the camera object is gone.
    // 10 Mirror Eye not chosen (after the spectator is off): the XR display's preferred mirror blit mode is RightEye
    //    (where the provider does not honor LeftEye / RightEye: the build's own mode). Then the row -> the other eye,
    //    then back (Left Eye, then Right Eye from the default): each stored, and the mode is LeftEye / RightEye (with no
    //    XR display: the mode checks "SKIP", not FAIL).
    // 11 Window Mode -> Full Screen: Resolution / Refresh rows on; -> Windowed / Borderless: off. The window itself is
    //    not changed (window rule; the probe blocks window changes while it runs), checked.
    //  5b Resolution offers every distinct size of Screen.resolutions (+ the native size), Refresh Rate every rate of the
    //    chosen size; whole-number steps; the read-outs show "W x H" and the rate rounded to whole Hz.
    // 12 Resolution row -> another size: stored, read-out follows, the Refresh Rate row steps over that size's rates
    //    (skipped with one size).
    // 13 save + reload: distinct values saved to recomp_settings.json, read back by RecompSettings.Load into a new
    //    object (equal), made current: the widgets show the reloaded values.
    // 14 images: the Recomp page and the game's first Configure page, rendered from in front of the Configure canvas
    //    (orthographic, UI layer) -> <-porttest-content dir>/porttest_recomp_page.png, porttest_recomp_reference.png.
    // Spectator Preview (P1-P9, with the spectator camera on): row Off / grayed without the spectator; on -> panel beside
    //  the page whose texture IS the spectator's output texture (Rectilinear routed through it), hidden from the spectator
    //  camera only; the panel's image equals the final spectator output (downsampled); it follows a head turn; no
    //  recursion (panel placed in front of the spectator: spectator picture unchanged, a Head copy sees it); off ->
    //  frozen last frame; image porttest_recomp_preview.png; leaving the tab removes it, toggle Off; not saved.
    // Spectator effects (Recomp Spectator tab): F0 effects volume on its own layer (not the Head's), profile from
    //  Resources; F1 all Off = today's picture; F2-F4 Bloom / Chromatic Aberration / Film Grain change the spectator
    //  picture, Head render identical, Off restores; F5 motion blur on a camera turn. S1-S5 camera shake via
    //  PortGameEvents (#401) and Player.Damage: bounds, duration, cut-offs, independent of Smoothness, Head untouched.
    //  X1-X3 Screen Effects Off: the hit vignette from Player.Damage is in the Head render, not in the spectator's.
    //  D1-D6 depth of field: far focus, near block at the edge blurred, short pass ignored, dwell racks, racks back.
    //  D7-D10 aiming rule (G17), bare hand; D11-D13 (round 16) a Modern1911 aimed with Smoothness 50 while the head walks
    //  and turns stays far; the support-hand hitbox on the sight line is skipped; a 0.25 s drop-out (shorter than the
    //  0.4 s hold) does not rack.
    //  H1-H6 (round 16) held objects while walking / turning: a block attached to the head keeps its sharpness and gets
    //  ~0 motion vector in Camera and Camera + Objects, a world block and the background blur; the old behavior (no
    //  attached draws) shown for comparison; Head render identical; PNGs porttest_recomp_held_*.png.
    // Tabs: "Recomp" (window + mirror), "Recomp Spectator", "Recomp Graphics" (last).
    // Recomp Graphics (last tab):
    //  G0 engine values at the start = the values RecompGraphics read at boot; G1 unchanged after the pages are built;
    //  G2 offscreen Head-camera render (UI layer excluded, scaled time frozen) identical before / after the pages exist;
    //  G3 rows LOD Distance, Render Scale, Anti-Aliasing (stepped FreeVendOSSlider), Anisotropic Filtering
    //     (FixedVendOSSlider), Reset to Quest Defaults (the game's button row), each default = first option "Quest (...)";
    //  G4 each row changes its engine value (lodBias x3, URP renderScale, URP MSAA, anisotropic ForceEnable; XR eye
    //     scale with a headset); G5 the reset button restores every engine value, setting and widget;
    //  G6 renders: LOD Distance at max differs from the defaults, after reset identical (desktop only).
    //  13b a settings file without the graphics keys loads them as defaults.
    // Oracle: expected values come from the request (row names, order, option labels, defaults) and from the game's own
    // objects (Settings categories, Head camera, XR display), not from the page code. The pause on focus loss is
    // blocked while the probe runs. Logs "[PortTest] recomp: PASS|FAIL|SKIP <check> | <detail>" and
    // "[PortTest] recomp: N passed, M failed, K skipped".
    [DefaultExecutionOrder(32003)]
    public sealed class RecompProbe : MonoBehaviour
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            var args = Environment.GetCommandLineArgs();
            if (Array.IndexOf(args, "-porttest-recomp") < 0) return;
            var go = new GameObject("PortTest.RecompProbe");
            DontDestroyOnLoad(go);
            var p = go.AddComponent<RecompProbe>();
            RecompRuntime.BlockWindow("RecompProbe running (-porttest-recomp)");   // the probe moves the window rows; the window must stay as the run set it
            int i = Array.IndexOf(args, "-porttest-content");
            p.outDir = i >= 0 && i + 1 < args.Length ? args[i + 1] : RecompPaths.PersistentDataPath;
        }

        int passed, failed, skipped;
        string outDir;
        bool running;

        void Check(string what, bool ok, object detail = null)
        {
            if (ok) passed++; else failed++;
            Debug.Log($"[PortTest] recomp: {(ok ? "PASS" : "FAIL")} {what}" + (detail != null ? " | " + detail : ""));
        }

        void Skip(string what, object detail)
        {
            skipped++;
            Debug.Log($"[PortTest] recomp: SKIP {what} | {detail}");
        }

        static void Log(string s) => Debug.Log("[PortTest] recomp: " + s);

        bool freeze;
        float timeScaleBefore = 1f;

        // the render comparisons need a still world: scaled time held at 0 while they run (desktop: the head does not move)
        void Freeze(bool on)
        {
            if (on && !freeze) { timeScaleBefore = Time.timeScale > 0f ? Time.timeScale : 1f; }
            freeze = on;
            Time.timeScale = on ? 0f : timeScaleBefore;
        }

        void LateUpdate()
        {
            if (!running) return;
            if (freeze && Time.timeScale != 0f) Time.timeScale = 0f;
            try
            {
                if (Pause.IsPaused) { Pause.BlockPauseUnpause = false; Pause.ForceUnpauseGame(); Log("game was paused - unpaused"); }
                Pause.BlockPauseUnpause = true;
            }
            catch (Exception) { }
        }

        static IEnumerator Frames(int n)
        {
            for (int i = 0; i < n; i++) yield return null;
        }

        // the Hub has a second Vendo for the onboarding; prefer the main one
        static bool Onboarding(Component c)
        {
            for (var t = c.transform; t != null; t = t.parent)
                if (t.name.Contains("Onboarding")) return true;
            return false;
        }

        // the main Vendo before the onboarding one; then one already up (active, with a current app)
        internal static bool Better(VendOSApp a, VendOSApp b)
        {
            bool ao = Onboarding(a), bo = Onboarding(b);
            if (ao != bo) return !ao;
            int Score(VendOSApp v) => (v.gameObject.activeInHierarchy ? 2 : 0) + (v.CurrentApp != null ? 1 : 0);
            return Score(a) > Score(b);
        }

        internal static string PathOf(Transform t)
        {
            var parts = new List<string>();
            for (; t != null; t = t.parent) parts.Add(t.name + (t.gameObject.activeSelf ? "" : "(off)"));
            parts.Reverse();
            return string.Join("/", parts);
        }

        static object Field(object o, string name)
        {
            for (var t = o.GetType(); t != null; t = t.BaseType)
            {
                var f = t.GetField(name, System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.DeclaredOnly);
                if (f != null) return f.GetValue(o);
            }
            return null;
        }

        // every VendOS and Vendo in the loaded scenes, inactive ones included, and their state
        internal static string Diagnose()
        {
            var parts = new List<string>();
            try
            {
                foreach (var v in FindObjectsByType<VendOSApp>(FindObjectsInactive.Include, FindObjectsSortMode.None))
                {
                    if (v == null || !v.gameObject.scene.IsValid()) continue;
                    var types = new List<string>();
                    foreach (var a in v.AllApps) types.Add(a != null ? a.GetType().Name : "null");
                    parts.Add($"VendOS {PathOf(v.transform)} (scene '{v.gameObject.scene.name}'): activeInHierarchy {v.gameObject.activeInHierarchy}, enabled {v.enabled}, " +
                              $"vendo {(v.Vendo != null ? v.Vendo.name : "null")}, saveData {(typeof(VendOSApp).GetProperty("SaveData")?.GetValue(v) != null)}, canvas {(v.Canvas != null)}, didInit {Field(v, "_didInitialInitialization")}, " +
                              $"current {(v.CurrentApp != null ? v.CurrentApp.name : "none")}, apps {v.AllApps.Count} [{string.Join(",", types)}], children of app container " +
                              $"{((Field(v, "_appContainer") as Transform) != null ? ((Transform)Field(v, "_appContainer")).childCount : -1)}");
                }
                foreach (var d in FindObjectsByType<Vendo>(FindObjectsInactive.Include, FindObjectsSortMode.None))
                {
                    if (d == null || !d.gameObject.scene.IsValid()) continue;
                    string coil;
                    try { coil = d.HasFunctionalSynthCoil.ToString(); } catch (Exception ex) { coil = ex.GetType().Name; }
                    parts.Add($"Vendo {PathOf(d.transform)}: activeInHierarchy {d.gameObject.activeInHierarchy}, enabled {d.enabled}, chips {(d.AttachedCHIPs != null ? d.AttachedCHIPs.Length : -1)}, " +
                              $"synth coil {coil}, os {((Field(d, "_vendOS") as Component) != null ? PathOf(((Component)Field(d, "_vendOS")).transform) : "null")}");
                }
                parts.Add($"scene settings {(SceneSettings.Current != null && SceneSettings.Current.SceneDef != null ? SceneSettings.Current.SceneDef.name : "none")}, loading {FLSceneManager.IsLoadingNewScene}");
            }
            catch (Exception ex) { parts.Add("diagnose failed: " + ex.Message); }
            return parts.Count == 0 ? "no VendOS / Vendo objects at all" : string.Join(" || ", parts);
        }

        static Slider SliderOf(Component row) => row != null ? row.GetComponentInChildren<Slider>(true) : null;

        static float ValueOf(Component row)
        {
            var s = SliderOf(row);
            return s != null ? s.value : float.NaN;
        }

        static void SetValue(Component row, float v)
        {
            var s = SliderOf(row);
            if (s != null) s.value = v;   // the slider's own event path, as a drag
        }

        static Camera HeadCamera()
        {
            try
            {
                var p = Singleton<Player>.I;
                if (p != null && p.Head != null && p.Head.TryGetComponent(out Camera c)) return c;
            }
            catch (Exception) { }
            return null;
        }

        internal static string TextOf(Component root)
        {
            if (root == null) return null;
            foreach (var c in root.GetComponentsInChildren<Component>(true))
            {
                if (c == null) continue;
                var t = c.GetType();
                if (!t.FullName.StartsWith("TMPro.")) continue;
                var prop = t.GetProperty("text");
                if (prop != null) return prop.GetValue(c) as string;
            }
            return null;
        }

        static bool AllSelectablesBlocked(Component row)
        {
            foreach (var s in row.GetComponentsInChildren<Selectable>(true))
                if (s.IsInteractable()) return false;
            return true;
        }

        string userFile;

        IEnumerator Start()
        {
            // the kit's boot Player exists from the first frame (GameBoot's LoadingScene set-up), so wait for the Hub itself:
            // a content scene whose SceneSettings names SceneDef_Hub, no transition, a player (any content scene after 240 s)
            float w0 = Time.realtimeSinceStartup;
            while (true)
            {
                bool settled = Singleton<Player>.I != null && !FLSceneManager.IsLoadingNewScene && FLSceneManager._loadingScreen == null && SceneSettings.Current != null;
                string sceneName = settled && SceneSettings.Current.SceneDef != null ? SceneSettings.Current.SceneDef.name : null;
                if (settled && sceneName != null && sceneName.IndexOf("Hub", StringComparison.OrdinalIgnoreCase) >= 0) { Log($"in scene {sceneName} after {Time.realtimeSinceStartup - w0:0.0} s"); break; }
                if (settled && Time.realtimeSinceStartup - w0 > 240f) { Log($"no Hub after 240 s - using scene {sceneName ?? "(no SceneDef)"}"); break; }
                if (Time.realtimeSinceStartup - w0 > 400f) { Log("no content scene with a player after 400 s - giving up"); yield break; }
                yield return null;
            }
            yield return new WaitForSecondsRealtime(3f);
            running = true;

            // the probe's own settings file; start from defaults
            userFile = RecompSettings.FilePath;
            string file = Path.Combine(outDir, "porttest_recomp_settings.json");
            if (File.Exists(file)) File.Delete(file);
            RecompRuntime.CancelPendingSave();
            RecompSettings.FilePathOverride = file;
            var screenMode = Screen.fullScreenMode;
            int screenW = Screen.width, screenH = Screen.height;
            RecompSettings.ReplaceCurrent(new RecompSettings());
            var defaults = new RecompSettings();
            Log($"settings file for the probe {file} (user's {userFile} untouched); window {screenW}x{screenH} {screenMode}; XR display {(RecompRuntime.ActiveDisplay() != null ? "running" : "none")}; " +
                $"window rule: {RecompRuntime.WindowBlockedReason ?? "applied"}");

            IEnumerator body = Body(defaults, screenMode, screenW, screenH);
            while (true)
            {
                object cur;
                try
                {
                    if (!body.MoveNext()) break;
                    cur = body.Current;
                }
                catch (Exception ex)
                {
                    Check("probe ran without an exception", false, ex.ToString());
                    break;
                }
                yield return cur;
            }
            Cleanup();
            Log($"{passed} passed, {failed} failed, {skipped} skipped");
            running = false;
        }

        void Cleanup()
        {
            try
            {
                if (freeze) Freeze(false);
                RecompRuntime.CancelPendingSave();
                RecompSettings.FilePathOverride = null;
                RecompSettings.ReplaceCurrent(RecompSettings.Load(RecompSettings.FilePath, out _));
                Log($"user's settings ({RecompSettings.FilePath}) current again: " + RecompSettings.Current);
            }
            catch (Exception ex) { Log("cleanup failed: " + ex.Message); }
        }

        IEnumerator Body(RecompSettings defaults, FullScreenMode screenMode, int screenW, int screenH)
        {
            // ---- find the Vendo's VendOS (inactive ones too; the main Vendo before the onboarding one) and bring it up the
            // game's way: Vendo.Awake -> VendOS.Initialize(vendo); VendOS.Start -> ScrapeApps, InitUnlockedApps (App.Init,
            // NavigateHome -> home app Open). No proximity or screen-on logic exists (Vendo/VendOS/PROccludable read).
            VendOSApp vendOS = null;
            float t0 = Time.realtimeSinceStartup;
            while (vendOS == null && Time.realtimeSinceStartup - t0 < 30f)
            {
                foreach (var v in FindObjectsByType<VendOSApp>(FindObjectsInactive.Include, FindObjectsSortMode.None))
                {
                    if (v == null || !v.gameObject.scene.IsValid()) continue;
                    if (vendOS == null || Better(v, vendOS)) vendOS = v;
                }
                if (vendOS == null) yield return null;
            }
            if (vendOS == null) { Check("1 Configure app found", false, "no VendOS in the loaded scenes in 30 s | " + Diagnose()); yield break; }
            Log($"chosen VendOS {PathOf(vendOS.transform)}: active {vendOS.gameObject.activeInHierarchy}, enabled {vendOS.enabled}, current app {(vendOS.CurrentApp != null ? vendOS.CurrentApp.name : "none")}, apps {vendOS.AllApps.Count}");
            if (!vendOS.gameObject.activeInHierarchy)
            {
                // the game shows the Vendo as part of the scene; switch on whatever ancestor is off (logged) so Awake/Start run
                for (var t = vendOS.transform; t != null; t = t.parent)
                    if (!t.gameObject.activeSelf) { Log($"activating inactive {PathOf(t)}"); t.gameObject.SetActive(true); }
                yield return Frames(3);
            }
            if (!vendOS.enabled) { Log("VendOS component was disabled - enabling"); vendOS.enabled = true; yield return Frames(3); }
            t0 = Time.realtimeSinceStartup;
            while ((vendOS.AllApps.Count == 0 || vendOS.CurrentApp == null) && Time.realtimeSinceStartup - t0 < 10f) yield return null;
            if (vendOS.AllApps.Count == 0)
            {
                // Start never completed: run it (the game's own start-up) and report what stops it
                Log("VendOS.Start has not run to the end (no apps) - running it | " + Diagnose());
                try { typeof(VendOSApp).GetMethod("Start", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic)?.Invoke(vendOS, null); }
                catch (Exception ex) { Log("VendOS.Start threw: " + (ex.InnerException ?? ex)); }
                yield return Frames(2);
            }
            if (vendOS.CurrentApp == null && vendOS.AllApps.Count > 0)
            {
                Log("VendOS has apps but no current app - NavigateHome()");
                try { vendOS.NavigateHome(); }
                catch (Exception ex) { Log("NavigateHome threw: " + ex); }
                yield return Frames(2);
            }
            ConfiguRApp conf = null;
            foreach (var a in vendOS.AllApps) if (a is ConfiguRApp c) conf = c;
            if (conf == null || vendOS.CurrentApp == null)
            {
                Check("1 Configure app found", false, $"VendOS {PathOf(vendOS.transform)}: current app {(vendOS.CurrentApp != null ? vendOS.CurrentApp.name : "none")}, ConfiguR in apps {conf != null} | " + Diagnose());
                yield break;
            }
            Log($"VendOS {PathOf(vendOS.transform)}, Configure '{conf.name}' (scene '{conf.gameObject.scene.name}'), initialized before: {conf.PortInitialized}");

            // ---- G0 today's picture before any Recomp page exists: engine values and a Head-camera render (frozen time)
            bool pageExistedBefore = RecompPage.For(conf) != null;
            bool xr = RecompRuntime.ActiveDisplay() != null;
            var engineBefore = RecompGraphics.Read();
            Check("G0 engine values at the probe start = the build's values read at boot (Recomp changes nothing at defaults)",
                engineBefore.SameAs(RecompGraphics.Base), $"now {engineBefore} | boot {RecompGraphics.Base}");
            Texture2D shotBefore = null;
            if (!xr && !pageExistedBefore)
            {
                Freeze(true);
                yield return ShotHead("before_page");
                shotBefore = lastShot;
            }

            // ---- 1 open Configure
            vendOS.NavigateAppState(conf, null);
            t0 = Time.realtimeSinceStartup;
            while (!conf.PortInitialized && Time.realtimeSinceStartup - t0 < 30f) yield return null;
            yield return Frames(2);
            var page = RecompPage.For(conf);
            var gpage = RecompPage.GraphicsFor(conf);
            var hpage = RecompPage.HapticsFor(conf);
            var engineAfterBuild = RecompGraphics.Read();
            Check("G1 engine values unchanged by building the pages (defaults = today's values)", gpage != null && engineAfterBuild.SameAs(engineBefore),
                $"graphics page {(gpage != null)}; after {engineAfterBuild} | before {engineBefore}");
            if (shotBefore != null)
            {
                yield return ShotHead("after_page");
                var d = Diff(shotBefore, lastShot);
                Check("G2 Head-camera render identical before / after the pages exist (within 1/255; UI layer excluded; time frozen)", lastShot != null && d.max <= 1,
                    $"max channel difference {d.max}/255, pixels differing by more than 1: {d.count} of {shotBefore.width * shotBefore.height}");
            }
            else Skip("G2 render identical before / after the pages exist", xr ? "XR display running (the head moves): desktop runs only" : "the pages existed before the probe started");
            if (freeze) Freeze(false);
            Check("1 Configure opens and initializes, Recomp page built", conf.PortInitialized && page != null,
                $"initialized {conf.PortInitialized}, page {(page != null ? "built" : "missing (patch 400 integrated? RecompPage installed?)")}");
            if (page == null) yield break;
            RecompPage.RefreshAll();

            // ---- 2 tab, last
            var tabs = conf.PortTabs;
            var container = conf.PortButtonContainer;
            Transform lastActive = null;
            for (int i = container.childCount - 1; i >= 0 && lastActive == null; i--)
                if (container.GetChild(i).gameObject.activeSelf) lastActive = container.GetChild(i);
            int categories = Singleton<Settings>.I != null && Singleton<Settings>.I.settingsCatogories != null ? Singleton<Settings>.I.settingsCatogories.Count : -1;
            string tabLabel = TextOf(page.Tab), sLabel = TextOf(page.SpectatorTab);
            string gLabel = gpage != null ? TextOf(gpage.Tab) : null;
            string hLabel = hpage != null ? TextOf(hpage.Tab) : null;
            bool order = gpage != null && hpage != null && lastActive == hpage.Tab.transform && page.SpectatorTab != null
                && page.Tab.transform.GetSiblingIndex() == page.SpectatorTab.transform.GetSiblingIndex() - 1
                && page.SpectatorTab.transform.GetSiblingIndex() == gpage.Tab.transform.GetSiblingIndex() - 1
                && gpage.Tab.transform.GetSiblingIndex() == hpage.Tab.transform.GetSiblingIndex() - 1;
            Check("2 'Recomp', 'Recomp Spectator', 'Recomp Graphics', 'RETUBED Haptics' are the last four tabs, in that order",
                tabs.ContainsKey(RecompPage.Key) && tabs.ContainsKey(RecompPage.SpectatorKey) && tabs.ContainsKey(RecompPage.GraphicsKey) && tabs.ContainsKey(RecompPage.HapticsKey)
                && tabLabel == RecompPage.Title && sLabel == RecompPage.SpectatorTitle && gLabel == RecompPage.GraphicsTitle && hLabel == RecompPage.HapticsTitle && order && tabs.Count == categories + 4,
                $"labels '{tabLabel}' / '{sLabel}' / '{gLabel}' / '{hLabel}', last active tab '{(lastActive != null ? TextOf(lastActive) : "none")}', order {order}, tabs {tabs.Count}, game categories {categories}");

            // ---- 3 the pages open (each shows its own rows only)
            var tabDetail = new List<string>();
            bool pagesOk = true;
            foreach (var (key, names) in new[] { (RecompPage.Key, RecompPage.RowOrder), (RecompPage.SpectatorKey, RecompPage.SpectatorRowOrder) })
            {
                vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(key));
                yield return Frames(3);
                bool own = true;
                foreach (var n in names) { var r = page.Row(n); own &= r != null && r.gameObject.activeInHierarchy; }
                int foreign = 0;
                foreach (var k in tabs.Keys)
                {
                    if (k == key) continue;
                    var rows = conf.PortTabRows(k);
                    if (rows != null) foreach (var g in rows) if (g != null && g.activeInHierarchy) foreign++;
                }
                bool ok = conf.PortCurrentTab == key && own && foreign == 0 && vendOS.CurrentApp == conf;
                pagesOk &= ok;
                tabDetail.Add($"'{key}': current '{conf.PortCurrentTab}', own rows shown {own}, other rows shown {foreign}");
            }
            Check("3 the Recomp and Recomp Spectator pages open with their own rows", pagesOk, string.Join("; ", tabDetail));

            // ---- 4 rows, order, types, labels
            var wantList = new List<(string name, Type type)>
            {
                ("Spectator Camera", typeof(VendOSToggle)), ("Smoothness", typeof(FreeVendOSSlider)), ("FOV", typeof(FreeVendOSSlider)),
                ("Eye", typeof(FixedVendOSSlider)), ("Lens", typeof(FixedVendOSSlider)), ("Barrel Strength", typeof(FreeVendOSSlider)),
                ("Spectator Preview", typeof(VendOSToggle)), ("Motion Blur", typeof(FixedVendOSSlider)), ("Bloom", typeof(VendOSToggle)),
                ("Chromatic Aberration", typeof(VendOSToggle)), ("Film Grain", typeof(VendOSToggle)), ("Depth of Field", typeof(VendOSToggle)),
                ("Camera Shake", typeof(FixedVendOSSlider)), ("Screen Effects", typeof(VendOSToggle)),
                ("Mirror Eye", typeof(FixedVendOSSlider)), ("Window Mode", typeof(FixedVendOSSlider)), ("Resolution", typeof(FreeVendOSSlider)),
                ("Refresh Rate", typeof(FreeVendOSSlider)),
            };
            var rowDetail = new List<string>();
            bool rowsOk = page.Rows.Count == wantList.Count;
            int lastSibling = -1;
            foreach (var (wname, wtype) in wantList)
            {
                var r = page.Row(wname);
                string label = RecompPage.RowLabel(r);
                bool ok = r != null && r.GetType() == wtype && label == wname && r.transform.parent == conf.PortInputContainer && r.transform.GetSiblingIndex() > lastSibling;
                if (r != null) lastSibling = r.transform.GetSiblingIndex();
                rowsOk &= ok;
                rowDetail.Add($"{wname}: {(r != null ? r.GetType().Name : "missing")} '{label}'{(ok ? "" : " WRONG")}");
            }
            Check($"4 the {wantList.Count} rows exist in order with the right widget and label (14 on Recomp Spectator, 4 on Recomp)", rowsOk, string.Join("; ", rowDetail));

            // ---- 5 defaults
            var sizes = page.Sizes;
            int nativeIdx = sizes.IndexOf(RecompRuntime.NativeSize);
            var rates = RecompRuntime.RatesFor(sizes[(int)Mathf.Max(0, ValueOf(page.Resolution))]);
            // Right Eye unless the provider is measured not to honor the eyes (then the build's mirror eye, as before)
            int wantMirror = RecompRuntime.MirrorEyesHonored == false && RecompRuntime.MirrorDefaultEye != "Right" ? 0 : 1;
            bool defOk = !page.Spectator.IsOn && Mathf.Approximately(ValueOf(page.Smoothness), defaults.smoothness) && Mathf.Approximately(ValueOf(page.Fov), defaults.fov)
                         && Mathf.Approximately(ValueOf(page.Eye), 2f) && Mathf.Approximately(ValueOf(page.MirrorEye), wantMirror) && RecompSettings.Current.mirrorEye == -1
                         && Mathf.Approximately(ValueOf(page.WindowMode), 1f) && (nativeIdx < 0 || Mathf.Approximately(ValueOf(page.Resolution), nativeIdx))
                         && Mathf.Approximately(ValueOf(page.Refresh), page.Rates.Count - 1) && page.Rates.Count == rates.Count
                         && Mathf.Approximately(ValueOf(page.Lens), 1f) && Mathf.Approximately(ValueOf(page.BarrelStrength), 5f) && RecompSettings.Current.lens == 1
                         && !page.Preview.IsOn && !RecompPreview.On && RecompPreview.Instance == null
                         && Mathf.Approximately(ValueOf(page.MotionBlur), 0f) && !page.Bloom.IsOn && !page.Chromatic.IsOn && !page.FilmGrain.IsOn && !page.DepthOfField.IsOn && Mathf.Approximately(ValueOf(page.Shake), 0f)
                         && page.ScreenEffects.IsOn;
            string mirrorLabels = string.Join(" / ", RecompPage.MirrorEyeLabels);
            defOk &= mirrorLabels == (wantMirror == 1 ? "Left Eye / Right Eye (default)" : "Left Eye (default) / Right Eye");
            Check("5 defaults: Off, 50, 75, Right Eye, Lens Rectilinear, Barrel Strength 40, mirror Right Eye (build's eye if the provider ignores eyes), Borderless Windowed, native size, highest rate", defOk,
                $"spectator {page.Spectator.IsOn}, smoothness {ValueOf(page.Smoothness)}, fov {ValueOf(page.Fov)}, eye {ValueOf(page.Eye)}, lens {ValueOf(page.Lens)}, barrel {ValueOf(page.BarrelStrength)}, mirror {ValueOf(page.MirrorEye)} " +
                $"(expected {wantMirror}; labels '{mirrorLabels}'; build's mirror eye {RecompRuntime.MirrorDefaultEye ?? "not measured"}, provider honors eyes {RecompRuntime.MirrorEyesHonored?.ToString() ?? "not measured"}, " +
                $"stored {RecompSettings.Current.mirrorEye}), window {ValueOf(page.WindowMode)}, " +
                $"resolution {ValueOf(page.Resolution)} of [{string.Join(", ", sizes)}] (native {RecompRuntime.NativeSize} at {nativeIdx}), refresh {ValueOf(page.Refresh)} of {page.Rates.Count}");

            // ---- 5b full lists, discrete steps, one read-out label
            var distinct = new List<Vector2Int>();
            foreach (var r in Screen.resolutions) { var v = new Vector2Int(r.width, r.height); if (!distinct.Contains(v)) distinct.Add(v); }
            if (RecompRuntime.NativeSize.x > 0 && !distinct.Contains(RecompRuntime.NativeSize)) distinct.Add(RecompRuntime.NativeSize);
            bool allSizes = distinct.Count == 0 ? sizes.Count == 1 : (sizes.Count == distinct.Count && distinct.TrueForAll(sizes.Contains));
            var distinctRates = new List<double>();
            var selSize = sizes[Mathf.Clamp(Mathf.RoundToInt(ValueOf(page.Resolution)), 0, sizes.Count - 1)];
            foreach (var r in Screen.resolutions)
                if (r.width == selSize.x && r.height == selSize.y && r.refreshRateRatio.denominator != 0 && !distinctRates.Exists(x => System.Math.Abs(x - r.refreshRateRatio.value) < 0.01))
                    distinctRates.Add(r.refreshRateRatio.value);
            bool allRates = distinctRates.Count == 0 ? page.Rates.Count == 1 : page.Rates.Count == distinctRates.Count;
            string resText = RecompPage.StepText(page.Resolution), rateText = RecompPage.StepText(page.Refresh);
            double topRate = page.Rates[page.Rates.Count - 1].value;
            bool textsOk = resText == $"{selSize.x} x {selSize.y}" && rateText != null && rateText.EndsWith(" Hz")
                           && (rateText == System.Math.Round(topRate).ToString("0", System.Globalization.CultureInfo.InvariantCulture) + " Hz"
                               || rateText == topRate.ToString("0.##", System.Globalization.CultureInfo.InvariantCulture) + " Hz");
            bool steps = SliderOf(page.Resolution).wholeNumbers && SliderOf(page.Refresh).wholeNumbers
                         && Mathf.Approximately(SliderOf(page.Resolution).maxValue, sizes.Count - 1) && Mathf.Approximately(SliderOf(page.Refresh).maxValue, page.Rates.Count - 1);
            Check("5b Resolution / Refresh Rate: every size and rate, whole steps, one read-out label", allSizes && allRates && textsOk && steps,
                $"sizes {sizes.Count} (display {distinct.Count}), rates {page.Rates.Count} (display {distinctRates.Count}), read-outs '{resText}' / '{rateText}', whole steps {steps}");

            // ---- 6 states at defaults
            Check("6 row states at defaults (spectator rows off, Mirror Eye on, Resolution/Refresh off)",
                !RecompPage.RowEnabled(page.Smoothness) && !RecompPage.RowEnabled(page.Fov) && !RecompPage.RowEnabled(page.Eye) && RecompPage.RowEnabled(page.MirrorEye)
                && !RecompPage.RowEnabled(page.Lens) && !RecompPage.RowEnabled(page.BarrelStrength) && !RecompPage.RowEnabled(page.SpectatorResolution) && !RecompPage.RowEnabled(page.SpectatorMsaa) && !RecompPage.RowEnabled(page.Preview)
                && !RecompPage.RowEnabled(page.MotionBlur) && !RecompPage.RowEnabled(page.Bloom) && !RecompPage.RowEnabled(page.Chromatic)
                && !RecompPage.RowEnabled(page.FilmGrain) && !RecompPage.RowEnabled(page.DepthOfField) && !RecompPage.RowEnabled(page.Shake) && !RecompPage.RowEnabled(page.ScreenEffects)
                && !RecompPage.RowEnabled(page.Resolution) && !RecompPage.RowEnabled(page.Refresh) && RecompPage.RowEnabled(page.Spectator) && RecompPage.RowEnabled(page.WindowMode)
                && AllSelectablesBlocked(page.Smoothness) && AllSelectablesBlocked(page.Resolution),
                $"smoothness {RecompPage.RowEnabled(page.Smoothness)}, fov {RecompPage.RowEnabled(page.Fov)}, eye {RecompPage.RowEnabled(page.Eye)}, mirror {RecompPage.RowEnabled(page.MirrorEye)}, " +
                $"resolution {RecompPage.RowEnabled(page.Resolution)}, refresh {RecompPage.RowEnabled(page.Refresh)}");

            // ---- 7 spectator on
            var display = RecompRuntime.ActiveDisplay();
            page.Spectator.ToggleOn();
            yield return Frames(3);
            var spec = RecompSpectatorCamera.Instance;
            var head = HeadCamera();
            if (spec == null || spec.Camera == null || head == null)
            {
                Check("7 spectator on creates the spectator camera", false, $"instance {(spec != null)}, head camera {(head != null ? head.name : "none")}, setting {RecompSettings.Current.spectator}");
            }
            else
            {
                var cam = spec.Camera;
                var cd = cam.GetComponent<UniversalAdditionalCameraData>();
                var hd = head.GetComponent<UniversalAdditionalCameraData>();
                bool camOk = RecompSettings.Current.spectator && cam.enabled && cam.stereoTargetEye == StereoTargetEyeMask.None && cd != null && !cd.allowXRRendering
                             && cam.targetTexture == null && cam.depth > head.depth && cam.cullingMask == head.cullingMask && Mathf.Approximately(cam.fieldOfView, 75f)
                             && (hd == null || (cd.renderPostProcessing == hd.renderPostProcessing && (cd.volumeLayerMask.value & ~(1 << RecompSpectatorFx.Layer)) == hd.volumeLayerMask.value
                                 && (cd.volumeLayerMask.value & (1 << RecompSpectatorFx.Layer)) != 0 && (hd.volumeLayerMask.value & (1 << RecompSpectatorFx.Layer)) == 0));
                bool statesOk = RecompPage.RowEnabled(page.Smoothness) && RecompPage.RowEnabled(page.Fov) && RecompPage.RowEnabled(page.Eye) && !RecompPage.RowEnabled(page.MirrorEye)
                                && RecompPage.RowEnabled(page.Lens) && !RecompPage.RowEnabled(page.BarrelStrength) && RecompPage.RowEnabled(page.SpectatorResolution) && RecompPage.RowEnabled(page.SpectatorMsaa) && RecompPage.RowEnabled(page.Preview)
                                && RecompPage.RowEnabled(page.MotionBlur) && RecompPage.RowEnabled(page.DepthOfField) && RecompPage.RowEnabled(page.Shake) && RecompPage.RowEnabled(page.ScreenEffects);
                Check("7 spectator on: non-XR camera to the display after the Head, Head's mask / post / volumes, FOV 75; rows switch", camOk && statesOk,
                    $"eye {cam.stereoTargetEye}, xr {cd?.allowXRRendering}, target {(cam.targetTexture != null ? "texture" : "display")}, depth {cam.depth} (head {head.depth}), " +
                    $"mask 0x{cam.cullingMask:X} (head 0x{head.cullingMask:X}), post {cd?.renderPostProcessing} (head {hd?.renderPostProcessing}), volumes 0x{cd?.volumeLayerMask.value:X} " +
                    $"(head 0x{hd?.volumeLayerMask.value:X}), fov {cam.fieldOfView}; rows smoothness/fov/eye {statesOk}");
                if (display != null)
                    Check("7b XR mirror blit off under the spectator camera", display.GetPreferredMirrorBlitMode() == XRMirrorViewBlitMode.None, $"mode {RecompRuntime.ModeName(display.GetPreferredMirrorBlitMode())}");
                else
                    Skip("7b XR mirror blit off under the spectator camera", "no XR display running");

                // ---- 8 eye and FOV
                SetValue(page.Smoothness, 0f);
                SetValue(page.Eye, 2f);
                yield return Frames(3);
                float xRight = head.transform.InverseTransformPoint(cam.transform.position).x;
                SetValue(page.Eye, 0f);
                yield return Frames(3);
                float xLeft = head.transform.InverseTransformPoint(cam.transform.position).x;
                SetValue(page.Eye, 1f);
                yield return Frames(3);
                float xCenter = head.transform.InverseTransformPoint(cam.transform.position).x;
                float angCenter = Quaternion.Angle(cam.transform.rotation, head.transform.rotation);
                SetValue(page.Eye, 2f);
                SetValue(page.Fov, 100f);
                yield return Frames(3);
                Check("8 eye and FOV follow the rows (Right +x, Left -x, Centered 0; FOV 100)",
                    xRight > 0.02f && xRight < 0.045f && xLeft < -0.02f && xLeft > -0.045f && Mathf.Abs(xCenter) < 0.001f && angCenter < 0.5f
                    && Mathf.Approximately(cam.fieldOfView, 100f) && RecompSettings.Current.smoothness == 0f && RecompSettings.Current.eye == 2 && RecompSettings.Current.fov == 100f,
                    $"head-space x: right {xRight * 1000f:0.0} mm, left {xLeft * 1000f:0.0} mm, center {xCenter * 1000f:0.0} mm ({angCenter:0.00} deg), source {spec.EyeSource}; fov {cam.fieldOfView}; " +
                    $"stored smoothness {RecompSettings.Current.smoothness}, eye {RecompSettings.Current.eye}, fov {RecompSettings.Current.fov}");

                // ---- L lens
                yield return LensChecks(page, spec, display != null);

                // ---- P spectator preview
                yield return PreviewChecks(vendOS, conf, page, spec, display != null);

                // ---- F spectator post-processing, S camera shake, X screen effects, D depth of field
                vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.SpectatorKey));
                yield return Frames(2);
                yield return EffectsChecks(page, spec, display != null);
                // depth of field before the damage tests (S4, X1): the hit vignette must not cover its pictures
                yield return DofChecks(page, spec, display != null);
                yield return ShakeChecks(page, spec);
                yield return ScreenEffectsChecks(page, spec, display != null);
            }

            // ---- 9 spectator off
            page.Spectator.ToggleOff();
            yield return Frames(3);
            Check("9 spectator off removes the camera", RecompSpectatorCamera.Instance == null && GameObject.Find("Recomp spectator camera (port)") == null && !RecompSettings.Current.spectator
                && RecompPage.RowEnabled(page.MirrorEye) && !RecompPage.RowEnabled(page.Eye),
                $"instance {(RecompSpectatorCamera.Instance != null)}, object {(GameObject.Find("Recomp spectator camera (port)") != null)}, setting {RecompSettings.Current.spectator}");

            // ---- 10 mirror eye
            // not chosen: RightEye (the default), or the build's own mode where the provider does not honor the eyes
            bool eyesIgnored = RecompRuntime.MirrorEyesHonored == false;
            int modeDefault = display != null ? display.GetPreferredMirrorBlitMode() : int.MinValue;
            int storedDefault = RecompSettings.Current.mirrorEye;
            int shownDefault = Mathf.RoundToInt(ValueOf(page.MirrorEye));
            if (display != null)
                Check("10 not chosen: XR mirror blit mode RightEye (the build's own where the provider ignores eyes), row on the default eye",
                    storedDefault == -1 && shownDefault == wantMirror
                    && (eyesIgnored ? modeDefault == RecompRuntime.BootMirrorMode : modeDefault == XRMirrorViewBlitMode.RightEye),
                    $"stored {storedDefault}, row {shownDefault} (expected {wantMirror}), mode {RecompRuntime.ModeName(modeDefault)} (build's {RecompRuntime.ModeName(RecompRuntime.BootMirrorMode)}); " +
                    $"provider honors eyes: {RecompRuntime.MirrorEyesHonored?.ToString() ?? "not measured"}");
            else
                Skip("10 not chosen: XR mirror blit mode RightEye", $"no XR display running (row {shownDefault}, expected {wantMirror}, stored {storedDefault})");
            // the row moves off the shown eye first (setting the value already shown changes nothing): Left, then Right
            int first = 1 - shownDefault;
            SetValue(page.MirrorEye, first);
            yield return Frames(2);
            int modeFirst = display != null ? display.GetPreferredMirrorBlitMode() : int.MinValue;
            int storedFirst = RecompSettings.Current.mirrorEye;
            SetValue(page.MirrorEye, 1 - first);
            yield return Frames(2);
            int modeSecond = display != null ? display.GetPreferredMirrorBlitMode() : int.MinValue;
            int storedSecond = RecompSettings.Current.mirrorEye;
            int storedRight = first == 1 ? storedFirst : storedSecond, storedLeft = first == 1 ? storedSecond : storedFirst;
            int modeRight = first == 1 ? modeFirst : modeSecond, modeLeft = first == 1 ? modeSecond : modeFirst;
            Check("10a Mirror Eye row stores Right / Left", storedRight == 1 && storedLeft == 0, $"stored {storedFirst} then {storedSecond}");
            if (display != null)
                Check("10b XR mirror blit mode follows (RightEye, LeftEye)", modeRight == XRMirrorViewBlitMode.RightEye && modeLeft == XRMirrorViewBlitMode.LeftEye,
                    $"{RecompRuntime.ModeName(modeRight)}, {RecompRuntime.ModeName(modeLeft)}; provider honors eyes: {RecompRuntime.MirrorEyesHonored?.ToString() ?? "not measured"}, build's eye {RecompRuntime.MirrorDefaultEye}");
            else
                Skip("10b XR mirror blit mode follows", "no XR display running: the row is present and stores the choice; the mode call is skipped");

            // ---- 11 window mode -> Resolution / Refresh states; window untouched in a test run
            SetValue(page.WindowMode, 0f);
            yield return Frames(2);
            bool fsOn = RecompPage.RowEnabled(page.Resolution) && RecompPage.RowEnabled(page.Refresh) && RecompSettings.Current.windowMode == 0;
            SetValue(page.WindowMode, 2f);
            yield return Frames(2);
            bool winOff = !RecompPage.RowEnabled(page.Resolution) && !RecompPage.RowEnabled(page.Refresh) && RecompSettings.Current.windowMode == 2;
            SetValue(page.WindowMode, 1f);
            yield return Frames(2);
            bool bwOff = !RecompPage.RowEnabled(page.Resolution) && !RecompPage.RowEnabled(page.Refresh) && RecompSettings.Current.windowMode == 1;
            Check("11a Resolution / Refresh Rate rows only in Full Screen", fsOn && winOff && bwOff, $"Full Screen on {fsOn}, Windowed off {winOff}, Borderless off {bwOff}");
            Check("11b the window is not changed in a test run (window rule)", RecompRuntime.WindowBlockedReason != null && Screen.fullScreenMode == screenMode && Screen.width == screenW && Screen.height == screenH,
                $"rule: {RecompRuntime.WindowBlockedReason ?? "none (would apply)"}; window {Screen.width}x{Screen.height} {Screen.fullScreenMode} (start {screenW}x{screenH} {screenMode})");

            // ---- 12 resolution -> refresh list
            if (sizes.Count >= 2)
            {
                SetValue(page.WindowMode, 0f);
                int other = (int)ValueOf(page.Resolution) == 0 ? 1 : 0;
                SetValue(page.Resolution, other);
                yield return Frames(2);
                var want = RecompRuntime.RatesFor(sizes[other]);
                Check("12 Resolution row stores the size; Refresh Rate lists that size's rates",
                    RecompSettings.Current.width == sizes[other].x && RecompSettings.Current.height == sizes[other].y && page.RatesSize == sizes[other] && page.Rates.Count == want.Count
                    && Mathf.Approximately(SliderOf(page.Refresh).maxValue, want.Count - 1) && RecompPage.StepText(page.Resolution) == $"{sizes[other].x} x {sizes[other].y}"
                    && RecompPage.StepText(page.Refresh) != null && RecompPage.StepText(page.Refresh).EndsWith(" Hz"),
                    $"stored {RecompSettings.Current.width}x{RecompSettings.Current.height}, read-out '{RecompPage.StepText(page.Resolution)}', rates for {page.RatesSize}: {page.Rates.Count} " +
                    $"(expected {want.Count}), slider max {SliderOf(page.Refresh).maxValue}, rate read-out '{RecompPage.StepText(page.Refresh)}'");
                SetValue(page.WindowMode, 1f);
            }
            else Skip("12 Resolution row -> Refresh Rate list", $"the display offers {sizes.Count} size");

            // ---- 13 save + reload
            var s = RecompSettings.Current;
            s.spectator = false; s.smoothness = 30f; s.fov = 110f; s.eye = 0; s.mirrorEye = 1; s.windowMode = 2;
            s.width = sizes[0].x; s.height = sizes[0].y;
            s.lodBiasScale = 3f; s.renderScale = 1.4f; s.msaa = 4; s.anisotropic = 1; s.lens = 1; s.barrelStrength = 55f; s.motionBlurMode = 2; s.bloom = true; s.depthOfField = true; s.cameraShake = true; s.screenEffects = false;
            RecompSettings.NotifyChanged(saveNow: true);
            var expect = RecompSettings.Current.Clone();
            var reloaded = RecompSettings.Load(RecompSettings.FilePath, out bool fromFile);
            RecompSettings.ReplaceCurrent(reloaded);
            yield return Frames(2);
            Check("13 settings persist through save + reload (file, new object, widgets)",
                fromFile && reloaded.SameAs(expect) && Mathf.Approximately(ValueOf(page.Fov), 110f) && Mathf.Approximately(ValueOf(page.Smoothness), 30f)
                && Mathf.Approximately(ValueOf(page.Eye), 0f) && Mathf.Approximately(ValueOf(page.MirrorEye), 1f) && Mathf.Approximately(ValueOf(page.WindowMode), 2f),
                $"from file {fromFile}, equal {reloaded.SameAs(expect)} ({reloaded}); widgets fov {ValueOf(page.Fov)}, smoothness {ValueOf(page.Smoothness)}, eye {ValueOf(page.Eye)}, " +
                $"mirror {ValueOf(page.MirrorEye)}, window {ValueOf(page.WindowMode)}");

            // missing keys (a file from before the graphics levers) = defaults
            string oldFile = Path.Combine(outDir, "porttest_recomp_settings_old.json");
            File.WriteAllText(oldFile, "{\"version\":1,\"spectator\":false,\"fov\":90.0}");
            var old = RecompSettings.Load(oldFile, out bool oldFromFile);
            Check("13b missing keys load as defaults (graphics Quest, Lens Barrel)", oldFromFile && old.GraphicsAreDefault && old.fov == 90f && old.smoothness == 30f && old.eye == 2
                && old.lens == 1 && old.barrelStrength == 5f && !old.bloom && old.motionBlurMode == 0 && !old.depthOfField && !old.cameraShake && old.screenEffects,
                $"{old}");
            File.WriteAllText(oldFile, "{\"version\":1,\"spectator\":true,\"motionBlur\":true}");
            var mig = RecompSettings.Load(oldFile, out _);
            // Anti-Aliasing is stored by sample count (0 = Quest), not by option index: files from the old option order
            // (Quest, Off, 4x, 8x) keep their meaning under the new one (Off, Quest, 4x, 8x)
            File.WriteAllText(oldFile, "{\"version\":1,\"msaa\":4}");
            var aa4 = RecompSettings.Load(oldFile, out _);
            File.WriteAllText(oldFile, "{\"version\":1,\"msaa\":1}");
            var aaOff = RecompSettings.Load(oldFile, out _);
            if (gpage != null)
                Check("13d Anti-Aliasing saved by value: 4 -> '4x MSAA', 1 -> 'Off', missing -> Quest, under the new option order",
                    aa4.msaa == 4 && aaOff.msaa == 1 && old.msaa == 0 && gpage.MsaaLabels[gpage.MsaaOptions.IndexOf(4)] == "4x MSAA" && gpage.MsaaLabels[gpage.MsaaOptions.IndexOf(1)] == "Off"
                    && gpage.MsaaLabels[gpage.MsaaOptions.IndexOf(0)].StartsWith("Quest ("),
                    $"options [{string.Join(", ", gpage.MsaaLabels)}]");
            Check("13c migration: the old Motion Blur On (bool) loads as Camera; missing loads as Off", mig.motionBlurMode == 1 && !mig.motionBlur && old.motionBlurMode == 0,
                $"old true -> {(RecompSettings.MotionBlurMode)mig.motionBlurMode}, missing -> {(RecompSettings.MotionBlurMode)old.motionBlurMode}");

            // ---- G3..G6 Recomp Graphics rows
            RecompSettings.ReplaceCurrent(new RecompSettings());
            yield return Frames(2);
            if (gpage != null)
                yield return GraphicsChecks(vendOS, conf, gpage, engineBefore, xr);

            // ---- 14 images: the Recomp page next to the game's first page
            RecompSettings.ReplaceCurrent(new RecompSettings());
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.Key));
            yield return Frames(3);
            string pagePng = Path.Combine(outDir, "porttest_recomp_page.png");
            yield return RenderCanvas(conf.transform as RectTransform, pagePng);
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.SpectatorKey));
            yield return Frames(3);
            yield return RenderCanvas(conf.transform as RectTransform, Path.Combine(outDir, "porttest_recomp_spectator_page.png"));
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(conf.PortHomeTab));
            yield return Frames(3);
            string refPng = Path.Combine(outDir, "porttest_recomp_reference.png");
            yield return RenderCanvas(conf.transform as RectTransform, refPng);
            bool images = File.Exists(pagePng) && new FileInfo(pagePng).Length > 0 && File.Exists(refPng) && new FileInfo(refPng).Length > 0;
            string gPng = Path.Combine(outDir, "porttest_recomp_graphics.png");
            string hPng = Path.Combine(outDir, "porttest_recomp_haptics.png");
            if (gpage != null)
            {
                vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.GraphicsKey));
                yield return Frames(3);
                yield return RenderCanvas(conf.transform as RectTransform, gPng);
                images &= File.Exists(gPng) && new FileInfo(gPng).Length > 0;
            }
            if (hpage != null)
            {
                vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.HapticsKey));
                yield return Frames(3);
                yield return RenderCanvas(conf.transform as RectTransform, hPng);
                images &= File.Exists(hPng) && new FileInfo(hPng).Length > 0;
            }
            Check("14 page images written (compare by eye)", images, $"{pagePng}; graphics {gPng}; haptics {hPng}; reference (tab '{conf.PortHomeTab}') {refPng}");
            yield return HandleChecks(vendOS, conf, page, gpage, hpage);
            vendOS.NavigateHome();
        }

        // ------------------------------------------------------------------ handle under the selected option (K)

        static readonly System.Reflection.FieldInfo optionsContainerField = typeof(FixedVendOSSlider).GetField("_optionsContainer", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);

        internal static List<RectTransform> OptionLabels(FixedVendOSSlider r)
        {
            var list = new List<RectTransform>();
            if (r != null && optionsContainerField?.GetValue(r) is Transform c)
                foreach (Transform t in c) if (t.gameObject.activeSelf && t is RectTransform rt) list.Add(rt);
            return list;
        }

        // the handle's center minus the selected option label's center, along the track, in the row's canvas units
        static float HandleOffset(FixedVendOSSlider r, out int index, out int count)
        {
            Canvas.ForceUpdateCanvases();
            var labels = OptionLabels(r);
            var slider = SliderOf(r);
            count = labels.Count;
            index = slider != null ? Mathf.RoundToInt(slider.value) : -1;
            if (slider == null || slider.handleRect == null || index < 0 || index >= count) return float.NaN;
            var space = r.transform as RectTransform;
            float hx = space.InverseTransformPoint(slider.handleRect.TransformPoint(slider.handleRect.rect.center)).x;
            float lx = space.InverseTransformPoint(labels[index].TransformPoint(labels[index].rect.center)).x;
            return hx - lx;
        }

        // every fixed-option row on our four tabs and two of the game's own: handle under the selected label at the
        // default, the first and the last option (within 3 canvas units)
        IEnumerator HandleChecks(VendOSApp vendOS, ConfiguRApp conf, RecompPage.Page page, RecompPage.Page gpage, RecompPage.Page hpage)
        {
            var rows = new List<(string tab, string name, FixedVendOSSlider row)>();
            foreach (var kv in page.Rows) if (kv.Value is FixedVendOSSlider f) rows.Add((Array.IndexOf(RecompPage.RowOrder, kv.Key) >= 0 ? RecompPage.Key : RecompPage.SpectatorKey, kv.Key, f));
            if (gpage != null) foreach (var kv in gpage.Rows) if (kv.Value is FixedVendOSSlider f) rows.Add((RecompPage.GraphicsKey, kv.Key, f));
            if (hpage != null) foreach (var kv in hpage.Rows) if (kv.Value is FixedVendOSSlider f) rows.Add((RecompPage.HapticsKey, kv.Key, f));
            // the game's own rows (Locomotion: Teleport Mode, Turn Mode) as the reference
            var game = new List<(string tab, string name, FixedVendOSSlider row)>();
            foreach (var key in conf.PortTabs.Keys)
            {
                if (key.StartsWith("recomp")) continue;
                var set = conf.PortTabRows(key);
                if (set == null) continue;
                foreach (var go in set)
                {
                    var f = go != null ? go.GetComponent<FixedVendOSSlider>() : null;
                    string label = RecompPage.RowLabel(f);
                    if (f != null && (label == "Teleport Mode" || label == "Turn Mode")) game.Add((key, label, f));
                }
            }
            var detail = new List<string>();
            var gameOffs = new List<float>();
            bool ok = rows.Count > 0;
            foreach (var group in new[] { (game, true), (rows, false) })
            {
                foreach (var (tab, name, row) in group.Item1)
                {
                    vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(tab));
                    yield return Frames(2);
                    var slider = SliderOf(row);
                    float start = slider.value;
                    var offs = new List<string>();
                    bool rowOk = true;
                    foreach (float v in new[] { start, slider.minValue, slider.maxValue })
                    {
                        if (!group.Item2) slider.value = v; // the game's rows are only measured at their value
                        else if (v != start) continue;
                        yield return Frames(2);
                        float d = HandleOffset(row, out int idx, out int count);
                        offs.Add($"{idx}/{count}: {d:0.0}");
                        if (group.Item2) { if (!float.IsNaN(d)) gameOffs.Add(d); rowOk &= !float.IsNaN(d); }
                        else if (gameOffs.Count > 0) rowOk &= !float.IsNaN(d) && d >= gameOffs.Min() - 1.5f && d <= gameOffs.Max() + 1.5f;
                        else rowOk &= !float.IsNaN(d) && Mathf.Abs(d) <= 3f;
                    }
                    if (!group.Item2) { slider.value = start; yield return Frames(2); }
                    detail.Add($"{(group.Item2 ? "game " : "")}{name} [{string.Join(", ", offs)}]{(rowOk ? "" : " WRONG")}");
                    ok &= rowOk;
                }
            }
            Check("K1 every option slider: handle-to-selected-label offset (default, first, last) within 1.5 canvas units of the range the game's own rows measure",
                ok && game.Count > 0, string.Join("; ", detail) + (game.Count == 0 ? " | no game reference row found" : ""));
            Log("K note: the game's Configure has no free (value read-out) sliders: Float settings get no row in ConfiguR.Opened; our read-out rows keep the read-out centered above the track");
        }

        // ------------------------------------------------------------------ spectator post-processing (F)

        RenderTexture FxTarget()
        {
            int w = 384, h = Mathf.Clamp(Mathf.RoundToInt(384f * Screen.height / Mathf.Max(1, Screen.width)), 120, 384);
            var t = new RenderTexture(w, h, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp fx capture", antiAliasing = PipelineMsaa() };
            t.Create();
            return t;
        }

        void SavePng(Texture2D t, string name)
        {
            try { if (t != null) File.WriteAllBytes(Path.Combine(outDir, name), t.EncodeToPNG()); }
            catch (Exception ex) { Log($"png {name} failed: {ex.Message}"); }
        }

        // F0 volume set-up; F1 all Off = today's picture; F2-F4 Bloom / Chromatic Aberration / Film Grain change the
        // spectator picture, the Head render stays identical, Off restores; F5 motion blur (same head turn with and without)
        IEnumerator EffectsChecks(RecompPage.Page page, RecompSpectatorCamera spec, bool xr)
        {
            var fx = spec.GetComponent<RecompSpectatorFx>();
            var lens = spec.GetComponent<RecompSpectatorLens>();
            var headCam = HeadCamera();
            var hd = headCam != null ? headCam.GetComponent<UniversalAdditionalCameraData>() : null;
            bool volOk = fx != null && fx.EffectsVolume != null && fx.EffectsVolume.gameObject.layer == RecompSpectatorFx.Layer && !fx.EffectsVolume.enabled
                         && hd != null && (hd.volumeLayerMask.value & (1 << RecompSpectatorFx.Layer)) == 0;
            Check("F0 spectator effects volume: own layer (not in the Head's volume mask), disabled with every effect Off, profile from Resources (variants kept)",
                volOk && fx.ProfileFromResources,
                fx == null ? "no RecompSpectatorFx" : $"layer {RecompSpectatorFx.Layer}, enabled {fx.EffectsVolume.enabled}, head volume mask 0x{hd?.volumeLayerMask.value:X}, profile from Resources {fx.ProfileFromResources}");
            if (fx == null || lens == null || xr) { if (xr) Skip("F1-F5 effect renders", "XR display running (the head moves): desktop runs only"); yield break; }

            var target = FxTarget();
            Freeze(true);
            Texture2D a = null, a2 = null;
            yield return CaptureSpectator(lens, target, (o, s) => a = o);
            yield return ShotHead("fx_off");
            var headA = lastShot;
            fx.EffectsVolume.gameObject.SetActive(false);
            yield return CaptureSpectator(lens, target, (o, s) => a2 = o);
            fx.EffectsVolume.gameObject.SetActive(true);
            var d0 = Diff(a, a2);
            Check("F1 every effect Off = today's spectator picture (identical with the effects volume removed)", d0.max <= 1, $"max {d0.max}/255");
            SavePng(a, "porttest_recomp_fx_none.png");

            var list = new List<(string name, VendOSToggle row)> { ("Bloom", page.Bloom), ("Chromatic Aberration", page.Chromatic), ("Film Grain", page.FilmGrain) };
            int n = 2;
            foreach (var (name, row) in list)
            {
                Texture2D b = null, c = null;
                row.ToggleOn();
                yield return Frames(2);
                yield return CaptureSpectator(lens, target, (o, s) => b = o);
                yield return ShotHead("fx_" + name.Replace(" ", "").ToLowerInvariant());
                var headB = lastShot;
                row.ToggleOff();
                yield return Frames(2);
                yield return CaptureSpectator(lens, target, (o, s) => c = o);
                SavePng(b, $"porttest_recomp_fx_{name.Replace(" ", "_").ToLowerInvariant()}.png");
                var dB = Diff(a, b);
                var dH = Diff(headA, headB);
                var dC = Diff(a, c);
                if (dB.count == 0 && name == "Bloom")
                    Skip($"F{n}a {name} changes the spectator picture", "no pixel above the bloom threshold (1.0) in view");
                else
                    Check($"F{n}a {name} changes the spectator picture", dB.count > 0, $"pixels differing {dB.count}, max {dB.max}/255");
                Check($"F{n}b {name}: Head-camera render identical, Off restores the picture", dH.max <= 1 && dC.max <= 1, $"head max {dH.max}/255, off-vs-before max {dC.max}/255");
                n++;
            }

            // F5 motion blur: the same 4 degree turn between two frames, without and with
            Texture2D m0 = null, m1 = null;
            for (int pass = 0; pass < 2; pass++)
            {
                SetValue(page.MotionBlur, pass == 1 ? 1f : 0f);
                lens.CaptureTarget = target;
                yield return Frames(4);
                TurnPlayspace(4f);
                yield return new WaitForEndOfFrame();
                var t = ReadRt(target);
                TurnPlayspace(-4f);
                lens.CaptureTarget = null;
                yield return Frames(3);
                if (pass == 0) m0 = t; else m1 = t;
            }
            yield return ShotHead("fx_motionblur");
            var headM = lastShot;
            SetValue(page.MotionBlur, 0f);
            SavePng(m1, "porttest_recomp_fx_motion_blur.png");
            var dM = Diff(m0, m1);
            var dHM = Diff(headA, headM);
            Check("F5 Motion Blur (Camera) blurs a camera turn in the spectator picture; Head-camera render identical", dM.count > 0 && dHM.max <= 1,
                $"turn without vs with blur: pixels differing {dM.count}, max {dM.max}/255; head max {dHM.max}/255");
            yield return ObjectBlurChecks(page, spec, lens, target, headA);
            Freeze(false);
            target.Release();
            Destroy(target);
        }

        // ------------------------------------------------------------------ Motion Blur "Camera + Objects" (F6-F9)

        // Motion Blur "Camera + Objects", decisive (round 15): camera still, time frozen, 1280 x 720 captures with the
        // pipeline's MSAA. A block 2 m ahead crosses the view in steps of MbStep m per rendered frame, moved by the
        // tracker's own per-frame hook (RecompSpectatorFx.ProbeBeforeSample), and the final picture AND the motion-vector
        // texture are read back at the end of the same moving frame (AsyncGPUReadback, float). Checks: F7a the motion
        // vector at the block is within 20 % of the expected px/frame and ~0 on the background; F7b the debug fill reads
        // back; F7c the block's extent along the motion grows (vs Camera mode) by >= 30 % of travel x intensity;
        // F8 three Head renders with the block parked at one place in the three modes are identical; F9 back to Off.
        public const float MbStep = 0.42f;

        int capMovers, capDraws;
        string capBlurMode = "";
        Vector3 capBlockPos, capVp;
        float capFov;
        float[] capVectors;
        int capVecW, capVecH;

        static float[] ReadVectors(RenderTexture rt)
        {
            if (rt == null) return null;
            var req = UnityEngine.Rendering.AsyncGPUReadback.Request(rt, 0, TextureFormat.RGBAFloat);
            req.WaitForCompletion();
            if (req.hasError) { Log("motion vector read-back failed"); return null; }
            return req.GetData<float>().ToArray();
        }

        static Vector2 VectorAt(float[] data, int w, int h, float u, float v)
        {
            if (data == null) return new Vector2(float.NaN, float.NaN);
            int x = Mathf.Clamp(Mathf.RoundToInt(u * w), 0, w - 1), y = Mathf.Clamp(Mathf.RoundToInt(v * h), 0, h - 1);
            int k = (y * w + x) * 4;
            return new Vector2(data[k] * w, data[k + 1] * h);   // px per frame
        }

        int capSweepCopies, capSweepDraws, capSteps;

        IEnumerator MovingBlockCapture(RecompSpectatorLens lens, RenderTexture target, RenderTexture mvCopy, GameObject block, Transform cam, Action<Texture2D, int> done, GameObject still = null)
        {
            Vector3 start = cam.position + cam.forward * 2f - cam.right * 1.9f;
            Vector3 right = cam.right;
            block.transform.SetPositionAndRotation(start, cam.rotation);
            lens.CaptureTarget = target;
            RecompObjectMotionPass.DebugCopyTarget = mvCopy;
            yield return Frames(4);
            int steps = 0, maxDrawn = 0;
            // 'still' (F7e): a STATIC block, placed once, 0.6 of the way to the point 0.25 m behind where the moving block
            // is at the capture (step 9: in its trail). Round 19: recomp-reg placed it with the moving block every frame,
            // so it moved too (a mover with its own velocity and trail: interior difference 16/255) - a probe fault.
            Vector3 camPos = cam.position;
            Quaternion camRot = cam.rotation;
            if (still != null) still.transform.SetPositionAndRotation(camPos + ((start + right * (MbStep * 9 - 0.25f)) - camPos) * 0.6f, camRot);
            RecompSpectatorFx.ProbeBeforeSample = () =>
            {
                steps++;
                block.transform.position = start + right * (MbStep * steps);
            };
            int f0 = Time.frameCount;
            while (steps < 8 && Time.frameCount - f0 < 30)
            {
                yield return null;
                maxDrawn = Mathf.Max(maxDrawn, RecompSpectatorFx.ObjectPassWorldMovers);
            }
            yield return new WaitForEndOfFrame();
            // all of the same (moving) frame
            capMovers = RecompSpectatorFx.ObjectPassWorldMovers;
            capDraws = RecompObjectMotionPass.LastDraws;
            capSweepCopies = RecompSpectatorFx.ObjectPassSweepCopies;
            capSweepDraws = RecompObjectMotionPass.LastSweepDraws;
            capSteps = steps;
            capBlurMode = RecompSpectatorFx.MotionBlurModeNow;
            capBlockPos = block.transform.position;
            var sc = RecompSpectatorCamera.Instance != null ? RecompSpectatorCamera.Instance.Camera : null;
            capVp = sc != null ? sc.WorldToViewportPoint(capBlockPos) : Vector3.zero;
            capFov = sc != null ? sc.fieldOfView : 60f;
            var t = ReadRt(target);
            capVectors = ReadVectors(mvCopy);
            capVecW = mvCopy.width; capVecH = mvCopy.height;
            RecompSpectatorFx.ProbeBeforeSample = null;
            RecompObjectMotionPass.DebugCopyTarget = null;
            lens.CaptureTarget = null;
            yield return Frames(2);
            done(t, maxDrawn);
        }

        // the block's extent (px) along x on its center row: pixels differing from the no-block picture by more than half
        // of that row's largest difference
        static int ExtentAlongX(Texture2D withBlock, Texture2D without, int row, int x0, int x1)
        {
            float max = 0f;
            var d = new float[x1 - x0];
            for (int x = x0; x < x1; x++)
            {
                Color a = withBlock.GetPixel(x, row), b = without.GetPixel(x, row);
                d[x - x0] = Mathf.Abs(a.r - b.r) + Mathf.Abs(a.g - b.g) + Mathf.Abs(a.b - b.b);
                max = Mathf.Max(max, d[x - x0]);
            }
            if (max <= 0.02f) return 0;
            int first = -1, last = -1;
            for (int i = 0; i < d.Length; i++) if (d[i] > max * 0.5f) { if (first < 0) first = i; last = i; }
            return first < 0 ? 0 : last - first + 1;
        }

        // columns of the trail outside the silhouette (see F7d)
        static int TrailBeyond(Texture2D cam, Texture2D obj, Texture2D without, int row, int x0, int x1, out int first, out int last)
        {
            int n = x1 - x0;
            var dc = new float[n];
            var dob = new float[n];
            float max = 0f;
            for (int x = x0; x < x1; x++)
            {
                float a = 0f, b = 0f; int k = 0;
                for (int y = Mathf.Max(0, row - 2); y <= Mathf.Min(cam.height - 1, row + 2); y++)
                {
                    Color c = cam.GetPixel(x, y), o = obj.GetPixel(x, y), w = without.GetPixel(x, y);
                    a += Mathf.Abs(c.r - w.r) + Mathf.Abs(c.g - w.g) + Mathf.Abs(c.b - w.b);
                    b += Mathf.Abs(o.r - w.r) + Mathf.Abs(o.g - w.g) + Mathf.Abs(o.b - w.b);
                    k++;
                }
                dc[x - x0] = a / Mathf.Max(1, k);
                dob[x - x0] = b / Mathf.Max(1, k);
                max = Mathf.Max(max, dc[x - x0]);
            }
            first = -1; last = -1;
            for (int i = 0; i < n; i++) if (dc[i] > max * 0.5f) { if (first < 0) first = i; last = i; }
            if (first < 0) return 0;
            float t = Mathf.Max(0.05f, 0.1f * max);
            int beyond = 0;
            for (int i = 0; i < n; i++) if ((i < first - 1 || i > last + 1) && dob[i] > t) beyond++;
            first += x0; last += x0;
            return beyond;
        }

        static Texture2D Crop(Texture2D t, RectInt r)
        {
            r = new RectInt(Mathf.Clamp(r.x, 0, t.width - 1), Mathf.Clamp(r.y, 0, t.height - 1), 0, 0) { width = Mathf.Min(r.width, t.width - Mathf.Clamp(r.x, 0, t.width - 1)), height = Mathf.Min(r.height, t.height - Mathf.Clamp(r.y, 0, t.height - 1)) };
            var c = new Texture2D(Mathf.Max(1, r.width), Mathf.Max(1, r.height), TextureFormat.RGBA32, false);
            c.SetPixels(t.GetPixels(r.x, r.y, c.width, c.height));
            c.Apply(false);
            return c;
        }

        IEnumerator ObjectBlurChecks(RecompPage.Page page, RecompSpectatorCamera spec, RecompSpectatorLens lens, RenderTexture smallTarget, Texture2D headA)
        {
            var cam = spec.Camera.transform;
            var block = MakeBlock();
            block.transform.localScale = new Vector3(0.25f, 0.25f, 0.25f);
            var target = new RenderTexture(1280, 720, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp mb capture", antiAliasing = PipelineMsaa() };
            target.Create();
            var mvCopy = new RenderTexture(1280, 720, 0, RenderTextureFormat.ARGBHalf, RenderTextureReadWrite.Linear) { name = "PortTest recomp motion vectors" };
            mvCopy.Create();
            Check("F6 Motion Blur row: Off / Camera / Camera + Objects", page.MotionBlur != null && Mathf.Approximately(SliderOf(page.MotionBlur).maxValue, 2f),
                $"options {(page.MotionBlur != null ? SliderOf(page.MotionBlur).maxValue + 1 : 0)}");

            // the background without the block (Off), and the Off picture with the block parked (for F9)
            SetValue(page.MotionBlur, 0f);
            yield return Frames(2);
            block.SetActive(false);
            lens.CaptureTarget = target;
            yield return Frames(4);
            yield return new WaitForEndOfFrame();
            var noBlock = ReadRt(target);
            lens.CaptureTarget = null;
            block.SetActive(true);

            Texture2D camShot = null, objShot = null;
            int drawnCam = 0, drawnObj = 0;
            SetValue(page.MotionBlur, 1f);
            yield return Frames(3);
            yield return MovingBlockCapture(lens, target, mvCopy, block, cam, (t, d) => { camShot = t; drawnCam = d; });
            var camPos = capBlockPos;
            SetValue(page.MotionBlur, 2f);
            yield return Frames(3);
            RecompObjectMotionPass.DebugLog = true;
            int exec0 = RecompObjectMotionPass.Executed, draws0 = RecompObjectMotionPass.DrawsIssued, rec0 = RecompSpectatorFx.ObjectPassEnqueued;
            yield return MovingBlockCapture(lens, target, mvCopy, block, cam, (t, d) => { objShot = t; drawnObj = d; });
            RecompObjectMotionPass.DebugLog = false;
            var vectors = capVectors;
            int vw = capVecW, vh = capVecH;
            Log($"F7 diagnostics: pass enqueued {RecompSpectatorFx.ObjectPassEnqueued - rec0}, executed {RecompObjectMotionPass.Executed - exec0}, draws issued {RecompObjectMotionPass.DrawsIssued - draws0}; " +
                $"in the captured frame: movers {capMovers}, draws {capDraws}, trail copies {capSweepCopies}, sweep draws (previous frame's pass) {capSweepDraws}, spectator MotionBlur mode {capBlurMode}");

            // F7a vectors
            Vector3 vpB = capVp;   // the spectator's projection in the captured frame (the 16:9 capture)
            float pxPerMeter = 0.5f * 720f / Mathf.Tan(capFov * 0.5f * Mathf.Deg2Rad) / 2f;
            float expected = MbStep * pxPerMeter;
            var atBlock = VectorAt(vectors, vw, vh, vpB.x, vpB.y);
            var atBg = VectorAt(vectors, vw, vh, vpB.x < 0.5f ? 0.9f : 0.1f, 0.85f);
            Check("F7a motion vector at the moving block within 20 % of its per-frame travel; ~0 on the background",
                !float.IsNaN(atBlock.x) && Mathf.Abs(atBlock.magnitude - expected) <= 0.2f * expected && atBg.magnitude < 0.5f,
                $"block {atBlock.x:0.0},{atBlock.y:0.0} px/frame (expected ~{expected:0.0} along x), background {atBg.x:0.0},{atBg.y:0.0} px/frame");

            // F7b the target path: a frame with the debug fill (0.01 UV everywhere)
            RecompObjectMotionPass.DebugFill = true;
            RecompObjectMotionPass.DebugCopyTarget = mvCopy;
            lens.CaptureTarget = target;
            yield return Frames(3);
            yield return new WaitForEndOfFrame();
            var fillData = ReadVectors(mvCopy);
            lens.CaptureTarget = null;
            RecompObjectMotionPass.DebugFill = false;
            RecompObjectMotionPass.DebugCopyTarget = null;
            var fillAt = VectorAt(fillData, mvCopy.width, mvCopy.height, 0.25f, 0.5f);
            Check("F7b debug fill (0.01 UV) reads back from the motion-vector texture", !float.IsNaN(fillAt.x) && Mathf.Abs(fillAt.x - 0.01f * mvCopy.width) < 1f,
                $"reads {fillAt.x:0.0} px/frame (expected {0.01f * mvCopy.width:0.0})");

            // F7c the picture: the block's extent along the motion
            SavePng(camShot, "porttest_recomp_mb_camera_moving.png");
            SavePng(objShot, "porttest_recomp_mb_objects_moving.png");
            int cx = Mathf.RoundToInt(vpB.x * 1280f), cy = Mathf.Clamp(Mathf.RoundToInt(vpB.y * 720f), 0, 719);
            var crop = new RectInt(cx - 160, cy - 80, 320, 160);
            SavePng(Crop(camShot, crop), "porttest_recomp_mb_camera_moving_crop.png");
            SavePng(Crop(objShot, crop), "porttest_recomp_mb_objects_moving_crop.png");
            int x0 = Mathf.Clamp(cx - 200, 0, 1279), x1 = Mathf.Clamp(cx + 200, 1, 1280);
            int wCam = ExtentAlongX(camShot, noBlock, cy, x0, x1), wObj = ExtentAlongX(objShot, noBlock, cy, x0, x1);
            float wantGrow = 0.3f * expected * RecompSpectatorFx.ObjectBlurIntensity;
            float dFar = MeanDiff(camShot, objShot, new RectInt(vpB.x < 0.5f ? 1100 : 60, 560, 120, 120));
            // round 17: URP's MotionBlur has no velocity dilation (CameraMotionBlur.shader reads the velocity at the
            // shaded pixel only), so a moving object is smeared INSIDE its own silhouette (its pixels gather the background
            // along its motion), not drawn longer; recomp15's "72 vs 0 px" compared against a Camera shot whose block had
            // not moved (the tracker hook did not run in Camera mode then). Since round 16 both shots have the block at the
            // same place: Camera + Objects must change the block region (smear) and nothing else.
            var blockRect = new RectInt(Mathf.Clamp(cx - 24, 0, 1232), Mathf.Clamp(cy - 16, 0, 688), 48, 32);
            float dBlock = MeanDiff(camShot, objShot, blockRect);
            Check("F7c Camera + Objects: the moving block is smeared (its region differs from Camera mode, same place); the still background identical",
                dBlock >= 3f && dFar <= 1f && drawnObj > 0 && drawnCam == 0 && capMovers >= 1 && capDraws >= 1,
                $"block region {blockRect} mean difference Camera vs Camera + Objects {dBlock:0.0}/255 (need 3); extent along the motion: Camera {wCam} px, Camera + Objects {wObj} px (not a criterion: no dilation, wanted +{wantGrow:0.0} before); background mean difference {dFar:0.0}/255; " +
                $"world movers in the pass: Camera {drawnCam}, Camera + Objects {drawnObj}; block in Camera at {camPos}, Objects at {capBlockPos}");

            // F7d trails (round 18): the streak extends BEYOND the silhouette along the motion. Same tracker frame, block
            // at the same place in both shots; per column, the mean over 5 rows of the difference from the no-block
            // picture: the silhouette = Camera-mode columns above half the maximum; the trail = Camera + Objects columns
            // outside it above max(0.05, 10 % of the maximum). Wanted: >= 30 % of (per-frame travel x shutter), shutter =
            // 2 x intensity (URP gathers +-intensity x motion around each pixel).
            float shutter = 2f * RecompSpectatorFx.ObjectBlurIntensity;
            int beyond = TrailBeyond(camShot, objShot, noBlock, cy, x0, x1, out int silFirst, out int silLast);
            float wantBeyond = 0.3f * expected * shutter;
            var above = new RectInt(Mathf.Clamp(cx - 200, 0, 1080), Mathf.Clamp(cy + 70, 0, 660), 400, 50);
            float dAbove = MeanDiff(camShot, objShot, above);
            Check("F7d Camera + Objects trails: the moving block's streak extends beyond its silhouette along the motion; pixels off the path identical",
                beyond >= wantBeyond && dAbove <= 1f && dFar <= 1f,
                $"silhouette columns {silFirst}-{silLast} (Camera), trail columns beyond it {beyond} px (need {wantBeyond:0.0} = 0.3 x {expected:0.0} px/frame x shutter {shutter:0.0}); " +
                $"off the path: above {dAbove:0.00}/255, far {dFar:0.00}/255; trail copies {capSweepCopies}, sweep draws {capSweepDraws}");
            SavePng(Crop(camShot, crop), "porttest_recomp_trail_off_crop.png");
            SavePng(Crop(objShot, crop), "porttest_recomp_trail_on_crop.png");

            // F7e a static block in FRONT of the moving block's trail (1.2 m vs 2 m) is not smeared: its interior is the
            // same in Camera and Camera + Objects (the trail copies are discarded where the scene is nearer)
            var still = MakeBlock();
            still.name = "PortTest recomp static front block";
            still.transform.localScale = Vector3.one * 0.06f;
            Texture2D camS = null, objS = null;
            SetValue(page.MotionBlur, 1f);
            yield return Frames(3);
            yield return MovingBlockCapture(lens, target, mvCopy, block, cam, (t, d) => camS = t, still);
            int stepsCam = capSteps;
            var scS = RecompSpectatorCamera.Instance.Camera;
            var stillVp = scS.WorldToViewportPoint(still.GetComponent<Renderer>().bounds.center);
            var vStillCam = VectorAt(capVectors, capVecW, capVecH, stillVp.x, stillVp.y);
            SetValue(page.MotionBlur, 2f);
            yield return Frames(3);
            yield return MovingBlockCapture(lens, target, mvCopy, block, cam, (t, d) => objS = t, still);
            int stepsObj = capSteps, moversObj = capMovers, copiesObj = capSweepCopies;
            var vStillObj = VectorAt(capVectors, capVecW, capVecH, stillVp.x, stillVp.y);
            var vBlockObj = VectorAt(capVectors, capVecW, capVecH, capVp.x, capVp.y);
            var stillR = still.GetComponent<Renderer>();
            var stillInner = ScreenRect(scS, stillR, 1280, 720, 0.2f);
            var stillOuter = ScreenRect(scS, stillR, 1280, 720, -0.6f);
            float dStill = MeanDiff(camS, objS, stillInner);
            float dAround = MeanDiff(camS, objS, stillOuter);
            // edge bleed: the trail pixels next to the static block gather its color (URP's gather has no depth weighting):
            // the widest run of changed pixels (> 4/255) inside the block's rectangle on its center row, from the edges
            var stillRect = ScreenRect(scS, stillR, 1280, 720, 0f);
            int rowS = Mathf.Clamp(stillRect.y + stillRect.height / 2, 0, 719), bleed = 0;
            for (int x = stillRect.xMin; x < stillRect.xMax; x++)
            {
                Color a = camS.GetPixel(x, rowS), b = objS.GetPixel(x, rowS);
                if ((Mathf.Abs(a.r - b.r) + Mathf.Abs(a.g - b.g) + Mathf.Abs(a.b - b.b)) / 3f > 4f / 255f) bleed++;
            }
            Check("F7e a static block in front of the moving block's trail is not smeared (interior identical in Camera and Camera + Objects)",
                dStill <= 1f && dAround > dStill && moversObj == 1 && vStillObj.magnitude < 0.5f,
                $"static block interior {stillInner} difference {dStill:0.00}/255; around it (the trail) {dAround:0.00}/255; changed pixels on its center row (edge bleed, of {stillRect.width}) {bleed}; " +
                $"motion vector at its center: Camera {vStillCam.magnitude:0.00}, Camera + Objects {vStillObj.magnitude:0.00} px/frame (moving block {vBlockObj.magnitude:0.0}); " +
                $"world movers {moversObj} (the static block must not be one), trail copies {copiesObj}, capture steps {stepsCam}/{stepsObj}");
            SavePng(Crop(camS, crop), "porttest_recomp_trail_static_off_crop.png");
            SavePng(Crop(objS, crop), "porttest_recomp_trail_static_on_crop.png");
            Destroy(still);
            yield return Frames(2);

            // F8 the Head picture: three renders with the block parked at one place, no motion, in the three modes
            var parked = cam.position + cam.forward * 2f;
            var heads = new List<Texture2D>();
            foreach (float mode in new[] { 0f, 1f, 2f })
            {
                SetValue(page.MotionBlur, mode);
                block.transform.position = parked;
                yield return Frames(4);
                yield return ShotHead($"mb_head_{(int)mode}");
                heads.Add(lastShot);
            }
            var d01 = Diff(heads[0], heads[1]);
            var d02 = Diff(heads[0], heads[2]);
            Check("F8 Head-camera render identical in all three modes (block parked, no motion, time frozen)", d01.max <= 1 && d02.max <= 1,
                $"off vs camera {d01.max}/255, off vs camera + objects {d02.max}/255");

            // F9 back to Off: the pass released, the picture the Off picture again
            SetValue(page.MotionBlur, 0f);
            yield return Frames(3);
            int enq = RecompSpectatorFx.ObjectPassEnqueued;
            lens.CaptureTarget = target;
            yield return Frames(4);
            yield return new WaitForEndOfFrame();
            var offAfter = ReadRt(target);
            lens.CaptureTarget = null;
            SetValue(page.MotionBlur, 0f);
            block.SetActive(false);
            lens.CaptureTarget = target;
            yield return Frames(4);
            yield return new WaitForEndOfFrame();
            var noBlockAfter = ReadRt(target);
            lens.CaptureTarget = null;
            var dOff = Diff(noBlock, noBlockAfter);
            Check("F9 back to Off: same picture as before, the object pass released (not enqueued, counter 0)",
                dOff.max <= 1 && !RecompSpectatorFx.ObjectMotionActive && RecompSpectatorFx.ObjectPassRenderers == 0 && RecompSpectatorFx.ObjectPassEnqueued == enq && offAfter != null,
                $"max {dOff.max}/255, active {RecompSpectatorFx.ObjectMotionActive}, renderers {RecompSpectatorFx.ObjectPassRenderers}, enqueued since {RecompSpectatorFx.ObjectPassEnqueued - enq}");
            Destroy(block);
            target.Release(); Destroy(target);
            mvCopy.Release(); Destroy(mvCopy);
            yield return Frames(2);
            yield return HeldBlurChecks(page, spec, lens);
        }

        // ------------------------------------------------------------------ held objects while walking (H1-H6)

        // Round 16 (user: "when walking with motion blur on, the objects in your hand look really blurry"). The head is
        // driven every rendered frame in its tracking space (Application.onBeforeRender: after the desktop rig's
        // LateUpdate, before the spectator takes its pose) - turning TurnStep degrees right and walking WalkStep along its
        // heading per frame, so the capture (frame DriveFrames of the motion) has the same poses in every mode. Smoothness
        // 0 (the spectator is the right eye exactly), time frozen. A "held" block is parented to the head 0.4 m ahead
        // (it moves with the view: on screen it stands still); a world block 1 m ahead on the left stands still in the
        // world. 1280 x 720 captures (picture + motion-vector texture of the same frame) in Off (the reference: same poses,
        // no blur), Camera with the attached draws switched off (the behavior before this round), Camera, Camera + Objects.
        public const float WalkStep = 0.025f, TurnStep = 2.0f;
        const int DriveFrames = 8;

        Transform driveHead;
        Vector3 driveBasePos;
        Quaternion driveBaseRot;
        int driveFrom = -1;

        void DriveHead()
        {
            if (driveHead == null || driveFrom < 0) return;
            int step = Mathf.Max(0, Time.frameCount - driveFrom);
            Vector3 pos = driveBasePos;
            for (int i = 1; i <= step; i++) pos += Quaternion.Euler(0f, TurnStep * i, 0f) * driveBaseRot * Vector3.forward * WalkStep;
            driveHead.localRotation = Quaternion.Euler(0f, TurnStep * step, 0f) * driveBaseRot;
            driveHead.localPosition = pos;
        }

        Texture2D drvShot;
        float[] drvVec;
        RectInt drvHeld, drvHeldInner, drvLoose;
        Vector3 drvHeldVp, drvLooseVp;
        int drvAttached, drvSkinned, drvCanvas;
        string drvMode = "";

        static RectInt ScreenRect(Camera c, Renderer r, int w, int h, float shrink)
        {
            var b = r.bounds;
            float x0 = 1f, y0 = 1f, x1 = 0f, y1 = 0f;
            for (int i = 0; i < 8; i++)
            {
                var p = b.center + Vector3.Scale(b.extents, new Vector3((i & 1) == 0 ? -1 : 1, (i & 2) == 0 ? -1 : 1, (i & 4) == 0 ? -1 : 1));
                var v = c.WorldToViewportPoint(p);
                x0 = Mathf.Min(x0, v.x); y0 = Mathf.Min(y0, v.y); x1 = Mathf.Max(x1, v.x); y1 = Mathf.Max(y1, v.y);
            }
            float sx = (x1 - x0) * shrink, sy = (y1 - y0) * shrink;
            int ax = Mathf.Clamp(Mathf.RoundToInt((x0 + sx) * w), 0, w - 1), ay = Mathf.Clamp(Mathf.RoundToInt((y0 + sy) * h), 0, h - 1);
            int bx = Mathf.Clamp(Mathf.RoundToInt((x1 - sx) * w), ax + 1, w), by = Mathf.Clamp(Mathf.RoundToInt((y1 - sy) * h), ay + 1, h);
            return new RectInt(ax, ay, bx - ax, by - ay);
        }

        IEnumerator DrivenCapture(RecompSpectatorLens lens, RenderTexture target, RenderTexture mvCopy, Renderer held, Renderer loose)
        {
            lens.CaptureTarget = target;
            RecompObjectMotionPass.DebugCopyTarget = mvCopy;
            yield return Frames(3);
            driveFrom = Time.frameCount + 1;
            while (Time.frameCount < driveFrom + DriveFrames) yield return null;
            yield return new WaitForEndOfFrame();
            var sc = RecompSpectatorCamera.Instance.Camera;
            drvShot = ReadRt(target);
            drvVec = RecompSpectatorFx.ObjectMotionActive ? ReadVectors(mvCopy) : null;
            drvHeld = ScreenRect(sc, held, target.width, target.height, -0.04f);
            drvHeldInner = ScreenRect(sc, held, target.width, target.height, 0.2f);
            drvLoose = ScreenRect(sc, loose, target.width, target.height, -0.04f);
            drvHeldVp = sc.WorldToViewportPoint(held.bounds.center);
            drvLooseVp = sc.WorldToViewportPoint(loose.bounds.center);
            drvAttached = RecompSpectatorFx.ObjectPassAttached;
            drvSkinned = RecompSpectatorFx.ObjectPassAttachedSkinned;
            drvCanvas = RecompSpectatorFx.ObjectPassAttachedCanvas;
            drvMode = RecompSpectatorFx.MotionBlurModeNow;
            driveFrom = -1;
            driveHead.localRotation = driveBaseRot;
            driveHead.localPosition = driveBasePos;
            RecompObjectMotionPass.DebugCopyTarget = null;
            lens.CaptureTarget = null;
            yield return Frames(3);
        }

        IEnumerator HeldBlurChecks(RecompPage.Page page, RecompSpectatorCamera spec, RecompSpectatorLens lens)
        {
            var p = Singleton<Player>.I;
            var head = p != null ? p.Head : null;
            if (head == null) { Skip("H1-H6 held objects while walking", "no Player.Head"); yield break; }
            float smooth0 = ValueOf(page.Smoothness);
            SetValue(page.Smoothness, 0f);
            SetValue(page.MotionBlur, 0f);
            yield return Frames(3);
            var heldGo = MakeBlock();
            heldGo.name = "PortTest recomp held block";
            heldGo.transform.localScale = Vector3.one * 0.06f;
            heldGo.transform.SetParent(head, false);
            heldGo.transform.localPosition = new Vector3(0.06f, -0.07f, 0.40f);
            heldGo.transform.localRotation = Quaternion.Euler(0f, 25f, 0f);
            var looseGo = MakeBlock();
            looseGo.name = "PortTest recomp world block";
            looseGo.transform.localScale = Vector3.one * 0.15f;
            looseGo.transform.SetPositionAndRotation(head.position + head.forward * 1.0f - head.right * 0.3f - head.up * 0.05f, head.rotation * Quaternion.Euler(0f, 30f, 0f));
            var heldR = heldGo.GetComponent<Renderer>();
            var looseR = looseGo.GetComponent<Renderer>();
            var target = new RenderTexture(1280, 720, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp held capture", antiAliasing = PipelineMsaa() };
            target.Create();
            var mvCopy = new RenderTexture(1280, 720, 0, RenderTextureFormat.ARGBHalf, RenderTextureReadWrite.Linear) { name = "PortTest recomp held motion vectors" };
            mvCopy.Create();
            driveHead = head;
            driveBasePos = head.localPosition;
            driveBaseRot = head.localRotation;
            UnityEngine.Events.UnityAction drive = DriveHead;
            Application.onBeforeRender += drive;
            var shots = new Texture2D[4];
            var vecs = new float[4][];
            var info = new string[4];
            var attachedDraws = new int[4];
            bool heldAttached = false, looseAttached = true;
            RectInt heldRect = default, heldInner = default, looseRect = default;
            Vector3 heldVp = default, looseVp = default;
            try
            {
                // 0 Off, 1 Camera exactly as before round 16 (URP CameraOnly, no object pass), 2 Camera, 3 Camera + Objects
                for (int k = 0; k < 4; k++)
                {
                    SetValue(page.MotionBlur, k == 0 ? 0f : k == 3 ? 2f : 1f);
                    RecompSpectatorFx.ProbeLegacyCamera = k == 1;
                    yield return Frames(3);
                    yield return DrivenCapture(lens, target, mvCopy, heldR, looseR);
                    shots[k] = drvShot;
                    vecs[k] = drvVec;
                    info[k] = $"mode '{drvMode}', attached draws {drvAttached} ({drvSkinned} skinned, {drvCanvas} UI)";
                    attachedDraws[k] = drvAttached;
                    if (k == 0) { heldRect = drvHeld; heldInner = drvHeldInner; looseRect = drvLoose; heldVp = drvHeldVp; looseVp = drvLooseVp; }
                    if (k == 2) { heldAttached = RecompSpectatorFx.IsPlayerAttached(heldR); looseAttached = RecompSpectatorFx.IsPlayerAttached(looseR); }
                }
            }
            finally
            {
                RecompSpectatorFx.ProbeLegacyCamera = false;
                Application.onBeforeRender -= drive;
                driveFrom = -1;
                head.localRotation = driveBaseRot;
                head.localPosition = driveBasePos;
            }
            SetValue(page.MotionBlur, 0f);
            for (int k = 0; k < 4; k++) Log($"H capture {k}: {info[k]}");
            if (shots[0] == null || shots[2] == null) { Check("H1 held-object captures", false, "capture failed"); yield break; }

            var bg = BusiestCell(shots[0], heldRect, looseRect);
            Vector2 V(int k, Vector3 vp) => vecs[k] != null ? VectorAt(vecs[k], mvCopy.width, mvCopy.height, vp.x, vp.y) : new Vector2(float.NaN, float.NaN);
            var bgVp = new Vector3((bg.x + bg.width * 0.5f) / 1280f, (bg.y + bg.height * 0.5f) / 720f, 1f);
            float sh0 = Sharpness(shots[0], heldRect), bgS0 = Sharpness(shots[0], bg), loS0 = Sharpness(shots[0], looseRect);
            string Row(int k)
            {
                var vh = V(k, heldVp); var vl = V(k, looseVp); var vb = V(k, bgVp);
                return $"held: interior diff {MeanDiff(shots[0], shots[k], heldInner):0.0}/255, sharpness {Sharpness(shots[k], heldRect):0.0} (Off {sh0:0.0}), vector {vh.magnitude:0.0} px/frame; " +
                       $"world block: diff {MeanDiff(shots[0], shots[k], looseRect):0.0}/255, sharpness {Sharpness(shots[k], looseRect):0.0} (Off {loS0:0.0}), vector {vl.magnitude:0.0}; " +
                       $"background {bg}: diff {MeanDiff(shots[0], shots[k], bg):0.0}/255, sharpness {Sharpness(shots[k], bg):0.0} (Off {bgS0:0.0}), vector {vb.magnitude:0.0}";
            }
            bool HeldSharp(int k) => MeanDiff(shots[0], shots[k], heldInner) <= 2.5f && V(k, heldVp).magnitude < 0.5f;
            // blurred = differs from the Off picture of the same poses (only the blur can make it differ) with a real
            // vector there. Not the Laplacian sharpness: URP's Low-quality motion blur gathers a few discrete samples, so
            // a streak is a set of sharp ghost copies and the Laplacian hardly drops or even rises (recomp16: world block
            // 15.3 vs 15.8 Off in Camera, 21.7 in Camera + Objects although it differed by 8-10/255)
            bool Blurred(int k, RectInt r, Vector3 vp) => MeanDiff(shots[0], shots[k], r) >= 1.5f && V(k, vp).magnitude > 3f;
            // the static world's camera blur in round-16 "Camera" = that of the pre-round-16 Camera (URP CameraOnly)
            bool SameAsLegacy(RectInt r) => Mathf.Abs(MeanDiff(shots[0], shots[2], r) - MeanDiff(shots[0], shots[1], r)) <= 1f && MeanDiff(shots[1], shots[2], r) <= 1.5f;

            Check("H1 the held block (parented to the head) is found as player-attached, the world block is not; attached renderers drawn in Camera mode",
                heldAttached && !looseAttached && attachedDraws[2] > 0 && attachedDraws[3] > 0 && attachedDraws[1] == 0,
                $"held attached {heldAttached}, world block attached {looseAttached}; Camera: {info[2]}; Camera + Objects: {info[3]}");
            Check("H2 before round 16 (Camera = URP CameraOnly): the held block got the camera streak (the user's report)",
                MeanDiff(shots[0], shots[1], heldInner) > 2.5f, Row(1));
            Check("H3 Camera while walking / turning: the held block as sharp as without blur and ~0 motion vector; background and world block blurred exactly as before round 16",
                HeldSharp(2) && Blurred(2, bg, bgVp) && Blurred(2, looseRect, looseVp) && SameAsLegacy(bg) && SameAsLegacy(looseRect),
                Row(2) + $"; vs before round 16: background {MeanDiff(shots[1], shots[2], bg):0.0}/255, world block {MeanDiff(shots[1], shots[2], looseRect):0.0}/255");
            Check("H4 Camera + Objects while walking / turning: the same (held sharp, ~0 vector; world block and background blurred)",
                HeldSharp(3) && Blurred(3, bg, bgVp) && Blurred(3, looseRect, looseVp), Row(3));
            SavePng(shots[0], "porttest_recomp_held_off.png");
            SavePng(shots[1], "porttest_recomp_held_camera_before.png");
            SavePng(shots[2], "porttest_recomp_held_camera.png");
            SavePng(shots[3], "porttest_recomp_held_objects.png");
            var crop = new RectInt(Mathf.Min(heldRect.x, looseRect.x) - 40, Mathf.Min(heldRect.y, looseRect.y) - 40, 0, 0);
            crop.width = Mathf.Max(heldRect.xMax, looseRect.xMax) + 40 - crop.x; crop.height = Mathf.Max(heldRect.yMax, looseRect.yMax) + 40 - crop.y;
            SavePng(Crop(shots[1], crop), "porttest_recomp_held_camera_before_crop.png");
            SavePng(Crop(shots[2], crop), "porttest_recomp_held_camera_crop.png");

            // H5 still: the attached draws change nothing when nothing moves (Camera vs Off spectator picture)
            SetValue(page.MotionBlur, 1f);
            yield return Frames(4);
            Texture2D stillCam = null, stillOff = null;
            yield return CaptureSpectator(lens, target, (o, s) => stillCam = o);
            yield return ShotHead("held_head_camera");
            var headCam = lastShot;
            SetValue(page.MotionBlur, 0f);
            yield return Frames(4);
            yield return CaptureSpectator(lens, target, (o, s) => stillOff = o);
            yield return ShotHead("held_head_off");
            var headOff = lastShot;
            var dStill = Diff(stillOff, stillCam);
            var dHead = Diff(headOff, headCam);
            Check("H5 no motion: Camera with the attached draws = the Off picture (vectors ~0, no blur)", dStill.max <= 2, $"max {dStill.max}/255, pixels {dStill.count}");
            Check("H6 Head-camera render identical with Motion Blur Camera (attached draws) and Off", dHead.max <= 1, $"max {dHead.max}/255");

            Destroy(heldGo);
            Destroy(looseGo);
            target.Release(); Destroy(target);
            mvCopy.Release(); Destroy(mvCopy);
            SetValue(page.Smoothness, smooth0);
            yield return Frames(2);
        }

        // ------------------------------------------------------------------ Modern1911 aiming in motion (D11-D13)

        static Vector3 ProbeBore(FirearmBase f, out Vector3 muzzle, out Transform muzzleT)
        {
            muzzleT = f.transform;
            try
            {
                var barrels = f.GetBarrels();
                if (barrels != null && barrels.Length > 0 && barrels[0] != null && barrels[0].MuzzleTransform != null) muzzleT = barrels[0].MuzzleTransform;
            }
            catch (Exception) { }
            muzzle = muzzleT.position;
            return muzzleT.forward;
        }

        // the bore along view forward, 'below' under 'eye', muzzle 'ahead' in front (the whole item moved)
        static void AimGunFrom(FirearmBase gun, Transform item, Vector3 eye, Quaternion view, float below, float ahead)
        {
            ProbeBore(gun, out _, out var muzzle);
            item.rotation = view * Quaternion.Inverse(Quaternion.Inverse(item.rotation) * muzzle.rotation);
            item.position += (eye + view * Vector3.forward * ahead - view * Vector3.up * below) - muzzle.position;
            Physics.SyncTransforms();
        }

        IEnumerator Aim1911Checks(RecompSpectatorFx fx, RecompSpectatorCamera spec, RecompPage.Page page, bool still)
        {
            var p = Singleton<Player>.I;
            var head = p != null ? p.Head : null;
            if (!still || head == null) { Skip("D11-D13 Modern1911 aiming in motion", still ? "no Player.Head" : "XR display running: the probe cannot drive the head"); yield break; }
            var def = FindItemDef("Modern1911", "Modern1911");
            GameObject go = null;
            FirearmBase gun = null;
            try
            {
                if (def != null) go = Items.SpawnItem(def, head.position + head.forward * 0.6f, head.rotation);
                gun = go != null ? go.GetComponentInChildren<FirearmBase>() : null;
            }
            catch (Exception e) { Log("1911: spawn threw " + e.Message); }
            if (gun == null) { Check("D11 Modern1911 spawned", false, def == null ? "no Modern1911 ItemDef" : "no FirearmBase"); if (go != null) Destroy(go); yield break; }
            // round 17: recomp16's gun was parented to the head with time running, and its interpolated rigidbody kept
            // writing its own pose back (muzzle 0.12-1.24 m from the head in the focus log): the gun did not follow the
            // head. Now time is frozen and the gun's pose is set from the head's every frame (after the head is driven,
            // before the focus test), interpolation off, rigidbody pose set too
            Freeze(true);
            var bodies = go.GetComponentsInChildren<Rigidbody>(true);
            foreach (var rb in bodies) { rb.isKinematic = true; rb.interpolation = RigidbodyInterpolation.None; }
            var bore0 = ProbeBore(gun, out _, out var muzzleT0);
            Log($"1911 layout: {gun.GetType().Name} on '{PathOf(gun.transform)}', item root '{go.name}', muzzle '{muzzleT0.name}', bore vs item forward {Vector3.Angle(bore0, go.transform.forward):0.0} deg");
            float smooth0 = ValueOf(page.Smoothness);
            spec.EyeOffset(RecompSettings.Eye.Right, out var eyeLocal, out _);
            var baseLocalPos = head.localPosition;
            var baseLocalRot = head.localRotation;
            Transform hitL = null;
            foreach (var t in p.GetComponentsInChildren<Transform>(true)) if (t.name == "hand L" && t.parent != null && t.parent.name == "PlayerBodyHitboxes") { hitL = t; break; }
            // the gun's pose in the head's space, an extra turn about the head's up axis through 'pivot' (D13)
            Vector3 gunLp = Vector3.zero, pivotLp = Vector3.zero;
            Quaternion gunLr = Quaternion.identity;
            float dropDeg = 0f, t0 = -1f;
            bool moving = false;
            UnityEngine.Events.UnityAction drive = () =>
            {
                if (moving)
                {
                    float t = Time.realtimeSinceStartup - t0;
                    head.localRotation = Quaternion.Euler(6f * Mathf.Sin(2f * Mathf.PI * 0.7f * t), 25f * Mathf.Sin(2f * Mathf.PI * 0.6f * t), 0f) * baseLocalRot;
                    head.localPosition = baseLocalPos + baseLocalRot * (Vector3.forward * (0.5f * Mathf.Sin(2f * Mathf.PI * 0.4f * t))) + Vector3.up * (0.02f * Mathf.Sin(2f * Mathf.PI * 1.8f * t));
                }
                var pos = head.TransformPoint(gunLp);
                var rot = head.rotation * gunLr;
                if (dropDeg != 0f)
                {
                    var pv = head.TransformPoint(pivotLp);
                    var q = Quaternion.AngleAxis(dropDeg, head.up);
                    pos = pv + q * (pos - pv);
                    rot = q * rot;
                }
                go.transform.SetPositionAndRotation(pos, rot);
                foreach (var rb in bodies) if (rb != null && rb.transform == go.transform) { rb.position = pos; rb.rotation = rot; }
                Physics.SyncTransforms();
            };
            bool installed = false;
            RecompSpectatorFx.ProbeHeldOverride = gun;
            try
            {
                SetValue(page.Smoothness, 50f);
                // aimed with the right eye (the spectator's eye): bore 2 cm under it along the head's forward, muzzle
                // 0.55 m ahead; held there in the head's space (a held, aimed gun)
                AimGunFrom(gun, go.transform, head.TransformPoint(eyeLocal), head.rotation, 0.02f, 0.55f);
                gunLp = head.InverseTransformPoint(go.transform.position);
                gunLr = Quaternion.Inverse(head.rotation) * go.transform.rotation;
                pivotLp = eyeLocal + Vector3.forward * 0.45f - Vector3.up * 0.02f;
                Application.onBeforeRender += drive;
                installed = true;
                yield return WaitFocus(0.8f);
                bool aimedStill = fx.Aiming && !fx.NearFocus;

                // D11 walking back and forth (+-0.5 m at 0.4 Hz: ~1.3 m/s, 2 cm bob) and turning (yaw +-25 deg at 0.6 Hz:
                // ~95 deg/s; pitch +-6 deg) in tracking space, where the spectator's smoothing applies
                t0 = Time.realtimeSinceStartup;
                moving = true;
                bool allAimed = true, everNear = false;
                float minFocus = 99f, maxLag = 0f, maxBore = 0f, maxLine = 0f, holdRun = 0f, holdRunMax = 0f, holdStart = -1f;
                int frames = 0, oldFail = 0, rawOnGun = 0, holdFrames = 0;
                string nearOn = "";
                while (Time.realtimeSinceStartup - t0 < 2.5f)
                {
                    yield return null;
                    frames++;
                    float now = Time.realtimeSinceStartup;
                    allAimed &= fx.Aiming;
                    if (fx.NearFocus && !everNear) nearOn = fx.CenterHitName;
                    everNear |= fx.NearFocus;
                    minFocus = Mathf.Min(minFocus, fx.FocusDistance);
                    maxLag = Mathf.Max(maxLag, fx.SpectatorLagAngle);
                    if (!fx.AimHolding) { maxBore = Mathf.Max(maxBore, fx.AimAngle); maxLine = Mathf.Max(maxLine, fx.AimLineDistance); }
                    if (fx.AimHolding) { holdFrames++; if (holdStart < 0f) holdStart = now; holdRun = now - holdStart; holdRunMax = Mathf.Max(holdRunMax, holdRun); }
                    else holdStart = -1f;
                    if (fx.RawCenterDistance < RecompSpectatorFx.DofNearEnter) rawOnGun++;
                    // the rule before round 16: against the smoothed spectator, bore within 12 deg of its forward, its eye
                    // within 10 cm of the bore line
                    var sc = spec.Camera.transform;
                    var bf = ProbeBore(gun, out var mz, out _).normalized;
                    if (!(Vector3.Angle(bf, sc.forward) < 12f && Vector3.Cross(sc.position - mz, bf).magnitude < 0.10f)) oldFail++;
                }
                moving = false;
                head.localRotation = baseLocalRot;
                head.localPosition = baseLocalPos;
                // the gun moves with the head: the head-based test must pass on its own in every frame (the hold is for
                // real-play drop-outs, not needed here); the pre-round-16 rule shows how often it dropped out
                Check("D11 a Modern1911 aimed (right eye) with Smoothness 50 while the head walks (+-0.5 m, ~1.3 m/s) and turns (+-25 deg, ~95 deg/s): aimed throughout without the hold, focus stays far",
                    aimedStill && allAimed && holdFrames == 0 && !everNear && minFocus > 5f,
                    $"aimed at rest {aimedStill}; over {frames} frames: aimed in all {allAimed}, through the hold {holdFrames} frames (longest {holdRunMax * 1000f:0} ms), near {everNear}{(everNear ? $" on '{nearOn}'" : "")}, min focus {minFocus:0.00} m; " +
                    $"spectator up to {maxLag:0.0} deg off the head; head test: bore up to {maxBore:0.0} deg, eye up to {maxLine * 100f:0.0} cm off the bore line; the cast met something nearer than 0.9 m (the gun) in {rawOnGun}/{frames} frames; " +
                    $"the rule before round 16 (vs the spectator, 12 deg / 10 cm) failed in {oldFail}/{frames} frames");

                // D12 two-handed hold: the support hand's hitbox ('hand L') on the sight line 0.3 m ahead for 1 s
                yield return WaitFocus(0.6f);
                if (hitL == null) Skip("D12 two-handed hold (support hand on the sight line)", "no PlayerBodyHitboxes/hand L");
                else
                {
                    var sc = spec.Camera.transform;
                    var hitLPos0 = hitL.position;
                    RecompSpectatorFx.ProbeBeforeFocus = () => { hitL.position = sc.position + sc.forward * 0.3f; Physics.SyncTransforms(); };
                    float t1 = Time.realtimeSinceStartup;
                    bool near2 = false, aimed2 = true;
                    int handHits = 0, n2 = 0;
                    while (Time.realtimeSinceStartup - t1 < 1.0f)
                    {
                        yield return null;
                        n2++;
                        near2 |= fx.NearFocus;
                        aimed2 &= fx.Aiming;
                        if (fx.RawCenterDistance < 0.35f) handHits++;
                    }
                    RecompSpectatorFx.ProbeBeforeFocus = null;
                    hitL.position = hitLPos0;
                    Physics.SyncTransforms();
                    Check("D12 two-handed hold: the support hand's hitbox on the sight line (0.3 m) is looked through while aiming: focus stays far",
                        aimed2 && !near2 && handHits > 0, $"aimed {aimed2}, near {near2}, the cast met something within 0.35 m in {handHits}/{n2} frames, center used {fx.CenterDistance:0.00} m on '{fx.CenterHitName}'");
                }

                // D13 a drop-out shorter than the hold: the gun turned 70 deg (bore across the view) about the middle of
                // its slide for 0.25 s, then back
                yield return WaitFocus(0.6f);
                bool aimedBefore = fx.Aiming, near3 = false, held3 = false, on3 = false;
                dropDeg = 70f;
                float t2 = Time.realtimeSinceStartup;
                while (Time.realtimeSinceStartup - t2 < 0.25f) { yield return null; near3 |= fx.NearFocus; held3 |= fx.AimHolding; on3 |= fx.RawCenterDistance < RecompSpectatorFx.DofNearEnter; }
                dropDeg = 0f;
                float t3 = Time.realtimeSinceStartup;
                while (Time.realtimeSinceStartup - t3 < 0.6f) { yield return null; near3 |= fx.NearFocus; }
                Check("D13 a 0.25 s drop-out (gun turned across the view; shorter than the 0.4 s aim hold) does not rack; aiming resumes",
                    aimedBefore && !near3 && held3 && fx.Aiming && !fx.AimHolding,
                    $"aimed before {aimedBefore}, near {near3}, held through the drop-out {held3}, the cast on the gun during it {on3}, aiming after {fx.Aiming} (hold {fx.AimHolding}: bore {fx.AimAngle:0.0} deg, eye {fx.AimLineDistance * 100f:0.0} cm, muzzle {fx.AimMuzzleDistance:0.00} m)");
            }
            finally
            {
                if (installed) Application.onBeforeRender -= drive;
                RecompSpectatorFx.ProbeHeldOverride = null;
                RecompSpectatorFx.ProbeBeforeFocus = null;
                head.localRotation = baseLocalRot;
                head.localPosition = baseLocalPos;
                if (go != null) Destroy(go);
                SetValue(page.Smoothness, smooth0);
            }
            yield return null;
            Physics.SyncTransforms();
            yield return WaitFocus(0.6f);
        }

        // ------------------------------------------------------------------ camera shake (S)

        float shakeMaxAngle, shakeMaxPos, shakeSettle;

        // the spectator's shake (final pose vs the unshaken pose) over 0.3 s of real time
        IEnumerator MeasureShake(RecompSpectatorCamera spec)
        {
            shakeMaxAngle = 0f; shakeMaxPos = 0f; shakeSettle = 0f;
            float t0 = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - t0 < 0.3f)
            {
                yield return null;
                float ang = SmallAngle(spec.UnshakenRotation, spec.transform.rotation);
                float pos = Vector3.Distance(spec.UnshakenPosition, spec.transform.position);
                shakeMaxAngle = Mathf.Max(shakeMaxAngle, ang);
                shakeMaxPos = Mathf.Max(shakeMaxPos, pos);
                if (ang > 0.002f || pos > 0.00002f) shakeSettle = Time.realtimeSinceStartup - t0;
            }
        }

        // Quaternion.Angle returns 0 below ~0.16 deg (its dot test uses 1 - 1e-6): measure from the vector part instead
        static float SmallAngle(Quaternion a, Quaternion b)
        {
            var d = Quaternion.Inverse(a) * b;
            float v = Mathf.Sqrt(d.x * d.x + d.y * d.y + d.z * d.z);
            return 2f * Mathf.Asin(Mathf.Min(1f, v)) * Mathf.Rad2Deg;
        }

        static bool DamagePlayer(float amount)
        {
            var p = Singleton<Player>.I;
            var t = Type.GetType("Footlong.Damage.DamageSummary, Footlong.Damage");
            if (p == null || t == null) return false;
            object ds = Activator.CreateInstance(t);
            t.GetField("amount")?.SetValue(ds, amount);
            var m = typeof(Player).GetMethod("Damage", new[] { t });
            if (m == null) return false;
            m.Invoke(p, new[] { ds });
            return true;
        }

        IEnumerator ShakeChecks(RecompPage.Page page, RecompSpectatorCamera spec)
        {
            Freeze(false);
            var head = HeadCamera();
            if (head == null) { Check("S camera shake", false, "no Head camera"); yield break; }
            // the head's pose in its tracking space: the Playspace itself may move while time runs here (recomp16: the
            // world pose moved 1.3 m, 0 deg, during S1-S4 - the player body / playspace, not the shake)
            Vector3 headPos0 = head.transform.localPosition, headWorld0 = head.transform.position;
            Quaternion headRot0 = head.transform.localRotation;
            var sc = spec.transform;
            Vector3 Near(float d) => spec.UnshakenPosition + spec.UnshakenRotation * Vector3.forward * d;

            // off: nothing
            RecompSpectatorFx.SeedRandom(7);
            Footlong.PortCompat.PortGameEvents.RaiseShot(Near(0.5f), null);
            yield return MeasureShake(spec);
            float offAngle = shakeMaxAngle;
            bool rowOk = page.Shake != null && Mathf.Approximately(SliderOf(page.Shake).maxValue, 2f);
            SetValue(page.Shake, 1f);          // Low: the shake as it has been
            yield return Frames(2);
            bool lowOk = RecompSettings.Current.cameraShake && RecompSettings.Current.CameraShakeLevel == 1 && Mathf.Approximately(RecompSpectatorFx.ShakeStrength, 1f);

            // own gun at arm's length (0.5 m), Smoothness 0
            SetValue(page.Smoothness, 0f);
            yield return Frames(2);
            RecompSpectatorFx.SeedRandom(7);
            Footlong.PortCompat.PortGameEvents.RaiseShot(Near(0.5f), null);
            yield return MeasureShake(spec);
            float a0 = shakeMaxAngle, p0 = shakeMaxPos, s0 = shakeSettle;
            Check("S1 shot 0.5 m away (own gun), Low: quick subtle kick (0.05 deg up to the constant's 0.4 deg peak, which a fast frame rate samples almost fully), <= 4 mm, gone within 0.15 s; Off: none",
                a0 >= 0.05f && a0 <= RecompSpectatorFx.ShotRot + 0.01f && a0 <= RecompSpectatorFx.ClampRot + 0.01f && p0 <= RecompSpectatorFx.ClampPos + 1e-4f && s0 <= 0.15f + 0.034f && offAngle == 0f,
                $"peak {a0:0.000} deg, {p0 * 1000f:0.0} mm, last movement {s0 * 1000f:0} ms after the shot; toggle Off peak {offAngle:0.000} deg");

            // beyond the cut-off
            Footlong.PortCompat.PortGameEvents.RaiseShot(Near(RecompSpectatorFx.ShotCut + 0.5f), null);
            yield return MeasureShake(spec);
            float far = shakeMaxAngle;
            // explosions: inside / beyond 5 m
            RecompSpectatorFx.SeedRandom(9);
            Footlong.PortCompat.PortGameEvents.RaiseExplosion(Near(3f), null);
            yield return MeasureShake(spec);
            float blast = shakeMaxAngle;
            Footlong.PortCompat.PortGameEvents.RaiseExplosion(Near(RecompSpectatorFx.BlastCut + 1f), null);
            yield return MeasureShake(spec);
            float blastFar = shakeMaxAngle;
            Check("S2 range: shot at 3 m none; explosion at 3 m a kick (Low: up to the constants' 0.5 deg x the 3 m falloff 0.33 = 0.17 deg), at 6 m none", far == 0f && blast > 0.01f && blast <= 0.17f && blastFar == 0f,
                $"shot 3 m {far:0.000} deg, explosion 3 m {blast:0.000} deg, explosion 6 m {blastFar:0.000} deg");

            // independent of Smoothness
            SetValue(page.Smoothness, 100f);
            yield return Frames(3);
            RecompSpectatorFx.SeedRandom(7);
            Footlong.PortCompat.PortGameEvents.RaiseShot(Near(0.5f), null);
            yield return MeasureShake(spec);
            float a100 = shakeMaxAngle;
            SetValue(page.Smoothness, 0f);
            Check("S3 the shake does not depend on Smoothness (same impulse at 0 and 100, sampled peaks within 30 %)",
                a100 > 0f && Mathf.Abs(a100 - a0) <= 0.3f * Mathf.Max(a0, a100), $"smoothness 0: {a0:0.000} deg, 100: {a100:0.000} deg");

            // the player being hit (the game's own Player.Damage)
            int hits = RecompSpectatorFx.HitsSeen;
            bool damaged = DamagePlayer(1f);
            yield return MeasureShake(spec);
            Check("S4 the player being hit (Player.Damage) gives the fixed small kick (halved: <= 0.2 deg; recomp15 0.28 before)", damaged && RecompSpectatorFx.HitsSeen > hits && shakeMaxAngle > 0.01f && shakeMaxAngle <= 0.2f,
                $"damage call {damaged}, hits seen {RecompSpectatorFx.HitsSeen - hits}, peak {shakeMaxAngle:0.000} deg");
            Check("S5 the Head camera's pose (in its tracking space) is untouched by the shake", Vector3.Distance(head.transform.localPosition, headPos0) < 1e-5f && Quaternion.Angle(head.transform.localRotation, headRot0) < 0.001f,
                $"head moved {Vector3.Distance(head.transform.localPosition, headPos0) * 1000f:0.000} mm, {Quaternion.Angle(head.transform.localRotation, headRot0):0.0000} deg in its playspace (world pose moved {Vector3.Distance(head.transform.position, headWorld0) * 1000f:0} mm: the playspace)");
            // High: the same shot, the same random seed, twice the kick (the amplitudes before the halving)
            SetValue(page.Shake, 2f);
            yield return Frames(2);
            bool highOk = RecompSettings.Current.cameraShake && RecompSettings.Current.CameraShakeLevel == 2 && Mathf.Approximately(RecompSpectatorFx.ShakeStrength, 2f);
            RecompSpectatorFx.SeedRandom(7);
            Footlong.PortCompat.PortGameEvents.RaiseShot(Near(0.5f), null);
            yield return MeasureShake(spec);
            float aHigh = shakeMaxAngle, pHigh = shakeMaxPos;
            Check("S6 Camera Shake row: Off / Low / High; High is twice Low (same shot: sampled peak 1.5x to 2.5x, within twice the clamp)",
                rowOk && lowOk && highOk && a0 > 0f && aHigh >= 1.5f * a0 && aHigh <= 2.5f * a0 && aHigh <= 2f * RecompSpectatorFx.ClampRot + 0.02f && pHigh <= 2f * RecompSpectatorFx.ClampPos + 2e-4f,
                $"row options {(page.Shake != null ? SliderOf(page.Shake).maxValue + 1 : 0)}; Low: level set {lowOk}, peak {a0:0.000} deg; High: level set {highOk}, peak {aHigh:0.000} deg, {pHigh * 1000f:0.0} mm (ratio {(a0 > 0f ? aHigh / a0 : 0f):0.00})");
            // a saved "On" from before the row had three options is Low
            var oldOn = JsonUtility.FromJson<RecompSettings>("{\"cameraShake\":true}");
            oldOn.Sanitize();
            Check("S7 a Camera Shake saved as On before is Low now", oldOn.CameraShakeLevel == 1 && Mathf.Approximately(oldOn.cameraShakeStrength, 1f), $"level {oldOn.CameraShakeLevel}, strength {oldOn.cameraShakeStrength}");
            Log($"shake events seen so far from the game: shots {RecompSpectatorFx.ShotsSeen}, explosions {RecompSpectatorFx.ExplosionsSeen}, player hits {RecompSpectatorFx.HitsSeen}");
            SetValue(page.Shake, 0f);
            yield return Frames(2);
        }

        // ------------------------------------------------------------------ screen effects (X)

        IEnumerator ScreenEffectsChecks(RecompPage.Page page, RecompSpectatorCamera spec, bool xr)
        {
            var fx = spec.GetComponent<RecompSpectatorFx>();
            var lens = spec.GetComponent<RecompSpectatorLens>();
            if (fx == null || lens == null) yield break;
            fx.RefreshTargets();
            var names = new List<string>();
            foreach (var v in fx.EffectVolumes) if (v != null) names.Add(v.name);
            Log($"screen effects: {fx.IrisRenderers.Count} iris vignette renderer(s), effect volumes [{string.Join(", ", names)}]");
            if (xr) { Skip("X screen effects renders", "XR display running: desktop runs only"); yield break; }
            PlayerHitVFXController ctl = null;
            foreach (var c in FindObjectsByType<PlayerHitVFXController>(FindObjectsInactive.Exclude, FindObjectsSortMode.None)) if (c.Vignette != null) ctl = c;
            Freeze(false);
            bool damaged = DamagePlayer(1f);
            float t0 = Time.realtimeSinceStartup;
            while (ctl != null && ctl.Vignette.strength < 0.05f && Time.realtimeSinceStartup - t0 < 0.4f) yield return null;
            float strength = ctl != null ? ctl.Vignette.strength : 0f;
            Freeze(true);
            yield return Frames(2);
            fx.RefreshTargets();
            var target = FxTarget();
            Texture2D sOn = null, sOff = null, sNone = null;
            yield return CaptureSpectator(lens, target, (o, s) => sOn = o);
            page.ScreenEffects.ToggleOff();
            yield return Frames(2);
            yield return CaptureSpectator(lens, target, (o, s) => sOff = o);
            yield return ShotHead("screenfx_hit", true);
            var hOff = lastShot;
            var saved = new List<(Renderer r, bool off)>();
            foreach (var r in fx.IrisRenderers) if (r != null) { saved.Add((r, r.forceRenderingOff)); r.forceRenderingOff = true; }
            yield return CaptureSpectator(lens, target, (o, s) => sNone = o);
            yield return ShotHead("screenfx_none", true);
            var hNone = lastShot;
            foreach (var (r, off) in saved) if (r != null) r.forceRenderingOff = off;
            page.ScreenEffects.ToggleOn();
            Freeze(false);
            SavePng(sOn, "porttest_recomp_screenfx_on.png");
            SavePng(sOff, "porttest_recomp_screenfx_off.png");
            var dSpec = Diff(sOff, sNone);
            var dHead = Diff(hOff, hNone);
            var dOn = Diff(sOn, sNone);
            Check("X1 the game's damage call drew its overlay (hit vignette)", damaged && ctl != null && strength >= 0.05f && fx.IrisRenderers.Count > 0,
                $"damage {damaged}, controller {(ctl != null)}, vignette strength {strength:0.00}, iris renderers {fx.IrisRenderers.Count}");
            Check("X2 Screen Effects Off: the spectator picture lacks the overlay; the Head render has it",
                dSpec.max <= 1 && dHead.count > 0 && fx.ScreenFxHiddenRenders > 0,
                $"spectator (off vs overlay hidden) max {dSpec.max}/255; head (with vs without overlay) pixels {dHead.count}; spectator renders with effects removed {fx.ScreenFxHiddenRenders}");
            if (dOn.count == 0) Log("INCONCLUSIVE X3 Screen Effects On shows the overlay to the spectator | no difference: the overlay is outside the spectator's view");
            else Check("X3 Screen Effects On (default): the spectator picture shows the overlay (today's picture)", true, $"pixels {dOn.count}");
            target.Release();
            Destroy(target);
        }

        // ------------------------------------------------------------------ depth of field (D)

        static float Sharpness(Texture2D t, RectInt r)
        {
            if (t == null) return 0f;
            double s = 0; int n = 0;
            for (int y = Mathf.Max(1, r.yMin); y < Mathf.Min(t.height - 1, r.yMax); y++)
                for (int x = Mathf.Max(1, r.xMin); x < Mathf.Min(t.width - 1, r.xMax); x++)
                {
                    float c = t.GetPixel(x, y).grayscale;
                    float l = 4f * c - t.GetPixel(x - 1, y).grayscale - t.GetPixel(x + 1, y).grayscale - t.GetPixel(x, y - 1).grayscale - t.GetPixel(x, y + 1).grayscale;
                    s += Mathf.Abs(l); n++;
                }
            return n > 0 ? (float)(s / n * 255.0) : 0f;
        }

        // an opaque, textured test block (a game material from the scene: it writes depth, which depth of field reads)
        static GameObject MakeBlock()
        {
            var go = GameObject.CreatePrimitive(PrimitiveType.Cube);
            go.name = "PortTest recomp dof block";
            go.transform.localScale = Vector3.one * 0.08f;
            Material mat = null;
            foreach (var mr in FindObjectsByType<MeshRenderer>(FindObjectsInactive.Exclude, FindObjectsSortMode.None))
            {
                var m = mr.sharedMaterial;
                if (m != null && m.renderQueue <= 2450 && m.mainTexture != null && !m.shader.name.StartsWith("UI")) { mat = m; break; }
            }
            if (mat != null) go.GetComponent<MeshRenderer>().sharedMaterial = mat;
            return go;
        }

        static void Place(GameObject block, Transform cam, float forward, float right, float up)
        {
            block.transform.SetPositionAndRotation(cam.position + cam.forward * forward + cam.right * right + cam.up * up, cam.rotation);
            Physics.SyncTransforms();
        }

        // the most detailed of a 6 x 4 grid of cells (in the reference image), away from the given rectangles
        static RectInt BusiestCell(Texture2D t, params RectInt[] avoid)
        {
            int cw = t.width / 6, ch = t.height / 4;
            RectInt best = new RectInt(0, 0, cw, ch);
            float bestS = -1f;
            for (int gy = 0; gy < 4; gy++)
                for (int gx = 0; gx < 6; gx++)
                {
                    var r = new RectInt(gx * cw + 4, gy * ch + 4, cw - 8, ch - 8);
                    bool clash = false;
                    foreach (var a in avoid) clash |= r.Overlaps(a);
                    if (clash) continue;
                    float sh = Sharpness(t, r);
                    if (sh > bestS) { bestS = sh; best = r; }
                }
            return best;
        }

        RenderTexture DofTarget() => new RenderTexture(1280, 720, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp dof capture", antiAliasing = PipelineMsaa() };

        void DofDiagnostics(RecompSpectatorFx fx, RecompSpectatorCamera spec, string when, float depth, int height)
        {
            float u = fx.CocAt(depth, out float n);
            var bokeh = Shader.Find("Hidden/Universal Render Pipeline/BokehDepthOfField");
            var depthTex = Shader.GetGlobalTexture("_CameraDepthTexture");
            var cd = spec.Camera.GetComponent<UniversalAdditionalCameraData>();
            Log($"DoF {when}: focus {fx.FocusDistance:0.00} m, f/{n:0.#}, CoC at {depth:0.00} m u={u:0.000} -> {Mathf.Abs(u) * RecompSpectatorFx.KernelPixels(height):0.0} px at {height} px height " +
                $"({Mathf.Abs(u) * RecompSpectatorFx.KernelPixels(1440):0.0} px at 1440); Bokeh shader in build {(bokeh != null)}; last _CameraDepthTexture {(depthTex != null ? $"{depthTex.width}x{depthTex.height}" : "none")}; " +
                $"spectator post {cd?.renderPostProcessing}, depth option {cd?.requiresDepthOption}, volume mask 0x{cd?.volumeLayerMask.value:X}");
        }

        IEnumerator DofChecks(RecompPage.Page page, RecompSpectatorCamera spec, bool xr)
        {
            var fx = spec.GetComponent<RecompSpectatorFx>();
            var lens = spec.GetComponent<RecompSpectatorLens>();
            if (fx == null || lens == null) yield break;
            var cam = spec.Camera;
            page.DepthOfField.ToggleOn();
            yield return Frames(4);
            bool centerFar = fx.CenterDistance > RecompSpectatorFx.DofNearExit;
            Check("D1 Depth of Field On, nothing near the center: far focus (10 m)", !fx.NearFocus && (!centerFar || Mathf.Abs(fx.FocusDistance - RecompSpectatorFx.DofFarFocus) < 0.5f),
                $"center distance {fx.CenterDistance:0.00} m, focus {fx.FocusDistance:0.00} m, near {fx.NearFocus}" + (centerFar ? "" : " (the center is near something: start view not usable)"));
            var block = MakeBlock();
            var target = DofTarget();
            target.Create();
            int w = target.width, h = target.height;
            bool still = !xr;
            if (still) Freeze(true);

            // D2 the far state blurs a near object at the frame edge, not the far scene (measured at 1280 x 720)
            Place(block, cam.transform, 0.32f, 0.13f, -0.09f);
            yield return Frames(3);
            Texture2D eOn = null, eOff = null;
            yield return CaptureSpectator(lens, target, (o, s) => eOn = o);
            DofDiagnostics(fx, spec, "far state, block", Vector3.Distance(cam.transform.position, block.transform.position), h);
            yield return ShotHead("dof_on", false);
            var hOn = lastShot;
            page.DepthOfField.ToggleOff();
            yield return Frames(2);
            yield return CaptureSpectator(lens, target, (o, s) => eOff = o);
            yield return ShotHead("dof_off", false);
            var hOff = lastShot;
            page.DepthOfField.ToggleOn();
            yield return Frames(3);
            Vector3 vp = cam.WorldToViewportPoint(block.transform.position);
            var blockRect = new RectInt(Mathf.RoundToInt(vp.x * w) - 40, Mathf.RoundToInt(vp.y * h) - 40, 80, 80);
            var centerRect = new RectInt(w / 2 - 60, h / 2 - 60, 120, 120);
            float sharpOn = Sharpness(eOn, blockRect), sharpOff = Sharpness(eOff, blockRect);
            float farDiff = MeanDiff(eOn, eOff, centerRect);
            var dHead = Diff(hOn, hOff);
            SavePng(eOn, "porttest_recomp_dof_far_focus.png");
            SavePng(eOff, "porttest_recomp_dof_off.png");
            if (still)
                Check("D2 far focus: the near block at the frame edge is blurred, the far center ~unchanged, Head render identical",
                    sharpOn < sharpOff * 0.9f && farDiff <= 3f && dHead.max <= 1,
                    $"block sharpness on {sharpOn:0.0} / off {sharpOff:0.0} (viewport {vp.x:0.00},{vp.y:0.00}), center mean difference {farDiff:0.0}/255, head max {dHead.max}/255");
            else Skip("D2 far-focus renders", "XR display running: desktop runs only");

            // D3 a pass across the center shorter than the dwell does not rack
            Place(block, cam.transform, 0.4f, 0f, 0f);
            float tPass = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - tPass < 0.06f) yield return null;
            Place(block, cam.transform, 0.32f, 0.13f, -0.09f);
            float tAfter = Time.realtimeSinceStartup;
            bool racked = false;
            while (Time.realtimeSinceStartup - tAfter < 0.4f) { yield return null; racked |= fx.NearFocus || fx.FocusDistance < 5f; }
            Check("D3 a 60 ms pass across the center does not rack focus (dwell 120 ms)", !racked, $"near {fx.NearFocus}, focus {fx.FocusDistance:0.00} m");

            // D4 dwelling on a near object racks to it
            Place(block, cam.transform, 0.4f, 0f, 0f);
            float tDwell = Time.realtimeSinceStartup, reached = -1f;
            while (Time.realtimeSinceStartup - tDwell < 0.8f)
            {
                yield return null;
                if (reached < 0f && fx.NearFocus && Mathf.Abs(fx.FocusDistance - fx.CenterDistance) < 0.1f * fx.CenterDistance) reached = Time.realtimeSinceStartup - tDwell;
            }
            Texture2D nOn = null;
            yield return CaptureSpectator(lens, target, (o, s) => nOn = o);
            DofDiagnostics(fx, spec, "near state, far background", 50f, h);
            SavePng(nOn, "porttest_recomp_dof_near_focus.png");
            Check("D4 looking at a block 0.4 m ahead racks focus to it (dwell 120 ms + ~0.3 s rack)", fx.NearFocus && reached > 0f && reached <= 0.6f,
                $"reached in {reached:0.000} s, focus {fx.FocusDistance:0.00} m, center {fx.CenterDistance:0.00} m");
            if (still)
            {
                // background: the most detailed cell of the DoF-off picture, away from the block (both positions) and the center
                Vector3 vpc = cam.WorldToViewportPoint(block.transform.position);
                var centerBlock = new RectInt(Mathf.RoundToInt(vpc.x * w) - 120, Mathf.RoundToInt(vpc.y * h) - 120, 240, 240);
                var bg = BusiestCell(eOff, blockRect, centerBlock);
                float bgOff = Sharpness(eOff, bg), bgFar = Sharpness(eOn, bg), bgNear = Sharpness(nOn, bg);
                Check("D5 near focus softens the background slightly (far focus keeps it)", bgOff > 0.5f && bgNear < bgFar * 0.92f && bgFar > bgOff * 0.9f,
                    $"background cell {bg}: sharpness DoF off {bgOff:0.0}, far focus {bgFar:0.0}, near focus {bgNear:0.0}");
            }

            // D6 removing it racks back
            Destroy(block);
            yield return null;
            Physics.SyncTransforms();
            float tBack = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - tBack < 0.8f) yield return null;
            Check("D6 the center far again: focus racks back to far (dwell 150 ms + rack)", !fx.NearFocus && fx.FocusDistance > 5f, $"near {fx.NearFocus}, focus {fx.FocusDistance:0.00} m");

            // D7-D10 aiming rule (a G17 treated as held through RecompSpectatorFx.ProbeHeldOverride: the desktop rig cannot
            // grab and aim it; the rule itself reads InteractionHand.HoldingInteractable in play)
            yield return AimChecks(fx, spec, lens, target, still);
            yield return Aim1911Checks(fx, spec, page, still);

            page.DepthOfField.ToggleOff();
            if (still) Freeze(false);
            target.Release();
            Destroy(target);
        }

        static Footlong.Content.ItemDef FindItemDef(string exact, string partial)
        {
            Footlong.Content.ItemDef p = null;
            foreach (var d in Footlong.Content.ContentLoadManager.GetAssetsOfType<Footlong.Content.ItemDef>())
            {
                if (d == null) continue;
                if (string.Equals(d.name, exact, StringComparison.OrdinalIgnoreCase)) return d;
                if (p == null && partial != null && d.name.IndexOf(partial, StringComparison.OrdinalIgnoreCase) >= 0) p = d;
            }
            return p;
        }

        // the gun with its bore along the camera forward, the bore 2 cm under the view center, muzzle 0.55 m ahead
        static void AimGun(FirearmBase gun, Transform cam)
        {
            var barrels = gun.GetBarrels();
            var muzzle = barrels != null && barrels.Length > 0 && barrels[0] != null ? barrels[0].MuzzleTransform : gun.transform;
            var root = gun.transform.root;
            var rot = Quaternion.LookRotation(cam.forward, cam.up) * Quaternion.Inverse(Quaternion.Inverse(root.rotation) * muzzle.rotation);
            root.rotation = rot;
            root.position += (cam.position + cam.forward * 0.55f - cam.up * 0.02f) - muzzle.position;
            Physics.SyncTransforms();
        }

        // side-on: turned 90 deg about the camera up axis, its center on the view center 0.4 m ahead
        static void SideOnGun(FirearmBase gun, Transform cam)
        {
            var root = gun.transform.root;
            root.rotation = Quaternion.AngleAxis(90f, cam.up) * Quaternion.LookRotation(cam.forward, cam.up);
            var b = new Bounds(root.position, Vector3.zero);
            foreach (var r in root.GetComponentsInChildren<Renderer>()) b.Encapsulate(r.bounds);
            root.position += (cam.position + cam.forward * 0.4f) - b.center;
            Physics.SyncTransforms();
        }

        IEnumerator WaitFocus(float seconds)
        {
            float t0 = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - t0 < seconds) yield return null;
        }

        IEnumerator AimChecks(RecompSpectatorFx fx, RecompSpectatorCamera spec, RecompSpectatorLens lens, RenderTexture target, bool still)
        {
            var cam = spec.Camera.transform;
            var gunDef = FindItemDef("G17Gen3", "G17");
            GameObject go = null;
            FirearmBase gun = null;
            try
            {
                if (gunDef != null) go = Items.SpawnItem(gunDef, cam.position + cam.forward * 0.5f, cam.rotation);
                gun = go != null ? go.GetComponentInChildren<FirearmBase>() : null;
            }
            catch (Exception e) { Log("aim: spawn threw " + e.Message); }
            if (gun == null) { Check("D7 aiming rule: G17 spawned", false, gunDef == null ? "no G17 ItemDef" : "no FirearmBase"); if (go != null) Destroy(go); yield break; }
            foreach (var rb in go.GetComponentsInChildren<Rigidbody>(true)) rb.isKinematic = true;
            RecompSpectatorFx.ProbeHeldOverride = gun;
            try
            {
                // D7 aimed along the view for 1 s: far focus, background unchanged
                AimGun(gun, cam);
                yield return WaitFocus(1.0f);
                Texture2D aimed = null;
                yield return CaptureSpectator(lens, target, (o, s) => aimed = o);
                DofDiagnostics(fx, spec, "aiming, rear of the gun", Mathf.Max(0.2f, fx.RawCenterDistance), target.height);
                SavePng(aimed, "porttest_recomp_dof_aiming.png");
                bool rawNear = fx.RawCenterDistance < RecompSpectatorFx.DofNearEnter;
                Check("D7 a held G17 aimed along the view for 1 s: focus stays far (the gun at the center is skipped)",
                    fx.Aiming && !fx.NearFocus && fx.FocusDistance > 5f,
                    $"aiming {fx.Aiming} (bore {fx.AimAngle:0.0} deg, eye {fx.AimLineDistance * 100f:0.0} cm off the bore line), raw center hit {fx.RawCenterDistance:0.00} m{(rawNear ? " (on the gun)" : " (the cast missed the gun: weak test)")}, center used {fx.CenterDistance:0.00} m on '{fx.CenterHitName}', focus {fx.FocusDistance:0.00} m");

                // D8 side-on at the center: inspecting racks near
                SideOnGun(gun, cam);
                float t0 = Time.realtimeSinceStartup, reached = -1f;
                // round 16: aiming is held 0.4 s after the test fails, then the 120 ms dwell, then the rack
                while (Time.realtimeSinceStartup - t0 < 1.4f) { yield return null; if (reached < 0f && fx.NearFocus) reached = Time.realtimeSinceStartup - t0; }
                Check("D8 the same gun side-on at the center (inspecting) racks focus near (after the 0.4 s aim hold + 120 ms dwell)", !fx.Aiming && fx.NearFocus && fx.FocusDistance < 1f && reached >= RecompSpectatorFx.AimHold,
                    $"aiming {fx.Aiming} (bore {fx.AimAngle:0.0} deg), near after {reached:0.000} s, focus {fx.FocusDistance:0.00} m");

                // D9 aimed again: racks far
                AimGun(gun, cam);
                yield return WaitFocus(0.8f);
                Check("D9 aimed again: focus racks back to far", fx.Aiming && !fx.NearFocus && fx.FocusDistance > 5f,
                    $"aiming {fx.Aiming} (bore {fx.AimAngle:0.0} deg), focus {fx.FocusDistance:0.00} m");
            }
            finally
            {
                RecompSpectatorFx.ProbeHeldOverride = null;
                if (go != null) Destroy(go);
            }
            yield return null;
            Physics.SyncTransforms();
            yield return WaitFocus(0.6f);

            // D10 a bare hand at the center: the real right hand (its body hitbox PlayerBodyHitboxes/hand R is what the
            // cast meets) moved in front of the view through the controller pose; no rack within 150 ms of it reaching the
            // center (hand dwell 600 ms), racked after 0.75 s
            var p = Singleton<Player>.I;
            Transform hb = null;
            if (p != null) foreach (var t in p.GetComponentsInChildren<Transform>(true)) if (t.name == "hand R" && t.parent != null && t.parent.name == "PlayerBodyHitboxes") { hb = t; break; }
            var driver = FindFirstObjectByType<HandTrackingDriver>();
            var ctrl = driver == null ? null : (Transform)typeof(HandTrackingDriver).GetField("rightController", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance)?.GetValue(driver);
            if (p == null || hb == null || ctrl == null || (p.RightInteractionHand != null && p.RightInteractionHand.IsHoldingSomething))
            {
                Skip("D10 bare hand", $"hand hitbox {(hb != null)}, controller {(ctrl != null)}, right hand free {(p != null && !(p.RightInteractionHand != null && p.RightInteractionHand.IsHoldingSomething))}");
                yield break;
            }
            if (freeze) Freeze(false);   // the hand follows its controller through physics: time must run
            bool ownOverride = Footlong.Platforms.PCVRPlatform.ControllerPoseOverride == null;
            if (ownOverride) Footlong.Platforms.PCVRPlatform.ControllerPoseOverride = hh => DesktopRig.HandPoses.TryGetValue(hh, out var pp) ? pp : (Pose?)null;
            var rest = DesktopRig.HandPoses[Footlong.Input.XRHand.Right];
            var ctrlParent = ctrl.parent;
            void Drive(Vector3 hitboxTarget)
            {
                var want = ctrl.position + (hitboxTarget - hb.position) * 0.5f;
                DesktopRig.HandPoses[Footlong.Input.XRHand.Right] = new Pose(ctrlParent != null ? ctrlParent.InverseTransformPoint(want) : want,
                    ctrlParent != null ? Quaternion.Inverse(ctrlParent.rotation) * ctrl.rotation : ctrl.rotation);
            }
            // aside first (out of the cast), then to the center
            float t0h = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - t0h < 0.8f) { Drive(cam.position + cam.forward * 0.4f + cam.right * 0.35f); yield return null; }
            float tEnter = -1f;
            bool rackedEarly = false, rackedLate = false;
            string hitSeen = "nothing near";
            float tStart = Time.realtimeSinceStartup;
            while (Time.realtimeSinceStartup - tStart < 2.5f)
            {
                Drive(cam.position + cam.forward * 0.4f);
                yield return null;
                if (!string.IsNullOrEmpty(fx.CenterHitName)) hitSeen = $"'{fx.CenterHitName}' at {fx.CenterDistance:0.00} m";
                if (tEnter < 0f && fx.CenterIsBareHand) tEnter = Time.realtimeSinceStartup;
                if (tEnter < 0f) continue;
                float el = Time.realtimeSinceStartup - tEnter;
                if (el < 0.15f) rackedEarly |= fx.NearFocus;
                else if (el > 0.75f) { rackedLate |= fx.NearFocus; if (el > 0.95f) break; }
            }
            DesktopRig.HandPoses[Footlong.Input.XRHand.Right] = rest;
            if (ownOverride) Footlong.Platforms.PCVRPlatform.ControllerPoseOverride = null;
            Check("D10 a bare hand at the center: no rack within 150 ms (hand dwell 600 ms); held up 0.9 s it racks", tEnter > 0f && !rackedEarly && rackedLate,
                $"hand hitbox reached the center {(tEnter > 0f)}, racked in the first 150 ms {rackedEarly}, after 0.75 s {rackedLate}; the cast hit {hitSeen}; hitbox at {hb.position}, target {cam.position + cam.forward * 0.4f}");
            yield return WaitFocus(0.6f);
        }

        // ------------------------------------------------------------------ spectator preview

        static void TurnPlayspace(float degrees)
        {
            var head = HeadCamera();
            var space = head != null ? head.transform.parent : null;
            if (space != null) space.RotateAround(head.transform.position, Vector3.up, degrees);
        }

        // P1 row; P2 on: panel, live texture = the lens source + grid, hidden from the spectator only; P3 the panel shows
        // the spectator's final output; P4 live: follows a head turn; P5 no recursion (panel in front of the spectator:
        // spectator picture identical with the panel drawn or not, a Head-camera copy does see it); P6 off: frozen;
        // P7 image; P8 leaving the Recomp tab closes it and resets the toggle; P9 not saved.
        IEnumerator PreviewChecks(VendOSApp vendOS, ConfiguRApp conf, RecompPage.Page page, RecompSpectatorCamera spec, bool xr)
        {
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.SpectatorKey));
            yield return Frames(2);
            var lens = spec.GetComponent<RecompSpectatorLens>();
            Check("P1 Spectator Preview row: Off, on while the spectator camera is on, no panel", page.Preview != null && !page.Preview.IsOn && RecompPage.RowEnabled(page.Preview)
                && RecompPreview.Instance == null && lens != null && !lens.Routed,
                $"row {(page.Preview != null)}, on {page.Preview?.IsOn}, enabled {RecompPage.RowEnabled(page.Preview)}, panel {(RecompPreview.Instance != null)}, routed {lens?.Routed}");
            if (lens == null) yield break;

            page.Preview.ToggleOn();
            yield return Frames(4);
            var pv = RecompPreview.Instance;
            if (pv == null) { Check("P2 preview on: panel", false, "no RecompPreview after ToggleOn"); yield break; }
            var headCam = HeadCamera();
            bool inHeadMask = headCam != null && (headCam.cullingMask & (1 << pv.Picture.gameObject.layer)) != 0;
            Check("P2 preview on: panel beside the page, live texture = spectator output texture, hidden from the spectator only",
                RecompPreview.On && page.Preview.IsOn && lens.Routed && pv.PictureTexture == lens.Display && pv.PictureMesh == lens.GridMesh && inHeadMask
                && pv.HiddenFromSpectator > 0 && pv.ShownToSpectator == 0 && pv.ShownToHead > 0 && spec.Camera.targetTexture == lens.Source,
                $"routed {lens.Routed}, texture is source {pv.PictureTexture == lens.Display}, mesh is grid {pv.PictureMesh == lens.GridMesh}, layer {pv.Picture.gameObject.layer} in head mask {inHeadMask}, " +
                $"spectator renders hidden {pv.HiddenFromSpectator} / shown {pv.ShownToSpectator}, head renders shown {pv.ShownToHead}");

            // P3 the panel picture = the final spectator output (same frame, downsampled)
            if (!xr) Freeze(true);
            int w = 384, h = Mathf.Clamp(Mathf.RoundToInt(384f * Screen.height / Mathf.Max(1, Screen.width)), 120, 384);
            var target = new RenderTexture(w, h, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp preview capture", antiAliasing = PipelineMsaa() };
            target.Create();
            lens.CaptureTarget = target;
            yield return Frames(3);
            var panelRt = new RenderTexture(w, h, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp panel" };
            panelRt.Create();
            var pcGo = new GameObject("PortTest recomp panel camera");
            var pc = pcGo.AddComponent<Camera>();
            pc.enabled = false;
            pc.orthographic = true;
            var ptr = pv.Picture.transform;
            float aspect = (float)lens.Display.width / lens.Display.height;
            pc.orthographicSize = ptr.lossyScale.y;
            pc.aspect = aspect;
            pc.nearClipPlane = 0.001f;
            pc.farClipPlane = 0.5f;
            pc.clearFlags = CameraClearFlags.SolidColor;
            pc.backgroundColor = Color.magenta;
            pc.cullingMask = 1 << pv.Picture.gameObject.layer;
            pc.stereoTargetEye = StereoTargetEyeMask.None;
            pc.targetTexture = panelRt;
            pc.depth = 200f;
            var pcd = pc.GetUniversalAdditionalCameraData();
            pcd.allowXRRendering = false;
            pcd.renderPostProcessing = false;
            pcd.antialiasing = AntialiasingMode.None;
            pcGo.transform.SetPositionAndRotation(ptr.position - ptr.forward * 0.05f, Quaternion.LookRotation(ptr.forward, ptr.up));
            pc.enabled = true;
            yield return new WaitForEndOfFrame();
            var outTex = ReadRt(target);
            var panelTex = ReadRt(panelRt);
            pc.enabled = false;
            lens.CaptureTarget = null;
            Destroy(pcGo);
            float dPanel = MeanDiff(Downsample(outTex, 32, 18), Downsample(panelTex, 32, 18), new RectInt(1, 1, 30, 16));
            try
            {
                File.WriteAllBytes(Path.Combine(outDir, "porttest_recomp_preview_output.png"), outTex.EncodeToPNG());
                File.WriteAllBytes(Path.Combine(outDir, "porttest_recomp_preview_panel.png"), panelTex.EncodeToPNG());
            }
            catch (Exception) { }
            Check("P3 the panel shows the spectator's final output (32x18 downsampled, mean difference <= 12/255)", dPanel <= 12f, $"mean difference {dPanel:0.0}/255");
            panelRt.Release(); Destroy(panelRt);
            yield return Frames(2);

            // P4 live: a head turn changes the panel's texture
            var before = ReadRtNow(lens.Display);
            TurnPlayspace(25f);
            yield return Frames(3);
            yield return new WaitForEndOfFrame();
            var after = ReadRt(lens.Display);
            TurnPlayspace(-25f);
            var dTurn = Diff(Downsample(before, 64, 36), Downsample(after, 64, 36));
            Check("P4 the live panel follows the spectator (head turn changes its texture)", pv.PictureTexture == lens.Display && dTurn.count > 0, $"pixels changed {dTurn.count}, max {dTurn.max}");

            // P5 no recursion
            pv.ManualPlacement = true;
            var sc = spec.Camera.transform;
            var parentScale = pv.transform.parent != null ? pv.transform.parent.lossyScale.y : 1f;
            pv.transform.SetPositionAndRotation(sc.position + sc.forward * 0.6f, Quaternion.LookRotation(sc.forward, sc.up));
            pv.transform.localScale = Vector3.one * (0.12f / Mathf.Max(1e-6f, parentScale));
            yield return Frames(2);
            Texture2D withPanel = null, withoutPanel = null, headWith = null, headWithout = null;
            yield return CaptureSpectator(lens, target, (o, src) => withPanel = o);
            if (!xr) { yield return ShotHead("preview_in_view", true); headWith = lastShot; }
            pv.Picture.enabled = false; pv.Frame.enabled = false;
            yield return CaptureSpectator(lens, target, (o, src) => withoutPanel = o);
            if (!xr) { yield return ShotHead("preview_hidden", true); headWithout = lastShot; }
            pv.Picture.enabled = true; pv.Frame.enabled = true;
            pv.ManualPlacement = false;
            var dRec = Diff(withPanel, withoutPanel);
            if (!xr)
            {
                var dHead = Diff(headWith, headWithout);
                Check("P5 no recursion: panel 0.6 m in front of the spectator is not in its picture; a Head-camera copy sees it",
                    dRec.max <= 1 && dHead.count > 0, $"spectator max difference {dRec.max}/255 ({dRec.count} px); head copy pixels differing {dHead.count}");
            }
            else Check("P5 no recursion (hook only; pixels need a still head)", pv.ShownToSpectator == 0, $"spectator renders shown {pv.ShownToSpectator}");
            yield return Frames(2);

            // P6 off: frozen
            page.Preview.ToggleOff();
            yield return Frames(3);
            bool frozenOk = RecompPreview.Instance == pv && !RecompPreview.On && pv.Frozen && !page.Preview.IsOn && !lens.Routed && spec.Camera.targetTexture == null;
            var f1 = ReadRtNow(pv.FrozenTexture);
            TurnPlayspace(25f);
            yield return Frames(3);
            var f2 = ReadRtNow(pv.FrozenTexture);
            TurnPlayspace(-25f);
            var dFrozen = Diff(f1, f2);
            Check("P6 preview off: panel stays with the last frame, frozen; the spectator draws straight to the window again",
                frozenOk && dFrozen.max == 0, $"panel {(RecompPreview.Instance == pv)}, frozen {pv.Frozen}, routed {lens.Routed}, frozen texture change after a head turn {dFrozen.max}");
            if (!xr) Freeze(false);

            // P7 image: the menu with the panel (UI layer, as the Head camera sees it)
            string png = Path.Combine(outDir, "porttest_recomp_preview.png");
            yield return RenderRegion(conf.transform as RectTransform, pv, png);

            // P8 leaving the Recomp tab closes the panel and resets the toggle
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(conf.PortHomeTab));
            yield return Frames(3);
            bool closed = RecompPreview.Instance == null && !RecompPreview.On;
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.SpectatorKey));
            yield return Frames(2);
            Check("P8 leaving the Recomp Spectator tab removes the panel; the toggle is Off again", closed && !page.Preview.IsOn && GameObject.Find("Recomp spectator preview (port)") == null,
                $"closed {closed}, toggle {page.Preview.IsOn}");

            // P9 not saved
            RecompSettings.SaveNow();
            string json = File.Exists(RecompSettings.FilePath) ? File.ReadAllText(RecompSettings.FilePath) : "";
            Check("P9 the preview is not written to the settings file", json.Length > 0 && json.IndexOf("preview", StringComparison.OrdinalIgnoreCase) < 0, RecompSettings.FilePath);
            target.Release();
            Destroy(target);
        }

        // the pipeline's MSAA (what the spectator uses on the window), for the probe's capture targets
        public static int PipelineMsaa()
        {
            var a = UnityEngine.Rendering.GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;
            return a != null ? Mathf.Max(1, a.msaaSampleCount) : 1;
        }

        static Texture2D ReadFloat(RenderTexture rt)
        {
            if (rt == null) return null;
            var prev = RenderTexture.active;
            var tex = new Texture2D(rt.width, rt.height, TextureFormat.RGBAHalf, false, true);
            try
            {
                RenderTexture.active = rt;
                tex.ReadPixels(new Rect(0, 0, rt.width, rt.height), 0, 0, false);
                tex.Apply(false);
            }
            catch (Exception ex) { Log("motion vector read failed: " + ex.Message); }
            finally { RenderTexture.active = prev; }
            return tex;
        }

        static Texture2D ReadRtNow(RenderTexture rt) => rt != null ? ReadRt(rt) : null;

        static Texture2D Downsample(Texture2D t, int w, int h)
        {
            var o = new Texture2D(w, h, TextureFormat.RGBA32, false);
            if (t == null) return o;
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                {
                    float r = 0, g = 0, b = 0; int n = 0;
                    int x0 = x * t.width / w, x1 = (x + 1) * t.width / w, y0 = y * t.height / h, y1 = (y + 1) * t.height / h;
                    for (int yy = y0; yy < y1; yy++)
                        for (int xx = x0; xx < x1; xx++) { var c = t.GetPixel(xx, yy); r += c.r; g += c.g; b += c.b; n++; }
                    o.SetPixel(x, y, n > 0 ? new Color(r / n, g / n, b / n, 1f) : Color.black);
                }
            o.Apply(false);
            return o;
        }

        // the Configure page and the preview panel together, UI layer, orthographic from in front of the canvas
        IEnumerator RenderRegion(RectTransform rt, RecompPreview pv, string path)
        {
            if (rt == null || pv == null) yield break;
            var pts = new List<Vector3>();
            var corners = new Vector3[4];
            rt.GetWorldCorners(corners);
            pts.AddRange(corners);
            var b = pv.Frame.bounds;
            pts.Add(b.min); pts.Add(b.max);
            var inv = Quaternion.Inverse(rt.rotation);
            Vector3 min = Vector3.positiveInfinity, max = Vector3.negativeInfinity;
            foreach (var q in pts) { var l = inv * q; min = Vector3.Min(min, l); max = Vector3.Max(max, l); }
            float wWorld = max.x - min.x, hWorld = max.y - min.y;
            Vector3 center = rt.rotation * ((min + max) * 0.5f);
            int width = 1280, height = Mathf.Clamp(Mathf.RoundToInt(1280f * hWorld / Mathf.Max(1e-5f, wWorld)), 64, 2048);
            var target = new RenderTexture(width, height, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp preview image" };
            target.Create();
            var go = new GameObject("PortTest recomp preview image camera");
            var cam = go.AddComponent<Camera>();
            cam.stereoTargetEye = StereoTargetEyeMask.None;
            cam.orthographic = true;
            cam.orthographicSize = hWorld * 0.5f * 1.05f;
            cam.aspect = wWorld / Mathf.Max(1e-5f, hWorld);
            cam.clearFlags = CameraClearFlags.SolidColor;
            cam.backgroundColor = new Color(0.1f, 0.1f, 0.1f, 1f);
            cam.cullingMask = 1 << rt.gameObject.layer;
            cam.nearClipPlane = 0.01f;
            cam.farClipPlane = 2f;
            cam.targetTexture = target;
            var cd = cam.GetUniversalAdditionalCameraData();
            cd.allowXRRendering = false;
            cd.renderPostProcessing = false;
            go.transform.SetPositionAndRotation(center - rt.forward * 1f, Quaternion.LookRotation(rt.forward, rt.up));
            yield return null;
            yield return new WaitForEndOfFrame();
            try
            {
                var tex = ReadRt(target);
                File.WriteAllBytes(path, tex.EncodeToPNG());
                Destroy(tex);
                Log($"image -> {path}");
            }
            catch (Exception ex) { Log($"image {path} failed: {ex.Message}"); }
            finally
            {
                cam.targetTexture = null;
                Destroy(go);
                target.Release();
                Destroy(target);
            }
        }

        // ------------------------------------------------------------------ spectator lens

        // the final spectator picture (either lens) rendered into a texture of the window's aspect, read back
        IEnumerator CaptureSpectator(RecompSpectatorLens lens, RenderTexture target, Action<Texture2D, Texture2D> done)
        {
            lens.CaptureTarget = target;
            yield return Frames(3);
            yield return new WaitForEndOfFrame();
            Texture2D outTex = ReadRt(target), srcTex = lens.BarrelActive && lens.Display != null ? ReadRt(lens.Display) : null;
            lens.CaptureTarget = null;
            // the lens re-routes at the next beginContextRendering: let that happen before the caller looks at the camera
            yield return Frames(2);
            done(outTex, srcTex);
        }

        static Texture2D ReadRt(RenderTexture rt)
        {
            if (rt != null && rt.antiAliasing > 1)
            {
                // resolve first (point-exact copy of the resolved samples), then read
                var tmp = RenderTexture.GetTemporary(rt.width, rt.height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                Graphics.Blit(rt, tmp);
                var t = ReadRt(tmp);
                RenderTexture.ReleaseTemporary(tmp);
                return t;
            }
            var prev = RenderTexture.active;
            var tex = new Texture2D(rt.width, rt.height, TextureFormat.RGBA32, false) { wrapMode = TextureWrapMode.Clamp };
            try
            {
                RenderTexture.active = rt;
                tex.ReadPixels(new Rect(0, 0, rt.width, rt.height), 0, 0, false);
                tex.Apply(false);
            }
            finally { RenderTexture.active = prev; }
            return tex;
        }

        static float MeanDiff(Texture2D a, Texture2D b, RectInt r)
        {
            double s = 0; int n = 0;
            for (int y = r.yMin; y < r.yMax; y++)
                for (int x = r.xMin; x < r.xMax; x++)
                {
                    Color32 p = a.GetPixel(x, y), q = b.GetPixel(x, y);
                    s += (Mathf.Abs(p.r - q.r) + Mathf.Abs(p.g - q.g) + Mathf.Abs(p.b - q.b)) / 3.0; n++;
                }
            return n > 0 ? (float)(s / n) : 0f;
        }

        static int BlackBorder(Texture2D t)
        {
            int n = 0;
            for (int x = 0; x < t.width; x++) { if (IsBlack(t.GetPixel(x, 0))) n++; if (IsBlack(t.GetPixel(x, t.height - 1))) n++; }
            for (int y = 1; y < t.height - 1; y++) { if (IsBlack(t.GetPixel(0, y))) n++; if (IsBlack(t.GetPixel(t.width - 1, y))) n++; }
            return n;
        }

        static bool IsBlack(Color c) => c.r < 1.5f / 255f && c.g < 1.5f / 255f && c.b < 1.5f / 255f;

        // L1 row states; L2 Barrel: lens active, wider render FOV, picture differs; L3 frame filled (mesh UVs inside the
        // source, no more black border pixels than the source has); L4 center = source center, edges differ (bent);
        // L5 the Head camera's render is identical with Barrel and Rectilinear; L6 back to Rectilinear restores the
        // picture exactly. Pixel comparisons need a still world: desktop only (time frozen).
        IEnumerator LensChecks(RecompPage.Page page, RecompSpectatorCamera spec, bool xr)
        {
            var lens = spec.GetComponent<RecompSpectatorLens>();
            if (lens == null) { Check("L lens component on the spectator camera", false, "no RecompSpectatorLens"); yield break; }
            int w = 384, h = Mathf.Clamp(Mathf.RoundToInt(384f * Screen.height / Mathf.Max(1, Screen.width)), 120, 384);
            var target = new RenderTexture(w, h, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp lens capture", antiAliasing = PipelineMsaa() };
            target.Create();
            if (!xr) Freeze(true);
            Texture2D rectA = null, barrel = null, barrelSrc = null, rectC = null, headR = null, headB = null;
            yield return CaptureSpectator(lens, target, (o, src) => rectA = o);
            if (!xr) { yield return ShotHead("lens_rectilinear"); headR = lastShot; }

            SetValue(page.Lens, 1f);
            yield return Frames(2);
            bool rowsOk = RecompSettings.Current.lens == 1 && RecompPage.RowEnabled(page.BarrelStrength) && Mathf.Approximately(ValueOf(page.BarrelStrength), 5f);
            Check("L1 Lens -> Barrel stored; Barrel Strength row on (40)", rowsOk, $"lens {RecompSettings.Current.lens}, strength row {RecompPage.RowEnabled(page.BarrelStrength)} {ValueOf(page.BarrelStrength)}");
            float renderFov = 0f;
            bool usesSource = false;
            yield return CaptureSpectator(lens, target, (o, src) => { barrel = o; barrelSrc = src; });
            renderFov = spec.Camera.fieldOfView;
            usesSource = lens.BarrelActive && lens.Source != null;
            if (!xr) { yield return ShotHead("lens_barrel"); headB = lastShot; }
            try
            {
                File.WriteAllBytes(Path.Combine(outDir, "porttest_recomp_lens_rectilinear.png"), rectA.EncodeToPNG());
                File.WriteAllBytes(Path.Combine(outDir, "porttest_recomp_lens_barrel.png"), barrel.EncodeToPNG());
            }
            catch (Exception ex) { Log("lens png failed: " + ex.Message); }
            var dAB = Diff(rectA, barrel);
            Check("L2 Barrel: lens drawn from the spectator's texture, wider render FOV, picture differs from Rectilinear",
                usesSource && renderFov > RecompSettings.Current.fov + 1f && dAB.count > 0,
                $"barrel active {usesSource}, render fov {renderFov:0.0} (setting {RecompSettings.Current.fov}), pixels differing {dAB.count}, max {dAB.max}");

            // L3 filled frame
            bool uvsInside = true;
            var uvs = lens.GridMesh != null ? lens.GridMesh.uv : new Vector2[0];
            foreach (var uv in uvs) uvsInside &= uv.x >= -1e-4f && uv.x <= 1.0001f && uv.y >= -1e-4f && uv.y <= 1.0001f;
            int gx = RecompSpectatorLens.GridX + 1;
            bool cornersExact = uvs.Length == gx * (RecompSpectatorLens.GridY + 1)
                && (uvs[0] - Vector2.zero).sqrMagnitude < 1e-8f && (uvs[gx - 1] - Vector2.right).sqrMagnitude < 1e-8f
                && (uvs[uvs.Length - gx] - Vector2.up).sqrMagnitude < 1e-8f && (uvs[uvs.Length - 1] - Vector2.one).sqrMagnitude < 1e-8f;
            int blackOut = barrel != null ? BlackBorder(barrel) : -1, blackSrc = barrelSrc != null ? BlackBorder(barrelSrc) : -1;
            Check("L3 Barrel frame stays filled: corners map to the source corners, every UV inside, no extra black border pixels",
                uvsInside && cornersExact && barrelSrc != null && blackOut <= blackSrc + 4,
                $"uvs inside {uvsInside}, corners exact {cornersExact}, black border pixels {blackOut} (source {blackSrc})");

            // L4 center kept, edges bent
            if (barrel != null && barrelSrc != null)
            {
                // the output must be the source remapped by the barrel mapping (RecompSpectatorLens.SourceUv), and differ
                // from the source taken straight (identity mapping): lines are bent, not just scaled
                float k = RecompSpectatorLens.K(RecompSettings.Current), aspect = (float)w / h;
                double remap = 0, ident = 0; int n = 0;
                for (int sy = 2; sy < 25; sy++)
                    for (int sx = 2; sx < 46; sx++)
                    {
                        int px = sx * w / 48, py = sy * h / 27;
                        float x = (2f * (px + 0.5f) / w - 1f) * aspect, y = 2f * (py + 0.5f) / h - 1f;
                        var uv = RecompSpectatorLens.SourceUv(x, y, aspect, k);
                        Color o = barrel.GetPixel(px, py), e = barrelSrc.GetPixelBilinear(uv.x, uv.y), id = barrelSrc.GetPixelBilinear((px + 0.5f) / w, (py + 0.5f) / h);
                        remap += (Mathf.Abs(o.r - e.r) + Mathf.Abs(o.g - e.g) + Mathf.Abs(o.b - e.b)) / 3.0;
                        ident += (Mathf.Abs(o.r - id.r) + Mathf.Abs(o.g - id.g) + Mathf.Abs(o.b - id.b)) / 3.0;
                        n++;
                    }
                float dRemap = (float)(remap / n * 255.0), dIdent = (float)(ident / n * 255.0);
                Check("L4 Barrel output = the source remapped by the barrel mapping (and not the source as is)", dRemap <= 8f && dIdent > dRemap + 2f,
                    $"mean difference to the remapped source {dRemap:0.0}/255, to the unmapped source {dIdent:0.0}/255 (k {k:0.###})");
            }
            else Check("L4 Barrel keeps the center and bends the edges", false, "no captures");

            SetValue(page.Lens, 0f);
            yield return Frames(2);
            yield return CaptureSpectator(lens, target, (o, src) => rectC = o);
            bool rectRestored = !lens.BarrelActive && spec.Camera.targetTexture == null && Mathf.Approximately(spec.Camera.fieldOfView, RecompSettings.Current.fov);
            if (!xr)
            {
                Freeze(false);
                var dH = Diff(headR, headB);
                Check("L5 Head camera render identical with Lens Barrel and Rectilinear (within 1/255)", headR != null && headB != null && dH.max <= 1,
                    $"max channel difference {dH.max}/255, pixels differing by more than 1: {dH.count}");
                var dAC = Diff(rectA, rectC);
                Check("L6 back to Rectilinear: straight to the window at the FOV setting, picture identical (within 1/255)", rectRestored && dAC.max <= 1,
                    $"restored {rectRestored} (barrel {lens.BarrelActive}, target {(spec.Camera.targetTexture != null ? "texture" : "window")}, fov {spec.Camera.fieldOfView}); " +
                    $"max channel difference {dAC.max}/255, pixels {dAC.count}");
            }
            else
            {
                Skip("L5 Head render identical with either lens", "XR display running (the head moves): desktop runs only");
                Check("L6 back to Rectilinear: straight to the window at the FOV setting", rectRestored, $"barrel {lens.BarrelActive}, fov {spec.Camera.fieldOfView}");
            }
            target.Release();
            Destroy(target);
        }

        // ------------------------------------------------------------------ Recomp Graphics

        IEnumerator GraphicsChecks(VendOSApp vendOS, ConfiguRApp conf, RecompPage.Page g, RecompGraphics.Snapshot before, bool xr)
        {
            vendOS.NavigateAppState(conf, new ConfiguRApp.SettingsAppState(RecompPage.GraphicsKey));
            yield return Frames(3);
            // G3 rows, widgets, labels, defaults = "Quest"
            // every row of the tab, in RecompPage.GraphicsRowOrder (round 0.2.13: the check had only the first five and failed
            // on the row count once Foveated Rendering was added). Rows whose default is not labeled "Quest (...)": the
            // default option's own label
            string[] names = { "LOD Distance", "Render Scale", "Anti-Aliasing", "Anisotropic Filtering", "Texture Quality", "Foveated Rendering",
                               "Foveation Follows Eyes", "HDR Precision", "Color LUT", "Mesh Detail", "Per-Object Lights",
                               "Soft Particles", "RT Reflections", "Weapon VFX", "Muzzle Light", "Reset to Quest Defaults" };
            Type[] types = { typeof(FixedVendOSSlider), typeof(FreeVendOSSlider), typeof(FixedVendOSSlider), typeof(FixedVendOSSlider), typeof(FixedVendOSSlider),
                             typeof(FixedVendOSSlider), typeof(VendOSToggle), typeof(FixedVendOSSlider), typeof(FixedVendOSSlider), typeof(FixedVendOSSlider),
                             typeof(FixedVendOSSlider), typeof(VendOSToggle), typeof(VendOSToggle), typeof(FixedVendOSSlider), typeof(FixedVendOSSlider), typeof(Button) };
            var plainDefault = new Dictionary<string, string> { { "Texture Quality", "Full Res" }, { "Foveated Rendering", "Off" }, { "Weapon VFX", "Standard" }, { "Muzzle Light", "Standard" } };
            var detail = new List<string>();
            bool ok = g.Rows.Count == names.Length && string.Join("|", names) == string.Join("|", RecompPage.GraphicsRowOrder);
            if (!ok) detail.Add($"rows {g.Rows.Count} ({string.Join(", ", g.Rows.Select(kv => kv.Key))}), expected {names.Length}");
            for (int i = 0; i < names.Length; i++)
            {
                var r = g.Row(names[i]);
                string label = r is Button ? RecompPage.ButtonText(r) : RecompPage.RowLabel(r);
                bool one = r != null && r.GetType() == types[i] && label == names[i] && r.gameObject.activeInHierarchy;
                if (r is FreeVendOSSlider f) { string ro = RecompPage.StepText(f); one &= Mathf.Approximately(ValueOf(f), 0f) && ro != null && ro.StartsWith("Quest (") && SliderOf(f).wholeNumbers; detail.Add($"{names[i]} '{ro}'"); }
                else if (r is FixedVendOSSlider p && plainDefault.TryGetValue(names[i], out string want))
                {
                    // Texture Quality's default, Full Res, is at the right (the bar full); Foveated Rendering's, Off, at the left;
                    // Weapon VFX and Muzzle Light default to Standard (index 1).
                    var ol = OptionLabels(p);
                    int at = names[i] == "Texture Quality" ? ol.Count - 1
                        : (names[i] == "Weapon VFX" || names[i] == "Muzzle Light") ? 1 : 0;
                    string l0 = ol.Count > 0 ? TextOf(ol[at]) : null;
                    one &= Mathf.Approximately(ValueOf(p), at) && l0 == want;
                    detail.Add($"{names[i]} {ValueOf(p)} '{l0}'");
                }
                else if (r is VendOSToggle tg)
                {
                    var dflt = new RecompSettings();
                    bool wantOn = names[i] == RecompPage.RowFoveationEyes ? dflt.foveationEyeTracking
                        : names[i] == RecompPage.RowSoftParticles ? dflt.softParticles
                        : dflt.realtimeReflectionProbes;
                    one &= tg.IsOn == wantOn;
                    detail.Add($"{names[i]} {(tg.IsOn ? "On" : "Off")}");
                }
                else if (r is FixedVendOSSlider x)
                {
                    // the default is the option labeled "Quest (...)", wherever it is (Anti-Aliasing: Off | Quest | 4x | 8x)
                    var ol = OptionLabels(x);
                    int qi = ol.FindIndex(l => (TextOf(l) ?? "").StartsWith("Quest ("));
                    string ql = qi >= 0 && qi < ol.Count ? TextOf(ol[qi]) : null;
                    one &= Mathf.Approximately(ValueOf(x), qi) && ql != null && ql.StartsWith("Quest (");
                    if (x == g.AntiAliasing) one &= ol.Count > 0 && TextOf(ol[0]) == "Off" && qi == 1;
                    detail.Add($"{names[i]} {ValueOf(x)} '{ql}' (Quest option {qi})");
                }
                else detail.Add($"{names[i]} '{label}'");
                ok &= one;
                if (!one) detail.Add("WRONG");
            }
            Check("G3 graphics rows exist (game widgets), shown, each at its default ('Quest (...)', Full Res, Off, On)", ok, string.Join("; ", detail));

            // G4 each row changes the engine value it claims
            var a = RecompGraphics.Asset;
            int lodIdx = Array.IndexOf(RecompGraphics.LodScales, 3f);
            SetValue(g.LodDistance, lodIdx);
            int rsIdx = g.RenderScaleOptions.IndexOf(1.4f);
            if (rsIdx < 0) rsIdx = g.RenderScaleOptions.Count - 1;
            float rsWant = g.RenderScaleOptions[rsIdx];
            SetValue(g.RenderScale, rsIdx);
            int aaIdx = g.MsaaOptions.IndexOf(4);
            if (aaIdx < 0) aaIdx = g.MsaaOptions.Count - 1;
            int aaWant = g.MsaaOptions[aaIdx];
            SetValue(g.AntiAliasing, aaIdx);
            SetValue(g.Anisotropic, 1f);
            SetValue(g.HdrPrecision, 1f);
            SetValue(g.ColorLut, 1f);
            SetValue(g.MeshDetail, 1f);
            g.SoftParticles.ToggleOn();
            g.RealtimeReflections.ToggleOn();
            yield return Frames(3);
            var now = RecompGraphics.Read();
            bool lodOk = Mathf.Approximately(now.lodBias, before.lodBias * 3f);
            bool rsOk = a != null && Mathf.Approximately(a.renderScale, rsWant);
            bool aaOk = a != null && a.msaaSampleCount == aaWant;
            bool anOk = QualitySettings.anisotropicFiltering == AnisotropicFiltering.ForceEnable;
            bool extraOk = a != null && a.hdrColorBufferPrecision == UnityEngine.Rendering.Universal.HDRColorBufferPrecision._64Bits
                && a.colorGradingLutSize == 64
                && Mathf.Approximately(QualitySettings.meshLodThreshold, RecompGraphics.MeshLodThresholds[1])
                && QualitySettings.softParticles
                && QualitySettings.realtimeReflectionProbes;
            Check("G4 rows change their engine values (lodBias x3, URP renderScale, URP MSAA, anisotropic forced, HDR/LUT/MeshLOD/SoftParticles/RTProbes)", lodOk && rsOk && aaOk && anOk && extraOk,
                $"lodBias {now.lodBias} (want {before.lodBias * 3f}), renderScale {now.renderScale} (want {rsWant}), msaa {now.msaa} (want {aaWant}), aniso {now.anisotropic}, extraOk {extraOk}; " +
                $"LOD option {ValueOf(g.LodDistance)}, render scale read-out '{RecompPage.StepText(g.RenderScale)}', AA option {ValueOf(g.AntiAliasing)}; stored {RecompSettings.Current}");
            if (xr) Check("G4b XR eye-buffer scale follows Render Scale", Mathf.Approximately(XRSettings.eyeTextureResolutionScale, rsWant), $"eyeTextureResolutionScale {XRSettings.eyeTextureResolutionScale}");
            else Skip("G4b XR eye-buffer scale follows Render Scale", "no XR display");

            // G5 reset restores every value
            g.Reset.onClick.Invoke();
            yield return Frames(3);
            var afterReset = RecompGraphics.Read();
            bool widgets = Mathf.Approximately(ValueOf(g.LodDistance), 0f) && Mathf.Approximately(ValueOf(g.RenderScale), 0f) && Mathf.Approximately(ValueOf(g.AntiAliasing), g.MsaaOptions.IndexOf(0)) && Mathf.Approximately(ValueOf(g.Anisotropic), 0f) && Mathf.Approximately(ValueOf(g.TextureQuality), RecompGraphics.TextureSliderIndex(0))
                && Mathf.Approximately(ValueOf(g.HdrPrecision), 0f) && Mathf.Approximately(ValueOf(g.ColorLut), 0f) && Mathf.Approximately(ValueOf(g.MeshDetail), 0f) && Mathf.Approximately(ValueOf(g.AdditionalLights), g.AdditionalLightOptions.IndexOf(0))
                && !g.SoftParticles.IsOn && !g.RealtimeReflections.IsOn;
            Check("G5 'Reset to Quest Defaults' restores every engine value, setting and widget", afterReset.SameAs(before) && RecompSettings.Current.GraphicsAreDefault && widgets && !RecompGraphics.AnyOverride,
                $"after reset {afterReset} | start {before}; settings default {RecompSettings.Current.GraphicsAreDefault}; widgets at 'Quest' {widgets}");

            // G6 renders: defaults vs LOD Distance at max vs reset (frozen time, desktop only)
            if (xr) { Skip("G6 render: LOD Distance max differs, reset is identical", "XR display running (the head moves)"); yield break; }
            Freeze(true);
            yield return ShotHead("defaults");
            var shotA = lastShot;
            SetValue(g.LodDistance, RecompGraphics.LodScales.Length - 1);
            yield return Frames(2);
            yield return ShotHead("lod_max");
            var shotB = lastShot;
            g.Reset.onClick.Invoke();
            yield return Frames(2);
            yield return ShotHead("reset");
            var shotC = lastShot;
            Freeze(false);
            if (shotA == null || shotB == null || shotC == null) { Check("G6 render: LOD Distance max differs, reset is identical", false, "no Head camera to render"); yield break; }
            var dAB = Diff(shotA, shotB);
            var dAC = Diff(shotA, shotC);
            if (dAB.count > 0)
                Check("G6a render with LOD Distance at max differs from the defaults", true,
                    $"max channel difference {dAB.max}/255, pixels differing by more than 1: {dAB.count} (lodBias {before.lodBias} x {RecompGraphics.LodScales[RecompGraphics.LodScales.Length - 1]})");
            else
                Skip("G6a render with LOD Distance at max differs from the defaults", "no LOD switch in the Head camera's view (the start view has no LODGroup changing between 1x and 8x); G4 proves lodBias is set");
            Check("G6b render after reset identical to the defaults (within 1/255)", dAC.max <= 1, $"max channel difference {dAC.max}/255, pixels differing by more than 1: {dAC.count}");
        }

        Texture2D lastShot;

        // an offscreen copy of the Head camera (pose, mask without the UI layer, clear, HDR, MSAA, near/far, URP post and
        // volumes; dithering and AA off for repeatability), 320 x 180 -> lastShot and <content>/porttest_recomp_render_<tag>.png
        IEnumerator ShotHead(string tag) => ShotHead(tag, false);

        IEnumerator ShotHead(string tag, bool includeUi)
        {
            lastShot = null;
            var head = HeadCamera();
            if (head == null) yield break;
            yield return Frames(3);
            var rt = new RenderTexture(320, 180, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp head copy" };
            rt.Create();
            var go = new GameObject("PortTest recomp head copy");
            var cam = go.AddComponent<Camera>();
            cam.enabled = false;
            cam.stereoTargetEye = StereoTargetEyeMask.None;
            cam.targetTexture = rt;
            cam.cullingMask = includeUi ? head.cullingMask : head.cullingMask & ~(1 << 5);
            cam.clearFlags = head.clearFlags;
            cam.backgroundColor = head.backgroundColor;
            cam.allowHDR = head.allowHDR;
            cam.allowMSAA = head.allowMSAA;
            cam.nearClipPlane = head.nearClipPlane;
            cam.farClipPlane = head.farClipPlane;
            cam.fieldOfView = XRSettings.enabled ? 90f : head.fieldOfView;
            var cd = cam.GetUniversalAdditionalCameraData();
            var hd = head.GetComponent<UniversalAdditionalCameraData>();
            cd.allowXRRendering = false;
            cd.renderPostProcessing = hd != null && hd.renderPostProcessing;
            cd.volumeLayerMask = hd != null ? hd.volumeLayerMask : (LayerMask)(1 << 30);
            cd.renderShadows = hd == null || hd.renderShadows;
            cd.antialiasing = AntialiasingMode.None;
            cd.dithering = false;
            go.transform.SetPositionAndRotation(head.transform.position, head.transform.rotation);
            cam.enabled = true;
            yield return new WaitForEndOfFrame();
            var prev = RenderTexture.active;
            var tex = new Texture2D(rt.width, rt.height, TextureFormat.RGBA32, false);
            try
            {
                RenderTexture.active = rt;
                tex.ReadPixels(new Rect(0, 0, rt.width, rt.height), 0, 0, false);
                tex.Apply(false);
                File.WriteAllBytes(Path.Combine(outDir, $"porttest_recomp_render_{tag}.png"), tex.EncodeToPNG());
                lastShot = tex;
            }
            catch (Exception ex) { Log($"render {tag} failed: {ex.Message}"); }
            finally
            {
                RenderTexture.active = prev;
                cam.enabled = false;
                cam.targetTexture = null;
                Destroy(go);
                rt.Release();
                Destroy(rt);
            }
        }

        static (int max, int count) Diff(Texture2D a, Texture2D b)
        {
            if (a == null || b == null || a.width != b.width || a.height != b.height) return (255, -1);
            var pa = a.GetPixels32();
            var pb = b.GetPixels32();
            int max = 0, count = 0;
            for (int i = 0; i < pa.Length; i++)
            {
                int d = Mathf.Max(Mathf.Abs(pa[i].r - pb[i].r), Mathf.Max(Mathf.Abs(pa[i].g - pb[i].g), Mathf.Abs(pa[i].b - pb[i].b)));
                if (d > max) max = d;
                if (d > 1) count++;
            }
            return (max, count);
        }

        // an orthographic camera in front of the Configure canvas, UI layer only
        IEnumerator RenderCanvas(RectTransform rt, string path)
        {
            if (rt == null) { Log("no canvas to render"); yield break; }
            var corners = new Vector3[4];
            rt.GetWorldCorners(corners);
            Vector3 center = (corners[0] + corners[2]) * 0.5f;
            float wWorld = (corners[3] - corners[0]).magnitude, hWorld = (corners[1] - corners[0]).magnitude;
            if (wWorld <= 1e-5f || hWorld <= 1e-5f) { Log($"canvas has no size ({wWorld} x {hWorld})"); yield break; }
            int width = 1024, height = Mathf.Clamp(Mathf.RoundToInt(1024f * hWorld / wWorld), 64, 2048);
            var target = new RenderTexture(width, height, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { name = "PortTest recomp page" };
            target.Create();
            var go = new GameObject("PortTest recomp page camera");
            var cam = go.AddComponent<Camera>();
            cam.stereoTargetEye = StereoTargetEyeMask.None;
            cam.orthographic = true;
            cam.orthographicSize = hWorld * 0.5f;
            cam.aspect = wWorld / hWorld;
            cam.clearFlags = CameraClearFlags.SolidColor;
            cam.backgroundColor = new Color(0.1f, 0.1f, 0.1f, 1f);
            cam.cullingMask = 1 << rt.gameObject.layer;
            cam.nearClipPlane = 0.01f;
            cam.farClipPlane = 1f;
            cam.targetTexture = target;
            var cd = cam.GetUniversalAdditionalCameraData();
            cd.allowXRRendering = false;
            cd.renderPostProcessing = false;
            go.transform.SetPositionAndRotation(center - rt.forward * 0.5f, Quaternion.LookRotation(rt.forward, rt.up));
            yield return null;
            yield return new WaitForEndOfFrame();
            var prev = RenderTexture.active;
            var tex = new Texture2D(width, height, TextureFormat.RGBA32, false);
            try
            {
                RenderTexture.active = target;
                tex.ReadPixels(new Rect(0, 0, width, height), 0, 0, false);
                tex.Apply(false);
                File.WriteAllBytes(path, tex.EncodeToPNG());
                Log($"image -> {path} ({width}x{height}, canvas {wWorld:0.000} x {hWorld:0.000} m)");
            }
            catch (Exception ex) { Log($"image {path} failed: {ex.Message}"); }
            finally
            {
                RenderTexture.active = prev;
                cam.targetTexture = null;
                Destroy(go);
                Destroy(tex);
                target.Release();
                Destroy(target);
            }
        }
    }
}
