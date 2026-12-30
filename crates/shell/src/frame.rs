//! The window of the settings as Windows sees it: an ordinary one that can be moved, resized, minimised and snapped, only
//! that the title bar is ours. Like those of the bar it only writes down what happened, see `win`; `window` does the rest.
use crate::app::App;
use crate::ui::Decor;
use crate::win::{self, Button, Ev};
use smooth_core::window::Room;
use smooth_core::Rect;
use smooth_platform::names;
use smooth_platform::util::{hwnd, id, Monitor};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It moved, or it has another size, state or scaling.
    Placed,
    /// Its button, Alt+F4 or the taskbar wants it to go.
    Close,
}

/// What of the window is its title bar, in pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// How high it is; 0 for none.
    pub head: f32,
    /// What can be clicked, and whether that is the button that maximises.
    pub taken: Vec<(Rect, bool)>,
    /// The smallest size of the whole window.
    pub least: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Inside,
    Title,
    Maximize,
}
fn part(s: &Shape, x: f32, y: f32) -> Part {
    match s.taken.iter().rfind(|t| t.0.contains(x, y)) {
        Some((_, true)) => Part::Maximize,
        None if y < s.head => Part::Title,
        _ => Part::Inside,
    }
}

thread_local! {
    static SHAPE: RefCell<Shape> = RefCell::default();
    /// The program, while it waits for messages and nothing else uses it.
    static LENT: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

/// While somebody drags or resizes a window, Windows keeps the thread in a loop of its own. The program lends itself to
/// that loop, or the bar would stand still for as long. Null takes it back.
pub fn lend(a: *mut App) {
    LENT.set(a);
}
fn meanwhile(h: HWND) {
    let a = LENT.replace(std::ptr::null_mut());
    if a.is_null() {
        return;
    }
    // It was lent by the loop that called us, which does not touch it before we return, and nobody else can take it now.
    let goes_on = unsafe { (*a).turn() };
    LENT.set(a);
    if !goes_on {
        unsafe { SendMessageW(h, WM_CANCELMODE, None, None) };
    }
}
/// The timer that runs during such a loop.
const DRAGGED: usize = 2;

/// How wide the edge is that resizes. A maximised window hangs over the screen by as much.
fn border(h: HWND) -> i32 {
    unsafe {
        let dpi = GetDpiForWindow(h);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let me = id(h);
        let theirs = || DefWindowProcW(h, m, w, l);
        // Messages about the frame come in pixels of the desktop.
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        let maximize = w.0 == HTMAXBUTTON as usize;
        match m {
            WM_NCCALCSIZE if w.0 != 0 => {
                // The edges at the sides and below stay with Windows, invisible as they are. The title bar goes.
                let top = (*(l.0 as *const NCCALCSIZE_PARAMS)).rgrc[0].top;
                let r = theirs();
                if r.0 == 0 {
                    (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0].top = top + if IsZoomed(h).as_bool() { border(h) } else { 0 };
                }
                return r;
            }
            WM_NCHITTEST => {
                let r = theirs();
                if r.0 != HTCLIENT as isize {
                    return r;
                }
                let mut p = POINT { x, y };
                let _ = ScreenToClient(h, &mut p);
                if p.y < border(h) / 2 && !IsZoomed(h).as_bool() {
                    return LRESULT(HTTOP as isize);
                }
                return LRESULT(match SHAPE.with_borrow(|s| part(s, p.x as f32, p.y as f32)) {
                    Part::Inside => HTCLIENT,
                    Part::Title => HTCAPTION,
                    // Then Windows 11 shows its places to snap to.
                    Part::Maximize => HTMAXBUTTON,
                } as isize);
            }
            WM_NCMOUSEMOVE if maximize => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                win::push(Ev::Move(me, x, y));
            }
            // Beside the button there is nothing to point at.
            WM_NCMOUSEMOVE => {
                win::push(Ev::Leave(me));
                return theirs();
            }
            WM_NCMOUSELEAVE => {
                win::push(Ev::Leave(me));
                return theirs();
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if maximize => win::push(Ev::Press(me, Button::Left, x, y)),
            WM_NCLBUTTONUP if maximize => win::push(Ev::Release(me, Button::Left, x, y)),
            // The arrows at the edges.
            WM_SETCURSOR if !matches!((l.0 & 0xffff) as u32, HTCLIENT | HTMAXBUTTON) => return theirs(),
            WM_SYSKEYDOWN if [VK_F4, VK_SPACE].iter().any(|k| k.0 as usize == w.0) => return theirs(),
            // Alt alone would open a menu that is not there. With a space it is the one of the window.
            WM_SYSCOMMAND if w.0 & 0xfff0 == SC_KEYMENU as usize && l.0 != ' ' as isize => {}
            WM_SYSCOMMAND | WM_POINTERACTIVATE => return theirs(),
            WM_CLOSE => win::push(Ev::Frame(me, Change::Close)),
            WM_GETMINMAXINFO => {
                let r = theirs();
                let least = SHAPE.with_borrow(|s| s.least);
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: least.0, y: least.1 };
                return r;
            }
            WM_DPICHANGED => {
                // On the way to another screen: as large to the eye there, as Windows suggests.
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                win::push(Ev::Frame(me, Change::Placed));
            }
            WM_WINDOWPOSCHANGED => {
                win::push(Ev::Frame(me, Change::Placed));
                meanwhile(h);
                return theirs();
            }
            WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => {
                SetTimer(Some(h), DRAGGED, 15, None);
            }
            WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
                let _ = KillTimer(Some(h), DRAGGED);
                win::push(Ev::Frame(me, Change::Placed));
            }
            WM_TIMER if w.0 == DRAGGED => meanwhile(h),
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSELEAVE | WM_NCDESTROY => {
                let r = win::proc(h, m, w, l);
                if m == WM_NCDESTROY {
                    SHAPE.set(Shape::default());
                }
                return r;
            }
            _ => return win::proc(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// Make the window, still unseen: `x, y, w, h` of all of it.
pub fn open((x, y, w, h): (i32, i32, i32, i32), title: &str) -> Result<isize> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let class = names::SETTINGS;
        let mut wc = WNDCLASSW::default();
        if GetClassInfoW(Some(hi.into()), class, &mut wc).is_err() {
            // The one `build.rs` puts into the program.
            let icon = LoadIconW(Some(hi.into()), PCWSTR(1 as _)).unwrap_or_default();
            let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
            if RegisterClassW(&wc) == 0 {
                return Err(Error::from_thread());
            }
        }
        let f = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW, class, &HSTRING::from(title), WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, Some(hi.into()), None)?;
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(f, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
        smooth_platform::util::see_behind(id(f));
        // Only now it hears that its title bar is ours.
        let _ = SetWindowPos(f, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        Ok(id(f))
    }
}
/// The words for Alt+Tab and the bar, and the shade of the edge that Windows draws.
pub fn dress(h: isize, title: &str, dark: bool) {
    unsafe {
        let _ = SetWindowTextW(hwnd(h), &HSTRING::from(title));
        let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark) as *const _ as _, 4);
    }
}
pub fn show(h: isize, maximized: bool, quietly: bool) {
    unsafe {
        let _ = ShowWindow(
            hwnd(h),
            if maximized {
                SW_SHOWMAXIMIZED
            } else if quietly {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOWNORMAL
            },
        );
    }
}
pub fn minimized(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() }
}
pub fn maximized(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
/// What the buttons of the title bar do. In the way of Windows, so it plays its own animations.
pub fn command(h: isize, d: Decor) {
    let what = match d {
        Decor::Minimize => SC_MINIMIZE,
        Decor::Maximize if maximized(h) => SC_RESTORE,
        Decor::Maximize => SC_MAXIMIZE,
    };
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0));
    }
}
pub fn shape(s: Shape) {
    SHAPE.set(s);
}
/// The whole window, `x, y, w, h`.
pub fn whole(h: isize) -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd(h), &mut r) };
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}
/// The part that is ours, as if it were a screen. Its number is that of the screen the window is on.
pub fn inner(h: isize) -> Monitor {
    unsafe {
        let (mut r, mut p) = (RECT::default(), POINT::default());
        let _ = GetClientRect(hwnd(h), &mut r);
        let _ = ClientToScreen(hwnd(h), &mut p);
        let scale = GetDpiForWindow(hwnd(h)).max(96) as f32 / 96.0;
        Monitor { id: smooth_platform::wins::monitor_of(h), name: String::new(), x: p.x, y: p.y, w: r.right.max(1), h: r.bottom.max(1), scale, primary: false }
    }
}
/// The room for windows on every screen. `size`: how large the interface is, 1 for as large as Windows has it.
pub fn rooms(size: f32) -> Vec<Room> {
    let work = |m: &Monitor| unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let r = if GetMonitorInfoW(HMONITOR(m.id as _), &mut i).as_bool() { i.rcWork } else { RECT { left: m.x, top: m.y, right: m.x + m.w, bottom: m.y + m.h } };
        Room { id: m.id, x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, scale: m.scale * size }
    };
    smooth_platform::util::monitors().iter().map(work).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::rect;

    #[test]
    fn the_title_bar_is_where_nothing_can_be_clicked() {
        let s = Shape { head: 58.0, taken: vec![(rect(10.0, 40.0, 100.0, 30.0), false), (rect(200.0, 10.0, 30.0, 30.0), true)], least: (0, 0) };
        assert_eq!([part(&s, 150.0, 20.0), part(&s, 50.0, 50.0), part(&s, 210.0, 20.0), part(&s, 150.0, 60.0)], [Part::Title, Part::Inside, Part::Maximize, Part::Inside]);
        assert_eq!(part(&Shape::default(), 150.0, 0.0), Part::Inside, "under a menu nothing moves the window");
    }
}
