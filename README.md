# MFG Unlocker GUI

A portable Windows app for [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker). Pick a game,
check which executable it runs, install the mod and tune frame generation. The app reads the
mod's status and logs so you can compare what you requested with what the game actually used.

[Download for Windows x64](https://github.com/lashmanRB/MFG-Unlocker-GUI/releases/latest/download/mfg-unlocker-gui.exe) | [Release notes and checksum](https://github.com/lashmanRB/MFG-Unlocker-GUI/releases/latest) | [First run](#first-run) | [Settings](#settings) | [Troubleshooting](#troubleshooting)

![Game library, frame generation controls and a sample session graph](docs/overview.png)

The screenshots show sample installations of different mod versions. Session figures are examples,
not benchmarks.

**Upgrading from 2.0.x:** Accept the in-app update, or close the app and replace `mfg-unlocker-gui.exe`
in its existing folder. Keep `data` beside it for your installation records and backups. Close
modded games first. [Automatic mod updates](#updates) are on by default at startup and on rescan.

## What's new in 2.1.0

- The library stays beside the selected game. Search with **Ctrl+K**, filter by installation or
  compatibility, or open **Issues** to see why a recorded session failed.
- The main screen puts quick controls beside **Last session**. Quick changes save immediately.
  **Game settings** gives you a draft to review before saving.
- [MFG Unlocker v1.8.2](https://github.com/dashdogy/MFG-Unlocker/releases/tag/v1.8.2) settings include
  native DLSS quality, custom render percentages and dynamic resolution limits. The editor also
  covers advanced overrides and the frame cap for Elden Ring and Sekiro.
- **Manage mod** shows the executable, proxy and files the app owns. You can review a switch to a
  different executable, restore a previous build or uninstall the mod.
- **Updates** separates mod updates from application updates. Background work shows its current
  stage in the status bar. Open the gear menu to adjust zoom, hints, number dragging, surface grain
  and reduced motion.

## First run

1. Put `mfg-unlocker-gui.exe` in a writable folder and run it. The app scans installed Steam games
   and caches the result. The mod is downloaded separately from its GitHub releases. The app checks
   the archive against the published SHA-256 when GitHub supplies one.
2. Select a game. Click its compatibility badge to check the detected renderer, components and
   community reports. These are clues, not a guarantee that the mod will load.
3. Close the game. Choose **Install mod** and check the executable. For an Unreal game this is often
   the `-Shipping.exe` in `Binaries\Win64`, not the launcher at the top of the game folder.
4. Choose a proxy name and review the optional runtime. Click **Review install**, read the file
   changes, then confirm **Install mod**. Choose **Guided setup** if you want help with the profile.
5. Launch the game and check **Live status**. If the mod did not load, see [Troubleshooting](#troubleshooting).

Avoid online games and games protected by anti-cheat. A proxy DLL can trigger anti-cheat even if
you are only changing graphics settings.

## The game list

### Many games at once

Ctrl+click to add a game or Shift+click to select a range. Right-click a selected row or press
Shift+F10 to open **Install mod**, **Uninstall mod** or **Clear selection**.

Use **Ctrl+A** with a game row focused to select the visible games. Check each proxy name in the
review. A locked folder fails on its own row, so you can retry failed games without reinstalling
the successful ones. **Undo batch** is available from the results while the backups are still held.
Bulk uninstall restores and pins a saved previous build when available. For a full removal in that
case, use **Uninstall mod** on the individual game.

![Checking the target executable and proxy name for each game before a batch install](docs/bulk.png)

### How Steam is found

The app looks for Steam in this order:

1. `HKCU\Software\Valve\Steam`, value `SteamPath`
2. `HKLM\SOFTWARE\WOW6432Node\Valve\Steam`, value `InstallPath`
3. `HKLM\SOFTWARE\Valve\Steam`, value `InstallPath`, including the 32-bit registry view
4. `%ProgramFiles(x86)%\Steam`, and the literal `C:\Program Files (x86)\Steam` as a last resort

A candidate is only accepted if the folder exists. For a missing library, open **Rescan** >
**Choose steamapps** and review the games before merging them. Libraries come from
`steamapps\libraryfolders.vdf`, both the modern layout (`"0" { "path" "D:\SteamLibrary" }`) and the
old one where the number maps straight to a path. Installed games come from
`steamapps\appmanifest_<appid>.acf`: the app needs `StateFlags` bit 4 (fully installed) and an
existing `steamapps\common\<installdir>` folder, and it skips the Steamworks redistributables.

### Choosing the executable

The scan walks up to four levels deep, stops after 4000 directories, skips content, movie, audio,
redist, EasyAntiCheat and BattlEye folders, and keeps `.exe` files of at least 512 KB. It then scores
the survivors: a name matching the game or folder wins, `-Shipping` and `Win64` get a bonus, anything
called launcher gets pushed down, and file size only breaks ties. Up to 24 candidates are kept and you
can pick another one under **Executable**. For an installed game, **Review switch** shows both
locations before the app removes the old proxy and installs the new one. It does not move your
settings between folders.

### Games outside Steam

Choose **Add game**, select the game's folder and confirm the name and executable. The app checks
that the executable is inside the folder and refuses duplicate folders.

## Compatibility

The app looks for a native DLSS Frame Generation integration first. When one is present it reports
the existing hook path. When one is absent, the **scene feed** looks for the
game's depth, motion vectors and camera while it draws, then adds frame generation, and DLSS or
DLAA where the game's renderer supports it. That works in 64-bit DirectX 11, DirectX 12 and Vulkan
games across Unity, Unreal Engine and other engines, without a per-game profile. DirectX 9 and
32-bit games are not supported directly. 2D and Vulkan games get frame generation only. The compatibility chips are
still a guide, not a promise. The runtime status and log after a launch are the real answer.

### The files the mod hooks

The scan looks in the folder of the chosen executable, its parent and its grandparent, and in the
`Plugins\<name>\Binaries\ThirdParty\Win64` folders Unreal games keep DLSS and Streamline in:

| Found | Meaning |
| --- | --- |
| `nvngx_dlssg.dll` or `sl.dlss_g.dll` | the game ships DLSS Frame Generation |
| `sl.interposer.dll` or `sl.common.dll` | the game ships NVIDIA Streamline |
| `nvngx_dlss.dll` | DLSS Super Resolution only, no frame generation |
| `vulkan-1.dll` | a Vulkan runtime is present; a 64-bit Vulkan game may work with the scene feed |
| `OptiScaler.ini` or `OptiScaler.dll` | OptiScaler is installed here, which changes the install route |

Frame generation plus Streamline reads as **hooks found**. Frame generation alone reads as
**likely**, because the mod can often attach to a statically linked integration too. Files on disk
are not the only route any more.

For a game without DLSS Frame Generation files, the app reads the executable's PE machine field
(32-bit or 64-bit) and looks for DirectX 11, DirectX 12 or Vulkan renderer names in the executable
and, for Unity games, in `UnityPlayer.dll` and `GameAssembly.dll`. A 64-bit game with one of those
renderers reads as **scene feed**. A 64-bit game whose renderer cannot be identified reads as
**check renderer** and is still offered: it may be a scene-feed game. A 32-bit executable or a
DirectX 9 or 10 game is labelled with the reason it does not fit the scene feed. All chips have
more detail in **Assessment** and **Components**. Check **Manage mod** for the runtime decision.

The **Compatible** filter includes native frame-generation hooks and scene-feed targets. The
**No DLSS** filter lists only games using the new scene-feed path. A game need not ship a single
DLSS DLL to be worth installing now.

### Scene feed setup

On an RTX 20, 30, 40 or 50 card, a game without DLSS needs the `RTXMFG-Streamline` folder from the
mod download, holding `sl.interposer.dll` and its licences. NVIDIA driver 621.24 or newer supplies
the rest; with an older driver, copy `nvngx_dlssg.dll` and `nvngx_dlss.dll` into that folder as well.
The app extracts the runtime folder from the archive along with `MFGUnlocker.dll`. When the app
recommends the runtime, **Include Streamline runtime** is on by default. Turn it off to install
only the proxy. Uninstall removes the runtime only if the app installed and recorded it.

On AMD and Intel cards, the mod offers XeMFG through OptiScaler or standalone, not DLSS upscaling.
XeMFG standalone is in the XeMFG settings and needs Intel's `libxess_fg.dll` and `libxell.dll` in
`RTXMFG-XeSS` beside the mod; the app does not supply those files. OptiScaler's FSR, XeSS and DLSS
inputs remain OptiScaler's setup and are not installed by this app.

In-game status and log files now live under `MFG-Unlocker` beside the executable. The mod creates
that folder on its first v1.8 launch and moves files from older versions into it. The app reads and
writes there as soon as the folder exists; before that it uses the files beside the executable,
which the mod will move. Existing settings carry over.

### NVIDIA's list

NVIDIA publishes a per-title table of DLSS overrides, including the Multi Frame Generation multiplier
they allow. The app downloads it once a week into `data\nvidia-overrides.json` and matches your game
names against it, with a tolerance for edition suffixes. **Rescan** > **Refresh all** requests a
fresh list and checks the library and releases again.

| Tier | Meaning |
| --- | --- |
| 6X MFG | NVIDIA publishes a 6x ceiling for the title |
| 4X MFG | NVIDIA publishes a 4x ceiling |
| Frame Generation, no MFG override | frame generation is listed, but no MFG multiplier |
| not listed | no entry, so the multiplier comes from the game's own integration |

When the probe finds no frame generation files but NVIDIA does list the title, the state becomes
**likely** and a note says so: the plug-in probably comes from the NVIDIA app rather than the game
folder. That is the native DLSS route. A title with no NVIDIA entry can still use the scene feed.

## Community notes

Some games need a nudge the scan cannot see: a launch option, a preset that avoids a freeze, a proxy
name another mod already owns. The app ships a small curated notes file for that, matched by Steam
app id, gathered from the mod's pinned compatibility thread, its compatibility-labelled issues and
its per-game filename table.

A document icon in the library marks a game with reports. Open the badge beside the game's name
to read the verdict and follow the source links. You can also search the full list of reports.

The file is part of the app and is refreshed with each release, so the notes never depend on a live
GitHub search. Folders added by hand have no app id and cannot be matched, so they show no notes.

## Installing the mod

### Proxy names

A DLL only gets loaded if something imports it by name, so the mod masquerades as a DLL the game
already loads and forwards the real calls. The mod supports 19 names (`version.dll`, `winmm.dll`,
`dinput8.dll`, `dxgi.dll`, `wininet.dll`, `winhttp.dll`, `dsound.dll`, the `d3d9`/`d3d10`/`d3d11`/
`d3d12` family, the `xinput` family, and the two Bink DLLs).

The picker only offers names that can work in that folder:

- **free** names, where nothing exists at that path, listed as plain filenames
- the name this app already installed, marked `(installed)` and selected first
- Bink names, marked `(bink route)`, and only when the game ships that DLL

Names the game already occupies are not offered at all, and the app refuses to write over a file it
did not put there.

### The Bink route

Games that play Bink video import `binkw64.dll` or `bink2w64.dll` from their own folder, early in
startup, which makes it a reliable hook point when nothing else is free. Since only one file can hold
that name, the app moves the game's copy to `binkw64Hooked.dll`, puts the mod under the original name,
and the mod loads the renamed DLL back so video keeps working. Uninstall reverses both steps.

There is nothing to back up for a free name, because nothing was there.

### Restore or uninstall

Open **Manage mod** > **Game files** to see what the app installed. Close the game before making
changes. Check the paths and the list of files in the confirmation dialog.

- To go back one version, open **Installation** and choose **Restore** beside the saved build.
  The game stays modded. The app pins that version so the next refresh won't replace it.
- To remove the mod from one game, choose **Uninstall**. The app removes the tracked proxy,
  restores the original Bink library if needed and leaves settings, presets and logs in place.

## Updates

**Updates** > **Mod** shows the latest release, the cached package and any older installations.
**Check again** checks releases and can download a package without changing any game folders.
**Update all** lets you review eligible games and their install paths before you confirm.

Automatic updates run after the startup scan and on library refreshes. They only update existing,
older installations. Turn **Automatic updates** off to review updates yourself, or use **Pin** on
an older installation to exclude it from automatic updates and **Update all**. The list explains
other exclusions, such as OptiScaler or a proxy the app cannot verify.

For the GUI itself, open **Updates** > **Application** > **Review update**. Apply or discard any
drafts before confirming the restart. The app replaces its own executable and keeps `data`.

## Settings

The frame generation controls on the main screen save immediately. After a save, you have 5.5
seconds to click **Undo** in the notification and restore the previous settings. Some changes
need a game restart.

Open **Game settings** to edit a draft instead. Press Ctrl+F to find a setting by label or file key.
Orange dots mark changes. **Review changes** compares them with the saved profile. **Apply settings**
(Ctrl+S) writes the changes, and **Revert** drops them. **Keep draft** lets you come back to that
game later while the app stays open. Drafts don't survive a restart.

**Guided setup** is offered after installation and is also available in **Game settings**.
On the review screen, select any row to go back to that choice before applying the profile.

![Guided setup review with frame generation, DLSS quality and preset choices](docs/guided-setup.png)

### Import settings

Open **Settings files** > **Read settings files** and select a control JSON, a settings INI or both.
Check the proposed values, especially any folder paths. Choose **Keep current** for values you
want to skip, then **Review draft**. Nothing is written to the game until you apply the draft.
The app preserves unrelated keys in the game's files.

### Frame generation and native DLSS

For games with built-in DLSS, **Game** leaves resolution to the game. Choose **DLAA**, **Quality**,
**Balanced**, **Performance**, **Ultra Performance**, **Custom** or **Dynamic** to override it.
Custom sets 30% to 100% of each output dimension. At 50%, the game renders a quarter of the pixels.

Dynamic adjusts resolution to meet the same FPS target as Dynamic MFG, even with frame generation
off. Set the lower limit to 30% to 100% and the upper limit to 50% to 100%. The sliders move together
if the limits cross. Ctrl+click a slider to enter an exact percentage.

![Dynamic DLSS resolution limits and the shared target frame rate](docs/settings.png)

| Setting | Values | What it changes |
| --- | --- | --- |
| Mode | Follow game, Fixed, Dynamic | Follow keeps the game's own requested multiplier, Fixed holds one value, Dynamic chases a target frame rate |
| Multiplier | Off (1x), 2x to 6x | Total frames displayed per rendered frame. At 3x, one is rendered and two are generated. Off keeps upscaling without adding frames |
| Dynamic target | Lock to refresh rate, or 1 to 1000 FPS | Shared by Dynamic MFG and Dynamic DLSS. Includes generated frames. The lock writes 0 to the control file |
| Dynamic maximum | Driver default, Up to 2x to 6x | Caps NVIDIA Dynamic MFG. Driver default leaves the NVIDIA app's limit in charge; the mod applies a change while the game runs |
| DLSS-G preset | Game / driver, A, B, C | C needs DLSS-G 310.9.16 or newer; applies live in DirectX 12 games, a Vulkan game needs a restart |
| VSync | Game default, Off, On | Off presents the game's frames without VSync; NVIDIA Control Panel settings still win |
| Reflex FPS limit | 0 to 1000 | 0 leaves the game's own limiter alone; unavailable while Dynamic is selected |
| Super Resolution preset | Game / driver, J, K, L, M | Switches live in DirectX 12 games without OptiScaler. K is the transformer model with the best image quality, J is the same model with a little less ghosting and more flicker, L and M are the newer presets meant for Ultra Performance and Performance |
| Ray Reconstruction preset | Game / driver, D, E, F | D is the first transformer model, E the newer one that games with a depth of field guide need, F is the second generation model (RR2) and needs NVIDIA driver 580 or newer |
| Language | Auto, English, Chinese, Ukrainian, Italian, Swedish, Turkish, Vietnamese, Spanish, Korean | Menu language only, diagnostics stay in English |
| Menu key | any single key | Stored as a Windows virtual key code; empty keeps the mod's default, Backspace |
| Pinned FPS | on, off | Small real and generated FPS readout in the corner while the menu is closed |
| Layout scale | number | Menu scale override, empty means the default |
| RTX 30 flip metering | Inherit, On, Off | Inherit removes the key so the mod's default applies (on); Off returns to the older pacing |
| GPU name override | on, off | RTX 30 only: the game is told it runs on an RTX 4090 and offers its DLSS Frame Generation option. Same switch as "Game FG option: Unlock" in the mod's menu; off by default |
| Interval logging | on, off | Extra per-frame timing lines in the runtime log |
| Generated-only debug | on, off | Mod debugging switch, leave off |

### Keybinds and XeMFG

**Keybinds** lets you assign the mod's fifteen actions to Ctrl/Shift/Alt combinations or mouse
buttons 4 and 5. Clearing an action leaves it unbound. **In-game menu** controls the latency
monitor and pinned readouts. **Diagnostics** controls log files and the latency probe CSV.

**XeMFG** carries the experimental standalone settings:
frame count, dynamic target, rounding, flip queue, pacing and the route choice. Auto runs behind
the game's own DLSS Frame Generation in DirectX 12, where the frame count is fixed; takeover always
takes the swap chain over. **Block HUD-less image** makes DirectX 12 XeMFG ignore the game's
HUD-less picture on both routes, which can stop menus and the cursor moving at the base frame rate.
It needs Intel's XeSS runtime in `RTXMFG-XeSS` beside the mod; the app does not ship it.

### Scene feed settings

The **Scene feed** section is for games that do not ship DLSS. It is read from and written to the
`[SceneFeed]` section of the preferences file. **Scene feed** is the master switch; changes to it
take effect after restarting the game. `Enabled`, `BridgeVulkan`, `Dlss`, `Jitter`, `DlssMode`,
`MipBias`, `OptiDlssMode`, `OptiUpscaleOnly`, `LayerView`, `LayerViewOpacity`, `LayerViewHudless`,
`GameMotionBlur`, `GameTaa` and `GameSpeed` are exposed.

| Setting | Values | What it changes |
| --- | --- | --- |
| Scene feed | on, off | Enables scene capture and the DLSS or XeMFG integration in games without a native integration |
| Vulkan bridge | on, off | Adds frame generation with the game's own upscaling. Dynamic MFG is unavailable. Restart the game after changing this |
| DLSS Super Resolution / DLAA | on, off | Runs the scene feed's DLSS on the finished frame |
| Sub-pixel jitter | on, off | Moves the game's viewport by a fraction of a pixel while DLSS runs; turn off if the picture shakes |
| Scene feed DLSS quality | DLAA, Quality, Balanced, Performance, Ultra Performance, Dynamic | Separate from native DLSS quality. Defaults to Performance and has no Custom mode |
| Texture mip bias | Auto, Sharp, Off, fixed values or Custom | Adjusts texture detail while DLSS upscales. Sharper textures may shimmer |
| Layer view | Off, Depth, Motion vectors, Vector check, Depth, vectors and picture | Draws what the frame generator receives, over the frame, for diagnosing a bad picture |
| Layer view opacity | 10% to 100% | Opacity of the diagnostic view over the frame |
| Keep layer view out of generated frames | on, off | Keeps the diagnostic view still in generated frames |
| OptiScaler DLSS quality | Auto, DLAA, Quality, Balanced, Performance, Ultra Performance | Auto follows OptiScaler's own ratio and overrides; a fixed value applies to this feed |
| OptiScaler upscaling only | on, off | Sends the feed to OptiScaler's upscaler without frame generation; set it before launch |
| Keep game motion blur | on, off | Off leaves out the game's motion blur while the feed runs |
| Keep game temporal anti-aliasing | on, off | Off skips the game's own temporal anti-aliasing while the feed's DLSS runs |
| Hold game at 60 FPS | on, off | Holds games whose physics depend on frame rate, such as Fallout 4 and Skyrim, at 60 FPS while generated frames are added on top |

### Compatibility and advanced settings

For Elden Ring and Sekiro, **Compatibility** > **Unlock 60 FPS limit** sets the cap before frame
generation. Use 0 to follow the display or enter 30 to 360 FPS. Only play modded Elden Ring offline
with Easy Anti-Cheat off. If you're using OptiScaler, this section also controls which menu opens.

**Advanced** exposes overrides such as `ObserveVulkan`, `PictureLayers`, `DepthContents` and
`InterfaceStands`. Only changed overrides are written. The Witcher 3 hair settings go in a separate
`RTXMFG.RtxHair.ini` file.

### DLSS 5 looks

DLSS 5 controls require the `nvngx_dlssnr.dll` provider. The preset list is saved separately in
`RTXMFG-Dlss5Presets.txt`, one `DLSS5-` share code per line. **Use** loads a look into the draft.
**Import code** accepts a code pasted on its own or inside a message. Apply the draft to change
the active settings.

Under **From mods**, paste INI sections, choose **Read mod INIs** or **Import from game folder**.
This adds presets without changing the current look. From
`ReShade.ini` it reads the RenoDX DLSS slots `[RENODX-DLSS-preset1]` to `[RENODX-DLSS-preset3]`
with their shared `[RENODX-DLSS]` settings, and the flat `[RenoDX.DLSS5]` settings. From
`OptiScaler.ini` it reads `[DlssNr]`, including the stage, transfer and halo controls, working
scale and second-pass settings. Each look joins the preset list as **RenoDX DLSS** (or
**RenoDX DLSS #1**, `#3` and so on when several slots are saved), **RenoDX DLSS5**, or
**OptiScaler NR**. A look already saved under any name is skipped, and an OptiScaler section that
still has only its `auto` defaults is not treated as a saved look. The other mods' files are only
read. Imported presets can carry the advanced pass, blend and halo values, which can be used and
shared as codes but stay editable only in the mod's own menu.

## Diagnostics

Open **View diagnostics** under **Last session**. For a recorded run, check **Run details**.
Failed runs also have a **Log excerpt**. **Copy report** puts the session summary on the clipboard.
Check it for local paths before sharing. A missing session does not mean the mod failed.

![Live status showing a sample frame rate trend and the requested and applied multipliers](docs/diagnostics.png)

**Live status** checks `RTXMFG-Universal.status.json` every two seconds while open. The graph
keeps up to 30 distinct live updates with both FPS values. Reading the same heartbeat twice does
not add another point. **Open status file** opens the mod's original data.

| Field | Meaning |
| --- | --- |
| Applied multiplier | what the running Frame Generation pipeline ended up with, and whether it matches the saved request. While Dynamic is active the app shows the running dynamic multiplier when the status reports one |
| Dynamic | whether the mod is chasing a target frame rate right now |
| Safe maximum | the smallest of the provider's compiled capacity and NVIDIA's per-title ceiling |
| Dynamic maximum | Driver default or the saved Up to limit, the runtime ceiling when known, and a restart warning when a live change did not reach the plug-in |
| Protocol | the status file version the mod writes |
| Real FPS, generated FPS | measured rates; a wide gap is the point of MFG |
| Patch route | how the mod applied frame generation |
| NVIDIA profile | the profile NVAPI resolved for the running executable |

The Runtime block is the "did it actually attach" answer: hook bridge loaded, the game's frame
generation state, whether the mod applied its request, the graphics API, GPU family, NVIDIA tier,
the Streamline `setOptions` result code (0 is accepted) and the status protocol. It also shows the
game engine and renderer the mod discovered, scene-feed state when the status carries it, XeMFG
when active, and which other mod owns DLSS 5 if another add-on is already rendering it.

When the mod's latency monitor is running, a **Latency** block shows mean, p99, real, game, frame
generation and display latency in milliseconds, with the monitor state and the snapshot age. The
mod writes the status file on state changes and every 30 seconds since v1.7.1, so the heartbeat
bands follow that cadence instead of calling an idle running game dead.

The Logs block lists every `RTXMFG-*.log` in the active mod data folder, newest first. Each launch
keeps the previous runtime log as `.previous.log`, so a crash can be compared against the run
before it. Logs land in `MFG-Unlocker`, beside the executable for older builds, or in `%TEMP%` when
the game folder is read only.

## Files and folders

Beside the game executable that you selected:

| File | Who owns it |
| --- | --- |
| the proxy DLL you picked | this app copies and removes it |
| `<name>Hooked.dll` | only on the Bink route: the game's own DLL, renamed, restored on uninstall |
| `RTXMFG-Streamline\` | optional runtime copied from the mod download; contains `sl.interposer.dll` and its licence files |
| `RTXMFG-XeSS\` | Intel runtime you provide for standalone XeMFG; the app does not add or remove it |
| `MFG-Unlocker\` | mod v1.8's data folder: settings, status, logs and DLSS 5 presets. Keep it to retain settings after removing the mod |
| `MFG-Unlocker\RTXMFG-Universal.json` | the mod reads it at startup; this app edits it |
| `MFG-Unlocker\RTX40MFG-UI.ini` | menu, scene feed and advanced preferences |
| `MFG-Unlocker\RTXMFG.RtxHair.ini` | optional hair overrides for The Witcher 3 |
| `MFG-Unlocker\RTXMFG-Universal.status.json` | written by the mod while a game runs; this app only reads it |
| `MFG-Unlocker\RTXMFG-*.log` | written by the mod; this app only reads it |
| `MFG-Unlocker\RTXMFG-Dlss5Presets.txt` | saved DLSS 5 share codes; this app edits it through the preset controls |

On builds before v1.8 the data files sat directly beside the executable. The first v1.8 launch
moves them into `MFG-Unlocker`. The app looks there first and falls back to the old location until
that folder exists.

Next to this app's own executable:

| File | Contents |
| --- | --- |
| `data\store.json` | extra Steam libraries, manual games, chosen executables and installation records |
| `data\scan-cache.json` | cached library scan: detected executables, renderers, compatibility and cover URLs, checked against Steam manifests and app records |
| `data\window.json` | last window position, size and maximized state |
| `data\release\` | downloaded mod builds and the release check cache |
| `data\backups\` | mod builds kept aside so an update or reinstall can be undone |
| `data\nvidia-overrides.json` | NVIDIA's per-title list, refreshed weekly |
| `data\steam-covers.json` | cover art URLs resolved from Steam's store API, refreshed monthly |
| `data\update\` | a downloaded app update, staged there before it is swapped in |
| `data\ui.json` | zoom, library order, appearance, controls, automatic mod updates and pinned games |

While an update replaces the app, the previous build briefly sits beside it as
`mfg-unlocker-gui.exe.old`. The new build deletes it on its first start.

## Portable

Everything the app keeps lives in that `data` folder, so copying the `.exe` together with the folder
moves the whole state. Nothing is written to AppData, nothing is written to the registry: Steam and
the graphics card are only read from there. There is no installer on purpose. Uninstalling the app
means deleting the exe and its data folder after uninstalling the mod from each game.

## Requirements

- Windows 10 or 11, x64
- For DLSS MFG: an RTX 20, 30, 40 or 50 card. RTX 20 and RTX 30 are experimental in the mod itself
- Native frame generation needs a Streamline DLSS Frame Generation integration, or one supplied by
  the NVIDIA app. The mod's README and the app's community notes carry the per-game caveats
- The scene feed needs a 64-bit DirectX 11, DirectX 12 or Vulkan game and works without a DLSS
  integration. See [Scene feed setup](#scene-feed-setup) for the RTX runtime and the extra DLLs
  needed with NVIDIA drivers older than 621.24
- XeSS MFG through OptiScaler works on NVIDIA, AMD and Intel cards, but that route is set up in
  OptiScaler, not here. Standalone XeMFG needs the Intel runtime files under `RTXMFG-XeSS`

## Build from source

Use current stable Rust with the `x86_64-pc-windows-msvc` target and the Visual Studio C++ build
tools. No Node runtime or WebView is needed.

```text
cd src-tauri
cargo test --locked
cargo build --release --locked
```

The output is `src-tauri/target/release/mfg-unlocker-gui.exe`.

The build script downloads Onest and its licence from a [pinned Google Fonts revision](https://github.com/google/fonts/tree/38f49ace70adb7c6cfa5953562eba3fd59a01cb7/ofl/onest)
and checks both SHA-256 hashes before embedding them. For a local copy, set `ONEST_FONT_DIR` to the
folder containing `Onest[wght].ttf` and `OFL.txt` from that revision. `CARGO_NET_OFFLINE=true`
skips the font download and requires cached Cargo dependencies. If the font or licence is unavailable
or fails verification, the app builds with Geist instead.

The Rust side lives in `src-tauri/src`: `steam.rs` reads Steam, `gamedir.rs` walks game folders,
`compat.rs` and `nvidia.rs` judge compatibility, `release.rs` handles GitHub, `install.rs` and
`store.rs` own install state and undo, and `settings.rs` and `status.rs` handle the mod's files.
The UI is native Rust in `src-tauri/src/rune_ui`, drawn by [Rune](https://github.com/anomalyco/rune).

## Troubleshooting

**The in-game menu never appears.** Check the menu key (Backspace by default) and make sure the
proxy is beside the game executable rather than a launcher. Check **Runtime** and **Logs** for
evidence that the mod loaded. If the game never loads that proxy name, try another free name such
as `winmm.dll` or `dinput8.dll`, especially for Vulkan.

**A game without DLSS still shows no DLSS or frame generation.** Check **Assessment** for a 64-bit
renderer, then **Manage mod** > **Game files** for the [runtime](#scene-feed-setup). In **Game
settings** > **Scene feed**, enable the feed and restart the game. Vulkan uses the game's own
upscaling. Check **Runtime** after launch for the detected renderer and feed state.

**The Frame Generation option is greyed out on an RTX 30 card.** Try **GPU name override** and
restart the game. It reports an RTX 4090, so the game may also suggest settings for a 4090.

**An update was skipped.** Check **Updates** > **Mod** for a pin or other reason. If the game was
running, close it before retrying. Check the executable and proxy path before replacing anything.

**Install or uninstall says the DLL is still in use.** A running game keeps the mod DLL mapped, and Windows
will not let anything replace or delete a mapped file. Close the game, then press the button again.

**Install says the folder needs administrator rights.** The game folder is not writable by your user,
so the app will not pretend the copy succeeded. Start the game folder from a writable library, or run
the app as administrator deliberately.

**NVIDIA data is unavailable.** Reconnect and use **Rescan** > **Refresh all**. A game with no
match in the downloaded list may still work through the scene feed.

**Offline.** Scanning, uninstalling, editing settings, reading logs and installing from an already
cached build all work without a network. The release check and the NVIDIA list need one the first
time.

**Anti-cheat.** A proxy DLL in a game folder can look like a cheat to kernel anti-cheat. That risk
exists with the mod alone, and online games are the wrong place to test any of this.

## Credits and licence

CC0 1.0 Universal. To the extent possible under law, lashman has waived all copyright and related or
neighbouring rights to this work, so it is public domain: use it, change it, ship it, no attribution
needed. The full text is in [LICENSE](LICENSE).

- [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) is the mod itself, MIT licensed. It is not
  included here. Its DLL embeds Intel XeSS program data under Intel's terms, which is why the app
  downloads it at run time instead of shipping it.
- NVIDIA's per-title DLSS override data is fetched from NVIDIA's own site.
- The interface is built with [Rune](https://github.com/anomalyco/rune), a native Rust UI toolkit.
- Icons come from [Hugeicons Core Free](https://hugeicons.com) (Stroke Rounded, MIT). Onest, Geist
  and JetBrains Mono are under the SIL Open Font License.
- Other dependencies keep their own licences (MIT and Apache-2.0).

Not affiliated with the mod's author, NVIDIA or Intel.
