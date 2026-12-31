//! What this fork is called, and what it comes from. Also read by `build.rs`, for the names in the translations.

/// The one place the product name lives. What Windows gets to see is in `names.rs` of the platform crate.
pub const APP: &str = "Haneul";
/// The program this one is a modified version of.
pub const ORIGIN: &str = "Smooth";
pub const ORIGIN_URL: &str = "https://github.com/fursonek/smooth";

/// Where the launcher was adapted from.
pub const LAUNCHER_URL: &str = "https://github.com/laroping/smooth-desktop";

/// Texts this fork has added. They are in English and Spanish, and other languages show the English one.
pub const OWN_TEXTS: &[&str] = &[
    "Move the window to another desktop",
    "Such as Ctrl+Alt+M. Empty for none",
    "Move to",
    "Move all windows to",
    "Minimize",
    "Maximize",
    "Restore",
    "Opens the Start menu of Windows",
    "Launcher",
    "Top hit",
    "Search apps, files and settings",
    "Start opens",
    "With the Windows key, Win+S and the button on the bar",
    "World clocks",
    "Add a clock",
    "City, country or offset",
    "Search the time zones of Windows",
    "Name of the clock",
    "No time zone fits that",
    "Windows does not know this time zone",
    "Tomorrow, there",
    "Two days ago",
    "In two days",
    "Hide the bar",
    "It keeps no room, and the screen edge does not bring it back",
    "Show or hide the bar",
    "Such as Ctrl+Alt+B. Empty for none",
    "Use Ctrl or Alt with a letter, a digit or F1–F12",
    "Seoul",
    "As on the others",
    "Wide panel",
    "Clocks, tasks and timer show all they have",
    "Islands of its own",
    "Choose and arrange them on the Islands page",
    "Suggested layout",
    "Apps and clock on the main screen, the computer on top of the right one, a panel on the left one",
    "Use",
];

/// The translations are those of Smooth and stay as they are in the files. Korean words change with the sound a name ends in.
pub fn rename(text: &str) -> String {
    text.replace("Smooth가", "Haneul이").replace("Smooth를", "Haneul을").replace(ORIGIN, APP)
}
