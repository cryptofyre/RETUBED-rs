using System;
using System.Reflection;
using UnityEngine;

namespace PortTest
{
    // The game's FMOD banks are encrypted: their sample data cannot be decoded without the key. FMOD Unity applies
    // Settings.EncryptionKey when RuntimeManager initializes; the project's FMOD settings carry no key (it must not be
    // committed or written anywhere), so in the game boot path the banks' metadata loaded (unencrypted) but every
    // event's sample data failed (vr2-vr4: events started, 0 channels, total silence). The test tools pass the key
    // in the PORTTEST_FMOD_KEY environment variable (child process only, tools/fmod_key.py); it is set in memory on
    // the settings object before anything touches FMOD. Never logged.
    // Also configures PC FMOD DSP buffer size (1024x4) and channel headroom (64 real / 256 virtual) before FMOD
    // initializes so wireless VR audio / physics bursts do not crackle, pop, or starve voices.
    public static class FmodKeyBoot
    {
        const int PcDspBufferLength = 1024;
        const int PcDspBufferCount = 4;
        const int PcRealChannels = 64;
        const int PcVirtualChannels = 256;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.SubsystemRegistration)]
        static void Apply()
        {
            ApplyPcAudioHeadroom();

            string key = Environment.GetEnvironmentVariable("PORTTEST_FMOD_KEY");
            if (string.IsNullOrEmpty(key))
            {
                Debug.LogWarning("[PortTest] FMOD: no PORTTEST_FMOD_KEY - the game's encrypted bank sample data will not play (start the player with tools/run_boot.py)");
                return;
            }
            FMODUnity.Settings.Instance.EncryptionKey = key;
            // every failing FMOD call reported to the log (RuntimeManager.ERROR_CALLBACK) - works with the release DLL
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "-porttest-fmod-errors") >= 0)
                FMODUnity.Settings.Instance.EnableErrorCallback = true;
            Debug.Log("[PortTest] FMOD: bank key set from the environment (" + key.Length + " characters)");
        }

        static void ApplyPcAudioHeadroom()
        {
            try
            {
                const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
                var settings = FMODUnity.Settings.Instance;
                if (settings == null) return;
                var st = settings.GetType();
                bool changed = false;

                object defaultPlat = st.GetField("DefaultPlatform", Any)?.GetValue(settings);
                changed |= SetPlatformAudio(defaultPlat);

                object currentPlat = st.GetProperty("CurrentPlatform", Any)?.GetValue(settings)
                    ?? st.GetField("CurrentPlatform", Any)?.GetValue(settings);
                if (currentPlat != null && !ReferenceEquals(currentPlat, defaultPlat))
                    changed |= SetPlatformAudio(currentPlat);

                if (changed)
                    Debug.Log($"[PortTest] FMOD: PC audio buffer {PcDspBufferLength}x{PcDspBufferCount}, channels {PcRealChannels}/{PcVirtualChannels}");
            }
            catch (Exception ex)
            {
                Debug.LogWarning("[PortTest] FMOD: could not apply PC audio headroom: " + ex.Message);
            }
        }

        static bool SetPlatformAudio(object platform)
        {
            if (platform == null) return false;
            const BindingFlags Inst = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;
            object props = platform.GetType().GetField("Properties", Inst)?.GetValue(platform);
            if (props == null) return false;
            bool ok = false;
            ok |= SetPropertyInt(props, "DSPBufferLength", PcDspBufferLength, onlyIfHigherOrUnset: true);
            ok |= SetPropertyInt(props, "DSPBufferCount", PcDspBufferCount, onlyIfHigherOrUnset: true);
            ok |= SetPropertyInt(props, "RealChannelCount", PcRealChannels, onlyIfHigherOrUnset: true);
            ok |= SetPropertyInt(props, "VirtualChannelCount", PcVirtualChannels, onlyIfHigherOrUnset: true);
            return ok;
        }

        static bool SetPropertyInt(object props, string fieldName, int value, bool onlyIfHigherOrUnset)
        {
            const BindingFlags Inst = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;
            var fi = props.GetType().GetField(fieldName, Inst);
            if (fi == null) return false;
            object prop = fi.GetValue(props);
            if (prop == null) return false;
            var pt = prop.GetType();
            var valueField = pt.GetField("Value", Inst);
            var hasValueField = pt.GetField("HasValue", Inst);
            if (valueField == null || hasValueField == null) return false;
            bool hasVal = hasValueField.GetValue(prop) is bool hv && hv;
            int cur = valueField.GetValue(prop) is int cv ? cv : 0;
            if (onlyIfHigherOrUnset && hasVal && cur >= value) return false;
            valueField.SetValue(prop, value);
            hasValueField.SetValue(prop, true);
            return true;
        }
    }
}
