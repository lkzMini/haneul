# Where the name Smooth is still in Haneul

Found with `git grep -i smooth` after the names were changed. Each group was kept on purpose.

**Used by the program**

| Name | Where | Why |
|---|---|---|
| `SmoothShellHost`, `SmoothShell-<number>`, `SMOOTH_HOME`, `%LOCALAPPDATA%\Smooth` as text | `crates/platform/src/names.rs` | To notice that Smooth is running. Nothing in the folder is opened; its path is only part of the name of the mutex |
| `Smooth`, the address of its repository | `crates/core/src/name.rs`, `crates/shell/src/views/settings.rs` | *About* names the original and links to it. It is opened only when clicked |
| `Smooth contributors`, "a modified version of Smooth" | `crates/shell/build.rs`, `crates/shell/src/install.rs`, `Cargo.toml` | Copyright notice, and where it comes from |
| "Smooth is running..." | `crates/shell/src/main.rs` | The message when both would compete |
| `smooth.exe` | `crates/core/src/stats.rs` | In the list of programs that start others, so that these are not counted as a part of it |
| `StartButton::Smooth`, written as `smooth` in `config.toml` | `crates/core/src/config.rs` | A value inside our own settings file. The interface says Haneul |
| `res/smooth.ico`, `res/smooth.manifest` | `crates/shell/res` | File names inside the project. The picture is still that of Smooth, as are the four drops in the interface |

**Not used**

| Name | Where | Why |
|---|---|---|
| `fursonek/smooth`, `smooth.exe`, `smooth-arm64.exe` | `crates/core/src/release.rs` and its tests | It only takes apart the text of an answer of GitHub, and nothing asks for one any more. It also holds `Version`, which is used. Unchanged for easier merges |

**For whoever builds or reads it**

| Name | Where | Why |
|---|---|---|
| `smooth-core`, `smooth-platform` and the other crates | everywhere | Internal, left alone for easier merges |
| `Smooth` in the translations | `crates/core/src/lang` | Exchanged for Haneul when it is built (`rename` in `name.rs`), so the 40 files stay as they are |
| Comments, names in tests, temporary files of tests, `SmoothFirst` in `keys.rs` | `crates` | Never seen by Windows or by you |
| `docs/SMOOTH.md`, `CHANGELOG.md`, `docs/DESIGN.md`, `film/` | | Texts of the original |
| Credits and origin | `README.md`, `CONTRIBUTING.md`, `CHANGELOG-HANEUL.md` | To say where Haneul comes from |
| `.github/` | | The workflows of the original. They expect `smooth.exe`, so they would fail here. They only run on GitHub |
| Smooth's locations | `scripts/`, `docs/SYSTEM-CHANGES.md` | Snapshot and restore keep covering Smooth |
| `Shell_TrayWnd`, `TaskbandHWND`, `TaskbarCreated` and the like | `crates/platform` | Not Smooth's: Windows requires these names |
