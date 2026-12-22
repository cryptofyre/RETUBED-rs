using System;
using System.Reflection;
using Footlong;
using UnityEngine;

namespace PortTest
{
    // Automatic out-of-focus pausing is disabled by default on PC (#583) so desktop focus changes and SteamVR
    // Desktop View / overlay visits do not pause gameplay. Pass -pcvr-focus-pause to opt back in (which also
    // clears Footlong.Pause.PortIgnoreFocusPause). Manual PauseMenu.TogglePause() is unaffected.
    // The OpenXR session state check stays active when TestState is set so -porttest-focuspause keeps working.
    public sealed class RecompFocusPause : MonoBehaviour
    {
        const int Visible = 4, Focused = 5;

        /// <summary>True when -pcvr-focus-pause enables live OpenXR/desktop focus-loss pausing.</summary>
        public static bool EnableRuntimeFocusPause { get; private set; }

        /// <summary>Test seam: the session state instead of the runtime's (null = the runtime's).</summary>
        public static Func<int> TestState;

        /// <summary>True while this class holds a pause.</summary>
        public static bool Holding { get; private set; }

        public static int Pauses { get; private set; }

        static Func<int> runtimeState;
        bool wasFocused;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Install()
        {
            EnableRuntimeFocusPause = Array.IndexOf(Environment.GetCommandLineArgs(), "-pcvr-focus-pause") >= 0;
            if (EnableRuntimeFocusPause)
            {
                try
                {
                    typeof(Pause).GetField("PortIgnoreFocusPause", BindingFlags.Public | BindingFlags.Static)?.SetValue(null, false);
                }
                catch (Exception ex)
                {
                    Debug.Log("[Recomp] focus pause: could not re-enable desktop focus pause: " + ex.Message);
                }
            }
            try
            {
                var t = Type.GetType("PortTest.OpenXR.PortHandTracking, PortTest.OpenXR");
                var p = t?.GetProperty("SessionState", BindingFlags.Public | BindingFlags.Static);
                if (p != null && p.PropertyType == typeof(int)) runtimeState = (Func<int>)Delegate.CreateDelegate(typeof(Func<int>), p.GetGetMethod());
            }
            catch (Exception ex)
            {
                Debug.Log("[Recomp] focus pause: no session state in this player: " + ex.Message);
            }
            var go = new GameObject("Recomp.FocusPause");
            DontDestroyOnLoad(go);
            go.AddComponent<RecompFocusPause>();
        }

        void Update()
        {
            var source = TestState ?? (EnableRuntimeFocusPause ? runtimeState : null);
            if (source == null) return;
            int state = source();
            if (state == Focused)
            {
                wasFocused = true;
                if (Holding)
                {
                    Holding = false;
                    Debug.Log("[Recomp] focus pause: the game has the input again");
                    Pause.UnpauseGame();
                }
            }
            else if (state == Visible && wasFocused && !Holding)
            {
                // only after the game once had the focus: a session passes through VISIBLE while it starts
                Holding = true;
                Pauses++;
                Debug.Log("[Recomp] focus pause: a headset menu has the input (session visible, not focused)");
                Pause.PauseGame();
            }
        }
    }
}
