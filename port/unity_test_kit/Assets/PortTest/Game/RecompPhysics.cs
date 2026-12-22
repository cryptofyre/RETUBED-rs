using System;
using System.Collections.Generic;
using Footlong;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: scoped PhysX solver fidelity controls for RETUBED.
    // Keeps Unity's Physics.defaultSolverIterations / defaultSolverVelocityIterations at Quest defaults
    // (preventing throwing-knife / melee / hinged-barrel instabilities) and only boosts non-jointed,
    // non-melee Rigidbodies actively participating in prop carry. RestoreBody returns each body to its
    // exact original iteration counts as soon as carry ends.
    public static class RecompPhysics
    {
        public enum SolverQuality
        {
            Quest = 0,
            High = 1,
            Ultra = 2
        }

        public static readonly string[] SolverQualityLabels = { "Quest", "High", "Ultra" };

        const int HighPosIterations = 10;
        const int HighVelIterations = 2;
        const int UltraPosIterations = 16;
        const int UltraVelIterations = 3;

        struct BoostedEntry
        {
            public Rigidbody rb;
            public int origPos;
            public int origVel;
        }

        static readonly Dictionary<int, BoostedEntry> boostedBodies = new Dictionary<int, BoostedEntry>();
        static readonly List<int> pruneScratch = new List<int>(16);
        static bool haveBase;
        static int lastLoggedQuality = int.MinValue;

        public static int BaseSolverIterations { get; private set; }
        public static int BaseSolverVelocityIterations { get; private set; }
        public static int TargetSolverIterations { get; private set; }
        public static int TargetSolverVelocityIterations { get; private set; }
        public static int CurrentQuality { get; private set; }
        public static int BoostedBodyCount => boostedBodies.Count;

        public static void CaptureBase()
        {
            if (haveBase) return;
            BaseSolverIterations = Mathf.Max(1, Physics.defaultSolverIterations);
            BaseSolverVelocityIterations = Mathf.Max(1, Physics.defaultSolverVelocityIterations);
            TargetSolverIterations = BaseSolverIterations;
            TargetSolverVelocityIterations = BaseSolverVelocityIterations;
            CurrentQuality = (int)SolverQuality.Quest;
            haveBase = true;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        public static void TargetFor(int quality, out int pos, out int vel)
        {
            CaptureBase();
            switch (Mathf.Clamp(quality, 0, 2))
            {
                case (int)SolverQuality.High:
                    pos = Mathf.Max(BaseSolverIterations, HighPosIterations);
                    vel = Mathf.Max(BaseSolverVelocityIterations, HighVelIterations);
                    break;
                case (int)SolverQuality.Ultra:
                    pos = Mathf.Max(BaseSolverIterations, UltraPosIterations);
                    vel = Mathf.Max(BaseSolverVelocityIterations, UltraVelIterations);
                    break;
                default:
                    pos = BaseSolverIterations;
                    vel = BaseSolverVelocityIterations;
                    break;
            }
        }

        public static void Apply(int quality)
        {
            CaptureBase();
            int clamped = Mathf.Clamp(quality, 0, 2);
            TargetFor(clamped, out int pos, out int vel);

            CurrentQuality = clamped;
            TargetSolverIterations = pos;
            TargetSolverVelocityIterations = vel;

            // Keep Unity global default solver iterations untouched at Quest baseline.
            if (Physics.defaultSolverIterations != BaseSolverIterations)
                Physics.defaultSolverIterations = BaseSolverIterations;
            if (Physics.defaultSolverVelocityIterations != BaseSolverVelocityIterations)
                Physics.defaultSolverVelocityIterations = BaseSolverVelocityIterations;

            if (clamped == (int)SolverQuality.Quest)
            {
                RestoreAll();
            }
            else if (boostedBodies.Count > 0)
            {
                pruneScratch.Clear();
                foreach (var kv in boostedBodies)
                {
                    var e = kv.Value;
                    if (e.rb == null)
                    {
                        pruneScratch.Add(kv.Key);
                        continue;
                    }
                    int wantPos = Mathf.Max(e.origPos, pos);
                    int wantVel = Mathf.Max(e.origVel, vel);
                    if (e.rb.solverIterations != wantPos)
                        e.rb.solverIterations = wantPos;
                    if (e.rb.solverVelocityIterations != wantVel)
                        e.rb.solverVelocityIterations = wantVel;
                }
                for (int i = 0; i < pruneScratch.Count; i++)
                    boostedBodies.Remove(pruneScratch[i]);
            }

            if (clamped != lastLoggedQuality)
            {
                lastLoggedQuality = clamped;
                Debug.Log($"[Recomp] physics: scoped solver quality {SolverQualityLabels[clamped]} " +
                          $"(target {pos}/{vel}, global default {BaseSolverIterations}/{BaseSolverVelocityIterations})");
            }
        }

        static bool IsUnsafeToBoost(Rigidbody rb)
        {
            if (rb == null) return true;
            if (rb.GetComponent<Joint>() != null) return true;
            if (rb.GetComponent<VirtualJoint>() != null) return true;
            if (rb.GetComponentInParent<VirtualJoint>() != null) return true;
            if (rb.GetComponentInChildren<VirtualJoint>(true) != null) return true;
            if (rb.GetComponentInParent<MeleeWeapon>() != null) return true;
            return false;
        }

        public static void BoostBody(Rigidbody rb)
        {
            if (rb == null || !haveBase || CurrentQuality <= (int)SolverQuality.Quest) return;
            if (IsUnsafeToBoost(rb)) return;

            int id = rb.GetInstanceID();
            if (!boostedBodies.TryGetValue(id, out BoostedEntry e))
            {
                e = new BoostedEntry
                {
                    rb = rb,
                    origPos = rb.solverIterations,
                    origVel = rb.solverVelocityIterations
                };
                boostedBodies[id] = e;
            }
            int wantPos = Mathf.Max(e.origPos, TargetSolverIterations);
            int wantVel = Mathf.Max(e.origVel, TargetSolverVelocityIterations);
            if (rb.solverIterations != wantPos)
                rb.solverIterations = wantPos;
            if (rb.solverVelocityIterations != wantVel)
                rb.solverVelocityIterations = wantVel;
        }

        public static void RestoreBody(Rigidbody rb)
        {
            if (rb == null) return;
            int id = rb.GetInstanceID();
            if (!boostedBodies.TryGetValue(id, out BoostedEntry e)) return;
            if (rb.solverIterations != e.origPos)
                rb.solverIterations = e.origPos;
            if (rb.solverVelocityIterations != e.origVel)
                rb.solverVelocityIterations = e.origVel;
            boostedBodies.Remove(id);
        }

        public static void RestoreAll()
        {
            if (boostedBodies.Count == 0) return;
            foreach (var kv in boostedBodies)
            {
                var e = kv.Value;
                if (e.rb == null) continue;
                if (e.rb.solverIterations != e.origPos)
                    e.rb.solverIterations = e.origPos;
                if (e.rb.solverVelocityIterations != e.origVel)
                    e.rb.solverVelocityIterations = e.origVel;
            }
            boostedBodies.Clear();
        }

        static void OnSceneUnloaded(Scene scene)
        {
            if (boostedBodies.Count == 0) return;
            pruneScratch.Clear();
            foreach (var kv in boostedBodies)
            {
                if (kv.Value.rb == null)
                    pruneScratch.Add(kv.Key);
            }
            for (int i = 0; i < pruneScratch.Count; i++)
                boostedBodies.Remove(pruneScratch[i]);
        }
    }
}
