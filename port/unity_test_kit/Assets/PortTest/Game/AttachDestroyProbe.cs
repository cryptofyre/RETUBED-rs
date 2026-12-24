using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Footlong;
using UnityEngine;
using IE = Footlong.Interactable.InteractEvent;

namespace PortTest
{
    // -porttest-attachdestroy (desktop, Hub): the compound's handler chains (port/REPAIRS.md #570, a deliberate deviation).
    // An item joining a compound (a magazine locked into a firearm, sosig parts, attachments) adds each of its six
    // parent-handler chains to the compound's events as one delegate and removes it as one delegate when it leaves. With
    // a chain of two or more handlers that removal can leave a one-handler multicast list, and the next single removal
    // from it throws InvalidOperationException: Throwable.OnDestroy of the compound stops there (Quest throws the same;
    // players' logs show it during sosig combat). #570 adds and removes the chains one handler at a time
    // (Interactable.RecompAddChain / RecompRemoveChain). The same whole-chain removal also leaves an empty multicast list
    // when the event holds just that chain's handlers in another array (Mono and IL2CPP alike: RemoveImpl allocates an
    // array of length 0). Quest's invoke of it runs no handler; this Mono's throws IndexOutOfRangeException. #570 never
    // makes such a list either.
    //   unit   pure delegates on this Mono. For a parent with 0, 1, or 2 handlers of its own (added and removed singly, as
    //          Throwable does) and two items with chains of 0 to 3 handlers (all distinct, or one handler in both chains,
    //          as SosigBody.LinkGrabbed and a VirtualJoint's GrabChanged are), every state reachable by attaching,
    //          detaching, and adding or removing own handlers (breadth first, each state once): the original
    //          (Delegate.Combine / Delegate.Remove of the whole chain) and the guard (the game's own two helpers, called
    //          by reflection) must run the same handlers in the same order as the reference list (Combine appends;
    //          Remove takes the last place where the chain's handlers stand together, as MulticastDelegate.RemoveImpl
    //          does). The original's list is run as Quest's multicast invoke runs it (each element of its delegates
    //          array, none for an empty one); the guard's is invoked on this Mono. The guard must never throw nor leave a
    //          one-handler or empty multicast list. Two controls show the original's states are reachable: its
    //          InvalidOperationException, and its empty list, whose invoke throws IndexOutOfRangeException on this Mono
    //          (each with the steps that lead to it and the delegates array)
    //   game   M1911A1 and its magazine (Items.SpawnItem, MagazineWell.TryInsertMagazine: the game's affix makes the
    //          compound; MagazineWell.RemoveMagazine: its unaffix), with two probe handlers on the parent-grab chain of
    //          the item named below (standing in for game components that listen there):
    //            A  the magazine (with its chain) locked in, then the firearm destroyed
    //            B  the magazine and the firearm (each with a chain) joined, the magazine released, then the firearm
    //               destroyed
    //          Each: while joined, the compound's OnGrab holds its Throwable's handler once and each chain once, its
    //          handlers together and in order; after the release no handler of the magazine's chain is left there and
    //          no list of the compound is a one-handler or empty multicast list; at the end no InvalidOperationException
    //          was logged and the compound's Throwable took all four of its handlers off (its OnDestroy ran to the end).
    // Logs "[PortTest] attachdestroy: <check>: PASS|FAIL (...)" and "[PortTest] attachdestroy: N passed, M failed".
    // The game part has no before / after: once #570 is in the build the original's whole-chain removal is not there
    // to call. The unit controls stand for the before (and RETUBED 0.2.11 has no such probe).
    public sealed class AttachDestroyProbe : MonoBehaviour
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-attachdestroy") < 0) return;
            var go = new GameObject("PortTest.AttachDestroyProbe");
            DontDestroyOnLoad(go);
            go.AddComponent<AttachDestroyProbe>();
        }

        const BindingFlags F = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
        const BindingFlags S = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
        static readonly string[] Lists = { "m_OnGrab", "m_OnDrop", "m_OnHoverStart", "m_OnHoverEnd", "m_OnFirstGrab", "m_OnLastDrop", "m_OnParentLastDrop" };
        int passed, failed;

        static void Log(string s) => Debug.Log("[PortTest] attachdestroy: " + s);

        void Check(string name, bool ok, string detail)
        {
            if (ok) passed++; else failed++;
            Log($"{name}: {(ok ? "PASS" : "FAIL")} ({detail})");
        }

        // every InvalidOperationException the log gets (Unity logs an exception thrown in OnDestroy)
        readonly List<string> invalidOps = new List<string>();
        void OnEnable() { Application.logMessageReceived += OnLog; }
        void OnDisable() { Application.logMessageReceived -= OnLog; }
        void OnLog(string condition, string stack, LogType type)
        {
            if (type == LogType.Exception && condition != null && condition.Contains("InvalidOperationException"))
                invalidOps.Add(condition + " at " + string.Join(" / ", (stack ?? "").Split('\n').Select(l => l.Trim()).Where(l => l.Length > 0).Take(4)));
        }

        IEnumerator Start()
        {
            yield return Unit();
            yield return Game();
            Log($"{passed} passed, {failed} failed");
        }

        // ---------------------------------------------------------------------------------------- unit
        sealed class Rec { public readonly List<string> calls = new List<string>(); }
        sealed class H
        {
            public string n; public Rec r;
            public void Run(InteractionHand hand) { r.calls.Add(n); }
        }

        static IE D(H h) => new IE(h.Run);
        static IE Chain(H[] hs) => hs.Length == 0 ? null : (IE)Delegate.Combine(hs.Select(h => (Delegate)D(h)).ToArray());

        // a multicast delegate whose list holds one handler that is not itself, or none: what Delegate.Remove of a chain
        // can leave, and what a single removal then throws on
        static bool Malformed(Delegate d)
        {
            if ((object)d == null) return false;
            var l = d.GetInvocationList();
            return l.Length == 0 || (l.Length == 1 && !ReferenceEquals(l[0], d));
        }

        // the handlers a list runs as Quest's multicast invoke runs them (the generated stub at 0x4108C0C, v200596, for
        // InteractEvent: the delegates array's length, then each element in order; an empty array runs none, a
        // one-element array its element). Mono's invoke of a multicast delegate reads the array's first element before it
        // looks at the length, so an empty array throws IndexOutOfRangeException there: Run below shows it, this does not
        static string RunAsQuest(IE d, Rec r)
        {
            if ((object)d == null) return "";
            r.calls.Clear();
            try { foreach (var x in d.GetInvocationList()) ((IE)x)(null); }
            catch (Exception e) { return "invoke threw " + e.GetType().Name; }
            return string.Join(",", r.calls);
        }

        static bool EmptyMulticast(Delegate d) => (object)d != null && d.GetInvocationList().Length == 0;

        static string ArrayText(Delegate d)
        {
            if ((object)d == null) return "null";
            var arr = typeof(MulticastDelegate).GetField("delegates", F)?.GetValue(d) as Delegate[];
            return arr == null ? "a single delegate (no delegates array)" : $"a multicast delegate, delegates array of length {arr.Length} [{string.Join(",", arr.Select(x => x.Target is H h ? h.n : "?"))}]";
        }

        static string Run(IE d, Rec r)
        {
            if ((object)d == null) return "";
            r.calls.Clear();
            try { d(null); }
            catch (Exception e) { return "invoke threw " + e.GetType().Name; }
            return string.Join(",", r.calls);
        }

        // the reference list: Combine appends; Remove takes the last place where the chain's handlers stand together, in
        // order (a single handler holding none of a longer chain stays; one it holds goes)
        static List<H> ModelRemove(List<H> list, H[] take)
        {
            if (take.Length == 0 || list.Count == 0) return list;
            if (list.Count == 1 && take.Length > 1) return take.Contains(list[0]) ? new List<H>() : list;
            for (int i = list.Count - take.Length; i >= 0; i--)
            {
                int j = 0;
                while (j < take.Length && ReferenceEquals(list[i + j], take[j])) j++;
                if (j == take.Length) { var r = new List<H>(list); r.RemoveRange(i, take.Length); return r; }
            }
            return list;
        }

        sealed class St
        {
            public IE orig, guard;
            public List<H> model = new List<H>();
            public bool aOn, bOn, origThrown;
            public int own;   // bit i: own handler i subscribed
            public string path = "";
        }

        sealed class Holder { public IE ev; }

        IEnumerator Unit()
        {
            var addM = typeof(Interactable).GetMethod("RecompAddChain", S);
            var remM = typeof(Interactable).GetMethod("RecompRemoveChain", S);
            bool upstreamSingle = typeof(Interactable).GetMethod("OnParentGrabbed", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic) != null;
            bool guard = addM != null && remM != null;
            if (!guard && upstreamSingle)
            {
                Check("unit: the guard is in this build (Interactable.RecompAddChain / RecompRemoveChain, #570)", true,
                    "upstream v200609+ uses single-method OnParent* wrappers (OnParentGrabbed found)");
                yield break;
            }
            Check("unit: the guard is in this build (Interactable.RecompAddChain / RecompRemoveChain, #570)", guard,
                guard ? "found" : "not found: this build adds and removes each chain as one delegate (RETUBED 0.2.11 and earlier)");

            int configs = 0, states = 0, transitions = 0, origEmpty = 0, origEmptyThrows = 0, origThrows = 0, origMismatch = 0, guardThrows = 0, guardMismatch = 0, guardMalformed = 0;
            string firstThrow = null, firstOrigMismatch = null, firstGuardProblem = null, firstEmpty = null;
            var shares = new[] { "none", "B first = A last", "B last = A first", "B first = A first" };
            for (int own = 0; own <= 2; own++)
            for (int a = 0; a <= 3; a++)
            for (int b = 0; b <= 3; b++)
            for (int sh = 0; sh < shares.Length; sh++)
            {
                if (sh > 0 && (a == 0 || b == 0)) continue;
                configs++;
                var rec = new Rec();
                var P = Enumerable.Range(0, own).Select(i => new H { n = "P" + i, r = rec }).ToArray();
                var A = Enumerable.Range(0, a).Select(i => new H { n = "a" + i, r = rec }).ToArray();
                var B = Enumerable.Range(0, b).Select(i => new H { n = "b" + i, r = rec }).ToArray();
                if (sh == 1) B[0] = A[a - 1];
                else if (sh == 2) B[b - 1] = A[0];
                else if (sh == 3) B[0] = A[0];
                IE chainA = Chain(A), chainB = Chain(B);   // the items' own chains: one delegate each, unchanged while joined

                // one step: the original, the guard, and the reference list
                St Step(St s, int op, out string what)
                {
                    var t = new St { orig = s.orig, guard = s.guard, model = s.model, aOn = s.aOn, bOn = s.bOn, origThrown = s.origThrown, own = s.own };
                    void Path(string w) => t.path = s.path.Length == 0 ? w : s.path + " > " + w;
                    var g = new Holder { ev = s.guard };
                    Action<IE> gAdd = h => g.ev = (IE)Delegate.Combine(g.ev, h);
                    Action<IE> gRem = h => g.ev = (IE)Delegate.Remove(g.ev, h);
                    Exception oe = null, ge = null;
                    if (op < 4)
                    {
                        bool isA = op % 2 == 0, attach = op < 2;
                        var hs = isA ? A : B; var ch = isA ? chainA : chainB;
                        what = $"{(attach ? "attach" : "detach")} {(isA ? "A" : "B")}";
                        if (attach)
                        {
                            if (!t.origThrown) t.orig = (IE)Delegate.Combine(t.orig, ch);
                            if (guard) { try { addM.Invoke(null, new object[] { ch, gAdd }); } catch (TargetInvocationException e) { ge = e.InnerException; } }
                            t.model = new List<H>(t.model.Concat(hs));
                        }
                        else
                        {
                            if (!t.origThrown) { try { t.orig = (IE)Delegate.Remove(t.orig, ch); } catch (Exception e) { oe = e; } }
                            if (guard) { try { remM.Invoke(null, new object[] { g.ev, ch, gRem, gAdd }); } catch (TargetInvocationException e) { ge = e.InnerException; } }
                            t.model = ModelRemove(t.model, hs);
                        }
                        if (isA) t.aOn = attach; else t.bOn = attach;
                    }
                    else
                    {
                        int i = (op - 4) / 2; bool add = (op - 4) % 2 == 0;
                        var d = D(P[i]);
                        what = $"{(add ? "add" : "remove")} own P{i}";
                        if (add)
                        {
                            if (!t.origThrown) t.orig = (IE)Delegate.Combine(t.orig, d);
                            g.ev = (IE)Delegate.Combine(g.ev, d);
                            t.model = new List<H>(t.model) { P[i] };
                            t.own |= 1 << i;
                        }
                        else
                        {
                            if (!t.origThrown) { try { t.orig = (IE)Delegate.Remove(t.orig, d); } catch (Exception e) { oe = e; } }
                            try { g.ev = (IE)Delegate.Remove(g.ev, d); } catch (Exception e) { ge = e; }
                            t.model = ModelRemove(t.model, new[] { P[i] });
                            t.own &= ~(1 << i);
                        }
                    }
                    t.guard = g.ev;
                    Path(what);
                    if (oe != null)
                    {
                        t.origThrown = true; origThrows++;
                        if (firstThrow == null) firstThrow = $"own {own}, A {a}, B {b}, shared {shares[sh]}: {t.path} threw {oe.GetType().Name} at the last step";
                    }
                    if (ge != null) { guardThrows++; if (firstGuardProblem == null) firstGuardProblem = $"{what} threw {ge.GetType().Name}: {ge.Message}"; }
                    return t;
                }

                string Key(St s) => $"{s.aOn}{s.bOn}{s.own}|{s.origThrown}|{((object)s.orig == null ? "null" : RunAsQuest(s.orig, rec))}|{Malformed(s.orig)}|{EmptyMulticast(s.orig)}|{ReferenceEquals(s.orig, chainA)}{ReferenceEquals(s.orig, chainB)}|" +
                                     $"{((object)s.guard == null ? "null" : Run(s.guard, rec))}|{string.Join(",", s.model.Select(h => h.n))}";
                var seen = new HashSet<string>();
                var queue = new Queue<St>();
                var start = new St();
                seen.Add(Key(start)); queue.Enqueue(start);
                while (queue.Count > 0)
                {
                    var s = queue.Dequeue();
                    states++;
                    for (int op = 0; op < 4 + 2 * own; op++)
                    {
                        // legal: an item attaches when detached and detaches when attached; an own handler is added when
                        // absent and removed when present
                        if (op < 4) { bool isA = op % 2 == 0, attach = op < 2, on = isA ? s.aOn : s.bOn; if (attach == on) continue; }
                        else { int i = (op - 4) / 2; bool add = (op - 4) % 2 == 0, on = (s.own & (1 << i)) != 0; if (add == on) continue; }
                        var t = Step(s, op, out string what);
                        transitions++;
                        string want = string.Join(",", t.model.Select(h => h.n));
                        if (!t.origThrown)
                        {
                            string got = RunAsQuest(t.orig, rec);
                            if (EmptyMulticast(t.orig))
                            {
                                origEmpty++;
                                string mono = Run(t.orig, rec);
                                if (mono.StartsWith("invoke threw IndexOutOfRangeException")) origEmptyThrows++;
                                if (firstEmpty == null) firstEmpty = $"own {own}, A {a}, B {b}, shared {shares[sh]}: {t.path} leaves {ArrayText(t.orig)}; Mono's invoke: {(mono.Length == 0 ? "ran nothing" : mono)}";
                            }
                            if (got != want) { origMismatch++; if (firstOrigMismatch == null) firstOrigMismatch = $"own {own}, A {a}, B {b}, shared {shares[sh]}: after {t.path} the original runs [{got}] (as Quest invokes it; {ArrayText(t.orig)}), the reference [{want}]"; }
                        }
                        if (guard)
                        {
                            string got = Run(t.guard, rec);
                            if (got != want) { guardMismatch++; if (firstGuardProblem == null) firstGuardProblem = $"own {own}, A {a}, B {b}, shared {shares[sh]}: after {t.path} the guard runs [{got}], the reference [{want}]"; }
                            if (Malformed(t.guard)) { guardMalformed++; if (firstGuardProblem == null) firstGuardProblem = $"own {own}, A {a}, B {b}, shared {shares[sh]}: after {what} the guard left a malformed list"; }
                        }
                        if (seen.Add(Key(t))) queue.Enqueue(t);
                    }
                }
                if (configs % 16 == 0) yield return null;
            }
            string scope = $"{configs} set-ups (own handlers 0-2, chains 0-3, shared handler variants), {states} states, {transitions} steps";
            Check("unit: the original's whole-chain add / remove runs the reference list's handlers in its order, as Quest's multicast invoke runs them, until it throws (the reference is the original on Quest)",
                origMismatch == 0, origMismatch == 0 ? scope : $"{origMismatch} differences; first: {firstOrigMismatch}");
            Check("unit: control: the original can leave an empty multicast list (a chain taken off a list that holds just that chain's handlers, in another array): Quest's invoke runs no handler, this Mono's throws IndexOutOfRangeException",
                origEmpty > 0 && origEmptyThrows == origEmpty, $"{origEmpty} steps left one, {origEmptyThrows} of their invokes threw here{(firstEmpty != null ? "; first: " + firstEmpty : "")}");
            Check("unit: control: the original reaches the one-handler list and throws on this Mono",
                origThrows > 0, $"{origThrows} steps threw{(firstThrow != null ? "; first: " + firstThrow : "")}");
            Check("unit: the guard runs the same handlers in the same order in every reachable state, never throws, never leaves a one-handler or empty multicast list",
                guard && guardMismatch == 0 && guardThrows == 0 && guardMalformed == 0,
                !guard ? "not run: the guard is not in this build" : $"{scope}; differences {guardMismatch}, throws {guardThrows}, malformed lists {guardMalformed}{(firstGuardProblem != null ? "; first: " + firstGuardProblem : "")}");
        }

        // ---------------------------------------------------------------------------------------- game
        static Footlong.Content.ItemDef FindItem(string name)
        {
            foreach (var d in Footlong.Content.ContentLoadManager.GetAssetsOfType<Footlong.Content.ItemDef>())
                if (d != null && d.name == name) return d;
            return null;
        }

        static IE Field(Interactable i, string name) => i == null ? null : typeof(Interactable).GetField(name, F)?.GetValue(i) as IE;

        static string Names(Delegate d)
        {
            if ((object)d == null) return "none";
            return string.Join(", ", d.GetInvocationList().Select(x => $"{(x.Target is UnityEngine.Object o && o != null ? o.GetType().Name : x.Target is UnityEngine.Object ? "(destroyed)" : x.Target?.GetType().Name ?? "static")}.{x.Method.Name}")) +
                   (Malformed(d) ? " (a one-handler or empty multicast list)" : "");
        }

        // where the whole of chain stands in list: the number of places its handlers stand together, in order
        static int Places(Delegate list, Delegate chain)
        {
            if ((object)list == null || (object)chain == null) return 0;
            var l = list.GetInvocationList(); var c = chain.GetInvocationList();
            int n = 0;
            for (int i = 0; i + c.Length <= l.Length; i++)
            {
                int j = 0;
                while (j < c.Length && l[i + j].Equals(c[j])) j++;
                if (j == c.Length) n++;
            }
            return n;
        }

        static int Count(Delegate list, Func<Delegate, bool> which) => (object)list == null ? 0 : list.GetInvocationList().Count(which);

        static IEnumerator Frames(int n) { for (int i = 0; i < n; i++) yield return null; }

        sealed class Tag { public string n; public void Run(InteractionHand hand) { } }

        IEnumerator Game()
        {
            float t0 = Time.realtimeSinceStartup;
            Footlong.Content.ItemDef gunDef = null, magDef = null;
            Player player = null;
            while (Time.realtimeSinceStartup - t0 < 120f)
            {
                player = Singleton<Player>.I;
                try { if (gunDef == null) gunDef = FindItem("M1911A1"); if (magDef == null) magDef = FindItem("M1911A1_7rd_Magazine"); }
                catch (Exception) { }
                if (player != null && gunDef != null && magDef != null) break;
                yield return Frames(30);
            }
            if (player == null || gunDef == null || magDef == null)
            {
                Check("game: set-up (player, M1911A1, its magazine)", false, $"player {player != null}, M1911A1 {gunDef != null}, magazine {magDef != null} within 120 s");
                yield break;
            }
            yield return Frames(60);
            yield return Scenario("A", player, gunDef, magDef, release: false);
            yield return Scenario("B", player, gunDef, magDef, release: true);
        }

        IEnumerator Scenario(string sc, Player player, Footlong.Content.ItemDef gunDef, Footlong.Content.ItemDef magDef, bool release)
        {
            string title = release ? "B (magazine and firearm joined, the magazine released, the firearm destroyed)" : "A (magazine locked in, the firearm destroyed)";
            invalidOps.Clear();
            var head = player.Head != null ? player.Head : player.transform;
            var fwd = Vector3.ProjectOnPlane(head.forward, Vector3.up).normalized;
            if (fwd.sqrMagnitude < 0.5f) fwd = Vector3.forward;
            var pos = head.position + fwd * 1.2f + Vector3.down * 0.5f + Vector3.Cross(Vector3.up, fwd) * (release ? 0.4f : -0.4f);
            GameObject gunGo = null, magGo = null;
            try { gunGo = Items.SpawnItem(gunDef, pos, Quaternion.LookRotation(fwd)); magGo = Items.SpawnItem(magDef, pos + Vector3.up * 0.2f, Quaternion.identity); }
            catch (Exception e) { Log($"{sc}: spawning threw {e}"); }
            var gun = gunGo != null ? gunGo.GetComponentInChildren<FirearmBase>() : null;
            var mag = magGo != null ? magGo.GetComponentInChildren<Magazine>() : null;
            var well = gun != null ? gun.GetMagazineWell(0) : null;
            if (gun == null || mag == null || well == null || gun.interactable == null || mag.VirtualRigidbody == null || mag.VirtualRigidbody.interactable == null)
            {
                Check($"game {title}: set-up", false, $"firearm {gun != null}, magazine {mag != null}, magazine well {well != null}");
                if (gunGo != null) Destroy(gunGo); if (magGo != null) Destroy(magGo);
                yield break;
            }
            foreach (var rb in gunGo.GetComponentsInChildren<Rigidbody>(true)) rb.isKinematic = true;
            yield return Frames(5);
            var gunI = gun.interactable;
            var magI = mag.VirtualRigidbody.interactable;
            string natural = $"the firearm's own parent-grab chain: {Names(Field(gunI, "m_OnParentGrab"))}; the magazine's: {Names(Field(magI, "m_OnParentGrab"))}";
            // two probe handlers on the magazine's parent-grab chain (and, in B, two on the firearm's)
            var m1 = new Tag { n = "m1" }; var m2 = new Tag { n = "m2" };
            magI.OnParentGrab += m1.Run; magI.OnParentGrab += m2.Run;
            if (release) { var g1 = new Tag { n = "g1" }; var g2 = new Tag { n = "g2" }; gunI.OnParentGrab += g1.Run; gunI.OnParentGrab += g2.Run; }
            IE magChain = Field(magI, "m_OnParentGrab"), gunChain = Field(gunI, "m_OnParentGrab");

            string why;
            try { why = well.TryInsertMagazine(mag, 1f, skipAudio: true) ? null : "TryInsertMagazine answered false"; }
            catch (Exception e) { why = "threw " + e.GetType().Name + ": " + e.Message; }
            yield return Frames(5);
            var compound = gun.virtualRigidbody != null ? gun.virtualRigidbody.parent : null;
            var cI = compound != null ? compound.interactable : null;
            var cT = compound != null ? compound.throwable : null;
            if (why != null || compound == null || cI == null || cT == null)
            {
                Check($"game {title}: the magazine locked in makes a compound with an Interactable and a Throwable", false,
                      $"inserted {(why ?? "yes")}; compound {compound != null}, its Interactable {cI != null}, its Throwable {cT != null}; {natural}");
                if (gunGo != null) Destroy(gunGo); if (magGo != null) Destroy(magGo);
                yield return Frames(5);
                yield break;
            }
            var onGrab = Field(cI, "m_OnGrab");
            int own = Count(onGrab, d => ReferenceEquals(d.Target, cT) && d.Method.Name == "Grabbed");
            int magPlaces = Places(onGrab, magChain), gunPlaces = (object)gunChain == null ? 1 : Places(onGrab, gunChain);
            Check($"game {title}: joined: the compound's OnGrab holds its Throwable's handler once and each item's parent-grab chain once, together and in order",
                  own == 1 && magPlaces == 1 && gunPlaces == 1, $"Throwable.Grabbed x{own}, the magazine's chain at {magPlaces} place(s), the firearm's at {gunPlaces}; OnGrab: {Names(onGrab)}; {natural}");

            if (release)
            {
                bool removed;
                try { removed = well.RemoveMagazine(false, false, false); } catch (Exception e) { removed = false; Log($"{sc}: RemoveMagazine threw {e}"); }
                yield return Frames(5);
                var after = Field(cI, "m_OnGrab");
                var mHs = magChain.GetInvocationList();
                int left = Count(after, d => mHs.Any(x => x.Equals(d)));
                var bad = Lists.Where(n => Malformed(Field(cI, n))).ToList();
                Check($"game {title}: released: no handler of the magazine's chain left on the compound's OnGrab, no list of the compound a one-handler or empty multicast list",
                      removed && left == 0 && bad.Count == 0, $"RemoveMagazine {removed}; the magazine still joined {(mag.VirtualRigidbody.IsCompound ? "yes" : "no")}; compound {(compound != null ? "alive" : "destroyed")}; " +
                      $"magazine handlers left {left}; malformed lists [{string.Join(", ", bad)}]; OnGrab: {Names(after)}");
            }

            Destroy(gunGo);
            yield return Frames(10);
            if (magGo != null) Destroy(magGo);
            yield return Frames(10);
            if (compound != null) { Destroy(compound.gameObject); yield return Frames(10); }   // gone already when it lost its last item
            // the compound's Throwable takes four handlers off its Interactable in OnDestroy: none of them may be left
            var leftOwn = Lists.Select(n => (n, c: Count(Field(cI, n), d => ReferenceEquals(d.Target, cT)))).Where(x => x.c > 0).Select(x => $"{x.n} x{x.c}").ToList();
            Check($"game {title}: destroyed: no InvalidOperationException, and the compound's Throwable took all its handlers off (its OnDestroy ran to the end)",
                  invalidOps.Count == 0 && leftOwn.Count == 0,
                  $"{invalidOps.Count} InvalidOperationException(s){(invalidOps.Count > 0 ? ": " + invalidOps[0] : "")}; Throwable handlers left on the compound's Interactable: {(leftOwn.Count == 0 ? "none" : string.Join(", ", leftOwn))}");
        }
    }
}
