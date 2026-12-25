# Changelog

## 0.3.0, 2026-12-24

For game build v200609 ("Update 3 - Meatmas", `20261221A`; in-game menu displays `20261218C`). Aligned with upstream RETUBED 0.3.0.

- Added native Rust patch `#589` (`Facility.PlayerEnteredGrinderToHub`, upstream `#583`) to drop the two IL2CPP exception-stack stores inside its catch clauses so an item failing to score in the grinder back to the Hub no longer aborts scoring and extraction.
- Fixed `Player.GetAllStorables` (`069`) to pass the occupied pocket instead of `null` so pocket contents are scanned.
- Updated `GridStorage.RestoreStateAsync` (`069`) so per-item null, bounds, and overlap checks run inside the per-item `try`/`catch`.
- Aligned `AIManager.SpawnSosigAsync` (`#175`), `Audio.LoadBankInternal` (`#014`), and `ObjectSerialization.RestoreObjectsAsync` (`069`) with upstream RETUBED 0.3.0.
- Decoupled release packaging from upstream's release feed via a pinned, SHA-256-verified `base-runtime-v1` archive hosted on `cryptofyre/RETUBED-rs`, and sped up CI builds (release-profile tests, concurrent zip creation, multi-threaded `lzma2/fast` Inno Setup, cached signing CLI).

## 0.2.23, 2026-12-24

For game build v200609 (`20261221A`; in-game menu displays `20261218C`). Built on upstream RETUBED 0.2.22.

- Updated the recompiler, patch pipeline (320 native Rust patches), build pins, and `PortTest.Game` probes for game build `v200609`, including new repairs for `ARStockFrictionLock.Update` (`#587`) and `MeatmasGiftSpawner` save/load (`#588`), re-lifted `ContentLoadManager.AbandonLoadRequest<T>`, `AIManager.SpawnSosigAsync` scoreable loot marking, `FirearmAiming.OffsetCache`, and `WearableSlot` removal.
- Restored `port/gamever.py` so content helpers (`resources`, `loadingscene`, `fmod_key`) resolve the active game build automatically.
- Ported upstream RETUBED 0.2.22: fixed setup from a Quest stopping when you own an alternate version of the pre-order DLC, and updated both Python and native Rust (`retubed-content`) add-on verification to accept multiple known add-on hashes.
- Ported upstream RETUBED 0.2.21: fixed debug mode misrepresenting OpenXR GPU frametimes (removed redundant ×1000 scaling), eliminated per-second Facility Sosig-count hitches in debug mode by reading `AIManager.sosigs`, and added per-phase frame timing averages and debug-log self-cost reporting.

## 0.2.20, 2026-12-21

For game build v200599 ("Update 2 - Patch 3").

- New **Mod browser** on the Mods page to install mods from the mod list.
- New search box on the Mods page.
- **Update mods automatically** no longer needs **Check for updates automatically**.
- Possibly fixed the right eye being black on PlayStation VR2 with some SteamVR setups.
- Possibly fixed hands and guns swaying after shots with PlayStation VR2 Sense controllers on Linux.
- Setup now retries by itself when the game code recovered on your PC is wrong.
- Setup's stop message now shows the real reason it stopped.
- **Zip my logs...** now includes the setup records.
- **Zip my logs...** now finds SteamVR's logs on Linux.
- Debug mode now records each eye's picture size and lens meshes.
- Fixed one log line repeating hundreds of times while the headset is off.

## 0.2.19, 2026-12-18

For game build v200599 ("Update 2 - Patch 3").

- Fixed the upside-down fix for SteamVR turning on when the headset is set down or held upside down.
- The save slot screen now faces you after the headset recenters or is put on.
- Debug mode now records where the controllers and menus are, and saves pictures of the game's view.

## 0.2.18, 2026-12-18

For game build v200599 ("Update 2 - Patch 3").

- Fixed **Check for updates now** doing nothing before the game is set up.
- Debug mode now records the controllers and menu presses.

## 0.2.17, 2026-12-18

For game build v200599 ("Update 2 - Patch 3").

- Fixed a graphics memory fault some users were experiencing in the facility (crashing when shooting).
- Mods can now update from their GitHub repository. The Mods page shows a newer version, with **Update**, **Update all**, **Notes**, and **Undo update**.
- New option: **Update mods automatically**, off by default.
- A mod's update that needs a newer RETUBED waits until RETUBED is updated.
- Debug mode now records the game's graphics load and the Vulkan layers on your PC.

## 0.2.16, 2026-12-17

For game build v200599 ("Update 2 - Patch 3").

- Fixed setup saying the game files are missing after an update, when the game comes from Venture or from files on your PC.

## 0.2.15, 2026-12-17

For game build v200599 ("Update 2 - Patch 3").

- Works with the game's Update 2 - Patch 3 (build v200599).
- The Mods page now shows what a mod needs, and how many mods use a library.
- RETUBED now asks before you turn off or uninstall a library that other mods need.
- New **Keep settings** checkbox when uninstalling a mod.
- RETUBED now starts the game again by itself when the PC VR app refuses it at start.
- The game now uses the same light limits as on Quest.
- Fixed an error when a gun is destroyed before its muzzle effects finish loading.
- Fixed raw text keys in the Vendo when Windows is set to a language the game has no texts for.
- Temporary fix: Depth of Field now turns off while you look through a scope.
- The Saves page now shows when a backup was made, and uses the newest working backup in a folder.
- Clearer messages on the Saves page when a backup cannot be imported.
- Clearer message when the PC VR app refuses the game at start.
- Setup now finishes on PCs with less than 16 GB of memory.
- RETUBED now warns you when setup is already running in another window.
- Zip my logs now includes your VR app's logs and the logs of every start attempt.
- Debug mode now records enemy shots and VR errors.
- The modding guide now covers .csproj builds, plugin settings, shaders, and checking Quest mods from the command line.

## 0.2.14, 2026-12-15

For game build v200596 ("Update 2 - Patch 2").

- Mods now open a BepInEx console window.
- Plugin settings can now be changed from the Mods page.
- Texture Quality is now built during setup and always available.
- The RECOMP pages in ConfiguR are now RETUBED Desktop, RETUBED Spectator, and RETUBED Graphics.
- The desktop window now mirrors the right eye by default.
- Improved default Valve Index grabbing behavior.
- Saves can now be imported from Frameport's tar or .json exports.
- Fixed Zip my logs leaving out some logs when mods are on.
- The log now shows graphics memory after a graphics setting changes.
- The Mods page now shows the author named inside a plugin.

## 0.2.13, 2026-12-15

For game build v200596 ("Update 2 - Patch 2").

- Saves can now be imported from a folder or backup file on your PC.
- Saves can now be exported to a file, or deleted.
- Saves can now be copied into Venture.
- New Texture Quality setting to lower graphics memory use. Build it from Options first.
- Powerups can now be popped by squeezing hard on Index controllers.
- Updates now download only the files that changed, usually 2 to 3 MB.
- Debug mode now records graphics driver errors.

## 0.2.12, 2026-12-15

For game build v200596 ("Update 2 - Patch 2").

- New Mods page in the launcher for installing, removing, and switching mods on and off.
- Quest mods (.h3mod) can now be installed alongside BepInEx plugins.
- Quest mods can be reordered and their options switched on and off.
- Controller vibration now plays the game's own vibration patterns, as on Quest.
- Fixed the thumb never resting on PSVR2 controllers.
- Fixed an error when destroying a gun with a magazine or attachment on it.
- The log now says when the graphics card runs out of memory.
- Debug mode now records graphics memory and dropped frames.
- Simplified wording across the launcher.

## 0.2.11, 2026-12-14

For game build v200596 ("Update 2 - Patch 2").

- Fixed Sosig patrols standing still until alerted in some Facility levels.
- Fixed the Warehouses boss squad spawning away from its patrol route.
- Fixed PSVR2 adaptive triggers on guns with a magazine, a closed breech, or an attachment.
- Fixed settings changing by themselves after clicking the game window.
- Fixed relays spawning on an occupied socket in relay boxes.
- Fixed transit hall lights getting mixed-up colors.
- Fixed the glitch spots on the glitching map display landing off the map.
- The mouse pointer now hides over the game window after two seconds without movement.
- The game now closes with a message when the VR session is lost, instead of freezing.
- The checksum bypass now carries over when updating.

## 0.2.10, 2026-12-13

For game build v200596 ("Update 2 - Patch 2").

- Fixed the game sometimes starting upside down on SteamVR. Recenter your playspace if you are still getting issues.
- Fixed the zoom ring on variable scopes not turning.
- Fixed controllers not being detected while an eye tracker is running.
- Fixed PSVR2 adaptive triggers not working on loaded guns, and the trigger buzz and headset pulse in sandbox.
- Fixed no-shoot targets in Rolling Block Accuracy counting as normal targets.
- Camera Shake now has Off, Low, and High.
- Debug mode now records more when the game freezes.

## 0.2.9, 2026-12-13

For game build v200596 ("Update 2 - Patch 2").

- Mod support via BepInEx.
- New debug mode accessible by holding shift when pressing Play.
- Improved ease of use when importing DLC.
- Simplified wording on various pages of the launcher.
- **Zip my logs...** now includes crash reports and the PSVR2 log.
- Fixed the PlayStation VR2 extras never starting.
- Launcher now says when the VR runtime refused the game at start.

## 0.2.8, 2026-12-12

For game build v200596 ("Update 2 - Patch 2").

- Fixed a small issue that prevented the checksum bypass from being activated.

## 0.2.7, 2026-12-12

For game build v200596 ("Update 2 - Patch 2").

- The pre-order pack comes along if your Quest or Venture has it.
- Improvements for players importing their game and saves from Venture.
- Improvements to Venture save management.
- Default Spectator frame cap has been adjusted to 60 FPS (from 120 FPS).
- RETUBED now warns you when your file path is too long.
- Added a bypass for builds with different checksums.
- New **Zip my logs...** button in Options for easier bug reports.
- New **Check for updates** button.
- The window now says when Venture saves were left out because those slots already hold saves on this PC.

## 0.2.6, 2026-12-12

For game build v200596 ("Update 2 - Patch 2").

- RETUBED.exe has an icon.
- Fixed bullets getting lost when they hit two or more surfaces at once. This also stops the error messages that flooded the log during big firefights.

## 0.2.5, 2026-12-12

For game build v200596 ("Update 2 - Patch 2").

- All text is now in American English: the window, the setup messages, and the guides.

## 0.2.4, 2026-12-11

For game build v200596 ("Update 2 - Patch 2").

- The first page asks where your copy of the game is: your Quest, the Venture emulator on this PC, or a folder.
- Saves from Venture are brought over: with the setup, and from the Saves page.
- Options no longer opens empty.

## 0.2.3, 2026-12-11

For game build v200596 ("Update 2 - Patch 2").

- RETUBED has a window now: set up, play, and update with one button each.
- The save manager is a page of that window. Drag a save onto another slot to copy it across or to swap two.
- It asks once whether it may check for updates. With a yes, an Update button appears when there is a newer version.
- Updates download only the files that changed (usually under 1 MB instead of 200 MB).

## 0.2.2, 2026-12-11

For game build v200596 ("Update 2 - Patch 2").

- Finger poses for Valve Index (Knuckles) and Steam Frame.

## 0.2.1, 2026-12-10

- The setup no longer runs out of memory on a 16 GB PC.
- Faster setup: the game code is recovered in one pass.
- The setup shows the USB connection type and the copy speed.

## 0.2.0, 2026-12-10

- Works with the game's Update 2 - Patch 2 (build v200596).
- Fixed a knife held blade down sitting crooked in the hand.
- Fixed the bathroom void not killing you while standing.
- The game pauses while a headset menu is open.
- Valve Index: finger tracking and a better grab.
- PlayStation VR2 (experimental): adaptive triggers and headset vibration.
- Foveated rendering (experimental, off by default).
- Update by dragging a new zip onto `RETUBED.exe`.
- Spectator camera defaults: Barrel lens at strength 5, Smoothness 30.

## 0.1.0, 2026-12-09

- First release, for game build v200584.
