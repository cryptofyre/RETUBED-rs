using System;
using System.Collections;
using Footlong.PortCompat;
using UnityEngine;

namespace PortTest
{
    // -porttest-weaponvfx: verifies PC firearm smoke/sparks (RecompWeaponVfx) and raycast bounce muzzle lighting
    // (RecompMuzzleLighting) end-to-end with synthetic test targets and casings.
    // Logs "[PortTest] weaponvfx: PASS|FAIL <check> | <detail>" and "[PortTest] weaponvfx: N passed, M failed".
    public sealed class RecompWeaponVfxProbe : MonoBehaviour
    {
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-weaponvfx") < 0) return;
            var go = new GameObject("PortTest.WeaponVfxProbe");
            DontDestroyOnLoad(go);
            go.AddComponent<RecompWeaponVfxProbe>();
        }

        int passed, failed;

        void Check(string name, bool ok, string detail)
        {
            if (ok) passed++;
            else failed++;
            Debug.Log($"[PortTest] weaponvfx: {(ok ? "PASS" : "FAIL")} {name} | {detail}");
        }

        static IEnumerator Frames(int count)
        {
            for (int i = 0; i < count; i++)
                yield return null;
        }

        IEnumerator Start()
        {
            int savedVfx = RecompSettings.Current.weaponVfxMode;
            int savedLight = RecompSettings.Current.muzzleLightingMode;
            bool savedVfxOverride = RecompWeaponVfx.TestOverrideAutomated;
            bool savedLightOverride = RecompMuzzleLighting.TestOverrideAutomated;

            GameObject casingGo = null;
            GameObject wallGo = null;
            GameObject floorGo = null;

            yield return Frames(2);

            try
            {
                RecompWeaponVfx.TestOverrideAutomated = true;
                RecompMuzzleLighting.TestOverrideAutomated = true;
                Vector3 origin = new Vector3(0f, 60f, 0f);

                // ---- 1. RecompWeaponVfx: sparks + barrel smoke + casing contrail
                RecompSettings.Current.weaponVfxMode = 1;
                RecompWeaponVfx.ResetStats();
                RecompWeaponVfx.NotifyTestShot(origin, Vector3.forward, origin - Vector3.forward * 0.15f, 0.5f);

                casingGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                casingGo.name = "Round_Test_Casing";
                casingGo.transform.position = origin + Vector3.right * 0.05f;
                casingGo.transform.localScale = new Vector3(0.015f, 0.015f, 0.03f);
                var casingRb = casingGo.AddComponent<Rigidbody>();
                casingRb.mass = 0.02f;
                casingRb.useGravity = true;
                casingRb.isKinematic = false;
                casingRb.linearVelocity = new Vector3(1.5f, 0.8f, 0f);
                RecompWeaponVfx.TrackTestCasing(casingRb);

                yield return Frames(15);

                Check("weapon vfx Standard emits sparks, starts casing trail, and emits smoke",
                    RecompWeaponVfx.TotalSparksEmitted > 0
                    && RecompWeaponVfx.TotalTrailsStarted > 0
                    && RecompWeaponVfx.TotalSmokeEmitted > 0,
                    $"sparks {RecompWeaponVfx.TotalSparksEmitted}, trails {RecompWeaponVfx.TotalTrailsStarted}, activeTrails {RecompWeaponVfx.ActiveTrailCount}, smoke {RecompWeaponVfx.TotalSmokeEmitted}, activeCasings {RecompWeaponVfx.ActiveCasingCount}, hotGuns {RecompWeaponVfx.ActiveHotGunCount}");

                // ---- 2. RecompWeaponVfx: Off emits nothing
                RecompSettings.Current.weaponVfxMode = 0;
                yield return Frames(2);
                RecompWeaponVfx.ResetStats();
                RecompWeaponVfx.NotifyTestShot(origin, Vector3.forward, origin - Vector3.forward * 0.15f, 0.5f);
                yield return Frames(4);

                Check("weapon vfx Off emits zero particles and zero trails",
                    RecompWeaponVfx.TotalSparksEmitted == 0
                    && RecompWeaponVfx.TotalSmokeEmitted == 0
                    && RecompWeaponVfx.TotalTrailsStarted == 0
                    && RecompWeaponVfx.ActiveTrailCount == 0,
                    $"sparks {RecompWeaponVfx.TotalSparksEmitted}, smoke {RecompWeaponVfx.TotalSmokeEmitted}, trails {RecompWeaponVfx.TotalTrailsStarted}, activeTrails {RecompWeaponVfx.ActiveTrailCount}");

                // ---- 3. RecompMuzzleLighting: small caliber fill + bounce VPLs + decay
                wallGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                wallGo.name = "PortTest.BounceWall";
                wallGo.transform.position = origin + Vector3.forward * 2.0f;
                wallGo.transform.localScale = new Vector3(4f, 4f, 0.2f);

                floorGo = GameObject.CreatePrimitive(PrimitiveType.Cube);
                floorGo.name = "PortTest.BounceFloor";
                floorGo.transform.position = origin + Vector3.down * 1.2f + Vector3.forward * 1.0f;
                floorGo.transform.localScale = new Vector3(5f, 0.2f, 5f);

                Physics.SyncTransforms();

                RecompSettings.Current.muzzleLightingMode = 1;
                RecompMuzzleLighting.ResetStats();
                RecompMuzzleLighting.TriggerTestFlash(origin, Vector3.forward, origin - Vector3.forward * 0.15f, -0.13f, 0.7f, isPlayerGun: true);

                if (PortMuzzleLight.Off)
                {
                    Check("muzzle lighting honors -no-muzzle-flash",
                        RecompMuzzleLighting.ActiveLightCount == 0 && RecompMuzzleLighting.TotalFlashesTriggered == 0,
                        $"active {RecompMuzzleLighting.ActiveLightCount}, flashes {RecompMuzzleLighting.TotalFlashesTriggered}");
                }
                else
                {
                    Check("muzzle lighting small caliber (-0.13) activates lights and bounce VPLs",
                        RecompMuzzleLighting.ActiveLightCount > 0 && RecompMuzzleLighting.LastBounceCount >= 1,
                        $"active {RecompMuzzleLighting.ActiveLightCount}, bounces {RecompMuzzleLighting.LastBounceCount}");

                    float waitEnd = Time.realtimeSinceStartup + 0.35f;
                    while (Time.realtimeSinceStartup < waitEnd) yield return null;

                    Check("muzzle lighting decays back to zero active lights",
                        RecompMuzzleLighting.ActiveLightCount == 0,
                        $"active {RecompMuzzleLighting.ActiveLightCount}");

                    RecompMuzzleLighting.ResetStats();
                    RecompMuzzleLighting.TriggerTestFlash(origin, Vector3.forward, origin - Vector3.forward * 0.15f, 0.46f, 7.2f, isPlayerGun: true);
                    Check("muzzle lighting .357 (0.46) triggers bounce VPLs",
                        RecompMuzzleLighting.ActiveLightCount > 0 && RecompMuzzleLighting.LastBounceCount >= 1,
                        $"active {RecompMuzzleLighting.ActiveLightCount}, bounces {RecompMuzzleLighting.LastBounceCount}");
                }

                // ---- 4. RecompMuzzleLighting: Off keeps active lights at 0
                RecompSettings.Current.muzzleLightingMode = 0;
                yield return Frames(2);
                RecompMuzzleLighting.ResetStats();
                RecompMuzzleLighting.TriggerTestFlash(origin, Vector3.forward, origin - Vector3.forward * 0.15f, 0.46f, 7.2f, isPlayerGun: true);
                yield return Frames(2);

                Check("muzzle lighting Off leaves zero active lights",
                    RecompMuzzleLighting.ActiveLightCount == 0 && RecompMuzzleLighting.TotalFlashesTriggered == 0,
                    $"active {RecompMuzzleLighting.ActiveLightCount}, flashes {RecompMuzzleLighting.TotalFlashesTriggered}");
            }
            finally
            {
                if (casingGo != null) Destroy(casingGo);
                if (wallGo != null) Destroy(wallGo);
                if (floorGo != null) Destroy(floorGo);
                RecompSettings.Current.weaponVfxMode = savedVfx;
                RecompSettings.Current.muzzleLightingMode = savedLight;
                RecompWeaponVfx.TestOverrideAutomated = savedVfxOverride;
                RecompMuzzleLighting.TestOverrideAutomated = savedLightOverride;
            }

            Debug.Log($"[PortTest] weaponvfx: {passed} passed, {failed} failed");
        }
    }
}
