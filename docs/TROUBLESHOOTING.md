# RETUBED: troubleshooting

**Where things are** (in the folder you unpacked):

- `RETUBED.exe`: starts the setup the first time, the game after that.
- `recompdata\logs`: what the setup and each start wrote. `recompdata\logs\game`: the game's own logs. Attach the
  newest of each to a bug report.
- Your saves: `%USERPROFILE%\AppData\LocalLow\RETUBED\RETUBED`. Back this folder up before trying a new version.

## Windows will not run RETUBED.exe

- "Windows protected your PC": the program is not signed. Choose **More info**, then **Run anyway**.
- Nothing happens at all: unpack the zip first (right-click, **Extract All**). It does not work from inside the zip.
- Errors about very long paths: move the folder somewhere short, for example directly onto drive C.

## The setup cannot find the headset

- Put the headset on: the "Allow USB debugging?" question only shows inside it. Check "Always allow from this
  computer".
- No question appears: developer mode is off. Turn it on in the Meta Horizon phone app (Devices, your headset,
  Headset settings, Developer mode), then unplug the cable and plug it back in.
- Try another USB port or cable. Some cables only charge.

## A save backup will not import

- On the Saves page, press **From a folder or file...** and pick the backup. It can be a .zip, .tar, or .tar.gz
  file, or a folder. The saves can sit anywhere inside it.
- "No saves of the game were found there": the backup holds no `SaveData\Profile` folders of this game. Pick
  another one, or the folder of the backup itself.
- Saves for Venture: quit the game in Venture first, then choose **Venture** above the upper row.

## Copying from the headset is slow

The setup says how the headset is connected ("USB connection: ..."). The game files are about 2.9 GB: a few minutes
over USB 2.0, under a minute over USB 3. If it says USB 2.0, use a USB 3 cable (many charging cables are USB 2 only)
in a USB 3 port of the PC (often blue, or marked SS).
- Close other programs that talk to the headset (SideQuest, Meta Quest Developer Hub) and try again.

## The setup says the game is the wrong version

Your headset has a different version of the game than 20261221A (build v200609). The message names the version you
have. Only that build can be converted: a game update on your headset means waiting for a matching RETUBED release,
and an older game means updating it.

The message has a small link, **I DON'T CARE, DO IT ANYWAY!**, which tries to build from your version all the same.
RETUBED's repairs are made for one exact build, so this may stop partway or give a game that misbehaves. There is no
support for it.

## The build stops or fails

- Press **Try again** (or start `RETUBED.exe` again and press **Continue**): it carries on where it stopped.
- **Details** in the window shows what was happening; **Open the log** opens the full log of the build.
- "The filename or extension is too long": the RETUBED folder's path is too long for Windows. Close RETUBED, move
  the whole folder to a short place such as `C:\RETUBED`, and start `RETUBED.exe` there. Zip programs often put the
  folder inside a second folder of the same name: move the inner one.
- "Not enough disk space": free about 15 GB on the drive the RETUBED folder is on.
- "RETUBED is already setting up the game in another window": another RETUBED is building or updating in the same
  folder. Let it finish, then press **Try again**.
- "The build ran out of memory": close other programs (browsers, games) and start it again. With little free memory
  the build still finishes, only slower.
- Anything else: send your logs with your report. In the RETUBED window, **Options**, **Zip my logs...** puts the logs
  of your last 5 play sessions and of the latest setup into one zip file (under 20 MB) wherever you choose. Crash
  reports of those sessions and the PlayStation VR2 log are included. So are the last two days of logs from SteamVR,
  Virtual Desktop, and Quest Link, with your user name, e-mail, and account numbers taken out.

## The game does not start

- Nothing happens in the headset: start your PC VR app (Quest Link / Air Link, Virtual Desktop, or SteamVR) first and
  put the headset on.
- "The game closed as it started: the PC VR app answered the game with an error": the PC VR app refused the game
  before it drew anything. Start the PC VR app and put the headset on before you press Play. With Quest Link / Air Link
  it happens by chance on some starts, so RETUBED starts the game again by itself, up to 5 times. If it still fails,
  press Play again. It happens before any mod runs. It has also been seen when
  RETUBED was started through Steam with Steam's overlay loaded into it. Start `RETUBED.exe` directly, or turn the
  overlay and game recording off for it.
- `RETUBED.exe --desktop` starts without VR (you can only look around). Use it to check that the game itself runs.
- `RETUBED.exe --check` checks the game folder without starting the game.
- **High display/graphics settings prevent startup:** open **Graphics** in the launcher and press **Reset graphics**, or pick **Play (Safe Graphics)** from the **Play** menu arrow (or run `RETUBED.exe -pcvr-safe-graphics`). After two consecutive failed boots with custom graphics or display settings, the game automatically resets graphics to safe Quest defaults and Borderless Windowed. None of these recovery options touch your saves or Vault.

## The pre-order pack

- The setup looks for the pre-order pack on your Quest or in Venture when **Check for pre-order DLC** (first page) or
  **Import pre-order DLC** (the Venture page) is checked. Uncheck it to build without the pack.
- "The pre-order DLC was not found on your Quest": install it in the game first (the panel to the left of the mirror
  in the Hub), then try again. You can also continue without it, or choose its file, `footlong.preorder_meta.hdog`,
  on this PC.
- You got the pack after the game was set up: **Options**, **Look for the pre-order DLC**, or drop its file on the
  RETUBED window.

## The game does not start with mods on

- Turn mods off. Press **Mods** in the RETUBED window, uncheck **Mods on**, and press Play again. Your mods stay
  installed.
- If the game starts without mods, one of your mods is the cause. Turn mods on again, then turn your mods off one at a
  time to find it. You can also ask its author.
- Read what the Mods page says next to each mod. A plugin may need another plugin that is missing or off. A mod may be
  made for H3VR or for another game version. A plugin may be installed twice.
- A Quest mod says "overridden by" another. Both change the same thing, and the lower one in the list wins. When both
  add something new with the same name, the upper one keeps it. Use **Up** and **Down** to change the order.
- A warning on a Quest mod comes from the mod itself and happens on the Quest too. It does not stop the mod.
- "Some Quest mods will not load". The mods it names do not work with this game build. Turn them off or ask their
  authors for an update. **Play anyway** starts the game without them.
- BepInEx writes its log of the last start to `recompdata\mods\BepInEx\LogOutput.log`. **Open mods folder** on the
  Mods page opens that folder. **Zip my logs...** includes the log and lists your mods.
- BepInEx's console window shows the same log while the game runs. Closing it also closes the game, as in other
  BepInEx games. To hide it, uncheck **Console window** on the Mods page.
- A plugin's **Settings** say "Start the game once to see this mod's settings." BepInEx writes a plugin's settings file
  the first time the plugin runs. Start the game once with mods on, then look again. Close the game before you save.
- Mods are unsupported. Problems caused by mods are not RETUBED's to fix.

## "This is a mod, not a RETUBED update"

A zip dropped on the main page updates RETUBED only when it is a RETUBED release. A mod's zip, `.dll`, or `.h3mod`
file goes to the Mods page instead. Press **Install on the Mods page**.

## Linux, Steam Deck, and Steam Frame (Proton)

RETUBED is a Windows program. Under Proton it is untested by me, but players report it working.

- Add `RETUBED.exe` to Steam as a non-Steam game and force a Proton version on it. Start SteamVR first, then start
  RETUBED from Steam. Proton only connects a game to SteamVR when Steam starts it.
- Under Wine or Proton the RETUBED window never says that no headset was found. Play always lets the game try.
- If no picture comes in the headset, press **Zip my logs...** and send the zip. The launcher's log says which Wine
  version it ran under and what it found of Proton's OpenXR bridge.
- PlayStation VR2 Sense controllers on Linux get a shorter vibration, because long vibrations upset their tracking
  over Linux's Bluetooth. If you have the Bluetooth patch from the PSVR2 Toolkit's Linux guide, start with
  `RETUBED.exe --play -- -pcvr-haptic-clips on` for the full vibration.

## "The VR session was lost"

"The VR session was lost: the VR runtime reported an error and stopped, and the game was closed." The VR runtime
(the part of your PC VR app that games talk to) ended the game's VR session, usually with an error it reports to the
game. That is not a crash of the game itself. Without a VR session the game cannot finish shutting VR down and would
stay frozen, so it waits a few seconds, writes what happened to its log, and closes.

- Close and restart your PC VR app (Virtual Desktop's Streamer, SteamVR, or your headset's PC app), then start the
  game again.
- With Virtual Desktop: in the Streamer's options, switch its OpenXR runtime from Virtual Desktop's own to SteamVR (or
  the other way around). For one player, the game lost its VR session on the first shot in the Facility with Virtual
  Desktop's own runtime and not with SteamVR.
- If it happens again, send a debug log (below). The message, the runtime's error, and how long the game waited are
  in the logs that **Zip my logs...** collects.

## The game freezes or crashes: send a debug log

A debug start writes a detailed record of what the game is doing, many times a second, so that a freeze or a crash
can be traced to its cause.

1. In the RETUBED window, hold **Shift**: the **Play** button turns into **Play (Debug)**. Press it while you hold
   Shift.
2. Play until the problem happens, then close the game.
3. On the page that follows, press **Zip my logs...** (it is also in **Options**), and attach the zip to your report.

If the picture freezes but the sound goes on, wait 15 seconds before you close the game. The debug log then shows
whether the game still drew frames and how full the graphics card's memory was.

The debug logs are in `recompdata\logs\debug`, about 5 to 20 MB per hour of play. Besides what the game did, they
contain your PC's hardware names (graphics card, processor, and memory), the Windows version, the graphics driver
version, the VR runtime and the graphics overlays that load into games (such as recording or chat overlays), free disk
space, folder paths that include your Windows user name, and the display-driver resets, crashes, and hangs that Windows
recorded recently. Nothing else from your PC is in them: no other programs' events and no PC name.

A debug session also saves up to 10 pictures of the game's view next to its log. They show only the game, as seen from
your head: not your room, and not your desktop. **Zip my logs...** includes them.

## No sound

The sound needs your copy of the game files, which the setup keeps in `recompdata`. If you moved or deleted parts of
that folder, open **Options** in the RETUBED window and choose **Restart setup**.

## Stutter

- **First start:** short hitches during the first minutes while the graphics driver compiles the game's shaders. The
  driver keeps them, so later starts are smoother.
- **A frame-rate cap in the graphics driver** (for example "Max Frame Rate" in the NVIDIA Control Panel) below your
  headset's refresh rate limits the game too. Turn it off for RETUBED.
- **Wireless streaming over Wi-Fi:** connect the PC to the router with an Ethernet cable, as the streaming apps
  recommend.
- A short hitch about every two seconds is a known issue under investigation.

## Graphics memory is full

When the game needs more graphics memory than your card has, the picture slows down or freezes. The log
(`Player.log`) then says "Graphics memory is full".

- Set *RETUBED Graphics > Texture Quality* to Half Res. Each step down uses about a quarter of the texture memory
  of the one before. Half Res frees about 600 MB in the Hub. Text, icons, scope reticles, and the in-game screens stay
  sharp.
- A lower *Render Scale* or *Anti-Aliasing* also needs less memory.
- To try a setting for one start only, start the game with `RETUBED.exe -- -pcvr-texture-quality half`. You can also
  use `quarter`, `eighth`, or `full`. The saved setting does not change.
- If high *Render Scale*, *Anti-Aliasing*, or other graphics settings stop the game from opening at all, open **Graphics**
  in the RETUBED launcher and press **Reset graphics**, or use **Play (Safe Graphics)** (`-pcvr-safe-graphics`) from the
  **Play** menu. Your saves and Vault are never touched.

## Controllers do not work with an eye tracker

Some setups with eye tracking, such as an add-on eye tracker passed to the PC through a streaming app, turn down a
game's request for eye tracking in a way that also leaves the game with no controllers: the game starts, but you
cannot select a save. RETUBED asks for eye tracking only when it starts with *Foveated Rendering* on and *Foveation
Follows Eyes* on (Foveated Rendering is Off by default), and it checks first that the request is accepted. If it is
not, the game goes on without eye tracking, and the log (`Player.log`) says "eye gaze: not used this session".

If your controllers still do not work while eye tracking is on:

- Start the game with `RETUBED.exe -- -pcvr-eye-gaze off`. The game then never asks for eye tracking, and foveated
  rendering keeps the sharp region in the middle of each lens.
- Or set `"foveationEyeTracking": false` in `recomp_settings.json` (next to your saves).
- Send your logs (**Options**, **Zip my logs...**). If the game sees its eye tracking request fail, it also turns
  *Foveation Follows Eyes* off by itself, so the next start has working controllers.

## Hands at a wrong angle

For controllers that SteamVR reports as Touch although they are not (for example PICO 4 Ultra), add an offset after
`--`: `RETUBED.exe -- -pcvr-controller-offset oculus=-15,0,0,0,0,0`. When SteamVR presents Steam Frame controllers as
Touch, use `RETUBED.exe -- -pcvr-controller-profile steamframe` to apply the built-in `-15°` grip angle.

## Valve Index and Steam Frame: grabbing and fingers

Finger poses are used whenever your PC VR app gives the game finger data for the hand (Valve Index, Steam Frame).
The grabbing rule below is for the Valve Index.

An item is held whenever your hand is closed around the controller. No squeeze is needed. Open your hand to let go.
Before 0.2.14 a light squeeze was needed to grab. `-pcvr-index-grip hybrid` brings that back, and the first four
options below apply to it. Options go after `--`:

| Option | Default | What it does |
|---|---|---|
| `-pcvr-index-grab-force 0.15` | 0.15 | how hard to squeeze to grab (0 to 1); raise it if you grab things by accident |
| `-pcvr-index-release 0.35` | 0.35 | how far the hand must open to let go; raise it if items stick to your hand, lower it if they drop |
| `-pcvr-index-release-force 0.05` | 0.05 | squeeze below this counts as "not squeezing" |
| `-pcvr-index-throw-speed 1` | 1 | hand speed (m/s) above which letting go of the squeeze throws; 0 turns that off |
| `-pcvr-index-grip hybrid` or `force` | `value` | `value` holds whenever the hand is closed around the controller, with no squeeze needed. `hybrid` grabs on a squeeze and holds while the hand is closed. `force` holds only while squeezing. |

The fingers of your empty hand follow your own fingers one by one. There is no setting for it. To turn it off, set
`"fingerTracking": 0` in `recomp_settings.json` (2 keeps it to Index controllers only).

## PlayStation VR2: adaptive triggers and headset vibration (experimental)

Sony's PC software supports neither of these features. The game can use them through the third-party **PSVR2 Toolkit** driver, which
you install yourself over Sony's SteamVR driver (see that project's own installation page). Nothing of it comes with RETUBED.

- When the game finds the toolkit and its driver is running, a tab **RETUBED PSVR2 (Experimental)** appears in the
  settings with *Adaptive Triggers*, *Trigger Strength*, *Headset Vibration*, and *Vibration Strength*. Without the
  toolkit the tab does not exist.
- **Adaptive triggers**: the trigger of the firearm in your hand has a wall that gives way where that firearm
  fires, goes slack until you let it travel back to that firearm's reset point (a small tick), is rigid with the
  safety on, loose when nothing is cocked, heavy and long on a double-action pull, and buzzes at the rate of fire of
  an automatic. The trigger has only ten positions, so on a firearm that fires at the very end of the pull the wall
  gives way slightly before the shot.
- **Headset vibration** needs a headset modified as the toolkit describes (that project warns it can damage the
  headset; it is your decision). The motor has no strength control, so *Vibration Strength* makes the pulses longer.
  A pulse comes with each of your shots and a longer one when you are hurt.
- We have no PSVR2 ourselves: this was written from the toolkit's documentation and is checked with players' logs. A
  Sony app update can break the toolkit until it is updated; the game then simply shows no tab.
  `RETUBED.exe -- -pcvr-no-psvr2` keeps the game from looking for the toolkit at all.

**If it does not work, send the log.** Every time the game runs with a headset it writes `psvr2_log.txt` beside
your saves (`AppData\LocalLow\RETUBED\RETUBED` in your Windows user folder; the run before is kept as
`psvr2_log_prev.txt`). It says where the toolkit was looked for and what was found, the result of every connection
attempt and of every command sent to the driver, which firearm the game saw in each hand (or what else the hand
held), and which hand each of your shots came from. It holds no user name.
To try every effect in turn, start the game with `RETUBED.exe -- -pcvr-psvr2-test`: once the driver is connected
each trigger effect plays for two seconds on the left controller, then on the right, then the headset motor runs at
10, 15, 20, and 25 Hz. Pull both triggers slowly through their travel while it runs, then send the log with a note of
which steps you felt.

## Foveated rendering

*RETUBED Graphics > Foveated Rendering* (Off, Low, Medium, High; Off is the default) makes the graphics card work less
hard on the edge of the picture: the middle is drawn as usual, and further out one shaded value is used for 2x2 and
then 4x4 pixels. It helps when the graphics card is the limit (high render scale, a high-resolution headset). It is
new and marked experimental.

- **It needs a graphics card with variable rate shading**: NVIDIA GTX 16 / RTX 20 or newer, AMD RX 6000 or newer,
  Intel Arc. On other cards the setting does nothing; the log (`Player.log`) says "foveation: not supported".
- **Without eye tracking** the sharp region stays in the middle of each lens. If you notice blur when you look
  towards the edge with your eyes, choose a lower level.
- **With eye tracking** (*Foveation Follows Eyes*, on by default) the sharp region follows your eyes. The game asks
  for eye tracking only when it starts with Foveated Rendering on and Foveation Follows Eyes on, so after turning
  them on, restart the game. The headset has to pass its eye tracking to the PC:
  - Steam Link (Quest Pro, Steam Frame, and others): turn on eye tracking in the headset, and "Share eye tracking
    data to other apps on this PC" in Steam Link's settings.
  - Virtual Desktop: turn on "Forward face/eye tracking to PC" in the streamer's options, and calibrate eye
    tracking in the headset.
  - Varjo, Pimax Crystal, Bigscreen Beyond 2e, and Vive Pro Eye pass it through their own software.
  - Quest Link / Air Link: only with Meta's developer features switched on, and reports on it are mixed.
  The log says "foveation: eye tracker '...' found" when it arrives. If it does not, the fixed mode is used. If your
  PC VR app turns down the game's request for eye tracking, the game goes on without it so that the controllers keep
  working (see "Controllers do not work with an eye tracker" above), and the fixed mode is used.
- **This mode could only be tested with a made-up gaze**, not with a real eye tracker. If the sharp spot moves down
  when you look up, set `"foveationFlipVertical": true` in `recomp_settings.json` (next to your saves) and tell us.
- Shimmer on thin bright lines far from where you look is how the technique looks; a lower level reduces it.

## The mouse pointer disappears over the game window

That is on purpose: after two seconds without mouse movement the pointer is hidden over the game window, so it stays
out of screen recordings. Move the mouse or press a button and it is back. To keep it always visible, start the game
with `RETUBED.exe -- -pcvr-cursor-hide off`.

## The mouse, keyboard, and gamepads do nothing in the game's menus

That is on purpose: with a headset, the game's menus listen only to the headset's controllers, as on Quest. On the
desktop, a click into the game window would otherwise press whatever part of a menu the headset happens to be looking
at, and a setting could change by itself. To let the mouse, the keyboard, and gamepads reach the menus anyway, start the
game with `RETUBED.exe -- -pcvr-desktop-ui on`.

## Known issues

- Only build v200609 of the game is supported.
- Some rarely used code of the game could not be recovered; the game skips it and lists it in the log.
- The PC version renders with Vulkan only (the game's shaders are the Quest's Vulkan programs).
