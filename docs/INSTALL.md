# Installing

You need your own copy of the game from your Quest or in the Venture emulator on your PC. RETUBED rebuilds the game on your PC and brings your saves over.

Back to the [front page](../README.md).

## From your Quest

1. **Download.** Use the button on the [front page](../README.md#download), or open the [releases page](../../../releases) and download the file that ends in `Windows-x64.zip` (about 200 MB).
2. **Unpack.** Extract the zip with your software of choice, to a short folder such as `C:\RETUBED`. Issues can arise with a folder path that is too long ("The filename or extension is too long").
3. **Get your Quest ready.** Turn on developer mode for the headset in the Meta Horizon mobile app, connect the headset to the PC with a USB cable, and put it on. A window will show up asking for USB debugging, and you can either hit **Allow** or **Always allow from this computer**. [Step by step](REQUIREMENTS.md#2-get-your-quest-ready-once).
4. **Double-click `RETUBED.exe`** and press **From my Quest**. It copies the game from your headset, brings your saves over, and builds the PC version. The build takes 10 to 30 minutes depending on your hardware.
5. **Play.** Start your PC VR app (Quest Link, Virtual Desktop, or SteamVR), then press **Play** in the RETUBED window.

## Coming from Venture

If you already play the game in the Venture emulator on this PC, RETUBED takes the game and your saves straight from it. No Quest, USB cable, or developer mode is needed.

1. **Have the game in Venture.** Install Venture, sign in with your Meta account, and install the game (build v200609).
2. **Download and unpack** RETUBED.
3. **Double-click `RETUBED.exe`** and press **Coming from Venture?**. RETUBED will import the game files, your Venture saves, and the pre-order DLC if you own it.
4. Check what you want brought over (**Bring my saves over**, **Import pre-order DLC**) and press **Start**. The build takes 10 to 30 minutes depending on your hardware.
5. **Play.** Start your PC VR app (Quest Link, Virtual Desktop, or SteamVR), then press **Play**.

Keep the game installed in Venture. RETUBED reads the game files where Venture keeps them, and uses them again when it updates.

## "Windows protected your PC"

Windows may show this the first time, because the program is not signed. Choose **More info**, then **Run anyway**.

## The pre-order pack

If your account has it, RETUBED finds it on your Quest or in Venture and brings it along. Uncheck **Check for pre-order DLC** on the first page to skip it. If you get the pack after setting up, press **Options**, then **Look for the pre-order DLC**.

## Updating

The launcher asks whether RETUBED may check for updates. If you say yes, an **Update** button appears beside Play when a newer version is found.

- An update downloads only the files that changed which is usually only 2 to 3 MB.
- Only the parts of the game that changed are recompiled again.
- Your game files, saves, and settings are unaffected by updates.
- To update by hand, press **Options**, then **Check for updates now**. Or drag the new zip into the RETUBED window.

RETUBED checks GitHub for updates once a day, and nothing about you or your PC is sent.

## Game updates

Each release supports only one build of the game. The setup checks your files and stops with a clear message if the files do not match. The copies it makes of your game files stay in the RETUBED folder (`recompdata\game_files`).

If the game updates on your Quest and there is no RETUBED for it yet, there is nothing to do. The game already built on this PC keeps working.

More detail: [Requirements](REQUIREMENTS.md).
