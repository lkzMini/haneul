//! A shortcut that the user picks, written like `Ctrl+Alt+B`.

/// The key is in the lowest byte, as Windows numbers it, and these stand for what is held with it.
pub const CTRL: u32 = 1 << 8;
pub const ALT: u32 = 1 << 9;
pub const SHIFT: u32 = 1 << 10;

/// What shows and hides the bar until somebody chooses something else.
pub const BAR: &str = "Ctrl+Alt+B";
/// The one that moves the window in front to another virtual desktop.
pub const MOVE: &str = "Ctrl+Alt+M";

const F1: u32 = 0x70;

/// A letter, a digit or F1–F12, with Ctrl or Alt, and Shift if wanted. Win is left out: those shortcuts belong to
/// Windows and to the shell. So is Alt+F4, which closes a window.
pub fn parse(text: &str) -> Option<u32> {
    let mut parts: Vec<String> = text.split('+').map(|p| p.trim().to_ascii_uppercase()).collect();
    let key = parts.pop()?;
    let mut with = 0;
    for part in parts {
        let bit = match part.as_str() {
            "CTRL" | "CONTROL" => CTRL,
            "ALT" => ALT,
            "SHIFT" => SHIFT,
            _ => return None,
        };
        if with & bit != 0 {
            return None;
        }
        with |= bit;
    }
    let vk = match key.as_bytes() {
        [c @ (b'A'..=b'Z' | b'0'..=b'9')] => u32::from(*c),
        [b'F', ..] => {
            let n: u32 = key[1..].parse().ok().filter(|n| (1..=12).contains(n))?;
            F1 + n - 1
        }
        _ => return None,
    };
    (with & (CTRL | ALT) != 0 && !(with == ALT && vk == F1 + 3)).then_some(with | vk)
}

/// The same written the one way, such as for `alt + ctrl + b`.
pub fn name(code: u32) -> String {
    let mut out: String = [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")].iter().filter(|m| code & m.0 != 0).map(|m| m.1).collect();
    let vk = code & 0xFF;
    match vk {
        F1..=0x7B => out += &format!("F{}", vk - F1 + 1),
        _ => out.push(char::from(vk as u8)),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes() {
        assert_eq!(parse(BAR), Some(CTRL | ALT | 0x42));
        assert_eq!(parse(" shift + alt+ctrl + f12 "), Some(CTRL | ALT | SHIFT | 0x7B));
        for text in [BAR, "Ctrl+Shift+7", "Alt+F1", "Ctrl+Alt+Shift+Z"] {
            assert_eq!(name(parse(text).unwrap()), text);
        }
    }
    #[test]
    fn refuses_what_would_get_in_the_way() {
        for text in ["", "B", "Shift+B", "Ctrl+", "Ctrl+Alt", "Win+B", "Ctrl+Ctrl+B", "Alt+Tab", "Alt+F4", "Ctrl+Esc", "Ctrl+F13", "Ctrl+F0", "Ctrl+BB"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
