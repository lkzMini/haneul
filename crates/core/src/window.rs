//! Where the window of the settings goes: what is remembered of it, and how that fits the screens there are now.
use serde::{Deserialize, Serialize};

/// The window as it was left, in pixels of the desktop. Without a width nothing is remembered yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// How many pixels a unit of the interface had there.
    pub scale: f32,
    pub maximized: bool,
    /// The page that was open.
    pub page: String,
}

/// A screen without its strips: where windows can go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub id: isize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Pixels for each unit of the interface.
    pub scale: f32,
}

/// So much of the upper edge has to be on a screen for the window to be taken by it.
const HOLD: (i32, i32) = (120, 24);

/// Where the window opens: `x, y, w, h`. `usual` is its size in units of the interface if nothing is remembered, and `here`
/// the screen it goes to then, or if the one it was on is gone.
pub fn fit(kept: &Kept, rooms: &[Room], here: isize, usual: (f32, f32)) -> Option<(i32, i32, i32, i32)> {
    let known = kept.w > 0 && kept.h > 0;
    let shows = |r: &&Room| {
        let wide = (kept.x + kept.w).min(r.x + r.w) - kept.x.max(r.x);
        wide >= HOLD.0.min(kept.w) && kept.y >= r.y - HOLD.1 && kept.y + HOLD.1 <= r.y + r.h
    };
    if let Some(r) = rooms.iter().find(|r| known && shows(r)) {
        // It may hang over the side, as it was left. Only its size has to fit.
        return Some((kept.x, kept.y.max(r.y), kept.w.min(r.w), kept.h.min(r.h)));
    }
    let r = rooms.iter().find(|r| r.id == here).or(rooms.first())?;
    let (w, h) = if known && kept.scale > 0.0 { (kept.w as f32 / kept.scale, kept.h as f32 / kept.scale) } else { usual };
    let (w, h) = (((w * r.scale).round() as i32).min(r.w), ((h * r.scale).round() as i32).min(r.h));
    Some((r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    const LARGE: Room = Room { id: 1, x: 0, y: 0, w: 3840, h: 2040, scale: 2.0 };
    const SMALL: Room = Room { id: 2, x: 3840, y: 0, w: 1920, h: 1040, scale: 1.0 };

    #[test]
    fn the_first_time_it_is_in_the_middle_of_the_screen_in_use() {
        let at = |here| fit(&Kept::default(), &[LARGE, SMALL], here, (900.0, 640.0));
        assert_eq!(at(1), Some((1020, 380, 1800, 1280)));
        assert_eq!(at(2), Some((3840 + 510, 200, 900, 640)));
        assert_eq!(at(9), at(1), "an unknown screen is the first one");
        assert_eq!(fit(&Kept::default(), &[], 1, (900.0, 640.0)), None);
    }
    #[test]
    fn it_comes_back_where_it_was() {
        let k = Kept { x: 4000, y: 100, w: 1000, h: 700, scale: 1.0, ..Default::default() };
        assert_eq!(fit(&k, &[LARGE, SMALL], 1, (900.0, 640.0)), Some((4000, 100, 1000, 700)));
        // Partly over the side is a place too, and so is one over two screens.
        let k = Kept { x: -500, ..k };
        assert_eq!(fit(&k, &[LARGE, SMALL], 1, (900.0, 640.0)), Some((-500, 100, 1000, 700)));
    }
    #[test]
    fn a_missing_screen_does_not_take_it_along() {
        let k = Kept { x: 4000, y: 100, w: 1000, h: 700, scale: 1.0, ..Default::default() };
        // As large to the eye on the other one.
        assert_eq!(fit(&k, &[LARGE], 1, (900.0, 640.0)), Some((920, 320, 2000, 1400)));
        // The upper edge is what one takes it by.
        for (x, y) in [(100, -300), (100, 2039), (-950, 100), (3800, 100)] {
            let k = Kept { x, y, w: 1000, h: 700, scale: 2.0, ..Default::default() };
            let (l, t, w, h) = fit(&k, &[LARGE], 1, (900.0, 640.0)).unwrap();
            assert!(l >= 0 && t >= 0 && l + w <= 3840 && t + h <= 2040, "{x} {y}");
        }
    }
    #[test]
    fn it_is_never_larger_than_the_screen() {
        let k = Kept { x: 0, y: 0, w: 3800, h: 2000, scale: 2.0, ..Default::default() };
        assert_eq!(fit(&k, &[Room { x: 0, ..SMALL }], 2, (900.0, 640.0)), Some((0, 0, 1920, 1040)));
    }
    #[test]
    fn a_file_with_less_in_it_still_loads() {
        let k: Kept = serde_json::from_str(r#"{"page":"Keys","later":1}"#).unwrap();
        assert_eq!((k.page.as_str(), k.w), ("Keys", 0));
    }
}
