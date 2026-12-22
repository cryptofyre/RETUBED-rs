using System;
using System.Collections.Generic;
using Footlong;
using Footlong.AI;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: pure math helpers for carrying loose props on top of held weapons/surfaces.
    // Separated from MonoBehaviour lifecycle so the math can be unit-tested standalone under C# 9.0.
    public static class RecompPropCarryMath
    {
        public struct CarryParams
        {
            public float minSupportDot;
            public float fullGripDot;
            public float maxTangentialAccel;
            public float tangentialGain;
            public float maxDownwardAssistAccel;
            public float downwardFollowMaxSpeed;
            public float maxUpwardPropSpeedForDownwardAssist;
            public float yawGain;
            public float maxAngularAccel;
            public float maxStepDisplacement;
            public float maxStepAngleDeg;

            public static CarryParams ForMode(int mode)
            {
                if (mode == 2) // Strong
                {
                    return new CarryParams
                    {
                        minSupportDot = 0.45f,
                        fullGripDot = 0.72f,
                        maxTangentialAccel = 35f,
                        tangentialGain = 0.98f,
                        maxDownwardAssistAccel = 16f,
                        downwardFollowMaxSpeed = 6.0f,
                        maxUpwardPropSpeedForDownwardAssist = 0.8f,
                        yawGain = 0.95f,
                        maxAngularAccel = 70f,
                        maxStepDisplacement = 0.75f,
                        maxStepAngleDeg = 60f
                    };
                }

                // Balanced (default for mode 1 or fallback)
                return new CarryParams
                {
                    minSupportDot = 0.62f,
                    fullGripDot = 0.86f,
                    maxTangentialAccel = 18f,
                    tangentialGain = 0.90f,
                    maxDownwardAssistAccel = 8f,
                    downwardFollowMaxSpeed = 3.5f,
                    maxUpwardPropSpeedForDownwardAssist = 0.8f,
                    yawGain = 0.85f,
                    maxAngularAccel = 35f,
                    maxStepDisplacement = 0.75f,
                    maxStepAngleDeg = 60f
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

        public static bool IsFinite(Quaternion q)
        {
            return IsFinite(q.x) && IsFinite(q.y) && IsFinite(q.z) && IsFinite(q.w);
        }

        public static bool TryComputeCarrierMotion(
            Vector3 prevPos,
            Quaternion prevRot,
            Vector3 curPos,
            Quaternion curRot,
            float dt,
            float maxStepDisp,
            float maxStepAngleDeg,
            out Quaternion deltaRot,
            out Vector3 carrierAngularVel)
        {
            deltaRot = Quaternion.identity;
            carrierAngularVel = Vector3.zero;

            if (!IsFinite(dt) || dt <= 1e-5f) return false;
            if (!IsFinite(prevPos) || !IsFinite(curPos) || !IsFinite(prevRot) || !IsFinite(curRot)) return false;

            float maxDispSq = maxStepDisp * maxStepDisp;
            if ((curPos - prevPos).sqrMagnitude > maxDispSq) return false;

            deltaRot = curRot * Quaternion.Inverse(prevRot);
            if (!IsFinite(deltaRot)) return false;
            if (deltaRot.w < 0f)
                deltaRot = new Quaternion(-deltaRot.x, -deltaRot.y, -deltaRot.z, -deltaRot.w);

            deltaRot.ToAngleAxis(out float angleDeg, out Vector3 axis);
            if (!IsFinite(angleDeg)) return false;
            if (angleDeg > 180f) angleDeg -= 360f;
            if (Mathf.Abs(angleDeg) > maxStepAngleDeg) return false;

            if (Mathf.Abs(angleDeg) < 1e-4f || !IsFinite(axis) || axis.sqrMagnitude < 0.5f)
            {
                carrierAngularVel = Vector3.zero;
            }
            else
            {
                carrierAngularVel = axis.normalized * (angleDeg * Mathf.Deg2Rad / dt);
                if (!IsFinite(carrierAngularVel)) return false;
            }

            return true;
        }

        public static Vector3 ComputeSurfaceVelocity(
            Vector3 prevCarrierPos,
            Quaternion deltaRot,
            Vector3 curCarrierPos,
            Vector3 worldPoint,
            float dt)
        {
            Vector3 r1 = worldPoint - curCarrierPos;
            Vector3 xPrev = prevCarrierPos + Quaternion.Inverse(deltaRot) * r1;
            return (worldPoint - xPrev) / dt;
        }

        public static bool ComputeCarryCorrection(
            Vector3 supportNormal,
            Vector3 surfaceVel,
            Vector3 carrierAngularVel,
            Vector3 propVel,
            Vector3 propAngularVel,
            float dt,
            in CarryParams p,
            out Vector3 deltaLinearVel,
            out Vector3 deltaAngularVel)
        {
            deltaLinearVel = Vector3.zero;
            deltaAngularVel = Vector3.zero;

            if (!IsFinite(dt) || dt <= 1e-5f) return false;
            if (!IsFinite(supportNormal) || !IsFinite(surfaceVel) || !IsFinite(carrierAngularVel)
                || !IsFinite(propVel) || !IsFinite(propAngularVel))
                return false;

            float nSq = supportNormal.sqrMagnitude;
            if (nSq < 1e-6f) return false;

            Vector3 n = supportNormal / Mathf.Sqrt(nSq);
            float supportDot = Vector3.Dot(n, Vector3.up);
            if (supportDot <= p.minSupportDot) return false;

            float denom = Mathf.Max(1e-4f, p.fullGripDot - p.minSupportDot);
            float tiltFactor = Mathf.Clamp01((supportDot - p.minSupportDot) / denom);

            Vector3 relVel = propVel - surfaceVel;
            float relNormal = Vector3.Dot(relVel, n);
            Vector3 relTan = relVel - n * relNormal;

            Vector3 tanDelta = -relTan * (p.tangentialGain * tiltFactor);
            float maxTan = p.maxTangentialAccel * tiltFactor * dt;
            float tanMag = tanDelta.magnitude;
            if (tanMag > maxTan && tanMag > 1e-6f)
                tanDelta *= maxTan / tanMag;

            // Gentle downward contact-keeping compensates for H3VR2's -5 m/s^2 gravity when lowering a weapon
            // without fighting upward tosses or hard downward yanks.
            float carrierNormalSpeed = Vector3.Dot(surfaceVel, n);
            float propNormalSpeed = Vector3.Dot(propVel, n);
            float normalDelta = 0f;
            if (carrierNormalSpeed < -0.02f
                && -carrierNormalSpeed <= p.downwardFollowMaxSpeed
                && relNormal > 0f
                && propNormalSpeed < p.maxUpwardPropSpeedForDownwardAssist
                && tiltFactor > 0.25f)
            {
                normalDelta = -Mathf.Min(relNormal * p.tangentialGain, p.maxDownwardAssistAccel * tiltFactor * dt);
            }

            deltaLinearVel = tanDelta + n * normalDelta;

            float angErr = Vector3.Dot(carrierAngularVel - propAngularVel, n);
            float maxAng = p.maxAngularAccel * tiltFactor * dt;
            deltaAngularVel = n * Mathf.Clamp(angErr * (p.yawGain * tiltFactor), -maxAng, maxAng);

            if (!IsFinite(deltaLinearVel) || !IsFinite(deltaAngularVel))
            {
                deltaLinearVel = Vector3.zero;
                deltaAngularVel = Vector3.zero;
                return false;
            }

            return true;
        }
    }

    // PORT - NOT recovered code: allows loose dynamic props to ride on top of moving held weapons/items
    // by polling held item roots (never subscribing to Interactable delegates), waking sleeping props near
    // moving carriers, and applying clamped tangential/yaw/downward carry corrections in FixedUpdate.
    [DefaultExecutionOrder(-50)]
    public sealed class RecompPropCarry : MonoBehaviour
    {
        public enum CarryMode
        {
            Off = 0,
            Balanced = 1,
            Strong = 2
        }

        public static readonly string[] ModeLabels = { "Off", "Balanced", "Strong" };

        const int GraceSteps = 2;
        const float MaxGraceGapSq = 0.035f * 0.035f;
        const float MaxPropMass = 25f;
        const float MaxPropAngularSpeedSq = 64f;     // 8 rad/s: ignore thrown/spinning items
        const float MaxRelativeSpeedSq = 2.25f;      // 1.5 m/s: ignore falling/thrown props crossing a carrier
        const float FastSwingAngSpeedSq = 36f;       // 6 rad/s: do not inject yaw during fast swings/throws
        const float MovePosThresholdSq = 4e-8f;
        const float MoveAngleThresholdDeg = 0.05f;

        static readonly string[] ExcludedLayerNames =
        {
            "CharacterController",
            "PlayerBody",
            "PlayerBarrier",
            "PlayerBarrierWalkable",
            "InteractionTrigger",
            "TriggerPin",
            "TriggerSocket",
            "UI",
            "Overlay UI",
            "NavMesh",
            "TeleportBlocker",
            "DistantGrabBlocker",
            "ProjectileBlocker",
            "PostProcessing",
            "VROverlay"
        };

        struct ContactEntry
        {
            public Rigidbody prop;
            public Vector3 pointSum;
            public Vector3 normalSum;
            public int count;
        }

        struct CarriedEntry
        {
            public Rigidbody prop;
            public Vector3 supportNormal;
            public Vector3 worldPoint;
            public Vector3 localContact;
            public Vector3 localPropPoint;
            public int grace;
            public bool freshThisStep;
        }

        sealed class CarrierSensor : MonoBehaviour
        {
            public Rigidbody ownerRb;
            public HashSet<Rigidbody> excludedBodies;
            public float minSupportDot = 0.62f;
            readonly ContactPoint[] contactBuf = new ContactPoint[16];
            readonly List<Joint> ownerJoints = new List<Joint>(4);
            public readonly List<ContactEntry> contacts = new List<ContactEntry>(8);

            void OnCollisionEnter(Collision c)
            {
                RecordCollision(c);
            }

            void OnCollisionStay(Collision c)
            {
                RecordCollision(c);
            }

            void RecordCollision(Collision c)
            {
                if (c == null || ownerRb == null) return;
                Rigidbody propRb = c.rigidbody;
                if (propRb == null || propRb == ownerRb || propRb.isKinematic || !propRb.useGravity) return;
                if (excludedBodies != null && excludedBodies.Contains(propRb)) return;

                ownerJoints.Clear();
                ownerRb.GetComponents(ownerJoints);
                for (int i = 0; i < ownerJoints.Count; i++)
                {
                    var j = ownerJoints[i];
                    if (j != null && j.connectedBody == propRb) return;
                }

                int n = c.GetContacts(contactBuf);
                if (n <= 0) return;

                Vector3 pSum = Vector3.zero;
                Vector3 nSum = Vector3.zero;
                int hits = 0;
                for (int i = 0; i < n; i++)
                {
                    // In a callback on the carrier, ContactPoint.normal points from otherCollider into thisCollider.
                    Vector3 supportNormal = -contactBuf[i].normal;
                    if (Vector3.Dot(supportNormal, Vector3.up) >= minSupportDot)
                    {
                        pSum += contactBuf[i].point;
                        nSum += supportNormal;
                        hits++;
                    }
                }
                if (hits == 0) return;

                for (int i = 0; i < contacts.Count; i++)
                {
                    if (contacts[i].prop == propRb)
                    {
                        var e = contacts[i];
                        e.pointSum += pSum;
                        e.normalSum += nSum;
                        e.count += hits;
                        contacts[i] = e;
                        return;
                    }
                }

                contacts.Add(new ContactEntry
                {
                    prop = propRb,
                    pointSum = pSum,
                    normalSum = nSum,
                    count = hits
                });
            }

            public void ClearStepContacts()
            {
                contacts.Clear();
            }
        }

        sealed class CarrierState
        {
            public Rigidbody rb;
            public Transform root;
            public CarrierSensor sensor;
            public Vector3 prevPos;
            public Quaternion prevRot;
            public bool hasPrev;
            public bool activeThisStep;
            public readonly List<CarriedEntry> carried = new List<CarriedEntry>(8);
        }

        static RecompPropCarry instance;
        static readonly List<Rigidbody> testCarriers = new List<Rigidbody>();
        static readonly List<CarrierState> states = new List<CarrierState>();
        static readonly Dictionary<Rigidbody, CarrierState> stateByRb = new Dictionary<Rigidbody, CarrierState>();
        static readonly HashSet<Rigidbody> heldBodies = new HashSet<Rigidbody>();
        static readonly HashSet<Rigidbody> excludedItemBodies = new HashSet<Rigidbody>();
        static readonly Dictionary<Rigidbody, Transform> heldRootByRb = new Dictionary<Rigidbody, Transform>();
        static readonly HashSet<Rigidbody> processedProps = new HashSet<Rigidbody>();
        static readonly List<Rigidbody> rbScratch = new List<Rigidbody>(16);
        static readonly List<Rigidbody> expansionQueue = new List<Rigidbody>(16);
        static readonly List<Collider> colScratch = new List<Collider>(16);
        static readonly List<Joint> jointScratch = new List<Joint>(4);
        static readonly List<VirtualJoint> vjScratch = new List<VirtualJoint>(8);
        static readonly Collider[] overlapBuf = new Collider[32];

        static int excludedLayerMask;
        static bool layerMaskReady;
        static int stepCounter;

        public static int ActiveCarrierCount { get; private set; }
        public static int ActiveCarriedPropCount { get; private set; }

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var go = new GameObject("Recomp.PropCarry");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompPropCarry>();
        }

        public static void RegisterTestCarrier(Rigidbody rb)
        {
            if (rb == null || testCarriers.Contains(rb)) return;
            testCarriers.Add(rb);
        }

        public static void UnregisterTestCarrier(Rigidbody rb)
        {
            if (rb == null) return;
            testCarriers.Remove(rb);
        }

        static void EnsureLayerMask()
        {
            if (layerMaskReady) return;
            layerMaskReady = true;
            int mask = 0;
            for (int i = 0; i < ExcludedLayerNames.Length; i++)
            {
                int layer = LayerMask.NameToLayer(ExcludedLayerNames[i]);
                if (layer >= 0 && layer < 32)
                    mask |= 1 << layer;
            }
            excludedLayerMask = mask;
        }

        void OnEnable()
        {
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        void OnDisable()
        {
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            CleanupAllSensors();
        }

        void OnDestroy()
        {
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            CleanupAllSensors();
            if (instance == this) instance = null;
        }

        static void OnSceneUnloaded(Scene scene)
        {
            CleanupAllSensors();
            testCarriers.Clear();
        }

        static void CleanupAllSensors()
        {
            for (int i = 0; i < states.Count; i++)
            {
                var st = states[i];
                for (int j = 0; j < st.carried.Count; j++)
                    RecompPhysics.RestoreBody(st.carried[j].prop);
                if (st.rb != null)
                    RecompPhysics.RestoreBody(st.rb);
                if (st.sensor != null)
                    Destroy(st.sensor);
                st.carried.Clear();
            }
            states.Clear();
            stateByRb.Clear();
            heldBodies.Clear();
            excludedItemBodies.Clear();
            heldRootByRb.Clear();
            processedProps.Clear();
            ActiveCarrierCount = 0;
            ActiveCarriedPropCount = 0;
        }

        static bool HasActiveJointOrVirtualJoint(Rigidbody rb)
        {
            if (rb == null) return false;
            jointScratch.Clear();
            rb.GetComponents(jointScratch);
            if (jointScratch.Count > 0) return true;

            vjScratch.Clear();
            rb.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                if (vjScratch[i] != null && vjScratch[i].Joint != null)
                    return true;
            }

            vjScratch.Clear();
            rb.GetComponentsInParent(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                if (vjScratch[i] != null && vjScratch[i].Joint != null)
                    return true;
            }

            return false;
        }

        static void AddExcludedBody(Rigidbody rb, bool enqueue)
        {
            if (rb == null) return;
            bool added = excludedItemBodies.Add(rb);
            if (enqueue && added && expansionQueue.Count < 16 && rb.GetComponentInParent<Player>() == null)
                expansionQueue.Add(rb);
        }

        static void ExcludeVirtualBody(VirtualRigidbody vrb)
        {
            if (vrb == null) return;
            var parentRb = vrb.GetComponentInParent<Rigidbody>();
            AddExcludedBody(parentRb, enqueue: true);
            rbScratch.Clear();
            vrb.GetComponentsInChildren(true, rbScratch);
            for (int i = 0; i < rbScratch.Count; i++)
                AddExcludedBody(rbScratch[i], enqueue: true);
        }

        static void CollectHeldFromHand(InteractionHand ih)
        {
            var held = RecompPlayerAttached.Held(ih);
            if (held == null) return;
            var root = RecompPlayerAttached.ItemRoot(held);
            if (root == null) return;

            expansionQueue.Clear();
            rbScratch.Clear();
            root.GetComponentsInChildren(true, rbScratch);
            for (int i = 0; i < rbScratch.Count; i++)
            {
                var rb = rbScratch[i];
                if (rb == null) continue;
                heldBodies.Add(rb);
                AddExcludedBody(rb, enqueue: true);
                if (rb.GetComponent<HingeJoint>() == null
                    && rb.GetComponentInParent<MeleeWeapon>() == null
                    && rb.GetComponentInParent<MultiGrabInstance>() == null
                    && rb.GetComponentInParent<Round>() == null
                    && !heldRootByRb.ContainsKey(rb))
                    heldRootByRb[rb] = root;
            }

            // Scan VirtualJoints directly under root in case a split child removed/replaced its Rigidbody.
            vjScratch.Clear();
            root.GetComponentsInChildren(true, vjScratch);
            for (int i = 0; i < vjScratch.Count; i++)
            {
                var vj = vjScratch[i];
                if (vj == null) continue;
                if (vj.Joint != null)
                {
                    AddExcludedBody(vj.Joint.GetComponent<Rigidbody>(), enqueue: true);
                    AddExcludedBody(vj.Joint.connectedBody, enqueue: true);
                }
                ExcludeVirtualBody(vj.virtualRigidbody);
                ExcludeVirtualBody(vj.connectedVirtualBody);
            }

            // Bounded transitive expansion across Joints and VirtualJoints (e.g. open break-action barrels).
            int head = 0;
            while (head < expansionQueue.Count && head < 16)
            {
                var cur = expansionQueue[head++];
                if (cur == null) continue;

                jointScratch.Clear();
                cur.GetComponentsInChildren(true, jointScratch);
                for (int i = 0; i < jointScratch.Count; i++)
                {
                    var j = jointScratch[i];
                    if (j == null) continue;
                    AddExcludedBody(j.GetComponent<Rigidbody>(), enqueue: true);
                    AddExcludedBody(j.connectedBody, enqueue: true);
                }

                vjScratch.Clear();
                cur.GetComponentsInChildren(true, vjScratch);
                for (int i = 0; i < vjScratch.Count; i++)
                {
                    var vj = vjScratch[i];
                    if (vj == null) continue;
                    if (vj.Joint != null)
                    {
                        AddExcludedBody(vj.Joint.GetComponent<Rigidbody>(), enqueue: true);
                        AddExcludedBody(vj.Joint.connectedBody, enqueue: true);
                    }
                    ExcludeVirtualBody(vj.virtualRigidbody);
                    ExcludeVirtualBody(vj.connectedVirtualBody);
                }
            }
            expansionQueue.Clear();
        }

        static void CollectCarriers()
        {
            heldBodies.Clear();
            excludedItemBodies.Clear();
            heldRootByRb.Clear();

            var player = Singleton<Player>.I;
            if (player != null)
            {
                InteractionHand ihL = player.LeftInteractionHand != null
                    ? player.LeftInteractionHand
                    : player.GetInteractionHand(Footlong.Input.XRHand.Left);
                InteractionHand ihR = player.RightInteractionHand != null
                    ? player.RightInteractionHand
                    : player.GetInteractionHand(Footlong.Input.XRHand.Right);
                CollectHeldFromHand(ihL);
                CollectHeldFromHand(ihR);
            }

            for (int i = testCarriers.Count - 1; i >= 0; i--)
            {
                var rb = testCarriers[i];
                if (rb == null)
                {
                    testCarriers.RemoveAt(i);
                    continue;
                }
                heldBodies.Add(rb);
                excludedItemBodies.Add(rb);
                if (!heldRootByRb.ContainsKey(rb))
                    heldRootByRb[rb] = rb.transform;
            }
        }

        static bool IsEligibleProp(Rigidbody propRb, Transform carrierRoot)
        {
            if (propRb == null || propRb.isKinematic || !propRb.useGravity) return false;
            if (propRb.mass > MaxPropMass) return false;
            if (excludedItemBodies.Contains(propRb)) return false;
            if (carrierRoot != null && propRb.transform.IsChildOf(carrierRoot)) return false;

            int layerBit = 1 << propRb.gameObject.layer;
            if ((excludedLayerMask & layerBit) != 0) return false;

            if (propRb.GetComponentInParent<Player>() != null) return false;
            if (propRb.GetComponentInParent<HandCollider>() != null) return false;
            if (propRb.GetComponentInParent<SosigBody>() != null) return false;
            if (propRb.GetComponentInParent<SosigLink>() != null) return false;
            if (propRb.GetComponentInParent<MultiGrabInstance>() != null) return false;
            if (propRb.angularVelocity.sqrMagnitude > MaxPropAngularSpeedSq) return false;

            var it = propRb.GetComponentInParent<Interactable>();
            if (it != null && it.IsBeingHeld) return false;

            var st = propRb.GetComponentInParent<Storable>();
            if (st != null && (st.IsInStorage || st.HarnessedTo != null)) return false;

            if (HasActiveJointOrVirtualJoint(propRb)) return false;

            return true;
        }

        static void WakeNearbyProps(CarrierState st)
        {
            colScratch.Clear();
            st.rb.GetComponentsInChildren(false, colScratch);

            bool haveBounds = false;
            Bounds bounds = default;
            for (int i = 0; i < colScratch.Count; i++)
            {
                var c = colScratch[i];
                if (c == null || !c.enabled || c.isTrigger || c.attachedRigidbody != st.rb) continue;
                if (!haveBounds)
                {
                    bounds = c.bounds;
                    haveBounds = true;
                }
                else
                {
                    bounds.Encapsulate(c.bounds);
                }
            }
            if (!haveBounds) return;

            Vector3 center = bounds.center + new Vector3(0f, 0.02f, 0f);
            Vector3 halfExtents = bounds.extents + new Vector3(0.02f, 0.06f, 0.02f);
            int hits = Physics.OverlapBoxNonAlloc(
                center,
                halfExtents,
                overlapBuf,
                Quaternion.identity,
                ~excludedLayerMask,
                QueryTriggerInteraction.Ignore);

            for (int i = 0; i < hits; i++)
            {
                var col = overlapBuf[i];
                if (col == null) continue;
                var rb = col.attachedRigidbody;
                if (rb == null || !rb.IsSleeping()) continue;
                if (IsEligibleProp(rb, st.root))
                    rb.WakeUp();
            }
        }

        void FixedUpdate()
        {
            int mode = RecompSettings.Current.propCarryMode;
            if (mode <= 0 || Pause.IsPaused || RecompFocusPause.Holding
                || (RecompRuntime.AutomatedRun() && testCarriers.Count == 0))
            {
                if (states.Count > 0)
                    CleanupAllSensors();
                return;
            }

            EnsureLayerMask();
            CollectCarriers();

            var carryParams = RecompPropCarryMath.CarryParams.ForMode(mode);
            float dt = Time.fixedDeltaTime;
            stepCounter++;

            for (int i = 0; i < states.Count; i++)
                states[i].activeThisStep = false;

            foreach (var kv in heldRootByRb)
            {
                var rb = kv.Key;
                var root = kv.Value;
                if (rb == null) continue;

                if (!stateByRb.TryGetValue(rb, out CarrierState st))
                {
                    var sensor = rb.gameObject.AddComponent<CarrierSensor>();
                    sensor.hideFlags = HideFlags.HideAndDontSave;
                    sensor.ownerRb = rb;
                    sensor.excludedBodies = excludedItemBodies;
                    sensor.minSupportDot = carryParams.minSupportDot;
                    st = new CarrierState
                    {
                        rb = rb,
                        root = root,
                        sensor = sensor,
                        activeThisStep = true
                    };
                    states.Add(st);
                    stateByRb[rb] = st;
                }
                else
                {
                    st.root = root;
                    st.activeThisStep = true;
                    if (st.sensor == null)
                    {
                        var sensor = rb.gameObject.AddComponent<CarrierSensor>();
                        sensor.hideFlags = HideFlags.HideAndDontSave;
                        sensor.ownerRb = rb;
                        st.sensor = sensor;
                    }
                    st.sensor.excludedBodies = excludedItemBodies;
                    st.sensor.minSupportDot = carryParams.minSupportDot;
                }
            }

            for (int i = states.Count - 1; i >= 0; i--)
            {
                var st = states[i];
                if (!st.activeThisStep || st.rb == null)
                {
                    for (int j = 0; j < st.carried.Count; j++)
                        RecompPhysics.RestoreBody(st.carried[j].prop);
                    if (st.rb != null)
                    {
                        RecompPhysics.RestoreBody(st.rb);
                        stateByRb.Remove(st.rb);
                    }
                    if (st.sensor != null)
                        Destroy(st.sensor);
                    st.carried.Clear();
                    states.RemoveAt(i);
                }
            }

            processedProps.Clear();
            int carriedTotal = 0;

            for (int i = 0; i < states.Count; i++)
            {
                var st = states[i];
                var rb = st.rb;
                var sensor = st.sensor;
                Vector3 curPos = rb.position;
                Quaternion curRot = rb.rotation;

                if (!st.hasPrev)
                {
                    st.prevPos = curPos;
                    st.prevRot = curRot;
                    st.hasPrev = true;
                    if (sensor != null) sensor.ClearStepContacts();
                    continue;
                }

                if (!RecompPropCarryMath.TryComputeCarrierMotion(
                    st.prevPos, st.prevRot,
                    curPos, curRot, dt,
                    carryParams.maxStepDisplacement, carryParams.maxStepAngleDeg,
                    out Quaternion deltaRot, out Vector3 carrierAngVel))
                {
                    st.prevPos = curPos;
                    st.prevRot = curRot;
                    st.carried.Clear();
                    if (sensor != null) sensor.ClearStepContacts();
                    continue;
                }

                bool moved = (curPos - st.prevPos).sqrMagnitude > MovePosThresholdSq
                    || Quaternion.Angle(st.prevRot, curRot) > MoveAngleThresholdDeg;

                if (moved || (stepCounter & 3) == 0)
                    WakeNearbyProps(st);

                for (int j = 0; j < st.carried.Count; j++)
                {
                    var e = st.carried[j];
                    e.freshThisStep = false;
                    st.carried[j] = e;
                }

                if (sensor != null && sensor.contacts.Count > 0)
                {
                    Quaternion invCurRot = Quaternion.Inverse(curRot);
                    for (int j = 0; j < sensor.contacts.Count; j++)
                    {
                        var c = sensor.contacts[j];
                        if (c.prop == null || c.count <= 0) continue;

                        Vector3 worldPt = c.pointSum / c.count;
                        Vector3 normal = c.normalSum / c.count;
                        if (normal.sqrMagnitude < 1e-6f) continue;
                        normal.Normalize();

                        Vector3 localContact = invCurRot * (worldPt - curPos);
                        Vector3 localPropPoint = Quaternion.Inverse(c.prop.rotation) * (worldPt - c.prop.position);

                        int existingIdx = -1;
                        for (int k = 0; k < st.carried.Count; k++)
                        {
                            if (st.carried[k].prop == c.prop)
                            {
                                existingIdx = k;
                                break;
                            }
                        }

                        var updated = new CarriedEntry
                        {
                            prop = c.prop,
                            supportNormal = normal,
                            worldPoint = worldPt,
                            localContact = localContact,
                            localPropPoint = localPropPoint,
                            grace = GraceSteps,
                            freshThisStep = true
                        };

                        if (existingIdx >= 0)
                            st.carried[existingIdx] = updated;
                        else
                            st.carried.Add(updated);
                    }
                    sensor.ClearStepContacts();
                }

                for (int j = st.carried.Count - 1; j >= 0; j--)
                {
                    var e = st.carried[j];
                    if (e.prop == null || !IsEligibleProp(e.prop, st.root))
                    {
                        RecompPhysics.RestoreBody(e.prop);
                        st.carried.RemoveAt(j);
                        continue;
                    }

                    if (!e.freshThisStep)
                    {
                        e.grace--;
                        Vector3 carrierPt = curPos + curRot * e.localContact;
                        Vector3 propPt = e.prop.position + e.prop.rotation * e.localPropPoint;
                        if (e.grace <= 0 || (propPt - carrierPt).sqrMagnitude > MaxGraceGapSq)
                        {
                            RecompPhysics.RestoreBody(e.prop);
                            st.carried.RemoveAt(j);
                            continue;
                        }
                        e.worldPoint = carrierPt;
                        e.supportNormal = (deltaRot * e.supportNormal).normalized;
                        st.carried[j] = e;
                    }

                    carriedTotal++;
                    if (!processedProps.Add(e.prop)) continue;

                    Vector3 surfaceVel = RecompPropCarryMath.ComputeSurfaceVelocity(st.prevPos, deltaRot, curPos, e.worldPoint, dt);
                    if ((e.prop.linearVelocity - surfaceVel).sqrMagnitude > MaxRelativeSpeedSq)
                        continue;

                    if (!HasActiveJointOrVirtualJoint(rb))
                        RecompPhysics.BoostBody(rb);
                    RecompPhysics.BoostBody(e.prop);
                    if (moved) e.prop.WakeUp();

                    if (RecompPropCarryMath.ComputeCarryCorrection(
                        e.supportNormal, surfaceVel, carrierAngVel,
                        e.prop.linearVelocity, e.prop.angularVelocity,
                        dt, in carryParams,
                        out Vector3 deltaLin, out Vector3 deltaAng))
                    {
                        e.prop.linearVelocity += deltaLin;
                        if (carrierAngVel.sqrMagnitude <= FastSwingAngSpeedSq)
                            e.prop.angularVelocity += deltaAng;
                    }
                }

                st.prevPos = curPos;
                st.prevRot = curRot;
            }

            ActiveCarrierCount = states.Count;
            ActiveCarriedPropCount = carriedTotal;
        }
    }
}
