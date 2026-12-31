# Changes of Haneul

What Haneul changed since Smooth v0.7.1. The history of Smooth itself is in [CHANGELOG.md](CHANGELOG.md).

## Unreleased

Changes from 29 to 31 December 2026.

### Added

- A launcher: one line that finds apps, settings and files and does sums. Its view is adapted from
  [Smooth Desktop](https://github.com/laroping/smooth-desktop) by laroping and contributors.
- *Start opens* chooses the launcher or the full Start, for the Windows key, Win+S and the button on the bar alike.
- Ctrl+Win opens the Start menu of Windows while the keys are still held. It waits 120 ms for another key, so that shortcuts such as
  Ctrl+Win+V go on working, and it is off while a game is in front.
- An island with the clocks of other time zones, with daylight saving, the difference to your own time and a mark for another day.
- Scripts that save and restore what Smooth and Haneul can change in Windows, with tests that touch only a scratch key and a temporary folder.
- [SYSTEM-CHANGES.md](docs/SYSTEM-CHANGES.md): what is changed in Windows, when, and what undoes it.
- The logic for named groups of windows in Alt+Tab. Nothing in the interface uses it yet.
- Ctrl+Alt+B shows and hides the bar. Hidden, it keeps no room and the screen edge does not bring it back; the Windows taskbar
  stays hidden. The pill still comes out for what it has to say, as with *Hide by itself: Always*, and what is opened by
  keyboard stands without the bar. The state is remembered. *Settings → Shortcuts* changes or removes the shortcut, and
  *Settings → Bar* has the same switch. AltGr does not count as Ctrl+Alt, and in games the shortcut is left to the game.
- A bar of its own for each screen: its edge, its islands and their places. *Settings → Bar* and *Settings → Islands*, after
  choosing a screen at *Settings for*. Settings belong to the screen, not to its number, so they stay through unplugging and
  reordering; a main screen that would be left without the apps anywhere falls back to the shared layout. Ctrl+Alt+B hides and
  shows all of them.
- *Move to* in the menu of an app's icon: each virtual desktop, and *New desktop*, which makes one and moves the window there
  with one click. The desktop you are on stays. It asks Explorer through its undocumented interfaces, from outside, with
  nothing put into any process; only on Windows 11 24H2 with a current update or later, elsewhere it says that it did not
  work. A title bar does not offer it: many programs draw their own, which has no menu of Windows to add to.
- Ctrl+Alt+M opens *Move to* for the window in front, in the middle of its screen, with programs that draw their own title
  bar too. The arrows and Enter choose; the keyboard then goes to a window that stayed. *Settings → Shortcuts* changes or
  removes it.
- Two islands: tasks and timer. On an upright bar set to *Wide panel* they, and the clocks, show all they have.
- A suggested layout, put there once when there are screens beside the main one and none has been set up, and again with
  *Settings → Bar → Suggested layout*: apps, clock and controls on the main screen; processor, memory, graphics card, disks and
  network along the top of the one to the right; a panel with the time of Korea, tasks and timer on the one to the left.
  It switches the bar on for every screen.

### Changed

- Program, data folder, entries in Windows, mutexes and window classes have names of their own. Haneul does not start while Smooth is
  running, except with `--try`. What still says Smooth, and why, is in [NAMES.md](docs/NAMES.md).
- The settings are a window of their own: on the bar and in Alt+Tab, open until it is closed. Its place, size and page are remembered.
- A finer look: the bar and its islands are lower, the islands stand closer together and have less room inside, and there is
  less between the windows and the bar, around panels and within them. Islands are 38 high, and what is clicked within one at least 30. The
  distance from the screen edge starts at 4 instead of 8.
- The mark for scrolling stands beside a list instead of on it, thin at rest and wider under the pointer.
- *About* names Smooth and Smooth Desktop, their licence and what Haneul is.

### Fixed

- The Start menu of Windows is no longer closed again when the keyboard moves between its own windows.

### Removed

- The music island and its card: the pill already shows what plays, and does it better. Settings that have it are read without it.
- The updater: the request to GitHub, the download, the settings for it and the news about a version.
