# What Smooth changes in Windows

Read from the source of Smooth v0.7.1 (commit `0b93af7`). Paths are relative to `crates/`; line numbers are those of that
commit. Nothing here was observed by running the program.

**In short**

- All registry writes go to `HKEY_CURRENT_USER`. The `HKEY_LOCAL_MACHINE` and `HKEY_CLASSES_ROOT` keys are only read.
- There are **no** scheduled tasks, services, drivers, policies or file associations, and no replaced shell
  (`Winlogon\Shell`). The program runs without administrator rights (`shell/res/smooth.manifest`).
- Merely starting it changes the taskbar while it runs, writes its data folder, and asks Windows for access to
  notifications. Everything else below needs a click in its interface or a command line option.

The column *Covered* says whether `scripts/snapshot.ps1` saves an item and `scripts/restore.ps1` puts it back.

## 1. Registry values Smooth writes itself

The only functions that write are `reg_set_text`, `reg_set_u32`, `reg_set_bytes`, `reg_delete` and `reg_delete_tree` in
`platform/src/util.rs:169-190`. These are all their callers. `~` is `HKCU\Software\Microsoft\Windows\CurrentVersion`.

| Item | When | Source | Undone by quitting? | Covered |
|---|---|---|---|---|
| `~\Run`, value `Smooth` | "Start with Windows" is switched on or off; corrected at start and by `--install`, but only if it exists | `shell/src/install.rs:45-58`, `:118-120`; `shell/src/acts.rs:707`; `shell/src/main.rs:107` | No. The switch or `--uninstall` removes it | Yes |
| `~\Explorer\StartupApproved\Run`, value `Smooth` | Deleted by the same switch and by `--uninstall`. Windows creates it when Task Manager disables the entry | `shell/src/install.rs:24`, `:51` | No | Yes |
| `~\Uninstall\Smooth`, the whole key | `--install`; version and size again after an update | `shell/src/install.rs:103-115`, `:129-137` | No. `--uninstall` removes it (`:158`) | Yes |
| `~\Themes\Personalize`, `SystemUsesLightTheme` and `AppsUseLightTheme` | The dark mode button | `platform/src/util.rs:268-280`; `shell/src/acts.rs:547-549` | No. `--uninstall` does not undo it either | Yes |
| `~\CloudStore\...\windows.data.bluelightreduction.bluelightreductionstate`, value `Data` | The night light button | `platform/src/night.rs:6-20`; `shell/src/acts.rs:541`, `shell/src/app.rs:1072-1076` | No | Yes |

## 2. The taskbar and the shell, while Smooth runs

By default (`replace_taskbar: true`, `core/src/config.rs:1094`) this happens at every start. `--try` does none of it
(`shell/src/app.rs:2270-2289`).

| Item | Source | Undone by quitting? | Covered |
|---|---|---|---|
| Explorer's taskbars are hidden and made fully transparent, and marked with the window property `Smooth.Clear` | `platform/src/taskbar.rs:171-219`, `:247-289` | Yes, `:226-238`, `:298-321` | Yes, as `taskbar.windows` |
| The taskbar is set to hide itself (`ABM_SETSTATE`). **Explorer writes this down** in `~\Explorer\StuckRects3` (and `MMStuckRects3`) | `platform/src/taskbar.rs:116-122`, `:259`, `:284` | Yes. The earlier state is kept in `taskbar.txt` first (`:249-250`) | Yes: live state and both keys |
| Explorer's taskbar names a window of Smooth as its task list (`TaskbandHWND`, `Smooth.Tasks`) | `platform/src/tray.rs:528-591` | Yes, `:583-591` | Yes, as part of `taskbar.windows` |
| A second `Shell_TrayWnd` receives the tray icons; all programs are asked to register theirs again | `platform/src/tray.rs:794-851` | Yes, the window goes. Programs that do not react may lack their icon until they start again | No, not a stored state |
| A strip along the screen edge is reserved (app bar) | `platform/src/taskbar.rs:409-446` | Yes. Windows also drops it when the process ends | No, not a stored state |
| Keyboard hook: Win, Alt+Tab, Win+V, Win+S, volume keys | `platform/src/keys.rs:590-623`; `shell/src/app.rs:2245-2268` | Yes. It ends with the process | No, not a stored state |
| The brightness window of Windows is made transparent, the volume bubble is hidden | `platform/src/indicator.rs:68-91`; `platform/src/wins.rs:813-821` | Yes, `indicator.rs:81-91` | No, not a stored state |
| Notification banners are moved below the screen, only with "only ours" (off by default) | `platform/src/wins.rs:839-884`; `core/src/config.rs:1399` | Yes. Windows places each new banner itself | No, not a stored state |

**If Smooth does not end properly.** A second process waits for it and gives the taskbar back
(`shell/src/guard.rs:29-98`); so do a crash handler (`shell/src/main.rs:125-133`), signing out (`shell/src/win.rs:376`)
and the next start (`shell/src/main.rs:102-104`). `smooth --restore` does it by hand. Only if both processes are killed
does the taskbar stay hidden; then `restore.ps1 -Apply` or a restart of Explorer brings it back, but after only a
restart of Explorer "hide automatically" may still be on.

## 3. What Windows writes because Smooth asks for something

| Item | When | Source | Undone by quitting? | Covered |
|---|---|---|---|---|
| Access to notifications: `~\CapabilityAccessManager\ConsentStore\userNotificationListener` | At start, as reading notifications is on by default | `platform/src/notify.rs:187-196`; `shell/src/app.rs:462` | No. Settings > Privacy > Notifications | Yes |
| Access to the location: `...\ConsentStore\location` | "Use my location" for the weather | `platform/src/place.rs:7-13`; `shell/src/acts.rs:705` | No | Yes, the entries of Smooth and the main switch |
| Access to the radios: `...\ConsentStore\radios` | A Wi-Fi, Bluetooth or flight mode button | `platform/src/net.rs:183-188` | No | Yes, the same |
| Wallpaper: `HKCU\Control Panel\Desktop`, `~\Explorer\Wallpapers`, `~\Themes`, the files `Transcoded*`, `slideshow.ini` and `Custom.theme`. Ends a slideshow. If Windows picks the accent colour from the picture, that changes as well: `HKCU\Software\Microsoft\Windows\DWM`, `~\Explorer\Accent`, `~\Themes\History` | A wallpaper is chosen | `platform/src/wallpaper.rs:113-120`; `shell/src/acts.rs:643-647` | No | Yes |

Smooth never sets the accent colour or transparency itself; it reads them (`platform/src/util.rs:298-313`). They are
covered because you asked for it and because a new wallpaper can change them.

## 4. Files

| Item | When | Source | Undone by quitting? | Covered |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Smooth\` (or `%SMOOTH_HOME%`): `config.toml`, `todos.json`, `events.json`, `stash.json`, `screen.json`, `habits.json`, `timer.json`, `update.json`, `claude*.json`, `claude-line.txt`, `taskbar.txt`, `crash.txt`, `stash\`, `calendars\`, and `.bad` or `.tmp` variants | At every start and while running, also with `--try` | `platform/src/util.rs:57-64`; `shell/src/app.rs:166-171`, `:435`, `:3344`, `:3428`; `shell/src/jobs.rs:253`, `:504`, `:545`; `shell/src/update.rs:27`; `shell/src/main.rs:113`; `core/src/store.rs:59-149` | No, only `taskbar.txt` goes. `--uninstall` asks (`shell/src/install.rs:159-165`) | Yes, with contents |
| `%LOCALAPPDATA%\Programs\Smooth\smooth.exe` | `--install` | `shell/src/install.rs:63-65`, `:94-99` | No. `--uninstall` | Yes |
| `smooth.new.exe` and `smooth.old.exe` beside the program | An update that was clicked | `shell/src/update.rs:33-47`, `:84-109` | They go 40 s after the next start | Only in the installed folder |
| `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Smooth.lnk` | `--install` | `shell/src/install.rs:66-68`, `:101` | No. `--uninstall` | Yes |
| `statusLine` in `%USERPROFILE%\.claude\settings.json` (or `%CLAUDE_CONFIG_DIR%`), and a copy `settings.json.before-smooth` | "Connect" for Claude Code | `shell/src/install.rs:188-283`; `shell/src/acts.rs:731-747` | No. The same button or `--uninstall` | Yes: that one member and the copy, never the rest of the file |
| `%TEMP%\smooth-<pid>-start.json` | Reading the Start layout; deleted at once | `platform/src/apps.rs:702-723` | Yes | No, temporary |
| Shortcuts in `%APPDATA%\Microsoft\Windows\Recent` are deleted | "Remove from list" on a recent document | `platform/src/apps.rs:732-742`; `shell/src/acts.rs:679` | No | **No** |
| Files go to the recycle bin; the bin is emptied | Dragging there; "Empty" | `platform/src/util.rs:465-484`; `shell/src/acts.rs:292` | No | **No** |

The list of notifications (`wpndatabase.db`) is opened read-only (`platform/src/sqlite.rs:18`, `:30`). Clearing
notifications in Smooth does remove them from Windows (`platform/src/notify.rs:208-219`). Not covered.

## 5. Buttons for ordinary Windows settings

Smooth uses the same functions as the buttons of Windows. Nothing here changes unless you click or scroll it, quitting
undoes none of it, and it is changed back in the same place or in Windows Settings.

| Item | Source | Covered |
|---|---|---|
| Power plan and power mode | `platform/src/power.rs:75-84`, `:127-129` | Yes |
| Volume, mute, volume of each app, default output device, microphones | `platform/src/audio.rs:317-393` | **No** |
| Brightness (panel, monitor by cable, SDR white with HDR) | `platform/src/power.rs:200-253`, `:378-392` | **No** |
| Wi-Fi, Bluetooth, flight mode; joining, leaving and forgetting networks | `platform/src/net.rs:183-188`, `:308-347`, `:656-677` | **No**. A forgotten network needs its password again |
| Bluetooth devices, hotspot, VPN connections | `platform/src/net.rs:601-611`; `platform/src/hotspot.rs:20-27`; `platform/src/vpn.rs:27-35` | **No** |
| Keyboard layout of a window | `platform/src/keyboard.rs:145-164` | **No** |
| Removing apps, ejecting drives, ending programs, restarting Explorer, sleep, sign out, shut down | `platform/src/apps.rs:255-276`; `platform/src/drives.rs:110-126`; `platform/src/wins.rs:542-551`; `shell/src/acts.rs:762-773`; `platform/src/util.rs:655-725` | **No**, these are actions |

## 6. Two things to know before Haneul is run

- **Shared names.** Haneul built from this source uses the same data folder, `Run` value, installed folder and mutex as
  Smooth. `SMOOTH_HOME` separates the data folder and the mutex, not the rest.
- **Updates come from upstream.** Smooth asks GitHub for releases of `fursonek/smooth` 40 s after the start and every six
  hours (`shell/src/app.rs:164`, `:3366`; `core/src/release.rs:7`; `general.updates`, on by default). It installs one only
  when that is clicked, and that would replace a Haneul build with the original Smooth.

# Snapshot and restore

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\snapshot.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1            # shows, changes nothing
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1 -Apply     # puts it back
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-roundtrip.ps1     # scratch key only
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-files.ps1         # temporary folder only
```

`restore.ps1` takes the newest snapshot, or the one given with `-Snapshot <folder>`. The scripts need only the folder
`scripts` and the snapshot, no administrator rights, and neither Smooth nor Haneul. Keep a copy of both elsewhere.

- Values are kept raw, as type number and bytes, and absent items are noted as absent.
- `-Apply` first saves the present state as a further snapshot, so a restore can be undone as well.
- Files and folders that were absent go to the recycle bin. Everything else is compared, changed and compared again.
- Both refuse to work on real items while `smooth` or `haneul` is running.
- The list of items is `Get-RealScopes` in `scripts/lib/state.ps1`; a snapshot carries its own copy of it.

**Limits**

- Windows changes some of these by itself: the wallpaper values with a slideshow, night light with a schedule, the
  taskbar keys when a screen is added. A later dry run shows that as a difference although Smooth did nothing. Read the
  dry run before using `-Apply`.
- `-Apply` goes back to the snapshot for *every* item, also for what you changed yourself since then, such as a new
  wallpaper or your notes in `%LOCALAPPDATA%\Smooth`.
- Taskbar, wallpaper and night light values are read by Windows when you sign in. Night light may ignore an older record;
  then its switch in Settings does it.
- File attributes such as read-only or hidden are not saved. A file that is still there keeps its own; one that was
  deleted comes back without.
- If `settings.json` of Claude Code was deleted, only its `statusLine` comes back, not the rest of the file.
- Putting back the live taskbar, power plan and power mode has not been tested: that would change real settings.
- Traces Windows keeps of every program that runs (Prefetch, UserAssist, tray icon settings) are not covered.
- `snapshots/` is private and not in git: it holds copies of the wallpaper and of Smooth's data.
