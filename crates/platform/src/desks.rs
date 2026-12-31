//! The virtual desktops. Windows writes down for everybody which there are and which one is shown. To change which one is
//! shown there are only its shortcuts. To move a window of another program there is nothing public: that takes what Explorer
//! itself uses, asked from here, with nothing put into any process.
use crate::keys::shortcut;
use crate::{util, Post};
use std::ffi::c_void;
use std::sync::Arc;
use std::time::Duration;
use windows::core::{IUnknown, Interface, GUID, HRESULT, HSTRING};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_EVENT, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_D, VK_F4, VK_LCONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_TAB};

const PLACE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    /// As Windows writes it: `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
    pub id: String,
    /// The one it was given, or nothing.
    pub name: String,
}
/// All of them in order; there is always one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desks {
    pub all: Vec<Desk>,
    pub shown: usize,
}
impl Default for Desks {
    fn default() -> Self {
        Self { all: vec![Desk::default()], shown: 0 }
    }
}

fn guid(b: &[u8; 16]) -> String {
    let (a, b, c, d) = (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u16::from_le_bytes([b[4], b[5]]), u16::from_le_bytes([b[6], b[7]]), &b[8..]);
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02X}")).collect::<String>();
    format!("{{{a:08X}-{b:04X}-{c:04X}-{}-{}}}", hex(&d[..2]), hex(&d[2..]))
}
fn written(g: &GUID) -> String {
    let mut b = [0; 16];
    b[..4].copy_from_slice(&g.data1.to_le_bytes());
    b[4..6].copy_from_slice(&g.data2.to_le_bytes());
    b[6..8].copy_from_slice(&g.data3.to_le_bytes());
    b[8..].copy_from_slice(&g.data4);
    guid(&b)
}
/// `ids` holds one after the other, `shown` one of them.
fn sort_out(ids: &[u8], shown: &[u8], name: impl Fn(&str) -> String) -> Desks {
    let ids = ids.as_chunks::<16>().0;
    let all: Vec<Desk> = ids.iter().map(guid).map(|id| Desk { name: name(&id), id }).collect();
    if all.is_empty() {
        return Desks::default();
    }
    Desks { all, shown: ids.iter().position(|i| i == shown).unwrap_or(0) }
}
pub fn read() -> Desks {
    let bytes = |name| util::reg_bytes(HKEY_CURRENT_USER, PLACE, name).unwrap_or_default();
    let name = |id: &str| util::reg_text(HKEY_CURRENT_USER, &format!(r"{PLACE}\Desktops\{id}"), "Name").unwrap_or_default().trim().into();
    sort_out(&bytes("VirtualDesktopIDs"), &bytes("CurrentVirtualDesktop"), name)
}

/// The interfaces of Explorer for this are not documented and change with Windows. These are those of 24H2 and later.
mod shell {
    use super::GUID;
    pub const IMMERSIVE_SHELL: GUID = GUID::from_u128(0xC2F03A33_21F5_47FA_B4BB_156362A2F239);
    pub const MANAGER_SERVICE: GUID = GUID::from_u128(0xC5E0CDCA_7B6E_41B2_9FC4_D93975CC467B);
    pub const MANAGER: GUID = GUID::from_u128(0x53F5CA0B_158F_4124_900C_057158060B27);
    pub const DESKTOP: GUID = GUID::from_u128(0x3F07F4BE_B107_441A_AF0F_39D82529072C);
    pub const VIEWS: GUID = GUID::from_u128(0x1841C6D7_4F9D_42C0_AF41_8747538F10E5);
    // Places in the tables of methods, after the three of every object.
    pub const COUNT: usize = 3;
    pub const MOVE_VIEW: usize = 4;
    pub const DESKTOPS: usize = 7;
    pub const CREATE: usize = 11;
    #[cfg(test)]
    pub const REMOVE: usize = 13;
    pub const VIEW_FOR_WINDOW: usize = 6;
    pub const ID: usize = 4;
    pub const ARRAY_COUNT: usize = 3;
    pub const ARRAY_AT: usize = 4;
}

/// Whether this Windows has the tables as they are written above. One method came in the middle of them with an update of
/// 24H2; on an older one, asking for a new desktop would do something else.
fn known_windows(build: u32, update: u32) -> bool {
    build > 26100 || build == 26100 && update >= 2605
}
fn this_windows_is_known() -> bool {
    const AT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = util::reg_text(HKEY_LOCAL_MACHINE, AT, "CurrentBuildNumber").and_then(|b| b.trim().parse().ok());
    let update = util::reg_bytes(HKEY_LOCAL_MACHINE, AT, "UBR").and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?)));
    known_windows(build.unwrap_or(0), update.unwrap_or(0))
}

/// The method at that place in the table of an object.
///
/// # Safety
/// `F` must be the type of the method that is there.
unsafe fn method<F: Copy>(of: &IUnknown, at: usize) -> F {
    let table = *(of.as_raw() as *const *const *const c_void);
    std::mem::transmute_copy(&*table.add(at))
}
type Out = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;

/// # Safety
/// `raw` must be an object that the caller owns, or null.
unsafe fn owned(result: HRESULT, raw: *mut c_void) -> Option<IUnknown> {
    (result.is_ok() && !raw.is_null()).then(|| IUnknown::from_raw(raw))
}

struct Explorer {
    manager: IUnknown,
    views: IUnknown,
}
impl Explorer {
    /// COM has to be up on this thread.
    unsafe fn ask() -> Option<Explorer> {
        if !this_windows_is_known() {
            return None;
        }
        let provider: IServiceProvider = CoCreateInstance(&shell::IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER).ok()?;
        let service = |service: &GUID, face: &GUID| {
            let mut raw = std::ptr::null_mut();
            let r = (provider.vtable().QueryService)(provider.as_raw(), service, face, &mut raw);
            owned(r, raw)
        };
        let e = Explorer { manager: service(&shell::MANAGER_SERVICE, &shell::MANAGER)?, views: service(&shell::VIEWS, &shell::VIEWS)? };
        // Does it count what the registry says there is? If not, the table is not what it is taken for.
        let count: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT = method(&e.manager, shell::COUNT);
        let mut n = 0;
        let fits = count(e.manager.as_raw(), &mut n).is_ok() && n as usize == read().all.len();
        fits.then_some(e)
    }
    /// All desktops, each with its id as the registry writes it.
    unsafe fn desktops(&self) -> Vec<(String, IUnknown)> {
        let get: Out = method(&self.manager, shell::DESKTOPS);
        let mut raw = std::ptr::null_mut();
        let r = get(self.manager.as_raw(), &mut raw);
        let Some(array) = owned(r, raw) else { return vec![] };
        let count: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT = method(&array, shell::ARRAY_COUNT);
        let at: unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT = method(&array, shell::ARRAY_AT);
        let mut n = 0;
        if count(array.as_raw(), &mut n).is_err() {
            return vec![];
        }
        (0..n)
            .filter_map(|i| {
                let mut raw = std::ptr::null_mut();
                let r = at(array.as_raw(), i, &shell::DESKTOP, &mut raw);
                let desk = owned(r, raw)?;
                let id: unsafe extern "system" fn(*mut c_void, *mut GUID) -> HRESULT = method(&desk, shell::ID);
                let mut g = GUID::zeroed();
                id(desk.as_raw(), &mut g).ok().ok()?;
                Some((written(&g), desk))
            })
            .collect()
    }
    unsafe fn view(&self, window: isize) -> Option<IUnknown> {
        let get: unsafe extern "system" fn(*mut c_void, isize, *mut *mut c_void) -> HRESULT = method(&self.views, shell::VIEW_FOR_WINDOW);
        let mut raw = std::ptr::null_mut();
        let r = get(self.views.as_raw(), window, &mut raw);
        owned(r, raw)
    }
    unsafe fn create(&self) -> Option<IUnknown> {
        let create: Out = method(&self.manager, shell::CREATE);
        let mut raw = std::ptr::null_mut();
        let r = create(self.manager.as_raw(), &mut raw);
        owned(r, raw)
    }
    unsafe fn put(&self, view: &IUnknown, desk: &IUnknown) -> bool {
        let put: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT = method(&self.manager, shell::MOVE_VIEW);
        put(self.manager.as_raw(), view.as_raw(), desk.as_raw()).is_ok()
    }
}

/// Move windows to the desktop with that id, or with none to a new one, which comes after the others. The desktop that is
/// shown stays. To be called on a thread of its own, with COM up. `false` if not all of them could be moved.
pub fn move_windows(windows: &[isize], to: Option<&str>) -> bool {
    unsafe {
        let Some(explorer) = Explorer::ask() else { return false };
        // Before anything is made: windows that have gone meanwhile must not leave an empty desktop behind.
        let views: Vec<IUnknown> = windows.iter().filter_map(|w| explorer.view(*w)).collect();
        if views.is_empty() {
            return false;
        }
        let desk = match to {
            Some(id) => explorer.desktops().into_iter().find(|d| d.0 == id).map(|d| d.1),
            None => explorer.create(),
        };
        let Some(desk) = desk else { return false };
        views.iter().filter(|v| explorer.put(v, &desk)).count() == windows.len()
    }
}

struct Event(HANDLE);
unsafe impl Send for Event {}
unsafe impl Sync for Event {}
impl Event {
    fn new() -> Option<Event> {
        unsafe { CreateEventW(None, false, false, None) }.ok().map(Event)
    }
}
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Reports the desktops as long as it is kept.
pub struct Watch(Arc<Event>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.0 .0);
        }
    }
}
/// Tells at once which there are, and again after every change. Sleeps in between.
pub fn watch(post: Post<Desks>) -> Option<Watch> {
    let stop = Arc::new(Event::new()?);
    let watch = Watch(stop.clone());
    util::thread("desks", move || unsafe {
        let mut key = HKEY::default();
        let Some(changed) = Event::new() else { return };
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(PLACE), None, KEY_NOTIFY, &mut key).is_err() {
            return;
        }
        let mut last = None;
        loop {
            // Before looking, or what changes in between would be missed.
            let armed = RegNotifyChangeKeyValue(key, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(changed.0), true).is_ok();
            let now = read();
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                post(now);
            }
            if !armed || WaitForMultipleObjects(&[stop.0, changed.0], false, INFINITE) != WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                break;
            }
        }
        let _ = RegCloseKey(key);
    });
    Some(watch)
}

/// So many further to the right, or to the left if it is less than 0. `false` if Windows does not take it.
pub fn go(by: isize) -> bool {
    let step = move || shortcut(&[VK_LCONTROL, VK_LWIN], if by > 0 { VK_RIGHT } else { VK_LEFT });
    if by == 0 || !step() {
        return by == 0;
    }
    if by.abs() > 1 {
        util::thread("desk", move || {
            for _ in 1..by.abs() {
                // One after the other, so that Windows gets to see each of them.
                std::thread::sleep(Duration::from_millis(30));
                step();
            }
        });
    }
    true
}
pub fn add() -> bool {
    shortcut(&[VK_LCONTROL, VK_LWIN], VK_D)
}
/// Close the one that is shown. Its windows move to the one next to it.
pub fn close() -> bool {
    shortcut(&[VK_LCONTROL, VK_LWIN], VK_F4)
}
pub fn task_view() -> bool {
    shortcut(&[VK_LWIN], VK_TAB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktops_as_windows_writes_them_down() {
        let one = [0xE9, 0x7D, 0xC4, 0x1E, 0xD0, 0x7F, 0x08, 0x49, 0xBB, 0x01, 0x0D, 0x64, 0xAB, 0x0A, 0xFC, 0x7A];
        let two = [0x40, 0x21, 0x34, 0xC8, 0xF0, 0x4C, 0xD0, 0x47, 0xA2, 0xB2, 0x6C, 0xA1, 0x17, 0x0E, 0xB8, 0x86];
        let name = |id: &str| if id.starts_with("{C8") { "Work".to_string() } else { String::new() };
        // Something half written at the end does no harm.
        let d = sort_out(&[&one[..], &two, &[0xAA, 0xBB]].concat(), &two, name);
        assert_eq!(d.all[0], Desk { id: "{1EC47DE9-7FD0-4908-BB01-0D64AB0AFC7A}".into(), name: String::new() });
        assert_eq!(d.all[1], Desk { id: "{C8342140-4CF0-47D0-A2B2-6CA1170EB886}".into(), name: "Work".into() });
        assert_eq!((d.all.len(), d.shown), (2, 1));
        assert_eq!(sort_out(&one, &[], name).shown, 0);
        assert_eq!(sort_out(&[], &two, name), Desks::default(), "nobody has made a second one yet");
    }
    #[test]
    fn ids_and_builds() {
        assert_eq!(written(&shell::DESKTOP), "{3F07F4BE-B107-441A-AF0F-39D82529072C}");
        assert!(known_windows(26300, 0) && known_windows(26100, 4000));
        assert!(!known_windows(26100, 1000) && !known_windows(22631, 9000) && !known_windows(19045, 9000));
    }
    /// Moves a window of another program, so it runs only when one is named: `HANEUL_TEST_WINDOW` holds its handle.
    /// It makes a desktop and removes it again, and never changes which one is shown.
    #[test]
    #[ignore]
    fn a_window_goes_to_a_new_desktop_and_back() {
        use windows::Win32::System::Com::{CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
        use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
        let window: isize = std::env::var("HANEUL_TEST_WINDOW").expect("the handle of a window made for this").parse().unwrap();
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let public: IVirtualDesktopManager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).unwrap();
            let h = windows::Win32::Foundation::HWND(window as *mut c_void);
            let on = || written(&public.GetWindowDesktopId(h).unwrap());
            let (before, home) = (read(), on());
            let explorer = Explorer::ask().expect("Explorer answers as expected");
            assert_eq!(explorer.desktops().iter().map(|d| d.0.clone()).collect::<Vec<_>>().len(), before.all.len());
            let known: Vec<String> = explorer.desktops().into_iter().map(|d| d.0).collect();

            let moved = move_windows(&[window], None);
            std::thread::sleep(Duration::from_millis(700));
            let (there, after) = (on(), read());
            let new: Vec<_> = explorer.desktops().into_iter().filter(|d| !known.contains(&d.0)).collect();
            let back = move_windows(&[window], Some(&home));
            std::thread::sleep(Duration::from_millis(700));
            let returned = on();
            // Away with what was made, before anything can fail.
            let fallback = explorer.desktops().into_iter().find(|d| d.0 == home).unwrap().1;
            let remove: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT = method(&explorer.manager, shell::REMOVE);
            for (_, desk) in &new {
                remove(explorer.manager.as_raw(), desk.as_raw(), fallback.as_raw()).ok().unwrap();
            }
            std::thread::sleep(Duration::from_millis(700));

            println!("before {} desktops, during {}, after {}", before.all.len(), after.all.len(), read().all.len());
            assert!(moved && back);
            assert_eq!(new.len(), 1);
            assert_eq!(there, new[0].0);
            assert_eq!(returned, home);
            assert_eq!(after.shown, before.shown, "nobody was taken along");
            assert_eq!(read().all.len(), known.len().max(1));
            assert!(!move_windows(&[1], None), "a window that is not there");
            assert_eq!(read().all.len(), known.len().max(1), "no desktop for nothing");
        }
    }
    #[test]
    fn watching_ends_when_nobody_cares() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let w = watch(Arc::new(move |d: Desks| _ = tx.lock().unwrap().send(d))).unwrap();
        assert!(!rx.recv_timeout(Duration::from_secs(5)).unwrap().all.is_empty());
        drop(w);
        let end = loop {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(_) => {}
                Err(e) => break e,
            }
        };
        assert_eq!(end, std::sync::mpsc::RecvTimeoutError::Disconnected);
    }
}
