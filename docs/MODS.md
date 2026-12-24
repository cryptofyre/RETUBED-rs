# Mods

RETUBED runs two kinds of mods. [BepInEx](https://github.com/BepInEx/BepInEx) 5 plugins are code mods for PC. Quest mods are `.h3mod` files made for the Quest version of the game. You manage both on the **Mods** page of the RETUBED window. Mods are off by default. With mods off, the game starts as if this feature did not exist.

Back to the [front page](../README.md). Want to make mods? Start with [TubeKit](https://github.com/TimBuckrue/TubeKit).

## Getting started

- **Open the Mods page.** Press **Mods** at the bottom of the RETUBED window. It lists every mod with its version and anything that stops it from working.
- **Turn mods on.** Check **Mods on** at the top of the page. The first time, RETUBED downloads BepInEx 5.4.23.6 from its GitHub release page and checks the file. BepInEx is not part of the RETUBED download.
- **Install mods.** Press **Install from PC** or drop the files on the Mods page. BepInEx mods come as `.dll` or `.zip` files, Thunderstore packages included. Quest mods come as `.h3mod` or `.hdog` files. A file with the same ID as an installed mod replaces it, whatever its version.
- **Turn mods off.** Uncheck **Mods on**. Every mod stays installed.

## The mod list

**Mod browser** on the Mods page opens the list of mods at [RETUBED-Mods](https://github.com/TimBuckrue/RETUBED-Mods). RETUBED reads it only when you open it or press **Refresh**.

- **Install.** Select a mod and press **Install**, or press Enter. Mods it needs are installed first. A mod you have in an older version shows **Update**.
- **Search.** Type in the box at the top. It looks in names, authors, descriptions, and tags.
- **What RETUBED checks.** Each file comes from its author's own GitHub release and must match the size and checksum the list gives. Then it goes through the same checks as **Install from PC**. A mod that needs a newer RETUBED, or a mod that is not on the list, is not installed, and the list says why.
- **Game builds.** A mod not tested on your game build can still be installed. The list says so.
- **A person reviews every entry.** A review is not a security audit. Install only mods you trust.

## Managing mods

- **Turn one mod on or off.** Use its checkbox. A mod that is off stays installed. Plugins you put in `BepInEx\plugins` yourself are listed too.
- **Uninstall.** Select the mod and press **Uninstall**. Plugin settings are kept unless you uncheck **Keep settings**.
- **Mods for the first game.** Mods made for H3VR do not work in H3VR2. Sideloader mods are refused, and plugins are marked "made for H3VR".

## BepInEx plugins

- **Mods that need other mods.** Some plugins need a library mod. When the library is missing, turned off, or too old, the plugin's row says what it needs. A library's row shows how many installed mods use it. RETUBED asks before you turn off or uninstall a library that other mods need.
- **Plugin settings.** Select a plugin and press **Settings**. Change a value and press **Save**. A folder setting has **Browse...**. **Defaults** puts back each default. A plugin's settings show after the game has started once with it. Close the game before you save.
- **Console window.** With mods on, the game opens BepInEx's console window, like other BepInEx games. It shows the log as the game runs and closes with the game. Uncheck **Console window** at the top of the page to turn it off.

## Updates

Some BepInEx mods name the GitHub repository they come from. RETUBED looks there for a newer release of them.

- **When it looks.** Only when **Check for updates automatically** or **Update mods automatically** is on, and mods are on. It looks at most once a day per mod, in the background, and never holds up Play. Offline is fine.
- **A newer version.** Its row says so, like `4.3.1 available`. Select the mod and press **Update**. **Notes** shows what is new. **Update all** at the top updates every mod that has one.
- **Undo.** After an update, **Undo update** puts the version before it back. That version is then not installed by itself again.
- **Update mods automatically.** A box in **Options**, off by default. With it on, mod updates are installed when RETUBED starts, before you press Play, and the main page lists them. Never while the game runs.
- **Your settings stay.** An update never changes a setting you have.
- **What RETUBED trusts.** An update comes only from the repository the installed mod itself names, so you trust the same author you installed it from, and nobody else. The file must be the one GitHub lists for that release, with GitHub's checksum. An update that names another repository, holds another mod, or needs a newer version of another mod is not installed, and its row says why. A mod's code still runs with the game, as it did before the update. Only install mods from authors you trust.
- **Quest mods** have no update source. Install a new `.h3mod` by hand.

## Quest mods

- **They apply when you press Play** after a change. This takes a few seconds.
- **Order.** Select a Quest mod and press **Up** or **Down**. When two mods change the same thing, the lower one wins. When both add something new with the same name, the upper one keeps it. After you press Play, the page shows which mod wins and any warnings. A warning never stops a mod.
- **Options.** Some Quest mods have options. They show as checkboxes under the list when you select the mod. They start off, like on the Quest. Turning one on also turns on its mod. Your choices are kept.

## Where they are

Mods live in `recompdata\mods`, outside the game folder, so they survive updates. **Open mods folder** opens it.

| What | Where |
|---|---|
| Plugin settings | `BepInEx\config` |
| BepInEx's log of the last start | `BepInEx\LogOutput.log` |

A mod made for one game build may need an update after a game update.

## Support

Mods are unsupported. Problems caused by mods are not RETUBED's to fix. Before you report a problem, turn mods off and check that it still happens.
