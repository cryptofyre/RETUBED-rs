using System;
using System.Collections.Generic;
using Footlong;
using Unity.Collections;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: pure math helpers for Source 2-style held-vs-held contact compliance
    // and magwell approach funneling. Kept engine-minimal so it compiles and tests standalone under C# 9.0.
    public static class RecompContactComplianceMath
    {
        public struct ComplianceParams
        {
            public float maxIntoSpeed;
            public float intoComplianceSlope;
            public float hardIntoCap;
            public float maxContactAngularSpeed;
            public float maxDepenetrationVelocity;
            public float maxBodyAngularVelocity;
            public float maxContactImpulse;
            public float magwellMaxImpulse;
            public float magwellFriction;
            public float deepPenetrationThreshold;

            public static ComplianceParams ForMode(int mode)
            {
                if (mode == 2) // Soft
                {
                    return new ComplianceParams
                    {
                        maxIntoSpeed = 0.22f,
                        intoComplianceSlope = 0.08f,
                        hardIntoCap = 0.45f,
                        maxContactAngularSpeed = 10f,
                        maxDepenetrationVelocity = 0.8f,
                        maxBodyAngularVelocity = 14f,
                        maxContactImpulse = 0.85f,
                        magwellMaxImpulse = 0.22f,
                        magwellFriction = 0.0f,
                        deepPenetrationThreshold = -0.005f
                    };
                }

                // Balanced (default for mode 1 or fallback)
                return new ComplianceParams
                {
                    maxIntoSpeed = 0.45f,
                    intoComplianceSlope = 0.15f,
                    hardIntoCap = 0.85f,
                    maxContactAngularSpeed = 16f,
                    maxDepenetrationVelocity = 1.4f,
                    maxBodyAngularVelocity = 22f,
                    maxContactImpulse = 1.6f,
                    magwellMaxImpulse = 0.45f,
                    magwellFriction = 0.02f,
                    deepPenetrationThreshold = -0.008f
                };
            }
        }

        public static bool IsFinite(float v)
        {
            return !float.IsNaN(v) && !float.IsInfinity(v);
        }

        public static bool IsFinite(Vector3 v)
        {
            return IsFinite(v.x) && IsFinite(v.y) && IsFinite(v.z);
        }

        public static float ComputeReducedMass(float massA, float massB)
        {
            float mA = IsFinite(massA) ? Mathf.Clamp(massA, 0.05f, 20f) : 0.5f;
            float mB = IsFinite(massB) ? Mathf.Clamp(massB, 0.05f, 20f) : 0.5f;
            return (mA * mB) / (mA + mB);
        }

        public static float ComputeContactMaxImpulse(
            float massA,
            float massB,
            int contactCount,
            bool isMagwellApproach,
            in ComplianceParams p)
        {
            float baseCap = isMagwellApproach ? p.magwellMaxImpulse : p.maxContactImpulse;
            float massScale = Mathf.Clamp(ComputeReducedMass(massA, massB) / 0.5f, 0.35f, 2.2f);
            float perContactScale = 1f / Mathf.Sqrt(Mathf.Max(1, contactCount));
            return Mathf.Max(0.08f, baseCap * massScale * perContactScale);
        }

        // outwardNormal points from the other held body INTO this body.
        // Only the inward-pushing component along the contact normal is soft-clamped;
        // tangential sliding and pulling-apart velocities stay 100% untouched.
        public static bool ApplyContactVelocityCompliance(
            Vector3 linearVelocity,
            Vector3 angularVelocity,
            Vector3 otherLinearVelocity,
            Vector3 outwardNormal,
            float minSeparation,
            bool isMagwellApproach,
            in ComplianceParams p,
            out Vector3 outLinearVelocity,
            out Vector3 outAngularVelocity)
        {
            outLinearVelocity = linearVelocity;
            outAngularVelocity = angularVelocity;

            if (!IsFinite(linearVelocity) || !IsFinite(angularVelocity)
                || !IsFinite(otherLinearVelocity) || !IsFinite(outwardNormal)
                || !IsFinite(minSeparation))
            {
                return false;
            }

            float nSq = outwardNormal.sqrMagnitude;
            if (nSq < 1e-6f)
                return false;

            Vector3 n = outwardNormal / Mathf.Sqrt(nSq);
            float vInto = -Vector3.Dot(linearVelocity - otherLinearVelocity, n);
            float maxInto = isMagwellApproach ? p.maxIntoSpeed * 0.75f : p.maxIntoSpeed;
            float hardCap = isMagwellApproach ? p.hardIntoCap * 0.75f : p.hardIntoCap;

            if (vInto > maxInto)
            {
                float clampedInto = Mathf.Min(hardCap, maxInto + (vInto - maxInto) * p.intoComplianceSlope);
                outLinearVelocity = linearVelocity + n * (vInto - clampedInto);
            }

            float angCap = p.maxContactAngularSpeed;
            if (isMagwellApproach)
                angCap *= 0.75f;
            if (minSeparation < p.deepPenetrationThreshold)
            {
                float pen = Mathf.Clamp01((p.deepPenetrationThreshold - minSeparation) / 0.025f);
                angCap *= Mathf.Lerp(1f, 0.55f, pen);
            }

            float angSq = angularVelocity.sqrMagnitude;
            if (angSq > angCap * angCap && angSq > 1e-8f)
                outAngularVelocity = angularVelocity * (angCap / Mathf.Sqrt(angSq));

            if (!IsFinite(outLinearVelocity) || !IsFinite(outAngularVelocity))
            {
                outLinearVelocity = linearVelocity;
                outAngularVelocity = angularVelocity;
                return false;
            }

            return true;
        }
    }

    // PORT - NOT recovered code: Source 2-style held-vs-held contact compliance and magwell approach funneling.
    // Strictly scoped to the two distinct roots currently held in Left and Right hands when they are within
    // 0.65 m of each other:
    //   1) Physics.ContactModifyEvent (+CCD): zeroes restitution, caps per-contact impulse via reduced mass,
    //      and drops friction + lowers impulse when a compatible Magazine approaches an empty MagazineWell.
    //   2) Temporary depenetration / maxAngularVelocity cap during active mutual contact (2-step grace).
    //   3) Throwable.AddHoldVelMod: soft-clamps only the inward-pushing normal velocity and contact angular
    //      speed right before Throwable overwrites Rigidbody.linearVelocity / angularVelocity.
    // Never subscribes to Interactable delegates, never touches single-handed weapon-vs-world collisions,
    // two-handed grips on the same compound weapon, jointed actions (slides/bolts/hinges), or unheld props.
    [DefaultExecutionOrder(-45)]
    public sealed class RecompContactCompliance : MonoBehaviour
    {
        public enum ComplianceMode
        {
            Off = 0,
            Balanced = 1,
            Soft = 2
        }

        public static readonly string[] ModeLabels = { "Off", "Balanced", "Soft" };

        const float PairActivationRadius = 0.65f;
        const float PairActivationRadiusSq = PairActivationRadius * PairActivationRadius;
        const float MagwellApproachRadius = 0.14f;
        const float MagwellApproachRadiusSq = MagwellApproachRadius * MagwellApproachRadius;
        const int ContactGraceSteps = 2;
        const int HoldVelModPriority = 500;

        sealed class PairContactSensor : MonoBehaviour
        {
            public HashSet<int> otherBodyIds;
            public int lastStep = -1000;
            public Vector3 normalSum;
            public int contactCount;
            public float minSeparation = 1f;
            public int currentStep;

            readonly ContactPoint[] buf = new ContactPoint[16];

            public void BeginStep(int step)
            {
                currentStep = step;
                normalSum = Vector3.zero;
                contactCount = 0;
                minSeparation = 1f;
            }

            void OnCollisionEnter(Collision c)
            {
                Record(c);
            }

            void OnCollisionStay(Collision c)
            {
                Record(c);
            }

            void Record(Collision c)
            {
                if (c == null || otherBodyIds == null) return;
                Rigidbody otherRb = c.rigidbody;
                if (otherRb == null || !otherBodyIds.Contains(otherRb.GetInstanceID())) return;

                int n = c.GetContacts(buf);
                if (n <= 0) return;

                lastStep = currentStep;
                for (int i = 0; i < n; i++)
                {
                    // ContactPoint.normal points from otherCollider into thisCollider.
                    normalSum += buf[i].normal;
                    contactCount++;
                    if (buf[i].separation < minSeparation)
                        minSeparation = buf[i].separation;
                }
            }

            public bool TryGetContact(int step, out Vector3 avgOutwardNormal, out float sep)
            {
                if (contactCount > 0 && lastStep == step && normalSum.sqrMagnitude > 1e-6f)
                {
                    avgOutwardNormal = normalSum.normalized;
                    sep = minSeparation;
                    return true;
                }
                avgOutwardNormal = Vector3.zero;
                sep = 0f;
                return false;
            }
        }

        struct ColliderBackup
        {
            public Collider collider;
            public bool origModifiable;
        }

        struct BodyLimitBackup
        {
            public Rigidbody rb;
            public float origMaxDepenetration;
            public float origMaxAngular;
        }

        static RecompContactCompliance instance;
        static Rigidbody testLeftRb;
        static Rigidbody testRightRb;
        static bool testForceMagwell;

        public static bool TestOverrideAutomated;
        public static bool ActivePairMonitoring { get; private set; }
        public static bool ActiveMutualContact { get; private set; }
        public static bool ActiveMagwellApproach { get; private set; }
        public static int ModifiedContactPairsTotal { get; private set; }
        public static int VelocityClampsAppliedTotal { get; private set; }

        readonly HashSet<int> leftBodyIds = new HashSet<int>();
        readonly HashSet<int> rightBodyIds = new HashSet<int>();
        readonly List<ColliderBackup> modifiedColliders = new List<ColliderBackup>(32);
        readonly List<BodyLimitBackup> bodyLimitBackups = new List<BodyLimitBackup>(2);
        readonly List<Rigidbody> rbScratch = new List<Rigidbody>(8);
        readonly List<Collider> colScratch = new List<Collider>(16);
        readonly List<Joint> jointScratch = new List<Joint>(4);
        readonly List<VirtualJoint> vjScratch = new List<VirtualJoint>(8);

        Transform activeLeftRoot;
        Transform activeRightRoot;
        Rigidbody activeLeftRb;
        Rigidbody activeRightRb;
        Throwable activeLeftThrowable;
        Throwable activeRightThrowable;
        Throwable.VelModifier leftVelMod;
        Throwable.VelModifier rightVelMod;
        PairContactSensor leftSensor;
        PairContactSensor rightSensor;
        RecompContactComplianceMath.ComplianceParams curParams;

        float leftMass = 0.5f;
        float rightMass = 0.5f;
        bool limitsApplied;
        bool isMagwellApproach;
        bool contactModifyHitThisStep;
        int lastContactModifyStep = -1000;
        int stepCounter;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var go = new GameObject("Recomp.ContactCompliance");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompContactCompliance>();
        }

        public static void ResetStats()
        {
            ModifiedContactPairsTotal = 0;
            VelocityClampsAppliedTotal = 0;
        }

        public static void RegisterTestPair(Rigidbody left, Rigidbody right, bool forceMagwellApproach = false)
        {
            testLeftRb = left;
            testRightRb = right;
            testForceMagwell = forceMagwellApproach;
        }

        public static void UnregisterTestPair()
        {
            testLeftRb = null;
            testRightRb = null;
            testForceMagwell = false;
            if (instance != null)
                instance.ReleaseAll();
        }

        void Awake()
        {
            leftVelMod = new Throwable.VelModifier(OnModifyLeftVel, HoldVelModPriority, applyToCompoundBodies: true);
            rightVelMod = new Throwable.VelModifier(OnModifyRightVel, HoldVelModPriority, applyToCompoundBodies: true);
        }

        void OnEnable()
        {
            Physics.ContactModifyEvent -= OnContactModify;
            Physics.ContactModifyEvent += OnContactModify;
            Physics.ContactModifyEventCCD -= OnContactModify;
            Physics.ContactModifyEventCCD += OnContactModify;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        void OnDisable()
        {
            Physics.ContactModifyEvent -= OnContactModify;
            Physics.ContactModifyEventCCD -= OnContactModify;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            ReleaseAll();
        }

        void OnDestroy()
        {
            Physics.ContactModifyEvent -= OnContactModify;
            Physics.ContactModifyEventCCD -= OnContactModify;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            ReleaseAll();
            if (instance == this) instance = null;
        }

        void OnSceneUnloaded(Scene scene)
        {
            ReleaseAll();
        }

        static bool IsActiveNow(out int mode)
        {
            mode = RecompSettings.Current.contactComplianceMode;
            if (mode <= 0) return false;
            if (Pause.IsPaused) return false;
            if (RecompRuntime.AutomatedRun() && !TestOverrideAutomated && testLeftRb == null) return false;
            return true;
        }

        bool AreConnectedOrSameWeapon(Transform leftRoot, Transform rightRoot, Rigidbody leftRb, Rigidbody rightRb)
        {
            if (leftRoot == rightRoot || leftRb == rightRb) return true;
            if (leftRoot.IsChildOf(rightRoot) || rightRoot.IsChildOf(leftRoot)) return true;

            // Check shared FirearmBase
            var leftGun = leftRoot.GetComponentInChildren<FirearmBase>(true) ?? leftRoot.GetComponentInParent<FirearmBase>(true);
            var rightGun = rightRoot.GetComponentInChildren<FirearmBase>(true) ?? rightRoot.GetComponentInParent<FirearmBase>(true);
            if (leftGun != null && leftGun == rightGun) return true;

            // Check physical Unity Joints or VirtualJoints bridging the two roots
            jointScratch.Clear();
            leftRoot.GetComponentsInChildren(true, jointScratch);
            for (int i = 0; i < jointScratch.Count; i++)
            {
                var j = jointScratch[i];
                if (j != null && j.connectedBody != null && j.connectedBody.transform.IsChildOf(rightRoot))
                    return true;
            }
            jointScratch.Clear();
            rightRoot.GetComponentsInChildren(true, jointScratch);
            for (int i = 0; i < jointScratch.Count; i++)
            {
                var j = jointScratch[i];
                if (j != null && j.connectedBody != null && j.connectedBody.transform.IsChildOf(leftRoot))
                    return true;
            }

            vjScratch.Clear();
            leftRoot.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                var vj = vjScratch[i];
                if (vj == null) continue;
                if (vj.connectedVirtualBody != null && vj.connectedVirtualBody.transform.IsChildOf(rightRoot))
                    return true;
                if (vj.Joint != null && vj.Joint.connectedBody != null && vj.Joint.connectedBody.transform.IsChildOf(rightRoot))
                    return true;
            }
            vjScratch.Clear();
            rightRoot.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                var vj = vjScratch[i];
                if (vj == null) continue;
                if (vj.connectedVirtualBody != null && vj.connectedVirtualBody.transform.IsChildOf(leftRoot))
                    return true;
                if (vj.Joint != null && vj.Joint.connectedBody != null && vj.Joint.connectedBody.transform.IsChildOf(leftRoot))
                    return true;
            }

            // Check VirtualRigidbody.jointedBodies
            var lvr = leftRb.GetComponent<VirtualRigidbody>();
            if (lvr != null && lvr.jointedBodies != null)
            {
                for (int i = 0; i < lvr.jointedBodies.Count; i++)
                {
                    var jb = lvr.jointedBodies[i];
                    if (jb != null && jb.transform.IsChildOf(rightRoot))
                        return true;
                }
            }
            var rvr = rightRb.GetComponent<VirtualRigidbody>();
            if (rvr != null && rvr.jointedBodies != null)
            {
                for (int i = 0; i < rvr.jointedBodies.Count; i++)
                {
                    var jb = rvr.jointedBodies[i];
                    if (jb != null && jb.transform.IsChildOf(leftRoot))
                        return true;
                }
            }

            return false;
        }

        static bool CheckMagwellPair(Transform magRoot, Transform gunRoot)
        {
            var mag = magRoot.GetComponentInChildren<Magazine>(true) ?? magRoot.GetComponentInParent<Magazine>(true);
            if (mag == null) return false;
            var gun = gunRoot.GetComponentInChildren<FirearmBase>(true) ?? gunRoot.GetComponentInParent<FirearmBase>(true);
            if (gun == null) return false;

            Footlong.Content.RoundContainerTypeDef cType = null;
            try { cType = mag.ContainerType; }
            catch (Exception) { return false; }
            if (cType == null) return false;

            MagazineWell[] wells = null;
            try { wells = gun.GetMagazineWells(); }
            catch (Exception) { return false; }
            if (wells == null) return false;

            Vector3 magPos = mag.transform.position;
            for (int i = 0; i < wells.Length; i++)
            {
                var w = wells[i];
                if (w == null || w.HasMagazine) continue;
                bool compatible = false;
                try { compatible = w.CompatibleType(cType); }
                catch (Exception) { }
                if (!compatible) continue;
                if ((magPos - w.transform.position).sqrMagnitude <= MagwellApproachRadiusSq)
                    return true;
            }
            return false;
        }

        bool DetectMagwellApproach(Transform leftRoot, Transform rightRoot, bool isTest)
        {
            if (isTest) return testForceMagwell;
            return CheckMagwellPair(leftRoot, rightRoot) || CheckMagwellPair(rightRoot, leftRoot);
        }

        void CollectBodyAndColliders(Transform root, HashSet<int> bodyIds, out float primaryMass, Rigidbody primaryRb)
        {
            bodyIds.Clear();
            primaryMass = primaryRb != null ? Mathf.Max(0.05f, primaryRb.mass) : 0.5f;

            rbScratch.Clear();
            root.GetComponentsInChildren(false, rbScratch);
            for (int i = 0; i < rbScratch.Count; i++)
            {
                var rb = rbScratch[i];
                if (rb == null) continue;
                bodyIds.Add(rb.GetInstanceID());
            }
            if (primaryRb != null)
                bodyIds.Add(primaryRb.GetInstanceID());

            colScratch.Clear();
            root.GetComponentsInChildren(false, colScratch);
            for (int i = 0; i < colScratch.Count; i++)
            {
                var col = colScratch[i];
                if (col == null || col.isTrigger) continue;
                modifiedColliders.Add(new ColliderBackup
                {
                    collider = col,
                    origModifiable = col.hasModifiableContacts
                });
                if (!col.hasModifiableContacts)
                    col.hasModifiableContacts = true;
            }
        }

        void BindPair(
            Transform leftRoot,
            Transform rightRoot,
            Rigidbody leftRb,
            Rigidbody rightRb,
            Throwable leftThrowable,
            Throwable rightThrowable)
        {
            ReleaseAll();

            activeLeftRoot = leftRoot;
            activeRightRoot = rightRoot;
            activeLeftRb = leftRb;
            activeRightRb = rightRb;
            activeLeftThrowable = leftThrowable;
            activeRightThrowable = rightThrowable;

            CollectBodyAndColliders(leftRoot, leftBodyIds, out leftMass, leftRb);
            CollectBodyAndColliders(rightRoot, rightBodyIds, out rightMass, rightRb);

            leftSensor = leftRb.gameObject.AddComponent<PairContactSensor>();
            leftSensor.hideFlags = HideFlags.HideAndDontSave;
            leftSensor.otherBodyIds = rightBodyIds;

            rightSensor = rightRb.gameObject.AddComponent<PairContactSensor>();
            rightSensor.hideFlags = HideFlags.HideAndDontSave;
            rightSensor.otherBodyIds = leftBodyIds;

            if (activeLeftThrowable != null)
                activeLeftThrowable.AddHoldVelMod(leftVelMod);
            if (activeRightThrowable != null)
                activeRightThrowable.AddHoldVelMod(rightVelMod);

            ActivePairMonitoring = true;
        }

        void ApplyBodyLimits(in RecompContactComplianceMath.ComplianceParams p)
        {
            if (limitsApplied)
            {
                for (int i = 0; i < bodyLimitBackups.Count; i++)
                {
                    var b = bodyLimitBackups[i];
                    if (b.rb == null) continue;
                    float wantDepen = Mathf.Min(b.origMaxDepenetration, p.maxDepenetrationVelocity);
                    float wantAng = Mathf.Min(b.origMaxAngular, p.maxBodyAngularVelocity);
                    if (b.rb.maxDepenetrationVelocity > wantDepen)
                        b.rb.maxDepenetrationVelocity = wantDepen;
                    if (b.rb.maxAngularVelocity > wantAng)
                        b.rb.maxAngularVelocity = wantAng;
                }
                return;
            }

            bodyLimitBackups.Clear();
            if (activeLeftRb != null)
            {
                var b = new BodyLimitBackup
                {
                    rb = activeLeftRb,
                    origMaxDepenetration = activeLeftRb.maxDepenetrationVelocity,
                    origMaxAngular = activeLeftRb.maxAngularVelocity
                };
                bodyLimitBackups.Add(b);
                activeLeftRb.maxDepenetrationVelocity = Mathf.Min(b.origMaxDepenetration, p.maxDepenetrationVelocity);
                activeLeftRb.maxAngularVelocity = Mathf.Min(b.origMaxAngular, p.maxBodyAngularVelocity);
            }
            if (activeRightRb != null && activeRightRb != activeLeftRb)
            {
                var b = new BodyLimitBackup
                {
                    rb = activeRightRb,
                    origMaxDepenetration = activeRightRb.maxDepenetrationVelocity,
                    origMaxAngular = activeRightRb.maxAngularVelocity
                };
                bodyLimitBackups.Add(b);
                activeRightRb.maxDepenetrationVelocity = Mathf.Min(b.origMaxDepenetration, p.maxDepenetrationVelocity);
                activeRightRb.maxAngularVelocity = Mathf.Min(b.origMaxAngular, p.maxBodyAngularVelocity);
            }
            limitsApplied = true;
        }

        void RestoreBodyLimits()
        {
            if (!limitsApplied) return;
            for (int i = 0; i < bodyLimitBackups.Count; i++)
            {
                var b = bodyLimitBackups[i];
                if (b.rb == null) continue;
                b.rb.maxDepenetrationVelocity = b.origMaxDepenetration;
                b.rb.maxAngularVelocity = b.origMaxAngular;
            }
            bodyLimitBackups.Clear();
            limitsApplied = false;
        }

        void ReleaseAll()
        {
            RestoreBodyLimits();

            if (activeLeftThrowable != null && leftVelMod != null)
            {
                try { activeLeftThrowable.RemoveHoldVelMod(leftVelMod); } catch (Exception) { }
            }
            if (activeRightThrowable != null && rightVelMod != null)
            {
                try { activeRightThrowable.RemoveHoldVelMod(rightVelMod); } catch (Exception) { }
            }

            if (leftSensor != null) Destroy(leftSensor);
            if (rightSensor != null) Destroy(rightSensor);
            leftSensor = null;
            rightSensor = null;

            for (int i = 0; i < modifiedColliders.Count; i++)
            {
                var cb = modifiedColliders[i];
                if (cb.collider != null && cb.collider.hasModifiableContacts != cb.origModifiable)
                    cb.collider.hasModifiableContacts = cb.origModifiable;
            }
            modifiedColliders.Clear();
            leftBodyIds.Clear();
            rightBodyIds.Clear();

            activeLeftRoot = null;
            activeRightRoot = null;
            activeLeftRb = null;
            activeRightRb = null;
            activeLeftThrowable = null;
            activeRightThrowable = null;
            isMagwellApproach = false;
            contactModifyHitThisStep = false;
            ActivePairMonitoring = false;
            ActiveMutualContact = false;
            ActiveMagwellApproach = false;
        }

        void FixedUpdate()
        {
            if (!IsActiveNow(out int mode))
            {
                if (ActivePairMonitoring) ReleaseAll();
                return;
            }

            curParams = RecompContactComplianceMath.ComplianceParams.ForMode(mode);
            stepCounter++;

            bool isTest = false;
            Transform leftRoot = null;
            Transform rightRoot = null;
            Rigidbody leftRb = null;
            Rigidbody rightRb = null;
            Throwable leftThrowable = null;
            Throwable rightThrowable = null;

            if (testLeftRb != null && testRightRb != null)
            {
                isTest = true;
                leftRb = testLeftRb;
                rightRb = testRightRb;
                leftRoot = leftRb.transform;
                rightRoot = rightRb.transform;
            }
            else
            {
                var player = RecompPlayerAttached.CurrentPlayer();
                if (player == null)
                {
                    if (ActivePairMonitoring) ReleaseAll();
                    return;
                }
                var ihL = player.LeftInteractionHand != null ? player.LeftInteractionHand : player.GetInteractionHand(Footlong.Input.XRHand.Left);
                var ihR = player.RightInteractionHand != null ? player.RightInteractionHand : player.GetInteractionHand(Footlong.Input.XRHand.Right);
                var heldL = RecompPlayerAttached.Held(ihL);
                var heldR = RecompPlayerAttached.Held(ihR);
                if (heldL == null || heldR == null)
                {
                    if (ActivePairMonitoring) ReleaseAll();
                    return;
                }

                leftRoot = RecompPlayerAttached.ItemRoot(heldL);
                rightRoot = RecompPlayerAttached.ItemRoot(heldR);
                if (leftRoot == null || rightRoot == null || leftRoot == rightRoot)
                {
                    if (ActivePairMonitoring) ReleaseAll();
                    return;
                }

                leftThrowable = heldL.throwable ?? leftRoot.GetComponent<Throwable>() ?? heldL.GetComponentInParent<Throwable>();
                rightThrowable = heldR.throwable ?? rightRoot.GetComponent<Throwable>() ?? heldR.GetComponentInParent<Throwable>();
                leftRb = (leftThrowable != null ? leftThrowable.Rigidbody : null) ?? heldL.Rigidbody ?? leftRoot.GetComponent<Rigidbody>();
                rightRb = (rightThrowable != null ? rightThrowable.Rigidbody : null) ?? heldR.Rigidbody ?? rightRoot.GetComponent<Rigidbody>();
            }

            if (leftRb == null || rightRb == null || leftRb == rightRb
                || leftRb.isKinematic || rightRb.isKinematic
                || AreConnectedOrSameWeapon(leftRoot, rightRoot, leftRb, rightRb))
            {
                if (ActivePairMonitoring) ReleaseAll();
                return;
            }

            if ((leftRb.position - rightRb.position).sqrMagnitude > PairActivationRadiusSq)
            {
                if (ActivePairMonitoring) ReleaseAll();
                return;
            }

            if (!ActivePairMonitoring
                || activeLeftRoot != leftRoot
                || activeRightRoot != rightRoot
                || activeLeftRb != leftRb
                || activeRightRb != rightRb
                || activeLeftThrowable != leftThrowable
                || activeRightThrowable != rightThrowable)
            {
                BindPair(leftRoot, rightRoot, leftRb, rightRb, leftThrowable, rightThrowable);
            }

            leftMass = Mathf.Max(0.05f, leftRb.mass);
            rightMass = Mathf.Max(0.05f, rightRb.mass);
            isMagwellApproach = DetectMagwellApproach(leftRoot, rightRoot, isTest);
            ActiveMagwellApproach = isMagwellApproach;

            if (contactModifyHitThisStep)
            {
                lastContactModifyStep = stepCounter;
                contactModifyHitThisStep = false;
            }

            bool inContact = (leftSensor != null && (stepCounter - leftSensor.lastStep) <= ContactGraceSteps)
                || (rightSensor != null && (stepCounter - rightSensor.lastStep) <= ContactGraceSteps)
                || ((stepCounter - lastContactModifyStep) <= ContactGraceSteps);

            ActiveMutualContact = inContact;
            if (inContact)
                ApplyBodyLimits(in curParams);
            else
                RestoreBodyLimits();

            if (leftSensor != null) leftSensor.BeginStep(stepCounter);
            if (rightSensor != null) rightSensor.BeginStep(stepCounter);
        }

        void OnContactModify(PhysicsScene scene, NativeArray<ModifiableContactPair> pairs)
        {
            if (!ActivePairMonitoring || pairs.Length == 0) return;

            for (int i = 0; i < pairs.Length; i++)
            {
                var pair = pairs[i];
                int bA = pair.bodyInstanceID;
                int bB = pair.otherBodyInstanceID;
                bool matched = (leftBodyIds.Contains(bA) && rightBodyIds.Contains(bB))
                    || (leftBodyIds.Contains(bB) && rightBodyIds.Contains(bA));
                if (!matched) continue;

                contactModifyHitThisStep = true;
                ModifiedContactPairsTotal++;

                int count = pair.contactCount;
                if (count <= 0) continue;

                float maxImpulse = RecompContactComplianceMath.ComputeContactMaxImpulse(
                    leftMass, rightMass, count, isMagwellApproach, in curParams);

                for (int c = 0; c < count; c++)
                {
                    pair.SetBounciness(c, 0f);
                    pair.SetMaxImpulse(c, maxImpulse);
                    if (isMagwellApproach)
                    {
                        pair.SetStaticFriction(c, curParams.magwellFriction);
                        pair.SetDynamicFriction(c, curParams.magwellFriction);
                    }
                }
                pairs[i] = pair;
            }
        }

        void ApplyHoldVelCompliance(
            PairContactSensor selfSensor,
            PairContactSensor otherSensor,
            Rigidbody otherRb,
            ref Vector3 linearVelocity,
            ref Vector3 angularVelocity)
        {
            if (!ActivePairMonitoring || !ActiveMutualContact || otherRb == null) return;

            Vector3 outwardNormal;
            float sep;
            if (selfSensor != null && selfSensor.TryGetContact(stepCounter, out outwardNormal, out sep))
            {
                // got direct contact normal pointing into self
            }
            else if (otherSensor != null && otherSensor.TryGetContact(stepCounter, out Vector3 otherNormal, out sep))
            {
                outwardNormal = -otherNormal;
            }
            else
            {
                return;
            }

            Vector3 origLin = linearVelocity;
            Vector3 origAng = angularVelocity;
            if (RecompContactComplianceMath.ApplyContactVelocityCompliance(
                origLin, origAng, otherRb.linearVelocity, outwardNormal, sep, isMagwellApproach, in curParams,
                out Vector3 nextLin, out Vector3 nextAng))
            {
                if ((nextLin - origLin).sqrMagnitude > 1e-6f || (nextAng - origAng).sqrMagnitude > 1e-6f)
                {
                    linearVelocity = nextLin;
                    angularVelocity = nextAng;
                    VelocityClampsAppliedTotal++;
                }
            }
        }

        void OnModifyLeftVel(Interactable interactable, ref Vector3 linearVelocity, ref Vector3 angularVelocity)
        {
            ApplyHoldVelCompliance(leftSensor, rightSensor, activeRightRb, ref linearVelocity, ref angularVelocity);
        }

        void OnModifyRightVel(Interactable interactable, ref Vector3 linearVelocity, ref Vector3 angularVelocity)
        {
            ApplyHoldVelCompliance(rightSensor, leftSensor, activeLeftRb, ref linearVelocity, ref angularVelocity);
        }
    }
}
