//! World clocks. The caller supplies the current time and both UTC offsets, so daylight saving is handled elsewhere.
use crate::date::{self, Date};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A clock in another zone, as configured by the user.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockEntry {
    pub label: String,
    /// A Windows time zone id, such as `Korea Standard Time`.
    pub zone: String,
}

/// The day in the other zone compared with the user's day. Real offsets range from UTC-12 to UTC+14,
/// so the dates can differ by two days. `BeforeYesterday` and `AfterTomorrow` keep those rare cases
/// honest instead of clamping them to `Yesterday` or `Tomorrow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    BeforeYesterday,
    Yesterday,
    Today,
    Tomorrow,
    AfterTomorrow,
}

/// What a world clock shows at a given moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub time: String,
    pub day: Day,
    /// The zone's offset minus the user's offset, in minutes.
    pub difference: i32,
}

/// The time and day in another zone, and how far its offset is from the user's.
pub fn show(utc_secs: i64, user_offset_min: i32, zone_offset_min: i32, h24: bool, seconds: bool) -> Shown {
    let zone_secs = utc_secs + zone_offset_min as i64 * 60;
    let user_secs = utc_secs + user_offset_min as i64 * 60;
    let time = if seconds {
        date::clock_seconds(zone_secs, h24)
    } else {
        date::clock(date::minutes(zone_secs), h24)
    };
    let days = Date::of(zone_secs).days() - Date::of(user_secs).days();
    let day = match days {
        ..=-2 => Day::BeforeYesterday,
        -1 => Day::Yesterday,
        0 => Day::Today,
        1 => Day::Tomorrow,
        _ => Day::AfterTomorrow,
    };
    Shown { time, day, difference: zone_offset_min - user_offset_min }
}

/// `+12 h`, `-3 h`, `+5:30 h`, `-0:30 h`, or `0 h`.
pub fn difference_text(minutes: i32) -> String {
    if minutes == 0 {
        return "0 h".into();
    }
    let (sign, total) = (if minutes < 0 { "-" } else { "+" }, minutes.unsigned_abs());
    let (h, m) = (total / 60, total % 60);
    if m == 0 {
        format!("{sign}{h} h")
    } else {
        format!("{sign}{h}:{m:02} h")
    }
}

/// Trims labels and zones, drops empty zones, and keeps only the first clock for each zone regardless of case.
pub fn tidy(entries: Vec<ClockEntry>) -> Vec<ClockEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for entry in entries {
        let clock = ClockEntry { label: entry.label.trim().to_string(), zone: entry.zone.trim().to_string() };
        if !clock.zone.is_empty() && seen.insert(clock.zone.to_lowercase()) {
            out.push(clock);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buenos_aires_and_seoul() {
        let utc = Date::new(2026, 12, 30).at(53);
        let buenos_aires = show(utc, -180, -180, true, false);
        assert_eq!(buenos_aires, Shown { time: "21:53".into(), day: Day::Today, difference: 0 });
        let seoul = show(utc, -180, 540, true, false);
        assert_eq!(seoul, Shown { time: "9:53".into(), day: Day::Tomorrow, difference: 720 });
    }

    #[test]
    fn the_same_moment_from_seoul() {
        let utc = Date::new(2026, 12, 30).at(53);
        let buenos_aires = show(utc, 540, -180, true, false);
        assert_eq!(buenos_aires, Shown { time: "21:53".into(), day: Day::Yesterday, difference: -720 });
    }

    #[test]
    fn half_and_quarter_hour_offsets() {
        let utc = Date::new(2026, 12, 30).at(53);
        assert_eq!(show(utc, 0, 330, true, false), Shown { time: "6:23".into(), day: Day::Today, difference: 330 });
        assert_eq!(show(utc, 0, 345, true, false), Shown { time: "6:38".into(), day: Day::Today, difference: 345 });
        assert_eq!(show(utc, 0, -210, true, false), Shown { time: "21:23".into(), day: Day::Yesterday, difference: -210 });
    }

    #[test]
    fn midnight_and_noon() {
        let midnight = Date::new(2026, 12, 30).at(0);
        let noon = Date::new(2026, 12, 30).at(12 * 60);
        assert_eq!(show(midnight, 0, 0, true, false).time, "0:00");
        assert_eq!(show(midnight, 0, 0, false, false).time, "12:00 AM");
        assert_eq!(show(noon, 0, 0, true, false).time, "12:00");
        assert_eq!(show(noon, 0, 0, false, false).time, "12:00 PM");
    }

    #[test]
    fn with_and_without_seconds() {
        let utc = Date::new(2026, 12, 30).at(14 * 60 + 3) + 7;
        assert_eq!(show(utc, 0, 0, true, true).time, "14:03:07");
        assert_eq!(show(utc, 0, 0, true, false).time, "14:03");
        assert_eq!(show(utc, 0, 0, false, true).time, "2:03:07 PM");
        assert_eq!(show(utc, 0, 0, false, false).time, "2:03 PM");
    }

    #[test]
    fn new_years_eve_and_leap_day() {
        let new_year = Date::new(2026, 12, 31).at(23 * 60 + 30);
        assert_eq!(show(new_year, 0, 540, true, false), Shown { time: "8:30".into(), day: Day::Tomorrow, difference: 540 });
        let leap = Date::new(2028, 2, 28).at(23 * 60 + 30);
        assert_eq!(show(leap, 0, 540, true, false), Shown { time: "8:30".into(), day: Day::Tomorrow, difference: 540 });
    }

    #[test]
    fn before_1970() {
        let utc = Date::new(1969, 12, 31).at(23 * 60 + 30);
        assert!(utc < 0);
        assert_eq!(show(utc, 0, 540, true, false), Shown { time: "8:30".into(), day: Day::Tomorrow, difference: 540 });
        assert_eq!(show(utc, 0, -180, true, false), Shown { time: "20:30".into(), day: Day::Today, difference: -180 });
    }

    #[test]
    fn extremes_can_differ_by_two_days() {
        let utc = Date::new(2026, 12, 31).at(11 * 60);
        assert_eq!(show(utc, -720, -720, true, false), Shown { time: "23:00".into(), day: Day::Today, difference: 0 });
        assert_eq!(show(utc, -720, 840, true, false), Shown { time: "1:00".into(), day: Day::AfterTomorrow, difference: 1560 });
        assert_eq!(show(utc, 840, -720, true, false), Shown { time: "23:00".into(), day: Day::BeforeYesterday, difference: -1560 });
        let one_day = Date::new(2026, 12, 31).at(12 * 60);
        assert_eq!(show(one_day, -720, 840, true, false).day, Day::Tomorrow);
    }

    #[test]
    fn differences_in_words() {
        assert_eq!(difference_text(720), "+12 h");
        assert_eq!(difference_text(-180), "-3 h");
        assert_eq!(difference_text(330), "+5:30 h");
        assert_eq!(difference_text(-30), "-0:30 h");
        assert_eq!(difference_text(0), "0 h");
        assert_eq!(difference_text(345), "+5:45 h");
        assert_eq!(difference_text(-210), "-3:30 h");
        assert_eq!(difference_text(-720), "-12 h");
    }

    fn entry(label: &str, zone: &str) -> ClockEntry {
        ClockEntry { label: label.into(), zone: zone.into() }
    }

    #[test]
    fn tidying_entries() {
        assert_eq!(tidy(vec![]), vec![]);
        let cleaned = tidy(vec![
            entry(" Buenos Aires ", " Argentina Standard Time "),
            entry("Empty", "   "),
            entry("Seoul", "Korea Standard Time"),
            entry("Seoul again", "korea standard time"),
            entry("Tokyo", "Tokyo Standard Time"),
            entry("Another empty", ""),
            entry("TOKYO", "TOKYO STANDARD TIME"),
        ]);
        assert_eq!(cleaned, vec![entry("Buenos Aires", "Argentina Standard Time"), entry("Seoul", "Korea Standard Time"), entry("Tokyo", "Tokyo Standard Time")]);
        let many: Vec<_> = (0..200).map(|i| entry("", &format!("Zone {i}"))).collect();
        assert_eq!(tidy(many).len(), 200);
    }

    #[test]
    fn missing_fields_load_as_empty_strings() {
        let full: ClockEntry = serde_json::from_str(r#"{"label":"Seoul","zone":"Korea Standard Time"}"#).unwrap();
        assert_eq!(full, entry("Seoul", "Korea Standard Time"));
        let no_zone: ClockEntry = serde_json::from_str(r#"{"label":"Seoul"}"#).unwrap();
        assert_eq!(no_zone, entry("Seoul", ""));
        let no_label: ClockEntry = serde_json::from_str(r#"{"zone":"Korea Standard Time"}"#).unwrap();
        assert_eq!(no_label, entry("", "Korea Standard Time"));
        let empty: ClockEntry = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ClockEntry::default());
    }
}
