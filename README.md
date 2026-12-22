# MFG Unlocker GUI

A Windows front end for [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) v1.8.1, the mod
that adds DLSS Multi Frame Generation, DLSS and DLAA to games, including 64-bit DirectX 11,
DirectX 12 and Vulkan games that never shipped DLSS.

The mod is a proxy DLL: you rename it, copy it beside the game executable and edit a JSON file to
change a preset. This app does that part. It scans Steam, decides which of your games the mod can
hook, installs and updates the DLL for you, edits the mod's settings while the game is closed, and
shows what happened the last time a game ran. The mod itself is not bundled; the app downloads it
from the mod's releases and checks the published SHA-256 before copying anything into a game folder.

![MFG Unlocker GUI](docs/overview.png)

## What it does

- Finds Steam through the registry, reads every library folder Steam knows about, and lists the
  games that are actually installed, not the ones that are only in your account.
- Picks the executable the mod should sit next to. This matters: the mod's files live beside the game
  binary, so an Unreal game ends up in `Binaries\Win64`, not in the game root.
- Checks for existing DLSS and Streamline files, reads the executable's bitness and renderer
  names, and separates games with a DLSS Frame Generation integration from 64-bit DirectX 11,
  DirectX 12 or Vulkan games the v1.8.1 scene feed can serve. NVIDIA's published per-title list is
  shown beside both.
- Carries curated community notes per game, matched by Steam app id: the tweaks and traps other
  players reported for that title, each with a link to its source, plus a shortcut to the mod's
  compatibility issue list.
- Installs the mod DLL under a proxy name that is free in that folder, takes care of the Bink route
  when a game links Bink video, and refuses to overwrite anything the game ships.
- Installs the optional `RTXMFG-Streamline` runtime from the v1.8.1 download for RTX games without
  DLSS, and records it as part of that install.
- Undoes an install completely: removes the DLL, gives the game's own Bink DLL its name back,
  removes a runtime the app added, and restores the mod build that was replaced.
- Checks the mod's releases on startup, downloads a new build, and moves every installed game to it.
  An **Update all** button in the top bar does the same on demand for every game the app has already
  modded, with the count and the target build in its tooltip.
- Updates itself the same way: the app asks GitHub for its own newest release on startup and on
  **Refresh**, downloads the exe, swaps it in place and restarts. One prompt, no installer, no trip
  to the releases page.
- One **Refresh** button in the top bar pulls everything again in one go: the mod release, the app
  itself, NVIDIA's per-title list, cover art and the game list.
- Saves the scanned library in `data\scan-cache.json`. Later launches show that list straight away
  and check the Steam manifests and app records before reusing it. A refresh, or a changed manifest,
  shows stage text and a progress bar while folders are inspected.
- Edits the mod's settings from outside the game: frame-generation mode with Off or a fixed
  multiplier, Dynamic's maximum multiplier, DLSS and DLSS-G presets, pacing, menu and keybinds,
  XeMFG standalone including Block Hudless, and Scene feed controls for DLSS without a game
  integration.
- Reads the mod's status file and logs from its `MFG-Unlocker` folder. Diagnostics includes the
  running dynamic multiplier, the applied dynamic ceiling, detected game engine and renderer, and
  XeMFG state when the mod reports it.
- Keeps everything in one folder next to its own exe: no installer, no AppData, no registry writes.
- Remembers its window position and size, and has a UI zoom control for small monitors.

## Why a front end exists

The mod's own [README](https://github.com/dashdogy/MFG-Unlocker#install) explains the manual route:
close the game, rename `MFGUnlocker.dll` to a DLL name the game loads early, place it beside the
actual game executable, launch the game, press Backspace for the in-game menu, then edit
`RTXMFG-Universal.json` or `RTX40MFG-UI.ini` by hand for anything the menu does not expose. Every step
has a trap: the wrong proxy name means the mod is never loaded, the wrong folder means it is loaded
from a launcher nobody reads, and a stray `version.dll` in the game folder is exactly how players
break games.

This app keeps the record of what it changed (`data\store.json`) so installing, updating and undoing
are all reversible, and it only writes files it can name.

## First run

1. Take the executable from the [latest release](../../releases/latest) (or build it yourself) and
   put it in a folder you can write to. A Program Files folder needs administrator rights, which the
   app does not ask for.
2. Run it. The first scan reads your Steam libraries and shows a progress bar while it checks game
   folders. Later launches show the saved library immediately and only rescan when something in
   the manifests or app records changed, or when you press **Refresh**.
3. The app checks the mod's releases and downloads the current build into `data\release` before you
   install anything.
4. Pick a game on the left, then press **Install** and choose a proxy name.

## The game list

### Many games at once

Ctrl click adds a game to the selection, shift click takes the range from the game on screen, and a
right click on the list opens the menu for whatever is selected: **Install mod**, **Uninstall mod**,
**Clear selection**. The same two actions sit above the list once more than one game is picked.

The bulk install walks each game's folder for a free proxy name, shows the one it picked per row, and
installs them one after another with a status per game, so a folder that is locked or missing a free
name fails on its own row instead of stopping the rest. Bulk uninstall works the same way, and an
undo that finds a build kept aside puts that build back rather than leaving the game without one.

![Bulk actions](docs/bulk.png)

### How Steam is found

No paths are hardcoded. The app tries, in order:

1. `HKCU\Software\Valve\Steam`, value `SteamPath`
2. `HKLM\SOFTWARE\WOW6432Node\Valve\Steam`, value `InstallPath`
3. `HKLM\SOFTWARE\Valve\Steam`, value `InstallPath`, including the 32-bit registry view
4. `%ProgramFiles(x86)%\Steam`, and the literal `C:\Program Files (x86)\Steam` as a last resort

A candidate is only accepted if the folder exists. Libraries come from
`steamapps\libraryfolders.vdf`, both the modern layout (`"0" { "path" "D:\SteamLibrary" }`) and the
old one where the number maps straight to a path. Installed games come from
`steamapps\appmanifest_<appid>.acf`: the app needs `StateFlags` bit 4 (fully installed) and an
existing `steamapps\common\<installdir>` folder, and it skips the Steamworks redistributables.

### Choosing the executable

The scan walks up to four levels deep, stops after 4000 directories, skips content, movie, audio,
redist, EasyAntiCheat and BattlEye folders, and keeps `.exe` files of at least 512 KB. It then scores
the survivors: a name matching the game or folder wins, `-Shipping` and `Win64` get a bonus, anything
called launcher gets pushed down, and file size only breaks ties. Up to 24 candidates are kept and you
can pick another one in the app, which moves the install target with it.

### Games outside Steam

**Add game** takes any folder. The same probe runs, the folder is remembered, and the entry disappears
if the folder is renamed or removed.

## Compatibility

The app looks for a native DLSS Frame Generation integration first. When one is present it reports
the existing hook path. When one is absent, v1.8.1 adds the **scene feed**: MFG Unlocker finds the
game's depth, motion vectors and camera while it draws, then adds frame generation, and DLSS or
DLAA where the game's renderer supports it. That works in 64-bit DirectX 11, DirectX 12 and Vulkan
games across Unity, Unreal Engine and other engines, without a per-game profile. DirectX 9 and
32-bit games are not supported. 2D games get frame generation only. The compatibility chips are
still a guide, not a promise. The runtime status and log after a launch are the real answer.

### The files the mod hooks

The scan looks in the folder of the chosen executable, its parent and its grandparent, and in the
`Plugins\<name>\Binaries\ThirdParty\Win64` folders Unreal games keep DLSS and Streamline in:

| Found | Meaning |
| --- | --- |
| `nvngx_dlssg.dll` or `sl.dlss_g.dll` | the game ships DLSS Frame Generation |
| `sl.interposer.dll` or `sl.common.dll` | the game ships NVIDIA Streamline |
| `nvngx_dlss.dll` | DLSS Super Resolution only, no frame generation |
| `vulkan-1.dll` | a Vulkan runtime is present; v1.8.1 can use the scene feed in a 64-bit Vulkan game |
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
the full explanation on hover, and the scene feed block in Overview shows the detected target and
runtime.

The **Compatible** filter includes native frame-generation hooks and scene-feed targets. The
**No DLSS** filter lists only games using the new scene-feed path. A game need not ship a single
DLSS DLL to be worth installing now.

### Scene feed setup

On an RTX 20, 30, 40 or 50 card, a game without DLSS needs the `RTXMFG-Streamline` folder from the
v1.8.1 download, holding `sl.interposer.dll` and its licences. NVIDIA driver 621.24 or newer supplies
the rest; with an older driver, copy `nvngx_dlssg.dll` and `nvngx_dlss.dll` into that folder as well.
The app extracts the runtime folder from the
verified archive along with `MFGUnlocker.dll`. For a recommended RTX scene-feed game, **Include
Streamline runtime** is ticked in the install card by default. It copies `RTXMFG-Streamline` beside
the proxy DLL. The checkbox is a choice; untick it to install only the proxy. Undo removes the
runtime only when this app installed and recorded it. A runtime that was already in the game
folder is left alone.

On AMD and Intel cards, v1.8.1 offers XeMFG through OptiScaler or standalone, not DLSS upscaling.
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
names against it, with a tolerance for edition suffixes. The **Refresh** button in the top bar pulls
everything again on the spot: the mod release and any pending updates, NVIDIA's list, cover art and
the game list.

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

A game with notes gets a small marker beside its compatibility chip, and a **Community notes** block
in the Overview tab: a verdict (works, needs tweaks, broken, mixed reports), the notes themselves,
and a source link per note back to the issue or comment it came from. The block ends with a link to
the mod's filtered issue list for everything not covered yet.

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
and the mod loads the renamed DLL back so video keeps working. Undo reverses both steps.

There is nothing to back up for a free name, because nothing was there.

### Update and undo

Every install records what it wrote and what it replaced. **Update** installs the newest downloaded
build over the current one, keeping the replaced build in `data\backups\<hash>\`. **Undo install**
removes the proxy DLL, restores the game's Bink DLL, and puts the replaced mod build back if there was
one, then refreshes the card. Settings files and logs are never deleted by an undo: they are the
mod's own data, and losing a tuned config to an uninstall would be rude.

A confirmation dialog spells out exactly which files are removed and which are restored before
anything touches the folder.

### Automatic updates

On startup, after the first scan settles, the app checks the mod's GitHub releases, downloads the
newest `MFGUnlocker.dll` when it is not cached, verifies the zip against the asset digest GitHub
publishes, and replaces the DLL in every game that is behind. A game that is running holds its DLL
open, so it is skipped with a warning and picked up on the next launch. Every update keeps the
replaced build, so undo still works per game. A rescan also rechecks the cached release.

## Settings

For a mod v1.8 install, settings are written to `MFG-Unlocker\RTXMFG-Universal.json` (the mod's
authoritative control file) and `MFG-Unlocker\RTX40MFG-UI.ini` (menu preferences). If that folder
does not exist yet, the app uses the legacy files beside the executable and the mod moves them on
first launch. Once `MFG-Unlocker` exists, it is always the folder used, even if old files remain
outside it. Keys the app does not own are preserved. Saves are atomic, with an in-place fallback
when the game holds the file open.

For a first install there is **Guided setup**: one setting per screen, with what it does, what most
people want and a one click way to take the recommended values. It opens on its own after installing
and lives behind the Guided setup button in the Settings tab. The table below is the same set of
settings, for reference.

![Guided setup](docs/guided-setup.png)

![Settings](docs/settings.png)

| Setting | Values | What it changes |
| --- | --- | --- |
| Mode | Follow game, Fixed, Dynamic | Follow keeps the game's own requested multiplier, Fixed holds one value, Dynamic chases a target frame rate |
| Multiplier | Off (1x), 2x to 6x | Fixed count of generated frames per real frame. Off is useful for DLSS Super Resolution or DLAA without generated frames, and now applies to DLSS Frame Generation on every GPU as well as XeMFG |
| Dynamic target | lock to refresh rate, or 30 to 1000 FPS | Only used in Dynamic mode; the lock option writes 0 to the control file |
| Dynamic maximum | Driver default, Up to 2x to 6x | Caps NVIDIA Dynamic MFG. Driver default leaves the NVIDIA app's limit in charge; the mod applies a change while the game runs |
| DLSS-G preset | Game / driver, A, B, C | C needs DLSS-G 310.9.16 or newer; applies live in DirectX 12 games, a Vulkan game needs a restart |
| V-Sync | Game / driver, Off, On | Off presents the game's frames without V-Sync; NVIDIA Control Panel settings still win |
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

Saved settings apply the next time the game starts unless the mod says a control is read live.
The app sets the v1.8 V-Sync chosen marker with a save, so an explicit Game / driver choice is
kept instead of being treated as an old default on a chain the mod adds.

The v1.7.1 surfaces sit in the same form. **Keybinds** binds the mod's fifteen actions (multiplier
up and down, mode switches, the FPS readout, the preset cycle) with Ctrl/Shift/Alt combinations or
mouse 4/5; clearing a binding leaves the action unbound, and the on-screen note can be turned off.
**Menu** gains the pinned latency row and the latency monitor switch, **Diagnostics** the write-log
switch and the latency probe csv, and **Compatibility** the OptiScaler menu ownership choice (both
menus, this menu, or the OptiScaler tab only). **XeMFG** carries the experimental standalone block:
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
| Vulkan scene feed | on, off | Routes Vulkan games, including DirectX 8 and 9 games on DXVK, through the scene feed. Applies at the next game start. Off leaves Vulkan games alone |
| DLSS Super Resolution / DLAA | on, off | Runs the scene feed's DLSS on the finished frame |
| Sub-pixel jitter | on, off | Moves the game's viewport by a fraction of a pixel while DLSS runs; turn off if the picture shakes |
| DLSS quality | DLAA, Quality, Balanced, Performance, Ultra Performance | Native DLAA or upscaling from a smaller render. Performance is the default for games without their own DLSS setting |
| Texture mip bias | Auto, Sharp, Off, -0.50 to -3.00 | Keeps textures sharp at the output size, adds detail with more shimmer, or sets a fixed bias while DLSS upscales |
| Layer view | Off, Depth, Motion vectors, Vector check, Depth, vectors and picture | Draws what the frame generator receives, over the frame, for diagnosing a bad picture |
| Layer view opacity | 10% to 100% | Opacity of the diagnostic view over the frame |
| Keep layer view out of generated frames | on, off | Keeps the diagnostic view still in generated frames |
| OptiScaler DLSS quality | Auto, DLAA, Quality, Balanced, Performance, Ultra Performance | Auto follows OptiScaler's own ratio and overrides; a fixed value applies to this feed |
| OptiScaler upscaling only | on, off | Sends the feed to OptiScaler's upscaler without frame generation; set it before launch |
| Keep game motion blur | on, off | Off leaves out the game's motion blur while the feed runs |
| Keep game temporal anti-aliasing | on, off | Off skips the game's own temporal anti-aliasing while the feed's DLSS runs |
| Hold game at 60 FPS | on, off | Holds games whose physics depend on frame rate, such as Fallout 4 and Skyrim, at 60 FPS while generated frames are added on top |

The Scene feed settings use the v1.8.1 preference names. An older `DlssMode=game` is read as DLAA.
`RTXMFG-XeSS` and OptiScaler itself are still set up separately.

`BridgeVulkan` and `GameSpeed` are the user-facing v1.8.1 additions. The other new scene-feed keys
in that release are internal detection controls and diagnostics (`ObserveVulkan`, `PictureLayers`,
`DepthContents`, `InterfaceStands`); they are not in the mod's menu and are left untouched when this
app saves your settings.

**DLSS 5** appears once `nvngx_dlssnr.dll` is found beside the executable: the hook stage, model,
the look strengths, resolution scale, half rate and pass count, plus the preset store. Presets are
the mod's `DLSS5-` share codes, one per line in `RTXMFG-Dlss5Presets.txt` in the `MFG-Unlocker`
folder. The tab saves, imports, exports, uses and deletes them, and a paste of chat text around a
code works. **Use** applies the saved look and turns DLSS 5 on while keeping the current compare
and inspect choices; save or revert unsaved edits before using another preset.

**From mods** reads the looks other DLSS 5 mods saved beside the game executable. From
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

![Diagnostics](docs/diagnostics.png)

The Live status block reads `RTXMFG-Universal.status.json` from `MFG-Unlocker` when it exists, or
from beside the executable before the first v1.8 launch. The mod rewrites it while a game runs, and
the app refreshes every two seconds while the tab is open:

| Field | Meaning |
| --- | --- |
| Applied multiplier | what the running Frame Generation pipeline ended up with, and whether it matches the saved request. While Dynamic is active the app shows the running dynamic multiplier when the status reports one |
| Dynamic | whether the mod is chasing a target frame rate right now |
| Safe maximum | the smallest of the provider's compiled capacity and NVIDIA's per-title ceiling |
| Dynamic maximum | Driver default or the saved Up to limit, the runtime ceiling when known, and a restart warning when a live change did not reach the plug-in |
| Protocol | the status file version the mod writes |
| Real FPS, generated FPS | measured rates; a wide gap is the point of MFG |
| Patch route | `dx12` or `vulkan`, whichever pipeline the mod hooked |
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
| `<name>Hooked.dll` | only on the Bink route: the game's own DLL, renamed, restored on undo |
| `RTXMFG-Streamline\` | optional runtime copied from the mod download; contains `sl.interposer.dll` and its licence files |
| `RTXMFG-XeSS\` | Intel runtime you provide for standalone XeMFG; the app does not add or remove it |
| `MFG-Unlocker\` | mod v1.8's data folder: settings, status, logs and DLSS 5 presets. Keep it to retain settings after removing the mod |
| `MFG-Unlocker\RTXMFG-Universal.json` | the mod reads it at startup; this app edits it |
| `MFG-Unlocker\RTX40MFG-UI.ini` | menu and scene feed preferences; this app edits the keys it exposes |
| `MFG-Unlocker\RTXMFG-Universal.status.json` | written by the mod while a game runs; this app only reads it |
| `MFG-Unlocker\RTXMFG-*.log` | written by the mod; this app only reads it |
| `MFG-Unlocker\RTXMFG-Dlss5Presets.txt` | saved DLSS 5 share codes; this app edits it through the preset controls |

On builds before v1.8 the data files sat directly beside the executable. The first v1.8 launch
moves them into `MFG-Unlocker`. The app looks there first and falls back to the old location until
that folder exists.

Next to this app's own executable:

| File | Contents |
| --- | --- |
| `data\store.json` | the game list, chosen executables, install and undo metadata |
| `data\scan-cache.json` | cached library scan: detected executables, renderers, compatibility and cover URLs, checked against Steam manifests and app records |
| `data\window.json` | last window position, size and maximized state |
| `data\release\` | downloaded mod builds and the release check cache |
| `data\backups\` | mod builds kept aside so an update or reinstall can be undone |
| `data\nvidia-overrides.json` | NVIDIA's per-title list, refreshed weekly |
| `data\steam-covers.json` | cover art URLs resolved from Steam's store API, refreshed monthly |
| `data\update\` | a downloaded app update, staged there before it is swapped in |
| `data\ui.json` | the UI zoom level |

While an update replaces the app, the previous build briefly sits beside it as
`mfg-unlocker-gui.exe.old`. The new build deletes it on its first start.

## Portable

Everything the app keeps lives in that `data` folder, so copying the `.exe` together with the folder
moves the whole state. Nothing is written to AppData, nothing is written to the registry: Steam and
the graphics card are only read from there. There is no installer on purpose. Uninstalling the app
means deleting the exe and its data folder, after undoing the mod from each game.

## Requirements

- Windows 10 or 11
- For DLSS MFG: an RTX 20, 30, 40 or 50 card. RTX 20 and RTX 30 are experimental in the mod itself
- Native frame generation needs a Streamline DLSS Frame Generation integration, or one supplied by
  the NVIDIA app. The mod's README and the app's community notes carry the per-game caveats
- The scene feed needs a 64-bit DirectX 11, DirectX 12 or Vulkan game and works without a DLSS
  integration. RTX cards also need the optional `RTXMFG-Streamline` runtime from the v1.8.1 ZIP and
  NVIDIA driver 621.24 or newer. DirectX 9 and 32-bit games are not supported by the scene feed
- XeSS MFG through OptiScaler works on NVIDIA, AMD and Intel cards, but that route is set up in
  OptiScaler, not here. Standalone XeMFG needs the Intel runtime files under `RTXMFG-XeSS`

## Build from source

Rust 1.82 or newer with the `x86_64-pc-windows-msvc` target, and the Visual Studio C++ build tools
for the linker. No Node runtime, browser, WebView or installer is involved.

```text
cd src-tauri
cargo build --release
```

The output is a single portable executable at
`src-tauri/target/release/mfg-unlocker-gui.exe`. It has no runtime dependencies beyond Windows itself
and writes nothing to Program Files or the registry.

The Rust side lives in `src-tauri/src`: `steam.rs` reads Steam, `gamedir.rs` walks game folders,
`compat.rs` and `nvidia.rs` judge compatibility, `release.rs` handles GitHub, `install.rs` and
`store.rs` own install state and undo, and `settings.rs` and `status.rs` handle the mod's files.
The UI is native Rust in `src-tauri/src/rune_ui`, drawn by [Rune](https://github.com/anomalyco/rune).

## Troubleshooting

**The in-game menu never appears.** The chosen proxy name was not loaded by that game. Try another
free name, `winmm.dll` and `dinput8.dll` are the usual fallbacks. Vulkan games may not load DirectX
proxy names at all; start with `winmm.dll` or `dinput8.dll` there. A launcher selected as the
executable will not load anything the real game does. If no `RTXMFG-*.log` shows up in
`MFG-Unlocker` beside the executable (or beside it directly with an older mod build), the DLL never
got loaded.

**A game without DLSS still shows no DLSS or Frame Generation.** Check the Overview's Scene feed
block. The game must be 64-bit DirectX 11, DirectX 12 or Vulkan. On an RTX card, the install card should show
**Include Streamline runtime** ticked for a new install, and Overview should report the runtime as
present after installing. A game that already ships its own Streamline files does not need the
copy, and should have NVIDIA driver 621.24 or newer. In Settings, keep **Scene feed** and **DLSS
Super Resolution / DLAA** on, and leave **Hold game at 60 FPS** on for games such as Fallout 4 and
Skyrim whose physics depend on the frame rate. Some games pick their own render resolution; use
Settings, Scene feed, to choose DLAA or a quality mode. Check Diagnostics after launch for the
engine, renderer and a log.

**The Frame Generation option is greyed out on an RTX 20 or 30 card.** The game may hide it on those
cards. Turn on **GPU name override** and restart the game: it reports the card as an RTX 4090, which
makes the option appear. It is off by default, it only does anything on RTX 30 cards, and the game
may then recommend settings for a 4090.

**An update was skipped.** The game was running and holding the DLL open. Close it and rescan; the
next scan updates it.

**Install or undo says the DLL is still in use.** A running game keeps the mod DLL mapped, and Windows
will not let anything replace or delete a mapped file. Close the game, then press the button again.
Nothing was changed by the failed attempt.

**Install says the folder needs administrator rights.** The game folder is not writable by your user,
so the app will not pretend the copy succeeded. Start the game folder from a writable library, or run
the app as administrator deliberately.

**The NVIDIA column is empty.** The list is fetched from NVIDIA's site once a week and cached. Without
a network connection and without a cached copy the column reads unavailable, and everything else keeps
working.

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
- Icons come from [Hugeicons Core Free](https://hugeicons.com) (MIT). The interface uses Geist and
  JetBrains Mono, both under the SIL Open Font License.
- Other dependencies keep their own licences (MIT and Apache-2.0).

Not affiliated with the mod's author, NVIDIA or Intel.
