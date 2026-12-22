using System;
using System.Collections;
using UnityEngine;

namespace PortTest
{
    // -porttest-physics: verifies PC PhysX 4.1 solver upgrades (RecompPhysics) and weapon prop carrying
    // (RecompPropCarry) end-to-end using a kinematic test tray and dynamic loose prop cube.
    // Logs "[PortTest] physics: PASS|FAIL <check> | <detail>" and "[PortTest] physics: N passed, M failed".
    public sealed class RecompPhysicsProbe : MonoBehaviour
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-physics") < 0) return;
            var go = new GameObject("PortTest.PhysicsProbe");
            DontDestroyOnLoad(go);
            go.AddComponent<RecompPhysicsProbe>();
        }

        int passed, failed;

        void Check(string name, bool ok, string detail)
        {
            if (ok) passed++;
            else failed++;
            Debug.Log($"[PortTest] physics: {(ok ? "PASS" : "FAIL")} {name} | {detail}");
        }

        static IEnumerator FixedSteps(int count)
        {
            for (int i = 0; i < count; i++)
                yield return new WaitForFixedUpdate();
        }

        IEnumerator Start()
        {
            int savedQuality = RecompSettings.Current.physicsSolverQuality;
            int savedCarry = RecompSettings.Current.propCarryMode;
            int savedContact = RecompSettings.Current.contactComplianceMode;
            GameObject trayGo = null;
            GameObject propGo = null;
            GameObject hingedGo = null;
            GameObject leftCcGo = null;
            GameObject rightCcGo = null;
            Rigidbody trayRb = null;

            yield return FixedSteps(2);

            try
            {
                // ---- 1. RecompPhysics solver iterations boost & restore
                var probeGo = new GameObject("PortTest.SolverProbeBody");
                var probeRb = probeGo.AddComponent<Rigidbody>();
                probeRb.isKinematic = true;
                probeRb.useGravity = false;
                RecompPhysics.CaptureBase();
                RecompPhysics.Apply(0);
                int origDefaultPos = Physics.defaultSolverIterations;
                int origDefaultVel = Physics.defaultSolverVelocityIterations;
                int origBodyPos = probeRb.solverIterations;
                int origBodyVel = probeRb.solverVelocityIterations;

                RecompPhysics.Apply(1);
                RecompPhysics.BoostBody(probeRb);
                Check("solver High (10/2) boosts targeted body while keeping global defaults at Quest baseline",
                    Physics.defaultSolverIterations == origDefaultPos
                    && Physics.defaultSolverVelocityIterations == origDefaultVel
                    && probeRb.solverIterations == Mathf.Max(origBodyPos, 10)
                    && probeRb.solverVelocityIterations == Mathf.Max(origBodyVel, 2),
                    $"default {Physics.defaultSolverIterations}/{Physics.defaultSolverVelocityIterations}, body {probeRb.solverIterations}/{probeRb.solverVelocityIterations}");

                RecompPhysics.Apply(2);
                Check("solver Ultra (16/3) updates boosted body while keeping global defaults at Quest baseline",
                    Physics.defaultSolverIterations == origDefaultPos
                    && Physics.defaultSolverVelocityIterations == origDefaultVel
                    && probeRb.solverIterations == Mathf.Max(origBodyPos, 16)
                    && probeRb.solverVelocityIterations == Mathf.Max(origBodyVel, 3),
                    $"default {Physics.defaultSolverIterations}/{Physics.defaultSolverVelocityIterations}, body {probeRb.solverIterations}/{probeRb.solverVelocityIterations}");

                RecompPhysics.RestoreBody(probeRb);
                bool singleRestored = probeRb.solverIterations == origBodyPos && probeRb.solverVelocityIterations == origBodyVel;
                RecompPhysics.BoostBody(probeRb);
                RecompPhysics.Apply(0);
                Check("solver RestoreBody and Quest (0) restore exact original body iterations",
                    singleRestored
                    && Physics.defaultSolverIterations == origDefaultPos
                    && Physics.defaultSolverVelocityIterations == origDefaultVel
                    && probeRb.solverIterations == origBodyPos
                    && probeRb.solverVelocityIterations == origBodyVel,
                    $"singleRestored {singleRestored}, default {Physics.defaultSolverIterations}/{Physics.defaultSolverVelocityIterations}, body {probeRb.solverIterations}/{probeRb.solverVelocityIterations} (orig {origBodyPos}/{origBodyVel})");

                Destroy(probeGo);

                // ---- 2. RecompPropCarry end-to-end with kinematic tray + dynamic prop
                RecompPhysics.Apply(1);

                Vector3 baseOrigin = new Vector3(0f, 50f, 0f);
                trayGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                trayGo.name = "PortTest.PropCarryTray";
                trayGo.transform.position = baseOrigin;
                trayGo.transform.rotation = Quaternion.identity;
                trayGo.transform.localScale = new Vector3(0.45f, 0.04f, 0.45f);
                trayRb = trayGo.AddComponent<Rigidbody>();
                trayRb.isKinematic = true;
                trayRb.useGravity = false;

                propGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                propGo.name = "PortTest.PropCarryCube";
                propGo.transform.localScale = new Vector3(0.08f, 0.08f, 0.08f);
                var propRb = propGo.AddComponent<Rigidbody>();
                propRb.mass = 0.3f;
                propRb.useGravity = true;
                propRb.isKinematic = false;
                propRb.linearVelocity = Vector3.zero;
                propRb.angularVelocity = Vector3.zero;

                RecompPropCarry.RegisterTestCarrier(trayRb);

                int[] modes = { 1, 2 };
                for (int m = 0; m < modes.Length; m++)
                {
                    int mode = modes[m];
                    string modeName = RecompPropCarry.ModeLabels[mode];
                    RecompSettings.Current.propCarryMode = mode;

                    Vector3 startPos = baseOrigin;
                    Quaternion startRot = Quaternion.identity;
                    trayRb.position = startPos;
                    trayRb.rotation = startRot;
                    trayGo.transform.SetPositionAndRotation(startPos, startRot);

                    Vector3 localStart = new Vector3(0.05f, 0.06f, 0.02f);
                    propRb.linearVelocity = Vector3.zero;
                    propRb.angularVelocity = Vector3.zero;
                    propRb.position = startPos + localStart;
                    propRb.rotation = Quaternion.identity;
                    propGo.transform.SetPositionAndRotation(startPos + localStart, Quaternion.identity);

                    yield return FixedSteps(20);

                    Vector3 localOffset = Quaternion.Inverse(trayRb.rotation) * (propRb.position - trayRb.position);
                    propRb.Sleep();
                    yield return FixedSteps(2);

                    bool woke = false;
                    Vector3 curPos = startPos;
                    Quaternion curRot = startRot;
                    for (int step = 0; step < 40; step++)
                    {
                        curPos += new Vector3(0.008f, 0f, 0.004f);
                        curRot = Quaternion.Euler(0f, (step + 1) * 1.0f, 0f);
                        trayRb.MovePosition(curPos);
                        trayRb.MoveRotation(curRot);
                        yield return new WaitForFixedUpdate();
                        if (!propRb.IsSleeping()) woke = true;
                    }

                    Vector3 expectedSpot = trayRb.position + trayRb.rotation * localOffset;
                    Vector3 horizDelta = propRb.position - expectedSpot;
                    horizDelta.y = 0f;
                    float horizErr = horizDelta.magnitude;

                    Check($"prop carry [{modeName}] wakes sleeping prop and keeps it riding moving/yawing tray",
                        woke && horizErr < 0.08f,
                        $"woke {woke}, horizOffset {horizErr:F4} m, prop {propRb.position}, expected {expectedSpot}, carried {RecompPropCarry.ActiveCarriedPropCount}");
                }

                // ---- 3. Tilt release check (Balanced)
                RecompSettings.Current.propCarryMode = 1;
                Vector3 tiltPos = baseOrigin;
                trayRb.position = tiltPos;
                trayRb.rotation = Quaternion.identity;
                trayGo.transform.SetPositionAndRotation(tiltPos, Quaternion.identity);
                propRb.linearVelocity = Vector3.zero;
                propRb.angularVelocity = Vector3.zero;
                propRb.position = tiltPos + new Vector3(0f, 0.06f, 0f);
                propRb.rotation = Quaternion.identity;
                propGo.transform.SetPositionAndRotation(tiltPos + new Vector3(0f, 0.06f, 0f), Quaternion.identity);
                yield return FixedSteps(15);

                Quaternion tiltedRot = Quaternion.Euler(75f, 0f, 0f);
                trayRb.MoveRotation(tiltedRot);
                yield return FixedSteps(45);

                float dropDist = tiltPos.y - propRb.position.y;
                Check("prop carry releases and drops off when tray tilts to 75 deg",
                    dropDist > 0.15f || RecompPropCarry.ActiveCarriedPropCount == 0,
                    $"dropDist {dropDist:F3} m, carriedCount {RecompPropCarry.ActiveCarriedPropCount}, propY {propRb.position.y:F3}");

                // ---- 4. Jointed/hinged body safety check (break-action barrels must not be boosted or carried)
                Destroy(propGo);
                propGo = null;
                RecompSettings.Current.propCarryMode = 1;
                RecompPhysics.Apply(0);
                trayRb.position = baseOrigin;
                trayRb.rotation = Quaternion.identity;
                trayGo.transform.SetPositionAndRotation(baseOrigin, Quaternion.identity);

                hingedGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                hingedGo.name = "PortTest.HingedBarrel";
                hingedGo.transform.position = baseOrigin + new Vector3(0f, 0.06f, 0f);
                hingedGo.transform.localScale = new Vector3(0.06f, 0.04f, 0.20f);
                var hingedRb = hingedGo.AddComponent<Rigidbody>();
                hingedRb.mass = 0.4f;
                hingedRb.useGravity = true;
                hingedRb.isKinematic = false;
                var hinge = hingedGo.AddComponent<HingeJoint>();
                hinge.connectedBody = trayRb;
                hinge.anchor = new Vector3(0f, -0.02f, -0.10f);
                hinge.axis = Vector3.right;

                int hingedOrigVel = hingedRb.solverVelocityIterations;
                RecompPhysics.Apply(1);
                RecompPhysics.BoostBody(hingedRb);
                yield return FixedSteps(15);

                Check("jointed hinged body is neither velocity-boosted nor carried",
                    hingedRb.solverVelocityIterations == hingedOrigVel
                    && RecompPropCarry.ActiveCarriedPropCount == 0,
                    $"hingedVel {hingedRb.solverVelocityIterations} (orig {hingedOrigVel}), carried {RecompPropCarry.ActiveCarriedPropCount}");

                // ---- 5. RecompContactCompliance end-to-end check (head-on dynamic pair)
                Destroy(hingedGo);
                hingedGo = null;
                RecompSettings.Current.contactComplianceMode = 1;
                RecompContactCompliance.ResetStats();

                leftCcGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                leftCcGo.name = "PortTest.ContactLeft";
                leftCcGo.transform.position = baseOrigin + new Vector3(-0.08f, 0f, 0f);
                leftCcGo.transform.localScale = new Vector3(0.10f, 0.10f, 0.10f);
                var leftCcRb = leftCcGo.AddComponent<Rigidbody>();
                leftCcRb.mass = 1.0f;
                leftCcRb.useGravity = false;
                leftCcRb.isKinematic = false;
                float origDepen = leftCcRb.maxDepenetrationVelocity;
                leftCcRb.linearVelocity = new Vector3(2.0f, 0f, 0f);

                rightCcGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                rightCcGo.name = "PortTest.ContactRight";
                rightCcGo.transform.position = baseOrigin + new Vector3(0.08f, 0f, 0f);
                rightCcGo.transform.localScale = new Vector3(0.10f, 0.10f, 0.10f);
                var rightCcRb = rightCcGo.AddComponent<Rigidbody>();
                rightCcRb.mass = 0.4f;
                rightCcRb.useGravity = false;
                rightCcRb.isKinematic = false;
                rightCcRb.linearVelocity = new Vector3(-2.0f, 0f, 0f);

                RecompContactCompliance.RegisterTestPair(leftCcRb, rightCcRb, forceMagwellApproach: true);
                bool sawMonitoring = false;
                bool sawLoweredDepen = false;
                for (int s = 0; s < 12; s++)
                {
                    yield return new WaitForFixedUpdate();
                    if (RecompContactCompliance.ActivePairMonitoring) sawMonitoring = true;
                    if (leftCcRb.maxDepenetrationVelocity < origDepen) sawLoweredDepen = true;
                }
                int modPairs = RecompContactCompliance.ModifiedContactPairsTotal;
                RecompContactCompliance.UnregisterTestPair();
                bool restoredDepen = Mathf.Approximately(leftCcRb.maxDepenetrationVelocity, origDepen);

                Check("contact compliance modifies colliding pair, lowers depenetration, and restores on detach",
                    sawMonitoring && modPairs > 0 && sawLoweredDepen && restoredDepen,
                    $"monitoring {sawMonitoring}, modPairs {modPairs}, loweredDepen {sawLoweredDepen}, restoredDepen {restoredDepen} ({leftCcRb.maxDepenetrationVelocity:F2}/{origDepen:F2})");
            }
            finally
            {
                RecompContactCompliance.UnregisterTestPair();
                if (trayRb != null) RecompPropCarry.UnregisterTestCarrier(trayRb);
                if (leftCcGo != null) Destroy(leftCcGo);
                if (rightCcGo != null) Destroy(rightCcGo);
                if (hingedGo != null) Destroy(hingedGo);
                if (propGo != null) Destroy(propGo);
                if (trayGo != null) Destroy(trayGo);
                RecompSettings.Current.physicsSolverQuality = savedQuality;
                RecompSettings.Current.propCarryMode = savedCarry;
                RecompSettings.Current.contactComplianceMode = savedContact;
                RecompPhysics.Apply(savedQuality);
            }

            Debug.Log($"[PortTest] physics: {passed} passed, {failed} failed");
        }
    }
}
