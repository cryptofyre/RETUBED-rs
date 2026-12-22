# What you need and how to set up RETUBED

RETUBED turns **your own copy** of the Meta Quest game *Hot Dogs, Horseshoes & Hand Grenades 2* into a game you
can play on a Windows PC with a PC VR headset. It is an unofficial fan project. It contains none of the game's files.
Everything game-related is made on your PC from the files it copies off your own headset.

Only one game version is supported, which is currently **build v200599**. The setup checks this and stops if your copy is a different
version.

## 1. What you need

| | Minimum | Notes |
|---|---|---|
| The game | installed on your own Meta Quest, build v200599 | start it on the Quest once and let it finish its download |
| Cable | a USB cable from the headset to the PC | only for the one-time copy |
| Windows | 10 or 11, 64-bit | |
| Graphics | a card that runs PC VR (Vulkan) | |
| Memory | 16 GB | the build keeps to about 6 GB there. It will use more memory to build faster if you have it. |
| Free disk | about 19 GB | your copy of the game 2.9 GB, the built game about 9 GB, 4 GB more while it builds, work files |
| Time | 10 to 30 minutes | a PC with more threads and more memory will go significantly faster |
| PC VR app | Quest Link / Air Link, Virtual Desktop, or SteamVR | |

## 2. Get your Quest ready (once)

1. **Developer mode.** In the Meta Horizon app on your phone: Devices, your headset, Headset settings,
   Developer mode, on. The first time, Meta asks you to create a free developer account.
2. **Connect.** Plug the headset into the PC with the USB cable and put it on.
3. **Allow.** When the headset asks "Allow USB debugging?", select **Always allow from this computer**. This lets the PC read files from the headset.

## 3. Set up

1. Download the release zip and unpack it (right-click, **Extract All**) into a short folder near the top of a drive, for
   example a new folder named `RETUBED` directly on drive C.
2. Double-click `RETUBED.exe`. A small window opens. Press **From my Quest**:
   - it copies the game from your headset into `recompdata\game_files`, after checking that it is the supported
     build;
   - it brings your save slots over (uncheck "Bring my saves over from the Quest" if you do not want that);
   - it builds the PC version and shows how far it is. You can leave it running. If it is
     interrupted, start `RETUBED.exe` again and press **Continue**.

   Two other sources: **Coming from Venture?** if you have the game in the Venture emulator on this PC (RETUBED
   shows the game and the saves it found there, and brings both over; no headset is needed), and **From this PC...** if you have the two game files in a folder (choose that folder).
3. When it says **Ready to play**, start your PC VR app of choice and press **Play**. From then on that is all there is to
   it: double-click `RETUBED.exe`, press Play.

To copy the game files again later, open **Options** in the window and choose **Restart setup**.
**Details** shows what RETUBED is doing. To bypass the launcher and start the game immediately (a shortcut,
or from inside the headset): `RETUBED.exe --play`.

## 4. Your saves

Your Quest saves can come with you. The setup brings them over, and you can do it again at any time: press
**Saves** in the RETUBED window. It shows the three save slots of this PC and of the connected Quest as cards, laid
out like the game's own slot screen, with what the game shows on them (XP, level, certifications, work orders,
playtime) and when each was saved. Close the game on the PC first.

- **Copy a save to the other device:** drag it onto a slot there (or click the save, then the slot). It asks before
  it overwrites a save.
- **Swap two saves on the same device:** drag one onto the other. Onto an empty slot, the save moves there.
- **Export or delete a save:** click it. **Export** saves that slot as a .zip file (with your Vault when **Vault
  copied** is on). **Delete** empties the slot.
- **Saves from a backup:** **From a folder or file...** reads a save folder, or a .zip, .tar, or .tar.gz backup (a
  Quest backup, the game's own data folder, or a RETUBED export). Its saves show in the lower row, and the three
  buttons above the upper row choose where they go: **This PC**, **Quest**, or **Venture**. Drag one onto a slot
  there. The backup itself is only read.
- Whatever is replaced, moved, or deleted is backed up on the PC first, and **Undo last on PC** / **Undo last on
  Quest** / **Undo last on Venture** puts it back.
- **The pre-order pack.** If your account has it, the game keeps it as one more file beside its content file
  (`footlong.preorder_meta.hdog`). RETUBED takes it along from the Quest and from Venture by itself; with
  **From this PC...**, put it in the same folder as `footlong.base.hdog`, or choose the file with the gray
  **Browse for the pre-order DLC file...** link on the first page. If you get the pack after
  setting up, **Options**, **Look for the pre-order DLC** looks in Venture and on the connected Quest and adds it
  to the game (a few minutes: only the parts that change are built again).
- **Saves from Venture.** If you played the game in the Venture emulator on this PC, the setup brings those saves
  over too, into the slots that are still empty (nothing is replaced). Later, the **From Venture** button on the
  Saves page changes the lower row from your Quest's slots to Venture's (with Venture's game build beside the
  title). Saves copy both ways, as with the Quest. Quit the game in Venture before changing its saves. **From
  Quest** changes the row back. RETUBED looks for Venture's saves in `%LOCALAPPDATA%\Venture`.
- On the PC the saves live in `%USERPROFILE%\AppData\LocalLow\RETUBED\RETUBED`.
- The game's own "Delete everything" button also deletes those backups.

**Changing saves on the Quest** (sending a PC save to it, or swapping two of its slots): quit the game on the headset
first (the tool checks, and stops if it is still open). What was on the headset before is copied to the PC first,
into the same backups folder. (The copying is also available as a text menu: `RETUBED.exe --headset`.)

**Newer saves are protected in both directions.** Before copying, the tool compares the dates. If the save about to
be replaced is newer than the one replacing it, it shows both dates and asks a separate question whose answer is No
unless you choose to replace it.

## 5. Updating

**A newer RETUBED.** The window asks once, with the setup: "Check for updates automatically". With that box
checked, an **Update to ...** button appears beside Play when there is a newer version, with what is new in it. Press
it. RETUBED downloads the files that changed, puts the new version in place of the old one, and builds the game
again. The download is usually 2 to 3 MB. Versions before 0.2.13 download the whole zip instead. Parts of the game
that did not change are not built again, so this is often a minute or two. The update to 0.2.14 takes a minute or
two longer, once.
Your saves and your settings are kept: they are not in the RETUBED folder. If you do not press it, nothing changes
and you play as before.

- With the box checked, RETUBED looks at the project's release page at most once a day, in the background, when you
  open it. Nothing about you or your PC is sent. Without it, it never looks by itself.
- To change your answer: **Options** in the window.
- To update when you want, whatever your answer: **Options**, then **Check for updates now**. Or download the new
  zip from the release page and drag it into the window (or onto `RETUBED.exe`).

A RETUBED release converts one version of the game, so there are two kinds of update:

1. The new RETUBED is for the **same version of the game**: it builds from the game files you already copied. No
  headset is needed.
2. It is for a **newer version of the game**: the Update button says so beforehand. After the update the window asks
  for your Quest, with the game updated on it, to copy the new game files first.

Either way, you can press **Play as it is** and keep playing the game you have.

**The game updated on your Quest, and there is no RETUBED for it yet.** Nothing to do: the game already built on
this PC keeps working. If you press **From my Quest** in that state, RETUBED says that the game on the headset
is newer than it supports and copies nothing. Wait for a RETUBED release that names the new version, then update as
above. Until then do not copy the newer game files over
the ones you have, and be careful with saves: a save from a newer version of the game may not load in an older one.

Unpacking a new RETUBED zip into a new folder works too, but it starts from nothing: the game files are copied and
the game is built again.

## 6. Controllers

| Controllers | Status |
|---|---|
| Meta Quest Touch (Quest 2, Rift S, Quest 3 Touch Plus, Touch Pro) | as on Quest |
| Valve Index | supported; a closed hand grabs and keeps hold; each finger of the empty hand is tracked; the game menu is a squeeze of the left trackpad |
| HTC Vive wands | supported; trackpad: press down = A, up = B, center = stick click; touch and hold = stick |
| Windows Mixed Reality, HP Reverb G2 | supported (Reverb G2 complete; WMR trackpad halves = A / B) |
| HTC Vive Cosmos / Focus 3, PICO 4 / Neo 3 | supported when the runtime offers their profile; otherwise they work as Touch |
| Valve Steam Frame | supported when the runtime offers its profile, with finger tracking; right A / B, left D-pad down / up, left View or right Menu; built-in -15 deg grip angle (`-pcvr-controller-profile steamframe` when SteamVR presents them as Touch) |
| PICO 4 Ultra (via SteamVR) | work as Touch; hand angle may need the offset option (see Troubleshooting) |
| PlayStation VR2 Sense (via Sony's PC adapter and SteamVR) | work as Touch; adaptive triggers and headset vibration with the third-party PSVR2 Toolkit (experimental, see Troubleshooting) |
| Basic "simple controller" profile | not playable (no grab or stick) |

Hand position and angle were checked against the controllers' 3D models; only Touch was tested in hand.

## 7. If you already have the game files, or prefer to copy them by hand

The setup also accepts files you copied yourself. It needs two:

| What | Where on the headset | Size |
|---|---|---|
| The game's app (APK) | wherever Android installed it (the `adb` command below finds it) | about 111 MB |
| The game's content | `/sdcard/Android/obb/com.rustltd.h3vr2/footlong.base.hdog` | about 2.8 GB |

With Google's `adb` (a copy is in the release under `app\platform-tools`):

```
adb shell pm path com.rustltd.h3vr2
    (prints something like  package:/data/app/.../base.apk)
adb pull /data/app/.../base.apk com.rustltd.h3vr2.apk
adb pull /sdcard/Android/obb/com.rustltd.h3vr2 .
```

Saves are in `/sdcard/Android/data/com.rustltd.h3vr2/files` on the headset: `SaveData\Profile0` to `Profile2` (the
game's slots 1 to 3), `SaveData\Global`, and `Vault\` (saved items, loadouts, and scenes). They are the same files on
the PC, so a copy is a complete import.

For scripts, the headset tool has sub-commands: `RETUBED.exe --headset status`, `extract [--out DIR]`, and
`import-saves [--from-slot N] [--to-slot M | --all] [--vault] [--dry-run] [--yes]` and `export-saves` with the same
options for PC to headset (`--restore` undoes the last one; `--replace-newer` is needed with `--yes` when the save
to be replaced is the newer one); `--help` lists everything.
