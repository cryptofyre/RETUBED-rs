# Controllers

RETUBED has built-in profiles for the controllers below. Hand position and angle were checked against the controllers' 3D models. Only Touch was tested in hand.

Back to the [front page](../README.md).

| Controllers | Status |
|---|---|
| Meta Quest Touch (Quest 2, Rift S, Quest 3 Touch Plus, Touch Pro) | As on Quest. |
| Valve Index | Supported with finger tracking. |
| HTC Vive wands | Supported. Trackpad: press down = A, up = B, center = stick click. Touch and hold = stick. |
| Windows Mixed Reality, HP Reverb G2 | Supported. WMR trackpad halves = A / B. |
| HTC Vive Cosmos / Focus 3, PICO 4 / Neo 3 | Supported when the runtime offers their profile. Otherwise they work as Touch. |
| Valve Steam Frame | Supported when the runtime offers its profile, with finger tracking, and auto-detected when SteamVR emulates Touch. Right A / B, left D-pad down / up, left View or right Menu for the game menu; built-in -17.5 deg pitch + (0, +1.0 cm, +2.8 cm) reload clearance. |
| PICO 4 Ultra (via SteamVR) | Work as Touch. Hand angle may need the offset option. |
| PlayStation VR2 Sense (via Sony's PC adapter and SteamVR) | Work as Touch. Adaptive triggers and headset vibration with the PSVR2 Toolkit (experimental). |
| Basic "simple controller" profile | Not playable (no grab or stick). |

## Valve Index

- **Fingers.** The fingers of your empty hand follow your own fingers one by one. This also works on Steam Frame.
- **Powerups.** Squeeze hard to pop the powerup you're holding.

## Valve Steam Frame

- **Face buttons and D-pad.** Right hand uses A / B for Primary / Secondary. Left hand uses D-pad down / up for Primary / Secondary (opposite ends of the rocker to avoid diagonal double-presses).
- **Menu.** Either the left View button or the right Menu button opens the game menu.
- **Grip angle & reload clearance.** Built-in `-17.5°` pitch (`Euler(-17.5, 0, 0)`) and `(0, +1.0 cm, +2.8 cm)` offset (zero lateral X so two-handed rifles stay straight), matching Valve's `-17.6°` Steam Frame CAD handle angle while clearing the Roy bumpers when inserting shorter magazines.
- **Haptics.** Defaults to frequency rendering with perceptual LRA scaling and crisp short-pulse throttling for vest hover/UI ticks.
- **Fingers.** The fingers of your empty hand follow your own fingers one by one through `XR_EXT_hand_tracking`.
- **Automatic Touch-emulation fallback.** When the OpenXR system name identifies Steam Frame / Deckard / Roy, Touch-emulated controllers are automatically promoted to the `steamframe` profile. You can still force it explicitly with `RETUBED.exe -- -pcvr-controller-profile steamframe`.

## PlayStation VR2 extras (experimental)

Sony's PC software supports neither of these features. The game can use them through the third-party **PSVR2 Toolkit** driver, which you install yourself. Nothing of it comes with RETUBED.

- **Adaptive triggers** follow each firearm's own break and reset points. The trigger is rigid with the safety on, heavy and long on a double-action pull, and buzzes at the rate of fire of an automatic.
- **Headset vibration** gives a pulse with each of your shots and a longer one when you are hurt. It needs a headset modified as the toolkit describes.
- A settings page *RETUBED PSVR2 (Experimental)* appears when everything is set up correctly.

Setup and what to send if it does not work: [Troubleshooting](TROUBLESHOOTING.md#playstation-vr2-adaptive-triggers-and-headset-vibration-experimental).

## Hands at a wrong angle

For controllers that SteamVR reports as Touch although they are not (for example PICO 4 Ultra), add an offset after `--`:

```
RETUBED.exe -- -pcvr-controller-offset oculus=-15,0,0,0,0,0
```

For Steam Frame controllers presented as Touch, you can pass `-pcvr-controller-profile steamframe` instead to use the built-in `-15°` pitch.

## Untested hardware

The Index, Steam Frame, PSVR2, and eye-tracking features were written without testing on actual hardware. If you have any of these, I would really appreciate a report.
