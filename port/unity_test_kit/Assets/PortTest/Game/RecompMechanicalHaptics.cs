using System;
using Footlong;
using Footlong.FirearmModules;
using Footlong.PortCompat;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PortTest
{
    // PORT - NOT recovered code: procedural mechanical weapon haptics (migrated from GameMod v4.2 into RETUBED).
    // Polls only the 0-2 player-held hands/firearms in LateUpdate with fixed-size state buffers (zero allocations per frame).
    // Dispatches pulses through RecompHapticClips.SendMechanicalImpulse so master haptic gain applies and active game
    // haptic clips (e.g. live gunshots) are never interrupted.
    [DefaultExecutionOrder(200)]
    public sealed class RecompMechanicalHaptics : MonoBehaviour
    {
        const int MaxBolts = 2;
        const int MaxWells = 2;
        const int MaxQueue = 8;

        struct ScheduledPulse
        {
            public float fireAt, amp, dur, hz;
        }

        struct BoltState
        {
            public CyclicBolt bolt;
            public float lastPos, lastTickPos;
            public bool wasBack, wasOpen, primed;
        }

        struct MagWellState
        {
            public MagazineWell well;
            public bool hadMag, wasLocked, pastCatch, primed;
        }

        sealed class HandState
        {
            public int logicalKey;
            public FirearmBase firearm;
            public bool wasHolding;
            public FireControlGroup.SelectorPositionType lastMode;
            public bool lastSafety, selectorPrimed;
            public bool wasCocked, cockPrimed;
            public bool trigOnWall, trigBroke, trigPrimed;
            public float lastShotTime = -10f;
            public float lastMagLockOtherHandTime = -10f;
            public float lastGrabPulseTime = -10f;
            public float lastBoltTickTime = -10f;
            public int lastShotFrame = -1;
            public readonly BoltState[] bolts = new BoltState[MaxBolts];
            public int boltCount;
            public readonly MagWellState[] wells = new MagWellState[MaxWells];
            public int wellCount;
            public readonly ScheduledPulse[] queue = new ScheduledPulse[MaxQueue];
            public int queueCount;
        }

        static RecompMechanicalHaptics instance;
        static readonly HandState[] hands = { new HandState(), new HandState() };
        static readonly InteractionHand[] ihBuf = new InteractionHand[2];
        static readonly FirearmBase[] firearmBuf = new FirearmBase[2];
        static readonly bool[] otherOnGunBuf = new bool[2];

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (instance != null) return;
            var go = new GameObject("Recomp.MechanicalHaptics");
            DontDestroyOnLoad(go);
            instance = go.AddComponent<RecompMechanicalHaptics>();
        }

        void OnEnable()
        {
            PortGameEvents.Shot -= OnShot;
            PortGameEvents.Shot += OnShot;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            SceneManager.sceneUnloaded += OnSceneUnloaded;
        }

        void OnDisable()
        {
            PortGameEvents.Shot -= OnShot;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
        }

        void OnDestroy()
        {
            PortGameEvents.Shot -= OnShot;
            SceneManager.sceneUnloaded -= OnSceneUnloaded;
            if (instance == this) instance = null;
        }

        static void OnSceneUnloaded(Scene scene)
        {
            ResetHand(0);
            ResetHand(1);
        }

        static void OnShot(Vector3 position, UnityEngine.Object source)
        {
            if (source == null) return;
            float now = Time.unscaledTime;
            int frame = Time.frameCount;
            for (int h = 0; h < 2; h++)
            {
                var st = hands[h];
                if (st.firearm != null && ReferenceEquals(st.firearm, source))
                {
                    st.lastShotTime = now;
                    st.lastShotFrame = frame;
                    st.queueCount = 0;
                }
            }
        }

        static void ResetHand(int h)
        {
            var st = hands[h];
            st.logicalKey = 0;
            st.firearm = null;
            st.wasHolding = false;
            st.selectorPrimed = false;
            st.cockPrimed = false;
            st.trigOnWall = false;
            st.trigBroke = false;
            st.trigPrimed = false;
            st.lastShotTime = -10f;
            st.lastMagLockOtherHandTime = -10f;
            st.lastGrabPulseTime = -10f;
            st.lastBoltTickTime = -10f;
            st.lastShotFrame = -1;
            st.boltCount = 0;
            st.wellCount = 0;
            st.queueCount = 0;
            for (int i = 0; i < MaxBolts; i++) st.bolts[i] = default;
            for (int i = 0; i < MaxWells; i++) st.wells[i] = default;
        }

        static void ClearQueues()
        {
            hands[0].queueCount = 0;
            hands[1].queueCount = 0;
        }

        static void Emit(int h, float amp, float dur, float hz)
        {
            RecompHapticClips.SendMechanicalImpulse(h, amp, hz, dur);
        }

        static void Schedule(int h, float fireAt, float amp, float dur, float hz)
        {
            var st = hands[h];
            if (st.queueCount >= MaxQueue) return;
            st.queue[st.queueCount++] = new ScheduledPulse { fireAt = fireAt, amp = amp, dur = dur, hz = hz };
        }

        static void FlushQueue(int h, float now)
        {
            var st = hands[h];
            int write = 0;
            for (int i = 0; i < st.queueCount; i++)
            {
                var p = st.queue[i];
                if (now >= p.fireAt) Emit(h, p.amp, p.dur, p.hz);
                else st.queue[write++] = p;
            }
            st.queueCount = write;
        }

        static void BindFirearm(HandState st, FirearmBase firearm)
        {
            st.firearm = firearm;
            st.selectorPrimed = false;
            st.cockPrimed = false;
            st.trigOnWall = false;
            st.trigBroke = false;
            st.trigPrimed = false;
            st.boltCount = 0;
            st.wellCount = 0;
            st.queueCount = 0;
            for (int i = 0; i < MaxBolts; i++) st.bolts[i] = default;
            for (int i = 0; i < MaxWells; i++) st.wells[i] = default;
            if (firearm == null) return;

            var bolts = firearm.GetCyclicBolts();
            if (bolts != null)
            {
                for (int i = 0; i < bolts.Length && st.boltCount < MaxBolts; i++)
                {
                    if (bolts[i] != null) st.bolts[st.boltCount++] = new BoltState { bolt = bolts[i] };
                }
            }

            var wells = firearm.GetMagazineWells();
            if (wells != null)
            {
                for (int i = 0; i < wells.Length && st.wellCount < MaxWells; i++)
                {
                    if (wells[i] != null) st.wells[st.wellCount++] = new MagWellState { well = wells[i] };
                }
            }
        }

        static bool HandHoldsPartOf(InteractionHand ih, FirearmBase firearm)
        {
            if (ih == null || firearm == null || ih.HoldingInteractable == null) return false;
            var gp = ih.grabInfo.grabPoint;
            if (gp == null) return false;
            return gp.GetComponentInParent<FirearmBase>(true) == firearm;
        }

        void LateUpdate()
        {
            var s = RecompSettings.Current;
            if (RecompRuntime.AutomatedRun() || RecompFocusPause.Holding || Pause.IsPaused || !s.mechanicalHaptics || s.hapticGain <= 0f)
            {
                ClearQueues();
                return;
            }
            if (RecompHapticClips.TestClock != null || RecompHapticClips.TestSink != null || RecompHapticClips.TestSinkHz != null || RecompHapticClips.TestPcm != null)
            {
                ClearQueues();
                return;
            }

            float now = Time.unscaledTime;
            FlushQueue(0, now);
            FlushQueue(1, now);

            var player = Singleton<Player>.I;
            if (player == null) return;
            var input = Singleton<Footlong.Input>.I;

            var ihL = player.GetInteractionHand(Footlong.Input.XRHand.Left);
            var ihR = player.GetInteractionHand(Footlong.Input.XRHand.Right);
            ihBuf[0] = ihL;
            ihBuf[1] = ihR;
            firearmBuf[0] = ihL != null ? RecompPsvr2Triggers.FirearmInHand(ihL, out _) : null;
            firearmBuf[1] = ihR != null ? RecompPsvr2Triggers.FirearmInHand(ihR, out _) : null;
            otherOnGunBuf[0] = HandHoldsPartOf(ihR, firearmBuf[0]);
            otherOnGunBuf[1] = HandHoldsPartOf(ihL, firearmBuf[1]);
            InteractionHand[] ihs = ihBuf;
            FirearmBase[] firearms = firearmBuf;
            bool[] otherOnGun = otherOnGunBuf;

            for (int h = 0; h < 2; h++)
            {
                int other = 1 - h;
                var st = hands[h];
                var ih = ihs[h];
                var held = ih != null ? ih.HoldingInteractable : null;
                var firearm = firearms[h];
                int newKey = firearm != null ? firearm.GetInstanceID() : held != null ? held.GetInstanceID() : 0;
                bool isHolding = newKey != 0;

                // 1. Pickup / Drop (using firearm ID when held by main grip so CompoundRigidbody reparenting doesn't retrigger)
                if (!st.wasHolding && isHolding)
                {
                    if (now - st.lastGrabPulseTime > 0.10f)
                    {
                        st.lastGrabPulseTime = now;
                        if (firearm != null) Emit(h, 0.045f, 0.006f, 165f);
                        else Emit(h, 0.030f, 0.005f, 180f);
                    }
                }
                else if (st.wasHolding && !isHolding)
                {
                    if (now - st.lastMagLockOtherHandTime > 0.12f && now - st.lastGrabPulseTime > 0.10f)
                    {
                        st.lastGrabPulseTime = now;
                        Emit(h, 0.025f, 0.005f, 140f);
                    }
                }

                st.wasHolding = isHolding;
                st.logicalKey = newKey;

                if (!ReferenceEquals(st.firearm, firearm))
                    BindFirearm(st, firearm);

                if (firearm == null) continue;

                bool offHandOnGun = otherOnGun[h];

                // 2. Magazines
                for (int i = 0; i < st.wellCount; i++)
                {
                    var well = st.wells[i].well;
                    if (well == null) continue;
                    bool hasMag = well.HasMagazine;
                    bool locked = well.HasLockedMagazine;
                    float insPos = well.MagazineInsertPosNrm;
                    if (!st.wells[i].primed)
                    {
                        st.wells[i].hadMag = hasMag;
                        st.wells[i].wasLocked = locked;
                        st.wells[i].pastCatch = hasMag && well.UseAnimatedInsertion && insPos >= well.MagCatchEnterThreshold;
                        st.wells[i].primed = true;
                        continue;
                    }

                    bool pastCatch = hasMag && !locked && well.UseAnimatedInsertion && insPos >= well.MagCatchEnterThreshold;
                    if (!st.wells[i].hadMag && hasMag)
                    {
                        Emit(h, 0.10f, 0.010f, 180f);
                        if (offHandOnGun || ihs[other] == null || ihs[other].HoldingInteractable == null)
                            Emit(other, 0.07f, 0.008f, 180f);
                    }
                    else if (hasMag && !locked && !st.wells[i].pastCatch && pastCatch)
                    {
                        Emit(h, 0.08f, 0.008f, 200f);
                    }

                    if (!st.wells[i].wasLocked && locked)
                    {
                        Emit(h, 0.14f, 0.012f, 165f);
                        Schedule(h, now + 0.024f, 0.22f, 0.018f, 125f);
                        Emit(other, 0.14f * 0.55f, 0.012f, 165f);
                        Schedule(other, now + 0.024f, 0.22f * 0.55f, 0.018f, 125f);
                        hands[other].lastMagLockOtherHandTime = now;
                    }
                    else if (st.wells[i].wasLocked && !locked)
                    {
                        Emit(h, 0.12f, 0.012f, 175f);
                    }

                    if (st.wells[i].hadMag && !hasMag)
                    {
                        Emit(h, 0.08f, 0.010f, 155f);
                    }

                    st.wells[i].hadMag = hasMag;
                    st.wells[i].wasLocked = locked;
                    st.wells[i].pastCatch = pastCatch;
                }

                // 3. Slides / Bolts / Charging Handles
                bool recentShot = now - st.lastShotTime < 0.18f;
                for (int i = 0; i < st.boltCount; i++)
                {
                    var bolt = st.bolts[i].bolt;
                    if (bolt == null) continue;
                    float pos = bolt.PosNrm;
                    bool open = bolt.IsPastOpenThreshold;
                    if (!st.bolts[i].primed)
                    {
                        st.bolts[i].lastPos = pos;
                        st.bolts[i].lastTickPos = pos;
                        st.bolts[i].wasBack = pos >= 0.55f;
                        st.bolts[i].wasOpen = open;
                        st.bolts[i].primed = true;
                        continue;
                    }

                    if (recentShot)
                    {
                        st.bolts[i].lastPos = pos;
                        st.bolts[i].lastTickPos = pos;
                        st.bolts[i].wasBack = pos >= 0.55f;
                        st.bolts[i].wasOpen = open;
                        continue;
                    }

                    // Spring-tension notches when manually pulling back
                    if (pos > st.bolts[i].lastTickPos + 0.14f
                        && Mathf.Abs(bolt.VelNrm) > 0.05f
                        && Mathf.Abs(bolt.VelNrm) < 15f
                        && now - st.lastBoltTickTime > 0.045f)
                    {
                        st.bolts[i].lastTickPos = pos;
                        st.lastBoltTickTime = now;
                        float tickAmp = 0.06f + 0.06f * Mathf.Clamp01(pos);
                        float tickHz = 165f + 55f * Mathf.Clamp01(pos);
                        if (offHandOnGun)
                        {
                            Emit(other, tickAmp, 0.008f, tickHz);
                            Emit(h, tickAmp * 0.50f, 0.008f, tickHz);
                        }
                        else
                        {
                            Emit(h, tickAmp, 0.008f, tickHz);
                        }
                    }
                    else if (pos < st.bolts[i].lastTickPos)
                    {
                        st.bolts[i].lastTickPos = pos;
                    }

                    // Rear lock-back
                    if ((pos >= 0.90f && st.bolts[i].lastPos < 0.85f) || (!st.bolts[i].wasOpen && open && pos > 0.65f))
                    {
                        Emit(h, 0.18f, 0.014f, 150f);
                        if (offHandOnGun) Emit(other, 0.18f * 0.60f, 0.012f, 150f);
                    }

                    // 2-part forward slam into battery
                    if (st.bolts[i].wasBack && pos <= 0.08f)
                    {
                        Emit(h, 0.26f, 0.022f, 105f);
                        Schedule(h, now + 0.032f, 0.10f, 0.010f, 160f);
                        if (offHandOnGun)
                        {
                            Emit(other, 0.26f * 0.45f, 0.020f, 105f);
                            Schedule(other, now + 0.032f, 0.10f * 0.45f, 0.010f, 160f);
                        }
                        st.bolts[i].wasBack = false;
                    }

                    if (pos >= 0.55f) st.bolts[i].wasBack = true;
                    st.bolts[i].lastPos = pos;
                    st.bolts[i].wasOpen = open;
                }

                // 4. Fire-mode selector & safety
                var mode = firearm.GetFiringMode();
                bool safe = firearm.IsSafetyEngaged();
                if (!st.selectorPrimed)
                {
                    st.lastMode = mode;
                    st.lastSafety = safe;
                    st.selectorPrimed = true;
                }
                else if (mode != st.lastMode || safe != st.lastSafety)
                {
                    st.lastMode = mode;
                    st.lastSafety = safe;
                    Emit(h, 0.10f, 0.008f, 220f);
                    Schedule(h, now + 0.020f, 0.15f, 0.010f, 185f);
                }

                // 5. Hammer / striker cocking & dry-fire
                var xrHand = h == 0 ? Footlong.Input.XRHand.Left : Footlong.Input.XRHand.Right;
                float rawTrig = input != null ? input.GetAxis1D(Footlong.Input.XRKeyCode.Trigger, xrHand) : 0f;
                bool cocked = firearm.IsCocked();
                if (!st.cockPrimed)
                {
                    st.wasCocked = cocked;
                    st.cockPrimed = true;
                }
                else
                {
                    if (!st.wasCocked && cocked && now - st.lastShotTime > 0.18f && rawTrig < 0.25f)
                        Emit(h, 0.13f, 0.010f, 190f);
                    else if (st.wasCocked && !cocked && st.lastShotFrame != Time.frameCount && now - st.lastShotTime > 0.08f)
                        Emit(h, 0.19f, 0.014f, 210f);
                    st.wasCocked = cocked;
                }

                // 6. Localized analog trigger wall & sear reset clicks
                if (s.triggerClicks && !(RecompPsvr2.Available && s.psvr2Triggers) && input != null)
                {
                    if (RecompPsvr2Triggers.Read(firearm, out var g) && !g.blocked && g.live)
                    {
                        float wall = Mathf.Clamp(g.breakRaw * 0.68f, 0.12f, Mathf.Max(0.15f, g.breakRaw - 0.08f));
                        if (!st.trigPrimed)
                        {
                            st.trigOnWall = rawTrig >= wall;
                            st.trigBroke = rawTrig >= g.breakRaw;
                            st.trigPrimed = true;
                        }
                        else if (!st.trigBroke)
                        {
                            if (!st.trigOnWall && rawTrig >= wall)
                            {
                                st.trigOnWall = true;
                                Emit(h, 0.07f, 0.008f, 205f);
                            }
                            else if (st.trigOnWall && rawTrig < wall - 0.06f)
                            {
                                st.trigOnWall = false;
                            }
                            if (rawTrig >= g.breakRaw) st.trigBroke = true;
                        }
                        else if (rawTrig <= g.resetRaw)
                        {
                            st.trigBroke = false;
                            st.trigOnWall = false;
                            if (now - st.lastShotTime > 0.09f)
                                Emit(h, 0.10f, 0.009f, 225f);
                        }
                    }
                    else
                    {
                        st.trigPrimed = false;
                        st.trigOnWall = false;
                        st.trigBroke = false;
                    }
                }
                else
                {
                    st.trigPrimed = false;
                    st.trigOnWall = false;
                    st.trigBroke = false;
                }
            }
        }
    }
}
