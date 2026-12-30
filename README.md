# Haneul

A light desktop shell for Windows 11: a floating glass bar, a launcher, live Alt+Tab, clipboard history, quick settings and
clocks for other time zones, in one native program written in Rust. It takes the place of the Windows taskbar while it runs, and
gives it back when it is closed. *Haneul* (하늘) is Korean for "sky".

**Haneul is a modified version of [Smooth](https://github.com/fursonek/smooth) v0.7.1 by fursonek and contributors**, changed since
29 December 2026. Most of what you see is their work. See [Credits](#credits).

> **State: early, a personal project.** There are no downloads and no releases; it is built from the source. It has been used on
> one computer so far. Start with `--try`, which leaves your taskbar and your keys alone.

![Smooth, on which Haneul is based: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

*This picture is of Smooth. Haneul looks nearly the same.*

## What Haneul adds

- **Launcher.** <kbd>Win</kbd> opens a single line that finds apps, settings and files and does sums. Results appear only while you type.
- **Two menus, not three.** The Windows key, <kbd>Win</kbd>+<kbd>S</kbd> and the button on the bar all open the same thing: the launcher,
  or the full Start if you prefer it. *Start opens* in the settings decides.
- **The Start menu of Windows is still there**, with <kbd>Ctrl</kbd>+<kbd>Win</kbd>. It opens while the keys are held, and shortcuts that
  begin with the same keys keep working.
- **World clocks.** An island with as many time zones as you like, with daylight saving and a small mark when it is another day there.
  Zones are found by their English names too.
- **Settings in a window of their own.** It is on the bar and in Alt+Tab, can be moved and resized, and stays open while you try things.
- **Scrollbars beside the content**, not on top of it.
- **No updater.** Haneul never asks for new versions and has no code to install them.
- **A way back.** Everything it can change in Windows is [written down](docs/SYSTEM-CHANGES.md), and scripts save and restore it.
- **Names of its own** everywhere, so it can be installed beside Smooth without touching what belongs to it.

Planned: named groups of windows in Alt+Tab. The logic and its tests are in
[`window_groups.rs`](crates/core/src/window_groups.rs), but nothing in the interface uses it yet.

All changes are in [CHANGELOG-HANEUL.md](CHANGELOG-HANEUL.md).

## What comes from Smooth

Islands for apps, memory, processor, graphics card, disks and network that can stand left, in the middle or right; a pill with music,
timers and notifications; a home panel with to-dos, calendar and a stash for files; clipboard history on <kbd>Win</kbd>+<kbd>V</kbd>;
Alt+Tab with live windows that filters while you type; volume per app and a quick change of the output device; colours that follow the
wallpaper. All of it, with every key, is described in the [README of Smooth](docs/SMOOTH.md).

## Build and run

Needs Windows 11, [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release --locked -p smooth-shell
```

```powershell
target\release\haneul.exe --try       # beside the Windows taskbar: hides nothing, takes no keys
target\release\haneul.exe             # the real thing: hides the taskbar and answers the keys
target\release\haneul.exe --quit      # ends it, and the taskbar comes back
target\release\haneul.exe --restore   # if the taskbar should ever be missing
```

Also with `--try` the buttons are real: volume, dark mode, "Start with Windows" and the like change your computer. It also remembers what
you copy while it runs, until you switch that off under *Settings > Privacy*.

If Smooth is running, Haneul does not start, except with `--try`. Do not start Smooth while Haneul is running.

## Going back

The taskbar comes back when Haneul ends, also after a crash: a second small process waits for that. It writes nothing outside your own user
account and needs no administrator rights. For everything else there are two scripts. Take a snapshot **before** the first start:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\snapshot.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1          # shows what differs, changes nothing
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1 -Apply   # puts back what belongs to Smooth and Haneul
```

Theme, wallpaper, colours, night light and power settings are only put back with `-IncludeWindowsSettings` as well. Haneul has to be closed
for all of this. Snapshots hold private data and are not in git.

## What it costs

One measurement so far: about **39 MB** of private memory, with `--try` and three screens. Explorer keeps running behind it, so this comes on
top of what Windows uses. The more detailed figures in the [README of Smooth](docs/SMOOTH.md#what-it-costs) are of Smooth, on the computer of
its author.

## Privacy

No telemetry, no account. With the settings of a first start it sends nothing. Weather, calendars, GitHub activity, lyrics and asking for AI
limits use the network only once you switch them on. What it reads and keeps on your computer is listed in
[SYSTEM-CHANGES.md](docs/SYSTEM-CHANGES.md#7-what-haneul---try-does) and in the [README of Smooth](docs/SMOOTH.md#privacy).

## Known limits

- Win+Tab stays with Windows.
- While a program that runs as administrator is in front, Windows keeps its keys from Haneul.
- Ctrl+Win is off while a game is in front.
- Some new texts are only in English and Spanish; other languages show them in English.
- `restore.ps1` has never put back the live taskbar, the power plan or the power mode on a real computer.
- The settings window has not been tried yet between screens of different scaling, nor with a screen reader.
- The limits of Smooth hold here as well: [see there](docs/SMOOTH.md#known-limits).

## The code

| | |
|---|---|
| [`crates/core`](crates/core) | everything decided without asking Windows, with tests |
| [`crates/platform`](crates/platform) | windows, keys, sound, time zones, network, taskbar |
| [`crates/shell`](crates/shell) | the program |
| [`crates/compose`](crates/compose), [`crates/motion`](crates/motion), [`crates/shapes`](crates/shapes) | glass and text, springs, colours |
| [`scripts`](scripts) | snapshot, restore and their tests |

The crates keep the names they have in Smooth, so its changes are easier to take over. More in [DESIGN.md](docs/DESIGN.md),
[NAMES.md](docs/NAMES.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

- **[Smooth](https://github.com/fursonek/smooth)** by fursonek and contributors, GPL-3.0. Haneul is built on it.
- **[Smooth Desktop](https://github.com/laroping/smooth-desktop)** by laroping and contributors, GPL-3.0, also a modified version of Smooth. The
  view of the launcher is adapted from its `find.rs`.
- **[ManagedShell](https://github.com/cairoshell/ManagedShell)**, Apache-2.0: its notes were the source for how Smooth reads the notification area.
- **[Open-Meteo](https://open-meteo.com)**: weather data, CC BY 4.0. **[LRCLIB](https://lrclib.net)**: lyrics.

None of them made, checked or endorsed Haneul. Please do not report its problems to them.

## Licence

Free software under the [GNU General Public License 3.0](LICENSE), without any warranty, like Smooth. All its copyright notices are kept. As in
Smooth, `motion`, `shapes` and `compose` may also be used under MIT or Apache-2.0.

An independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
