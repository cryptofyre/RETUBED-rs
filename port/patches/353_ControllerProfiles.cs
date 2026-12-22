// Port-added (port/REPAIRS.md #353, #354) - NOT recovered code: PC controllers other than Meta Touch.
// See port/patches/353_PCVRPlatform_controller_profiles.py and _analysis/work/controllers/NOTES.md for the evidence.
//
// The Quest build only ever sees Meta Touch controllers through OVRInput. On PC the Unity OpenXR plugin creates one
// legacy UnityEngine.XR.InputDevice per hand for the interaction profile the runtime picked; its name is the profile
// feature's ActionMapConfig.localizedName and its features carry the profile's legacy usages. This class
//  * names the profile from that device (Detect),
//  * gives PCVRPlatform a per-profile correction applied between the OpenXR grip pose and #350's OVR constant
//    (identity for Touch: the caller then takes the unchanged #350 path, bit for bit),
//  * reads the controller state for Footlong.Input.GetInput with exactly the usages the recovered method read, and
//    fills the gaps of controllers that lack controls the game needs (Vive wand, Windows MR, Index, KHR simple).
//    For Touch the values are the ones the recovered method produced.
// Overrides: -pcvr-controller-profile <key> (force the profile), -pcvr-controller-offset "<key>=ex,ey,ez,px,py,pz[;...]"
// (Unity axes, left hand, degrees and meters), -pcvr-controller-offsets <file> (default
// <persistentDataPath>/recomp_controller_offsets.json), -pcvr-index-grip hybrid|force|value, -pcvr-vive-pad-delay <s>.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;
using UnityEngine;
using UnityEngine.XR;

namespace Footlong.PortCompat
{
	public static class ControllerProfiles
	{
		public enum Profile
		{
			Unknown,
			Oculus,
			MetaPlus,
			MetaPro,
			Index,
			Vive,
			Wmr,
			HpG2,
			Cosmos,
			Focus3,
			Pico4,
			Simple,
			SteamFrame
		}

		public static readonly string[] Keys = { "unknown", "oculus", "metaplus", "metapro", "index", "vive", "wmr", "hpg2", "cosmos", "focus3", "pico4", "simple", "steamframe" };

		public static string Key(Profile p)
		{
			return Keys[(int)p];
		}

		public static bool TryParseKey(string key, out Profile p)
		{
			int i = Array.IndexOf(Keys, (key ?? "").Trim().ToLowerInvariant());
			p = (i < 0) ? Profile.Unknown : (Profile)i;
			return i >= 0;
		}

		private static string Arg(string name)
		{
			string[] args = Environment.GetCommandLineArgs();
			for (int i = 0; i < args.Length - 1; i++)
			{
				if (args[i] == name)
				{
					return args[i + 1];
				}
			}
			return null;
		}

		// ---------------------------------------------------------------- detection

		/// <summary>The profile of a legacy XR device of the Unity OpenXR plugin: InputDevice.name is the profile
		/// feature's ActionMapConfig.localizedName (com.unity.xr.openxr 1.16.1, Runtime/Features/Interactions, and the
		/// kit's PortOpenXRProfiles for Cosmos / Focus 3 / Pico).</summary>
		/// <summary>When true (set by RecompSenseThumb when the OpenXR system name identifies Steam Frame / Deckard / Roy),
		/// controllers emulated as Oculus Touch are promoted to Profile.SteamFrame unless a profile was forced on the CLI.</summary>
		public static bool AutoSteamFrame { get; set; }

		public static Profile Detect(string name, string manufacturer)
		{
			if (ForcedProfile.HasValue)
			{
				return ForcedProfile.Value;
			}
			string n = (name ?? "").ToLowerInvariant();
			if (n.Length == 0)
			{
				return Profile.Unknown;
			}
			if (n.Contains("touch plus"))
			{
				return AutoSteamFrame ? Profile.SteamFrame : Profile.MetaPlus;
			}
			if (n.Contains("touch pro") || n.Contains("pro touch"))
			{
				return AutoSteamFrame ? Profile.SteamFrame : Profile.MetaPro;
			}
			if (n.Contains("oculus touch") || n.Contains("touch controller"))
			{
				return AutoSteamFrame ? Profile.SteamFrame : Profile.Oculus;
			}
			if (n.Contains("index controller"))
			{
				return Profile.Index;
			}
			if (n.Contains("steam frame") || n.Contains("frame controller") || n.Contains("deckard") || n.Contains("roy"))
			{
				return Profile.SteamFrame;
			}
			if (n.Contains("cosmos"))
			{
				return Profile.Cosmos;
			}
			if (n.Contains("focus 3") || n.Contains("focus3"))
			{
				return Profile.Focus3;
			}
			if (n.Contains("pico"))
			{
				return Profile.Pico4;
			}
			if (n.Contains("htc vive controller") || n.Contains("vive controller"))
			{
				return Profile.Vive;
			}
			if (n.Contains("reverb") || n.Contains("hp mixed reality"))
			{
				return Profile.HpG2;
			}
			if (n.Contains("windows mr") || n.Contains("motion controller"))
			{
				return Profile.Wmr;
			}
			if (n.Contains("simple controller"))
			{
				return Profile.Simple;
			}
			return Profile.Unknown;
		}

		private static Profile? forcedProfile;

		private static bool forcedRead;

		private static Profile? ForcedProfile
		{
			get
			{
				if (!forcedRead)
				{
					forcedRead = true;
					string f = Arg("-pcvr-controller-profile");
					if (f != null && TryParseKey(f, out Profile p))
					{
						forcedProfile = p;
					}
				}
				return forcedProfile;
			}
		}

		private static string lastName;

		private static Profile lastProfile;

		/// <summary>Profile of the device last seen at either hand (cached per device name).</summary>
		public static Profile Current { get; private set; }

		public static Profile DetectCached(string name, string manufacturer)
		{
			if (!ReferenceEquals(name, lastName) && name != lastName)
			{
				lastName = name;
				lastProfile = Detect(name, manufacturer);
				Debug.Log("[ControllerProfiles] controller '" + name + "' (" + manufacturer + ") -> profile " + Key(lastProfile) + CorrectionText(lastProfile));
			}
			Current = lastProfile;
			return lastProfile;
		}

		// InputDevice.name / manufacturer marshal a new string per call: the profile is cached per device (two slots,
		// one per hand) so the per-frame reads allocate nothing
		private static InputDevice cacheDeviceA;

		private static InputDevice cacheDeviceB;

		private static Profile cacheProfileA;

		private static Profile cacheProfileB;

		private static bool cacheValidA;

		private static bool cacheValidB;

		public static Profile ProfileOf(InputDevice device)
		{
			if (cacheValidA && device == cacheDeviceA)
			{
				return Current = cacheProfileA;
			}
			if (cacheValidB && device == cacheDeviceB)
			{
				return Current = cacheProfileB;
			}
			Profile p = DetectCached(device.name, device.manufacturer);
			cacheDeviceB = cacheDeviceA;
			cacheProfileB = cacheProfileA;
			cacheValidB = cacheValidA;
			cacheDeviceA = device;
			cacheProfileA = p;
			cacheValidA = true;
			return p;
		}

		// ---------------------------------------------------------------- pose correction

		public struct Correction
		{
			public Vector3 euler;

			public Vector3 position;

			public bool IsIdentity => euler == Vector3.zero && position == Vector3.zero;
		}

		/// <summary>Built-in table (Unity axes, LEFT hand; the right hand is mirrored). Evidence: NOTES.md section 3,
		/// tools/pose_check.py. Index and Vive wand: SteamVR has no openxr_grip for them and reports its legacy 'grip'
		/// component; measured against the controllers' handles relative to Touch. Steam Frame (Roy): Euler(-17.5, 0, 0)
		/// matches Valve's -17.6 deg CAD handle pitch, and (0, +0.010, +0.028) clears the bulky bumpers for short-magazine reloads
		/// while keeping X = 0 for straight two-handed rifle alignment.</summary>
		public static Correction BuiltIn(Profile p)
		{
			switch (p)
			{
			case Profile.Index:
				return new Correction { euler = new Vector3(-10f, 0f, 0f), position = new Vector3(0f, 0f, 0.020f) };
			case Profile.Vive:
				return new Correction { euler = new Vector3(-9f, 0f, 0f), position = Vector3.zero };
			case Profile.SteamFrame:
				return new Correction { euler = new Vector3(-17.5f, 0f, 0f), position = new Vector3(0f, 0.010f, 0.028f) };
			default:
				return default;
			}
		}

		private static Correction[] table;

		public static string TableSource { get; private set; } = "built-in";

		/// <summary>Test hook: reload the table (after changing the override file or arguments).</summary>
		public static void ReloadTable()
		{
			table = null;
		}

		private static Correction[] Table
		{
			get
			{
				if (table == null)
				{
					Correction[] t = new Correction[Keys.Length];
					for (int i = 0; i < t.Length; i++)
					{
						t[i] = BuiltIn((Profile)i);
					}
					string src = "built-in";
					string file = Arg("-pcvr-controller-offsets");
					if (string.IsNullOrEmpty(file))
					{
						try
						{
							file = Path.Combine(Application.persistentDataPath, "recomp_controller_offsets.json");
						}
						catch (Exception)
						{
							file = null;
						}
					}
					if (!string.IsNullOrEmpty(file) && File.Exists(file))
					{
						try
						{
							int n = ParseFile(File.ReadAllText(file), t);
							src += " + " + file + " (" + n + " profiles)";
						}
						catch (Exception e)
						{
							Debug.LogWarning("[ControllerProfiles] could not read " + file + ": " + e.Message);
						}
					}
					string cmd = Arg("-pcvr-controller-offset");
					if (!string.IsNullOrEmpty(cmd))
					{
						foreach (string part in cmd.Split(';'))
						{
							int eq = part.IndexOf('=');
							if (eq > 0 && TryParseKey(part.Substring(0, eq), out Profile p))
							{
								float[] v = Floats(part.Substring(eq + 1));
								if (v.Length == 6)
								{
									t[(int)p] = new Correction { euler = new Vector3(v[0], v[1], v[2]), position = new Vector3(v[3], v[4], v[5]) };
									src += " + -pcvr-controller-offset " + Key(p);
									continue;
								}
							}
							Debug.LogWarning("[ControllerProfiles] -pcvr-controller-offset: cannot read '" + part + "' (want key=ex,ey,ez,px,py,pz)");
						}
					}
					TableSource = src;
					table = t;
				}
				return table;
			}
		}

		private static float[] Floats(string s)
		{
			List<float> r = new List<float>();
			foreach (string x in s.Split(','))
			{
				if (float.TryParse(x.Trim(), NumberStyles.Float, CultureInfo.InvariantCulture, out float f))
				{
					r.Add(f);
				}
			}
			return r.ToArray();
		}

		private static readonly Regex ProfileRx = new Regex("\"(\\w+)\"\\s*:\\s*\\{([^{}]*)\\}");

		private static readonly Regex EulerRx = new Regex("\"euler\"\\s*:\\s*\\[([^\\]]*)\\]");

		private static readonly Regex PositionRx = new Regex("\"position\"\\s*:\\s*\\[([^\\]]*)\\]");

		/// <summary>{"profiles": {"index": {"euler": [x, y, z], "position": [x, y, z]}, ...}}: only the listed profiles
		/// change; a profile without "euler" or "position" keeps that part.</summary>
		public static int ParseFile(string json, Correction[] t)
		{
			int n = 0;
			foreach (Match m in ProfileRx.Matches(json))
			{
				if (!TryParseKey(m.Groups[1].Value, out Profile p))
				{
					continue;
				}
				Correction c = t[(int)p];
				Match e = EulerRx.Match(m.Groups[2].Value);
				if (e.Success)
				{
					float[] v = Floats(e.Groups[1].Value);
					if (v.Length == 3)
					{
						c.euler = new Vector3(v[0], v[1], v[2]);
					}
				}
				Match q = PositionRx.Match(m.Groups[2].Value);
				if (q.Success)
				{
					float[] v = Floats(q.Groups[1].Value);
					if (v.Length == 3)
					{
						c.position = new Vector3(v[0], v[1], v[2]);
					}
				}
				t[(int)p] = c;
				n++;
			}
			return n;
		}

		public static Correction GetCorrection(Profile p)
		{
			return Table[(int)p];
		}

		private static string CorrectionText(Profile p)
		{
			Correction c = GetCorrection(p);
			return c.IsIdentity ? ", pose correction none (" + TableSource + ")" : (", pose correction euler " + c.euler.ToString("F2") + " position " + c.position.ToString("F4") + " (" + TableSource + ")");
		}

		/// <summary>The correction for this hand (right hand mirrored: x position, y and z Euler negated), false for
		/// identity - the caller then keeps the unchanged path.</summary>
		public static bool TryGetPoseCorrection(Profile p, global::Footlong.Input.XRHand hand, out Vector3 position, out Quaternion rotation)
		{
			Correction c = GetCorrection(p);
			if (c.IsIdentity)
			{
				position = Vector3.zero;
				rotation = Quaternion.identity;
				return false;
			}
			if (hand == global::Footlong.Input.XRHand.Right)
			{
				position = new Vector3(0f - c.position.x, c.position.y, c.position.z);
				rotation = Quaternion.Euler(c.euler.x, 0f - c.euler.y, 0f - c.euler.z);
			}
			else
			{
				position = c.position;
				rotation = Quaternion.Euler(c.euler);
			}
			return true;
		}

		public static bool TryGetPoseCorrection(InputDevice device, global::Footlong.Input.XRHand hand, out Vector3 position, out Quaternion rotation)
		{
			Profile p = device.isValid ? ProfileOf(device) : (TestSource != null ? TestProfile(hand) : Profile.Unknown);
			return TryGetPoseCorrection(p, hand, out position, out rotation);
		}

		// ---------------------------------------------------------------- controller state

		/// <summary>Where GetInput reads a hand's usages from: the XR device, or (test hook) a fake.</summary>
		public abstract class Source
		{
			public abstract string Name { get; }

			public abstract string Manufacturer { get; }

			public abstract bool TryGetBool(string usage, out bool value);

			public abstract bool TryGetFloat(string usage, out float value);

			public abstract bool TryGetVector2(string usage, out Vector2 value);

			public virtual bool TryGetVector3(string usage, out Vector3 value)
			{
				value = default;
				return false;
			}
		}

		private sealed class DeviceSource : Source
		{
			public InputDevice device;

			public override string Name => device.name;

			public override string Manufacturer => device.manufacturer;

			public override bool TryGetBool(string usage, out bool value)
			{
				return device.TryGetFeatureValue(new InputFeatureUsage<bool>(usage), out value);
			}

			public override bool TryGetFloat(string usage, out float value)
			{
				return device.TryGetFeatureValue(new InputFeatureUsage<float>(usage), out value);
			}

			public override bool TryGetVector2(string usage, out Vector2 value)
			{
				return device.TryGetFeatureValue(new InputFeatureUsage<Vector2>(usage), out value);
			}

			public override bool TryGetVector3(string usage, out Vector3 value)
			{
				return device.TryGetFeatureValue(new InputFeatureUsage<Vector3>(usage), out value);
			}
		}

		/// <summary>A fake device for tests: usages present in the dictionaries exist, others do not (like a profile
		/// that lacks them).</summary>
		public sealed class FakeSource : Source
		{
			public string name = "";

			public string manufacturer = "";

			public readonly Dictionary<string, bool> bools = new Dictionary<string, bool>();

			public readonly Dictionary<string, float> floats = new Dictionary<string, float>();

			public readonly Dictionary<string, Vector2> vectors = new Dictionary<string, Vector2>();

			public readonly Dictionary<string, Vector3> vectors3 = new Dictionary<string, Vector3>();

			public override string Name => name;

			public override string Manufacturer => manufacturer;

			public override bool TryGetBool(string usage, out bool value)
			{
				return bools.TryGetValue(usage, out value);
			}

			public override bool TryGetFloat(string usage, out float value)
			{
				return floats.TryGetValue(usage, out value);
			}

			public override bool TryGetVector2(string usage, out Vector2 value)
			{
				return vectors.TryGetValue(usage, out value);
			}

			public override bool TryGetVector3(string usage, out Vector3 value)
			{
				return vectors3.TryGetValue(usage, out value);
			}
		}

		/// <summary>Test hook (port/unity_test_kit ControllerProfilesProbe): when set and returning a source for a
		/// hand, GetInput reads that hand from it instead of the XR device.</summary>
		public static Func<global::Footlong.Input.XRHand, Source> TestSource;

		private static Profile TestProfile(global::Footlong.Input.XRHand hand)
		{
			Source s = TestSource?.Invoke(hand);
			return (s == null) ? Profile.Unknown : DetectCached(s.Name, s.Manufacturer);
		}

		/// <summary>One hand's values as Footlong.Input stores them.</summary>
		public struct HandValues
		{
			public Vector2 stick;

			public float trigger;

			public float grip;

			public bool primary;

			public bool secondary;

			public bool stickClick;

			public bool menu;

			public bool primaryTouch;

			public bool secondaryTouch;

			public bool triggerTouch;

			public bool thumbrestTouch;
		}

		private struct HandState
		{
			public bool indexEngaged;

			public bool indexForceHeld;

			public bool indexMenu;

			public bool padPrevClick;

			public int padRegion;

			public float padTouchTime;
		}

		private static HandState stateLeft;

		private static HandState stateRight;

		private static readonly DeviceSource deviceLeft = new DeviceSource();

		private static readonly DeviceSource deviceRight = new DeviceSource();

		/// <summary>Profile last read per hand (for the probe and the log).</summary>
		public static Profile LeftProfile { get; private set; }

		public static Profile RightProfile { get; private set; }

		/// <summary>Footlong.Input.GetInput (#354): the recovered method's reads - device [0] at each hand node, the same
		/// usages in the same order, MenuButton from the left device only, fields untouched when a hand has no device -
		/// followed by the per-profile gap filling (none for Touch).</summary>
		public static void ReadInput(global::Footlong.Input input, List<InputDevice> leftHandDevices, List<InputDevice> rightHandDevices)
		{
			InputDevices.GetDevicesAtXRNode(XRNode.LeftHand, leftHandDevices);
			InputDevices.GetDevicesAtXRNode(XRNode.RightHand, rightHandDevices);
			Source left = TestSource?.Invoke(global::Footlong.Input.XRHand.Left);
			if (left == null && leftHandDevices.Count >= 1)
			{
				deviceLeft.device = leftHandDevices[0];
				left = deviceLeft;
			}
			Source right = TestSource?.Invoke(global::Footlong.Input.XRHand.Right);
			if (right == null && rightHandDevices.Count >= 1)
			{
				deviceRight.device = rightHandDevices[0];
				right = deviceRight;
			}
			if (left != null)
			{
				Profile p = (left == deviceLeft) ? ProfileOf(deviceLeft.device) : DetectCached(left.Name, left.Manufacturer);
				LeftProfile = p;
				HandValues v = Read(left);
				FillGaps(p, global::Footlong.Input.XRHand.Left, left, ref v, ref stateLeft);
				input.leftStick_raw = v.stick;
				input.leftTrigger_raw = v.trigger;
				input.leftGrip_raw = v.grip;
				input.leftPrimaryButton_raw = v.primary;
				input.leftSecondaryButton_raw = v.secondary;
				input.leftStickButton_raw = v.stickClick;
				input.menuButton_raw = v.menu;
				input.leftPrimaryTouch_raw = v.primaryTouch;
				input.leftSecondaryTouch_raw = v.secondaryTouch;
				input.leftTriggerTouch_raw = v.triggerTouch;
				input.leftThumbrestTouch_raw = v.thumbrestTouch;
			}
			if (right != null)
			{
				Profile p = (right == deviceRight) ? ProfileOf(deviceRight.device) : DetectCached(right.Name, right.Manufacturer);
				RightProfile = p;
				HandValues v = Read(right);
				FillGaps(p, global::Footlong.Input.XRHand.Right, right, ref v, ref stateRight);
				input.rightStick_raw = v.stick;
				input.rightTrigger_raw = v.trigger;
				input.rightGrip_raw = v.grip;
				input.rightPrimaryButton_raw = v.primary;
				input.rightSecondaryButton_raw = v.secondary;
				input.rightStickButton_raw = v.stickClick;
				input.rightPrimaryTouch_raw = v.primaryTouch;
				input.rightSecondaryTouch_raw = v.secondaryTouch;
				input.rightTriggerTouch_raw = v.triggerTouch;
				input.rightThumbrestTouch_raw = v.thumbrestTouch;
				// the game's menu is the left controller's; profiles without a usable left menu take it from either hand
				if (MenuFromEitherHand(p) && v.menu)
				{
					input.menuButton_raw = true;
				}
			}
		}

		/// <summary>The recovered reads (TryGetFeatureValue leaves the default when a usage is missing).</summary>
		public static HandValues Read(Source s)
		{
			HandValues v = default;
			s.TryGetVector2("Primary2DAxis", out v.stick);
			s.TryGetFloat("Trigger", out v.trigger);
			s.TryGetFloat("Grip", out v.grip);
			s.TryGetBool("PrimaryButton", out v.primary);
			s.TryGetBool("SecondaryButton", out v.secondary);
			s.TryGetBool("Primary2DAxisClick", out v.stickClick);
			s.TryGetBool("MenuButton", out v.menu);
			s.TryGetBool("PrimaryTouch", out v.primaryTouch);
			s.TryGetBool("SecondaryTouch", out v.secondaryTouch);
			s.TryGetBool("TriggerTouch", out v.triggerTouch);
			s.TryGetBool("ThumbrestTouch", out v.thumbrestTouch);
			return v;
		}

		private static bool MenuFromEitherHand(Profile p)
		{
			return p == Profile.Vive || p == Profile.Wmr || p == Profile.Simple || p == Profile.SteamFrame;
		}

		// tunables (command line)
		private static float? indexGrabForce;

		public static float IndexGrabForce => indexGrabForce ?? (indexGrabForce = ArgFloat("-pcvr-index-grab-force", 0.15f)).Value;

		private static float? indexReleaseForce;

		public static float IndexReleaseForce => indexReleaseForce ?? (indexReleaseForce = ArgFloat("-pcvr-index-release-force", 0.05f)).Value;

		private static float? indexThrowSpeed;

		/// <summary>m/s; 0 = no throw release.</summary>
		public static float IndexThrowSpeed => indexThrowSpeed ?? (indexThrowSpeed = ArgFloat("-pcvr-index-throw-speed", 1f)).Value;

		private static float? indexReleaseValue;

		public static float IndexReleaseValue => indexReleaseValue ?? (indexReleaseValue = ArgFloat("-pcvr-index-release", 0.35f)).Value;

		private static string indexGripMode;

		public static string IndexGripMode => indexGripMode ?? (indexGripMode = (Arg("-pcvr-index-grip") ?? "value").ToLowerInvariant());

		private static float? vivePadDelay;

		public static float VivePadDelay => vivePadDelay ?? (vivePadDelay = ArgFloat("-pcvr-vive-pad-delay", 0.2f)).Value;

		private static float ArgFloat(string name, float def)
		{
			string a = Arg(name);
			return (a != null && float.TryParse(a, NumberStyles.Float, CultureInfo.InvariantCulture, out float f)) ? f : def;
		}

		/// <summary>Test hook: the frame time the trackpad delay uses (the probe steps it deterministically).</summary>
		public static Func<float> DeltaTime;

		/// <summary>Trackpad click region, latched at press: 0 center / sides, 1 up, 2 down.</summary>
		public static int PadRegion(Vector2 pad)
		{
			if (pad.magnitude < 0.5f)
			{
				return 0;
			}
			if (pad.y >= Mathf.Abs(pad.x))
			{
				return 1;
			}
			if (0f - pad.y >= Mathf.Abs(pad.x))
			{
				return 2;
			}
			return 0;
		}

		private static void FillGaps(Profile p, global::Footlong.Input.XRHand hand, Source s, ref HandValues v, ref HandState st)
		{
			switch (p)
			{
			case Profile.Oculus:
			case Profile.MetaPlus:
			case Profile.MetaPro:
				return;   // the profile the game was written for: unchanged
			case Profile.Index:
				IndexGrip(s, ref v, ref st);
				if (hand == global::Footlong.Input.XRHand.Left && s.TryGetFloat("Secondary2DAxisForce", out float padForce))
				{
					// the left system button (MenuButton) is SteamVR's dashboard button: the game's menu = squeeze the left trackpad
					if (padForce >= 0.6f)
					{
						st.indexMenu = true;
					}
					else if (padForce < 0.3f)
					{
						st.indexMenu = false;
					}
					v.menu |= st.indexMenu;
				}
				break;
			case Profile.Vive:
				VivePad(s, ref v, ref st);
				break;
			case Profile.Wmr:
				WmrPad(s, ref v, ref st);
				break;
			case Profile.Simple:
				// select (Unity: PrimaryButton) is the only button: it is the trigger (fire / UI); no grab, no stick
				v.trigger = v.primary ? 1f : 0f;
				v.primary = false;
				break;
			case Profile.SteamFrame:
				// Valve's SteamFrameControllerProfile exposes PrimaryButtonTouch / SecondaryButtonTouch while
				// PortSteamFrameProfile exposes Unity's legacy PrimaryTouch / SecondaryTouch.
				if (!s.TryGetBool("PrimaryTouch", out bool _) && s.TryGetBool("PrimaryButtonTouch", out bool sfPrimaryTouch))
				{
					v.primaryTouch |= sfPrimaryTouch;
				}
				if (!s.TryGetBool("SecondaryTouch", out bool _) && s.TryGetBool("SecondaryButtonTouch", out bool sfSecondaryTouch))
				{
					v.secondaryTouch |= sfSecondaryTouch;
				}
				break;
			}
			SynthesizeTouch(s, ref v);
		}

		/// <summary>Controllers without capacitive sensors: a touch usage the device does not have follows its click
		/// (StickyShoe's reach and the finger animation then behave as on Touch when the button is pressed).</summary>
		private static void SynthesizeTouch(Source s, ref HandValues v)
		{
			if (!s.TryGetBool("PrimaryTouch", out bool _))
			{
				v.primaryTouch |= v.primary;
			}
			if (!s.TryGetBool("SecondaryTouch", out bool _))
			{
				v.secondaryTouch |= v.secondary;
			}
			if (!s.TryGetBool("TriggerTouch", out bool _))
			{
				v.triggerTouch |= v.trigger > 0.01f;
			}
		}

		/// <summary>Index: squeeze/value is the capacitive reading of the fingers on the handle (it reaches 1 by just
		/// holding the controller), so grabbing on it alone grabs everything touched; squeeze/force is the pressure.
		/// Default "value" (the raw squeeze value against the game's own grip threshold, from 0.2.14). "hybrid" follows the "Grab" input mode Valve ships in SteamVR's binding editor (a grab made by force
		/// is kept by the capacitive reading, because people relax their squeeze right after picking something up):
		///  - grab: the force passes IndexGrabForce (0.15; Valve's default is 0.10);
		///  - hold: for as long as the hand is on the handle (value at or above IndexReleaseValue 0.35 - Valve's 0.65
		///    lets go sooner - or any force at or above IndexReleaseForce 0.05). No single finger, and not the trigger
		///    finger, is needed to keep the item;
		///  - release: the hand opens (value and force both below those), or - a throw - the squeeze is let go
		///    (force falls below IndexReleaseForce) while the controller moves faster than IndexThrowSpeed (1 m/s,
		///    Valve's default): the force falls at once, the capacitive reading lags.
		/// "force": grip = force; "value": the raw value.</summary>
		private static void IndexGrip(Source s, ref HandValues v, ref HandState st)
		{
			if (!s.TryGetFloat("GripForce", out float force) || IndexGripMode == "value")
			{
				return;
			}
			if (IndexGripMode == "force")
			{
				v.grip = force;
				return;
			}
			bool wasForceHeld = st.indexForceHeld;
			if (force >= IndexGrabForce)
			{
				st.indexEngaged = true;
				st.indexForceHeld = true;
			}
			else if (force < IndexReleaseForce)
			{
				st.indexForceHeld = false;
				if (v.grip < IndexReleaseValue)
				{
					st.indexEngaged = false;   // the hand is open
				}
				else if (st.indexEngaged && wasForceHeld && 0f < IndexThrowSpeed && s.TryGetVector3("DeviceVelocity", out Vector3 velocity) && velocity.magnitude > IndexThrowSpeed)
				{
					st.indexEngaged = false;   // the squeeze was let go in a swing: a throw
				}
			}
			v.grip = st.indexEngaged ? Mathf.Max(v.grip, 0.51f) : Mathf.Min(v.grip, 0.49f);
		}

		/// <summary>Vive wand (no thumbstick, no A/B): the trackpad. Pressed: down = Primary, up = Secondary, center or
		/// sides = stick click (region latched at the press); the stick reads 0 while pressed. Touched (not pressed)
		/// for VivePadDelay seconds: the touch position is the stick (a quick press never moves / turns / jumps).</summary>
		private static void VivePad(Source s, ref HandValues v, ref HandState st)
		{
			Vector2 pad = v.stick;
			bool click = v.stickClick;
			s.TryGetBool("Primary2DAxisTouch", out bool touch);
			if (click && !st.padPrevClick)
			{
				st.padRegion = PadRegion(pad);
			}
			st.padPrevClick = click;
			v.primary |= click && st.padRegion == 2;
			v.secondary |= click && st.padRegion == 1;
			v.stickClick = click && st.padRegion == 0;
			if (touch && !click)
			{
				st.padTouchTime += (DeltaTime != null) ? DeltaTime() : Time.unscaledDeltaTime;
			}
			else
			{
				st.padTouchTime = 0f;
			}
			v.stick = (touch && !click && st.padTouchTime >= VivePadDelay) ? pad : Vector2.zero;
		}

		/// <summary>Windows MR (thumbstick and trackpad, no A/B): trackpad press, upper half = Secondary, lower half =
		/// Primary (latched at the press). The thumbstick stays the stick.</summary>
		private static void WmrPad(Source s, ref HandValues v, ref HandState st)
		{
			if (!s.TryGetBool("Secondary2DAxisClick", out bool click))
			{
				return;
			}
			s.TryGetVector2("Secondary2DAxis", out Vector2 pad);
			if (click && !st.padPrevClick)
			{
				st.padRegion = (pad.y >= 0f) ? 1 : 2;
			}
			st.padPrevClick = click;
			v.primary |= click && st.padRegion == 2;
			v.secondary |= click && st.padRegion == 1;
		}

		/// <summary>Test hook: forget the per-hand latches (between probe cases).</summary>
		public static void ResetState()
		{
			stateLeft = default;
			stateRight = default;
			lastName = null;
			cacheValidA = false;
			cacheValidB = false;
		}
	}
}
