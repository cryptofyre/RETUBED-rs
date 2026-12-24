using System;
using System.Collections;
using System.Collections.Generic;
using System.Reflection;
using Footlong;
using UnityEngine;

namespace PortTest
{
    // -porttest-melee (desktop, Hub): the melee change of game build v200599 (port/REPAIRS.md, "Game builds", v200596 ->
    // v200599). A MeleeWeapon now keeps the colliders it touched in this physics step (touchedThisFrame) and ignores a
    // second collision with one of them in the same step; it is an IOnUpdate, registered with UpdateManager for
    // FixedUpdate in OnEnable and taken off in OnDisable, and OnFixedUpdate clears the set. The game's Hammer is used.
    //   update      the weapon is an IOnUpdate in UpdateManager's list as FixedUpdate while enabled, and out of it while
    //               disabled
    //   clear       a collider put in its set (held kinematic in the air, so nothing else touches it) is gone after the
    //               next physics step while enabled, still there after three steps while disabled, gone again one step
    //               after it is enabled
    //   throw x2    the weapon thrown by the game's own Throwable.Throw (IsBeingThrown: "used by the player") at a
    //               probe target (a kinematic body whose collider has an IGetBluntHit): on each collision with the target
    //               the probe calls the weapon's OnCollisionEnter a second time with the same Collision, in the same
    //               physics step. The target gets exactly one blunt hit in every step with a collision (two before
    //               v200599), at least one in all, and the game's own "Melee weapon ... hitting collider ..." log line
    //               once per hit; a second throw, later, hits again (the set was cleared)
    // Logs "[PortTest] melee: <check>: PASS|FAIL (...)" and "[PortTest] melee: N passed, M failed".
    public sealed class MeleeOnceProbe : MonoBehaviour
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-melee") < 0) return;
            var go = new GameObject("PortTest.MeleeOnceProbe");
            DontDestroyOnLoad(go);
            go.AddComponent<MeleeOnceProbe>();
        }

        const BindingFlags F = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
        const BindingFlags S = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
        const string TargetName = "PortTest.MeleeTarget";
        static readonly string[] ItemNames = { "Hammer", "Crowbar", "PipeWrench" };
        int passed, failed;
        static int step;                       // physics steps seen by this probe
        int gameLogLines;

        static void Log(string s) => Debug.Log("[PortTest] melee: " + s);

        void Check(string name, bool ok, string detail)
        {
            if (ok) passed++; else failed++;
            Log($"{name}: {(ok ? "PASS" : "FAIL")} ({detail})");
        }

        void FixedUpdate() { step++; }
        void OnEnable() { Application.logMessageReceived += OnLog; }
        void OnDisable() { Application.logMessageReceived -= OnLog; }
        void OnLog(string condition, string stack, LogType type)
        {
            if (type == LogType.Log && condition != null && condition.StartsWith("Melee weapon ") && condition.EndsWith(" hitting collider " + TargetName))
                gameLogLines++;
        }

        // the target: counts the blunt hits the weapon delivers, by physics step
        sealed class Target : MonoBehaviour, IGetBluntHit
        {
            public readonly List<int> hits = new List<int>();
            public void BluntHit(BluntHitSummary summary) { hits.Add(step); }
        }

        // on the weapon's GameObject: a second OnCollisionEnter with the same Collision, in the same step
        sealed class Relay : MonoBehaviour
        {
            public MeleeWeapon weapon; public Collider target; public MethodInfo enter;
            public readonly List<int> calls = new List<int>(); public int thrownAtCall = -1; public string error;
            void OnCollisionEnter(Collision c)
            {
                if (c.collider != target) return;
                calls.Add(step);
                if (thrownAtCall < 0) thrownAtCall = weapon.IsBeingUsedByPlayer() ? 1 : 0;
                try { enter.Invoke(weapon, new object[] { c }); }
                catch (Exception e) { error = (e.InnerException ?? e).GetType().Name + ": " + (e.InnerException ?? e).Message; }
            }
        }

        static IEnumerator Steps(int n) { for (int i = 0; i < n; i++) yield return new WaitForFixedUpdate(); }

        static Footlong.Content.ItemDef FindItem(string name)
        {
            foreach (var d in Footlong.Content.ContentLoadManager.GetAssetsOfType<Footlong.Content.ItemDef>())
                if (d != null && d.name == name) return d;
            return null;
        }

        IEnumerator Start()
        {
            yield return Run();
            Log($"{passed} passed, {failed} failed");
        }

        IEnumerator Run()
        {
            float t0 = Time.realtimeSinceStartup;
            Player player = null; Footlong.Content.ItemDef def = null;
            while (Time.realtimeSinceStartup - t0 < 120f)
            {
                player = Singleton<Player>.I;
                try { foreach (var n in ItemNames) { def = FindItem(n); if (def != null) break; } } catch (Exception) { }
                if (player != null && def != null) break;
                yield return null;
            }
            if (player == null || def == null) { Check("set-up (player, a melee item)", false, $"player {player != null}, item {def != null} within 120 s"); yield break; }
            for (int i = 0; i < 60; i++) yield return null;

            var head = player.Head != null ? player.Head : player.transform;
            var fwd = Vector3.ProjectOnPlane(head.forward, Vector3.up).normalized;
            if (fwd.sqrMagnitude < 0.5f) fwd = Vector3.forward;
            var side = Vector3.Cross(Vector3.up, fwd);
            var spot = head.position + fwd * 1.5f + Vector3.up * 0.5f;      // in the air, in front of the player

            GameObject item = null;
            try { item = Footlong.Items.SpawnItem(def, spot, Quaternion.LookRotation(fwd)); }
            catch (Exception e) { Log("spawning threw " + e); }
            var mw = item != null ? item.GetComponentInChildren<MeleeWeapon>() : null;
            var th = item != null ? item.GetComponentInChildren<Throwable>() : null;
            var rb = mw != null ? mw.Rigidbody : null;
            var setField = typeof(MeleeWeapon).GetField("touchedThisFrame", F);
            var enter = typeof(MeleeWeapon).GetMethod("OnCollisionEnter", F, null, new[] { typeof(Collision) }, null);
            var set = mw != null && setField != null ? setField.GetValue(mw) as HashSet<Collider> : null;
            if (mw == null || th == null || rb == null || set == null || enter == null)
            {
                Check($"set-up ({def.name})", false, $"spawned {item != null}, MeleeWeapon {mw != null}, Throwable {th != null}, Rigidbody {rb != null}, touchedThisFrame {(setField == null ? "no such field" : set != null ? "set" : "null")}, OnCollisionEnter {enter != null}");
                if (item != null) Destroy(item);
                yield break;
            }
            Log($"INFO item {def.name}: MeleeWeapon on '{mw.gameObject.name}', its Rigidbody on '{rb.gameObject.name}'");

            // the target, beside the spot (a kinematic body: the weapon needs both colliders on bodies to deal a blunt hit)
            var tgo = GameObject.CreatePrimitive(PrimitiveType.Cube);
            tgo.name = TargetName;
            tgo.transform.localScale = new Vector3(0.4f, 0.4f, 0.4f);
            tgo.transform.position = spot + side * 0.9f;
            var trb = tgo.AddComponent<Rigidbody>(); trb.isKinematic = true; trb.useGravity = false;
            var target = tgo.AddComponent<Target>();
            var tcol = tgo.GetComponent<Collider>();

            // ---- update registration and the set's clearing
            rb.isKinematic = true; rb.useGravity = false;
            rb.position = spot; item.transform.position = spot;
            yield return Steps(2);
            var lst = typeof(UpdateManager).GetField("behaviours", S)?.GetValue(null) as List<IOnUpdate>;
            var typ = typeof(UpdateManager).GetField("types", S)?.GetValue(null) as List<UpdateType>;
            var asUpd = (object)mw as IOnUpdate;
            Func<string> where = () =>
            {
                if (asUpd == null) return "not an IOnUpdate";
                if (lst == null || typ == null) return "UpdateManager's lists not found";
                int i = asUpd.Index;
                return i >= 0 && i < lst.Count && ReferenceEquals(lst[i], asUpd) ? "in the list as " + typ[i] : "not in the list";
            };
            string on = where();
            Check("update: the weapon is an IOnUpdate in UpdateManager's list as FixedUpdate while enabled",
                  asUpd != null && asUpd.NeedsUpdate && on == "in the list as " + UpdateType.FixedUpdate, $"{on}; NeedsUpdate {(asUpd != null && asUpd.NeedsUpdate)}");

            set.Add(tcol);
            yield return Steps(1);
            bool clearedOn = !set.Contains(tcol);
            mw.enabled = false;
            yield return Steps(1);
            string off = where();
            set.Add(tcol);
            yield return Steps(3);
            bool keptOff = set.Contains(tcol);
            mw.enabled = true;
            yield return Steps(1);
            bool clearedAgain = !set.Contains(tcol);
            Check("update: out of UpdateManager's list while disabled", off != "in the list as " + UpdateType.FixedUpdate, off);
            Check("clear: a collider in the set is gone after the next physics step, kept while disabled, gone one step after enabling",
                  clearedOn && keptOff && clearedAgain, $"enabled: cleared {clearedOn}; disabled, after 3 steps: kept {keptOff}; enabled again: cleared {clearedAgain}");

            // ---- two throws at the target
            var relay = rb.gameObject.AddComponent<Relay>();
            relay.weapon = mw; relay.target = tcol; relay.enter = enter;
            if (rb.gameObject != mw.gameObject) Log("INFO the Rigidbody is not on the MeleeWeapon's GameObject: the relay sits on the Rigidbody's");
            int firstHitStep = -1;
            for (int round = 1; round <= 2; round++)
            {
                relay.calls.Clear(); relay.thrownAtCall = -1; relay.error = null; target.hits.Clear(); gameLogLines = 0;
                rb.isKinematic = true;
                var from = tgo.transform.position - side * 0.7f;
                rb.position = from; item.transform.position = from; item.transform.rotation = Quaternion.LookRotation(side);
                yield return Steps(2);
                rb.isKinematic = false; rb.useGravity = true;
                rb.linearVelocity = Vector3.zero; rb.angularVelocity = Vector3.zero;
                int s0 = step;
                try { th.Throw(side * 6f + Vector3.up * 0.5f, Vector3.zero); }
                catch (Exception e) { Log($"throw {round}: Throwable.Throw threw {e}"); }
                float tt = Time.realtimeSinceStartup;
                while (Time.realtimeSinceStartup - tt < 1.5f) yield return new WaitForFixedUpdate();

                var perStep = new Dictionary<int, int>();
                foreach (var s in target.hits) perStep[s] = perStep.TryGetValue(s, out var c) ? c + 1 : 1;
                var callSteps = new HashSet<int>(relay.calls);
                int maxPerStep = 0; foreach (var kv in perStep) maxPerStep = System.Math.Max(maxPerStep, kv.Value);
                bool everyCallStepOne = true; foreach (var s in callSteps) if (!perStep.TryGetValue(s, out var c) || c != 1) everyCallStepOne = false;
                string detail = $"collisions with the target {relay.calls.Count} in {callSteps.Count} step(s), each called twice; thrown (used by the player) at the first {(relay.thrownAtCall == 1 ? "yes" : relay.thrownAtCall == 0 ? "no" : "-")}; " +
                                $"blunt hits {target.hits.Count} in {perStep.Count} step(s), at most {maxPerStep} in one; the game's log line x{gameLogLines}" +
                                (relay.error != null ? "; the second call threw " + relay.error : "");
                Check($"throw {round}: one blunt hit in every physics step with a collision (the second call in the same step is ignored)",
                      relay.calls.Count > 0 && target.hits.Count > 0 && maxPerStep == 1 && everyCallStepOne && relay.error == null && (gameLogLines == 0 || gameLogLines == target.hits.Count), detail);
                if (round == 1 && target.hits.Count > 0) firstHitStep = target.hits[0];
                if (round == 2)
                    Check("throw 2: a later throw hits the same target again (the set was cleared)", firstHitStep >= 0 && target.hits.Count > 0 && target.hits[0] > firstHitStep,
                          $"first throw's hit at step {firstHitStep}, this throw's {(target.hits.Count > 0 ? target.hits[0].ToString() : "none")}");
                if (s0 == step) Log("INFO no physics step ran during the throw");
            }
            Destroy(relay);
            Destroy(item);
            Destroy(tgo);
            yield return Steps(2);
        }
    }
}
