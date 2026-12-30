//! What this fork is called, and what it comes from. Also read by `build.rs`, for the names in the translations.

/// The one place the product name lives. What Windows gets to see is in `names.rs` of the platform crate.
pub const APP: &str = "Haneul";
/// The program this one is a modified version of.
pub const ORIGIN: &str = "Smooth";
pub const ORIGIN_URL: &str = "https://github.com/fursonek/smooth";

/// Texts this fork has added. They are in English and Spanish, and other languages show the English one.
pub const OWN_TEXTS: &[&str] = &["Opens the Start menu of Windows"];

/// The translations are those of Smooth and stay as they are in the files. Korean words change with the sound a name ends in.
pub fn rename(text: &str) -> String {
    text.replace("Smooth가", "Haneul이").replace("Smooth를", "Haneul을").replace(ORIGIN, APP)
}
