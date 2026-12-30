//! The time zones Windows knows, and how far each is from UTC at a given moment. All of it is only read.
use crate::util::text;
use windows::core::HSTRING;
use windows::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE, SYSTEMTIME};
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_AS_DATAFILE};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Time::*;
use windows::Win32::UI::WindowsAndMessaging::LoadStringW;

#[derive(Clone, Debug)]
pub struct Zone {
    /// The name that never changes and is never translated, such as `Korea Standard Time`.
    pub id: String,
    /// What the settings of Windows call it, in their language: `(UTC+09:00) Seoul`.
    pub name: String,
    /// The same in English, if Windows has it. Somebody may well type London where the settings say Londres.
    pub english: String,
    of: DYNAMIC_TIME_ZONE_INFORMATION,
}

impl Zone {
    /// Minutes ahead of UTC at that moment (seconds since 1970), with the rules for daylight saving of that year.
    pub fn offset(&self, utc: i64) -> Option<i32> {
        offset(Some(&self.of), utc)
    }
    /// What to call a clock there: the place that was searched for, or else the first one.
    pub fn city(&self, query: &str) -> &str {
        let all = || each(cities(&self.name));
        let found = all().chain(each(cities(&self.english))).find(|c| !query.trim().is_empty() && smooth_core::search::mentions(query, &[c]));
        found.or_else(|| all().next()).unwrap_or(&self.id)
    }
}

/// The places in a name, without the offset in front of them.
fn cities(name: &str) -> &str {
    name.strip_prefix('(').and_then(|n| n.split_once(')')).map_or(name, |n| n.1).trim()
}
fn each(cities: &str) -> impl Iterator<Item = &str> {
    cities.split(',').map(str::trim).filter(|c| !c.is_empty())
}

/// The same for the zone this computer is in.
pub fn here(utc: i64) -> i32 {
    offset(None, utc).unwrap_or(0)
}

const EPOCH: i64 = 11_644_473_600;
fn offset(zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>, utc: i64) -> Option<i32> {
    let t = u64::try_from((utc + EPOCH).checked_mul(10_000_000)?).ok()?;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut s).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(zone.map(|z| z as *const _), &s, &mut l).ok()?;
        SystemTimeToFileTime(&l, &mut out).ok()?;
    }
    let local = ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH;
    Some(((local - utc) / 60) as i32)
}

/// Every zone, from west to east as in the settings of Windows. Reads the registry, so not to be asked all the time.
pub fn all() -> Vec<Zone> {
    let mut all = vec![];
    let english = English::open();
    for i in 0.. {
        let mut of = DYNAMIC_TIME_ZONE_INFORMATION::default();
        // Anything but success is the end of the list.
        if unsafe { EnumDynamicTimeZoneInformation(i, &mut of) } != 0 {
            break;
        }
        let id = text(&of.TimeZoneKeyName);
        if !id.is_empty() {
            let english = english.as_ref().and_then(|e| e.name(&id)).unwrap_or_default();
            all.push(Zone { name: name(&id).unwrap_or_else(|| id.clone()), english, id, of });
        }
    }
    all.sort_by(|a, b| b.of.Bias.cmp(&a.of.Bias).then_with(|| a.name.cmp(&b.name)));
    all
}
fn path(id: &str) -> HSTRING {
    HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{id}"))
}
fn name(id: &str) -> Option<String> {
    let path = path(id);
    let mut key = HKEY::default();
    let mut buf = [0u16; 256];
    let found = unsafe {
        RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, None, KEY_READ, &mut key).ok().ok()?;
        let translated = RegLoadMUIStringW(key, &HSTRING::from("MUI_Display"), Some(windows::core::PWSTR(buf.as_mut_ptr())), size_of_val(&buf) as u32, None, 0, None);
        let _ = RegCloseKey(key);
        translated.is_ok()
    };
    if !found {
        let mut size = size_of_val(&buf) as u32;
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &path, &HSTRING::from("Display"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) }.ok().ok()?;
    }
    Some(text(&buf)).filter(|n| !n.is_empty())
}

/// The English texts for the time zones, opened as mere data. Not every computer has them.
struct English(HMODULE);
impl English {
    fn open() -> Option<English> {
        let mut dir = [0u16; 260];
        let n = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
        let dir = String::from_utf16_lossy(dir.get(..n)?);
        let file = HSTRING::from(format!(r"{dir}\en-US\tzres.dll.mui"));
        unsafe { LoadLibraryExW(&file, None, LOAD_LIBRARY_AS_DATAFILE) }.ok().map(English)
    }
    fn name(&self, id: &str) -> Option<String> {
        let mut buf = [0u16; 128];
        let mut size = size_of_val(&buf) as u32;
        // Such as `@tzres.dll,-620`.
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &path(id), &HSTRING::from("MUI_Display"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) }.ok().ok()?;
        let number: u32 = text(&buf).rsplit_once(",-")?.1.parse().ok()?;
        let mut buf = [0u16; 256];
        let n = unsafe { LoadStringW(Some(self.0.into()), number, windows::core::PWSTR(buf.as_mut_ptr()), buf.len() as i32) };
        (n > 0).then(|| text(&buf))
    }
}
impl Drop for English {
    fn drop(&mut self) {
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::date::Date;

    fn zone(id: &str) -> Zone {
        all().into_iter().find(|z| z.id == id).unwrap()
    }

    #[test]
    fn windows_knows_many_zones() {
        let all = all();
        assert!(all.len() > 100, "{}", all.len());
        assert!(all.iter().all(|z| !z.name.is_empty() && !cities(&z.name).is_empty()));
        assert!(all.windows(2).all(|z| z[0].of.Bias >= z[1].of.Bias), "from west to east");
    }

    #[test]
    fn english_names_are_there_if_windows_has_them() {
        if English::open().is_some() {
            assert!(zone("GMT Standard Time").english.contains("London"));
            assert!(zone("Korea Standard Time").english.contains("Seoul"));
        }
    }

    #[test]
    fn daylight_saving_counts() {
        let (winter, summer) = (Date::new(2026, 1, 15).at(720), Date::new(2026, 7, 15).at(720));
        let both = |id: &str| [winter, summer].map(|t| zone(id).offset(t).unwrap());
        assert_eq!(both("Korea Standard Time"), [540, 540]);
        assert_eq!(both("Argentina Standard Time"), [-180, -180]);
        assert_eq!(both("Romance Standard Time"), [60, 120]);
        assert_eq!(both("Eastern Standard Time"), [-300, -240]);
        assert_eq!(both("AUS Eastern Standard Time"), [660, 600]);
        assert_eq!(both("India Standard Time"), [330, 330]);
        assert_eq!(both("Nepal Standard Time"), [345, 345]);
        assert_eq!(both("UTC"), [0, 0]);
    }

    #[test]
    fn it_changes_at_the_right_minute() {
        // In Spain at 1:00 UTC on 29 March 2026.
        let (z, at) = (zone("Romance Standard Time"), Date::new(2026, 3, 29).at(60));
        assert_eq!([at - 60, at].map(|t| z.offset(t)), [Some(60), Some(120)]);
    }

    #[test]
    fn the_rules_are_those_of_the_year() {
        // The United States began three weeks later in 2006 than since 2007.
        let z = zone("Eastern Standard Time");
        assert_eq!([2006, 2007].map(|y| z.offset(Date::new(y, 3, 20).at(720))), [Some(-300), Some(-240)]);
    }

    #[test]
    fn this_computer_agrees_with_its_clock() {
        for utc in [Date::new(2026, 1, 15).at(720), Date::new(2026, 7, 15).at(720)] {
            assert_eq!(here(utc) as i64 * 60, crate::util::to_local(utc) - utc);
        }
    }

    #[test]
    fn a_clock_is_called_like_what_was_searched() {
        let z = Zone {
            id: "Romance Standard Time".into(),
            name: "(UTC+01:00) Bruselas, Copenhague, Madrid, París".into(),
            english: "(UTC+01:00) Brussels, Copenhagen, Madrid, Paris".into(),
            of: Default::default(),
        };
        assert_eq!([z.city("madr"), z.city(""), z.city("romance"), z.city("brussels")], ["Madrid", "Bruselas", "Bruselas", "Brussels"]);
        let odd = Zone { id: "UTC".into(), name: "(UTC) ".into(), english: String::new(), of: Default::default() };
        assert_eq!(odd.city(""), "UTC");
    }
}
