//! The frame of a window on Windows, as Chromium has it (ui/views/win/hwnd_message_handler.cc and
//! chrome/browser/ui/views/frame/browser_desktop_window_tree_host_win.cc): the shell's own parts reach to the upper edge, and the system keeps the sides
//! and the bottom, by which the window has its shadow, its round corners and its place among those that are set side by side. What of the shell's parts is
//! at a point the system asks (WM_NCHITTEST) and does the rest itself: it moves the window, enlarges it, and shows its layouts over the button for that.
//!
//! winit's own procedure stands behind this one, and has the window as one that the system draws all of.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, PoisonError};

use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, HMONITOR, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
    MonitorFromRect, MonitorFromWindow, ScreenToClient,
};
use windows_sys::Win32::System::Power::RegisterSuspendResumeNotification;
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent, VK_SPACE,
};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAR, ABM_GETSTATE, ABM_GETTASKBARPOS,
    ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, EnableMenuItem, FindWindowW,
    GWL_STYLE, GWLP_WNDPROC, GetClientRect, GetSystemMenu, GetWindowLongW, HTCAPTION, HTCLIENT,
    HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsWindow, IsZoomed,
    MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, NCCALCSIZE_PARAMS, PBT_APMSUSPEND, PostMessageW, SC_CLOSE,
    SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, SM_CXPADDEDBORDER, SM_CXSIZEFRAME,
    SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetMenuDefaultItem, SetWindowLongPtrW, SetWindowPos, TPM_RETURNCMD, TrackPopupMenu,
    WM_DPICHANGED, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONUP, WM_POWERBROADCAST, WM_SYSCHAR,
    WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_WTSSESSION_CHANGE, WNDPROC, WS_THICKFRAME, WTS_SESSION_LOCK,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::{Buttons, FrameLaid, FramePart, Input};

/// How far from its upper edge the window is made larger by, and how much of that is a corner, in logical pixels: `kTabStripPadding`, and
/// `kResizeCornerWidth` without the side.
const EDGE: i32 = 6;
const CORNER: i32 = 8;

/// How much an enlarged window leaves of an edge that a hidden taskbar comes from (`kAutoHideTaskbarThicknessPx`).
const TASKBAR: i32 = 2;

struct Framed {
    /// winit's.
    behind: WNDPROC,
    laid: FrameLaid,
    /// The part under the pointer, and whether a button that went down on it is down.
    pointed: Option<(FramePart, bool)>,
}

thread_local! {
    /// The windows of this thread, by their handles.
    static FRAMED: RefCell<BTreeMap<isize, Framed>> = const { RefCell::new(BTreeMap::new()) };
}

/// The edges of a screen that a hidden taskbar comes from, as they were last seen.
static HIDDEN: Mutex<BTreeMap<isize, u32>> = Mutex::new(BTreeMap::new());

const STAYS: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;

pub(crate) fn handle(window: &Window) -> HWND {
    let handle = window.window_handle().expect("the window stands");
    match handle.as_raw() {
        RawWindowHandle::Win32(of) => of.hwnd.get() as HWND,
        _ => unreachable!("a window of Windows"),
    }
}

/// Nothing is held of the window while the system is called, which may call the procedure again.
fn with<T>(hwnd: HWND, does: impl FnOnce(&mut Framed) -> T) -> Option<T> {
    FRAMED.with_borrow_mut(|all| all.get_mut(&(hwnd as isize)).map(does))
}

/// Takes the window's upper part over from the system.
pub(crate) fn take(window: &Window) {
    let hwnd = handle(window);
    // SAFETY: a window of this thread, whose procedure takes what this one does.
    let behind = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hears as *const () as isize) };
    assert!(behind != 0, "winit gave the window a procedure");
    // SAFETY: what stood there is a procedure, or a handle to one that CallWindowProcW takes.
    let behind = unsafe { std::mem::transmute::<isize, WNDPROC>(behind) };
    let framed = Framed {
        behind,
        laid: FrameLaid::new(),
        pointed: None,
    };
    FRAMED.with_borrow_mut(|all| all.insert(hwnd as isize, framed));
    // SAFETY: a window of this thread, which hears of the lock and of the sleep until it is gone. One that cannot is told of neither.
    unsafe {
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, STAYS | SWP_FRAMECHANGED);
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        RegisterSuspendResumeNotification(hwnd, DEVICE_NOTIFY_WINDOW_HANDLE);
    }
}

/// Gives the window such an inner size, in its pixels.
pub(crate) fn fits(window: &Window, [width, height]: [u32; 2]) {
    let hwnd = handle(window);
    let side = side(hwnd);
    let (width, height) = (width as i32 + 2 * side, height as i32 + side);
    let how = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: a window of this thread.
    unsafe { SetWindowPos(hwnd, null_mut(), 0, 0, width, height, how) };
}

/// What the shell laid out for it.
pub(crate) fn has(window: &Window, laid: FrameLaid) {
    with(handle(window), |of| of.laid = laid);
}

pub(crate) fn pointed(window: &Window) -> Option<(FramePart, bool)> {
    with(handle(window), |of| of.pointed)?
}

/// Those of this Windows: from the build of the first Windows 11 on their signs have round corners.
pub(crate) fn buttons() -> Buttons {
    let mut of = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: a record of the size that it states.
    unsafe { RtlGetVersion(&mut of) };
    Buttons::Windows {
        is_round: of.dwBuildNumber >= 22000,
    }
}

fn points(hwnd: HWND, now: Option<(FramePart, bool)>) {
    let was = with(hwnd, |of| std::mem::replace(&mut of.pointed, now));
    if was != Some(now) {
        // SAFETY: a window of this thread, all of which is to be drawn again.
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

fn pixels(hwnd: HWND, logical: i32) -> i32 {
    // SAFETY: a window.
    logical * unsafe { GetDpiForWindow(hwnd) } as i32 / 96
}

/// How wide a side of it is that the system keeps (`ui::GetResizableFrameThicknessFromMonitorInPixels`).
fn side(hwnd: HWND) -> i32 {
    // SAFETY: a window, and numbers.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

/// Whether it has a frame, which one that fills the screen has not. Its style has a caption all the same, as Windows gives each window of the top level
/// that is no popup, so it is known by the edges to size it by.
fn is_framed(hwnd: HWND) -> bool {
    // SAFETY: a window.
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    style & WS_THICKFRAME != 0
}

fn is_large(hwnd: HWND) -> bool {
    // SAFETY: a window.
    unsafe { IsZoomed(hwnd) != 0 }
}

/// The inner area of a window with these bounds. An enlarged one stands over each edge of the screen by as much as its sides are wide.
fn inner(hwnd: HWND, mut of: RECT) -> RECT {
    if !is_framed(hwnd) {
        return of;
    }
    let side = side(hwnd);
    of.left += side;
    of.right -= side;
    of.bottom -= side;
    if is_large(hwnd) {
        of.top += side;
        // SAFETY: a window and its bounds. A window that comes back from the taskbar stands nowhere yet.
        let on = unsafe {
            let on = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
            if on.is_null() {
                MonitorFromRect(&of, MONITOR_DEFAULTTONEAREST)
            } else {
                on
            }
        };
        let hidden = hidden(hwnd, on);
        let leaves = |edge: u32| if hidden & 1 << edge != 0 { TASKBAR } else { 0 };
        of.left += leaves(ABE_LEFT);
        of.top += leaves(ABE_TOP);
        of.right -= leaves(ABE_RIGHT);
        of.bottom -= leaves(ABE_BOTTOM);
    }
    of
}

/// The edges of this screen that a hidden taskbar comes from, each by its bit. The system answers with messages to this thread, so another one asks, and
/// the window is framed anew where that finds others. Until then it is the lower one: a window over all of the screen has the taskbar stay away.
fn hidden(hwnd: HWND, on: HMONITOR) -> u32 {
    let (hwnd, on) = (hwnd as isize, on as isize);
    let known = move || HIDDEN.lock().unwrap_or_else(PoisonError::into_inner);
    let last = known().get(&on).copied();
    std::thread::spawn(move || {
        let now = [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM]
            .into_iter()
            .filter(|edge| is_hidden(*edge, on as HMONITOR))
            .fold(0, |all, edge| all | 1 << edge);
        known().insert(on, now);
        if last != Some(now) {
            let how = STAYS | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS;
            // SAFETY: a window, or what was one, which the system refuses.
            unsafe { SetWindowPos(hwnd as HWND, null_mut(), 0, 0, 0, 0, how) };
        }
    });
    last.unwrap_or(1 << ABE_BOTTOM)
}

/// `MonitorHasAutohideTaskbarForEdge` of Chromium's chrome_views_delegate_win.cc, which asks for the taskbar itself where the system names none.
fn is_hidden(edge: u32, on: HMONITOR) -> bool {
    let mut of = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        uEdge: edge,
        ..Default::default()
    };
    let name: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    // SAFETY: a record of the size that it states, a name that ends, and handles that the system judges.
    unsafe {
        let mut bar = SHAppBarMessage(ABM_GETAUTOHIDEBAR, &mut of) as HWND;
        if IsWindow(bar) == 0 {
            if SHAppBarMessage(ABM_GETSTATE, &mut of) as u32 & ABS_AUTOHIDE == 0 {
                return false;
            }
            bar = FindWindowW(name.as_ptr(), null());
            of.hWnd = bar;
            SHAppBarMessage(ABM_GETTASKBARPOS, &mut of);
            if of.uEdge != edge {
                return false;
            }
        }
        IsWindow(bar) != 0 && MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) == on
    }
}

/// Where a message was, in the window's pixels.
fn place(hwnd: HWND, at: LPARAM) -> POINT {
    let mut point = POINT {
        x: i32::from(at as u16 as i16),
        y: i32::from((at >> 16) as u16 as i16),
    };
    // SAFETY: a window and a point.
    unsafe { ScreenToClient(hwnd, &mut point) };
    point
}

/// What of the window is there.
fn hits(hwnd: HWND, at: LPARAM) -> LRESULT {
    let POINT { x, y } = place(hwnd, at);
    let mut own = RECT::default();
    // SAFETY: a window and a rectangle.
    unsafe { GetClientRect(hwnd, &mut own) };
    if !(0..own.right).contains(&x) || !(0..own.bottom).contains(&y) {
        // SAFETY: what the procedure was given.
        return unsafe { DefWindowProcW(hwnd, WM_NCHITTEST, 0, at) };
    }
    let is_there = |[left, top, right, bottom]: [i32; 4]| {
        (left..right).contains(&x) && (top..bottom).contains(&y)
    };
    let part = with(hwnd, |of| {
        let mut laid = of.laid.iter().rev();
        laid.find(|(area, _)| is_there(*area))
            .and_then(|(_, part)| *part)
    });
    let part = part.flatten();
    if let Some(button) = part.and_then(code) {
        return button as LRESULT;
    }
    if is_framed(hwnd) && !is_large(hwnd) && y < pixels(hwnd, EDGE) {
        let corner = pixels(hwnd, CORNER);
        return match x {
            _ if x < corner => HTTOPLEFT,
            _ if x >= own.right - corner => HTTOPRIGHT,
            _ => HTTOP,
        } as LRESULT;
    }
    match part {
        Some(_) => HTCAPTION as LRESULT,
        None => HTCLIENT as LRESULT,
    }
}

fn code(part: FramePart) -> Option<u32> {
    match part {
        FramePart::Minimises => Some(HTMINBUTTON),
        FramePart::Enlarges => Some(HTMAXBUTTON),
        FramePart::Closes => Some(HTCLOSE),
        FramePart::Grip => None,
    }
}

/// The button that a message was on by the answer of `hits`.
fn button(at: WPARAM) -> Option<FramePart> {
    let all = [FramePart::Minimises, FramePart::Enlarges, FramePart::Closes];
    all.into_iter().find(|part| code(*part) == Some(at as u32))
}

fn commands(hwnd: HWND, command: u32) {
    // SAFETY: a window. It is posted, as one of the system's own menu is.
    unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0) };
}

fn acts(hwnd: HWND, part: FramePart) {
    commands(
        hwnd,
        match part {
            FramePart::Minimises => SC_MINIMIZE,
            FramePart::Enlarges if is_large(hwnd) => SC_RESTORE,
            FramePart::Enlarges => SC_MAXIMIZE,
            FramePart::Closes => SC_CLOSE,
            FramePart::Grip => unreachable!("it is no button"),
        },
    );
}

/// The system's menu of the window, with its upper left corner there on the screen. The system states by itself what of it can be done only for a window
/// whose title it draws.
fn menu(hwnd: HWND, at: POINT) {
    let is_large = is_large(hwnd);
    let can = |is: bool| MF_BYCOMMAND | if is { MF_ENABLED } else { MF_GRAYED };
    // SAFETY: a window of this thread and its own menu.
    let chosen = unsafe {
        let menu = GetSystemMenu(hwnd, 0);
        for (command, is) in [
            (SC_RESTORE, is_large),
            (SC_MOVE, !is_large),
            (SC_SIZE, !is_large),
            (SC_MAXIMIZE, !is_large),
            (SC_MINIMIZE, true),
            (SC_CLOSE, true),
        ] {
            EnableMenuItem(menu, command, can(is));
        }
        // What two presses of the strip do.
        SetMenuDefaultItem(menu, if is_large { SC_RESTORE } else { SC_MAXIMIZE }, 0);
        TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, 0, hwnd, null())
    };
    if chosen != 0 {
        commands(hwnd, chosen as u32);
    }
}

/// The menu opened by its keys stands below what the window is taken by.
fn menu_by_keys(hwnd: HWND) {
    let below = with(hwnd, |of| {
        let grips = of.laid.iter().filter(|of| of.1 == Some(FramePart::Grip));
        grips.map(|of| of.0[3]).max()
    });
    let mut at = POINT {
        x: 0,
        y: below.flatten().unwrap_or(0),
    };
    // SAFETY: a window and a point.
    unsafe { ClientToScreen(hwnd, &mut at) };
    menu(hwnd, at);
}

unsafe extern "system" fn hears(hwnd: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let behind = with(hwnd, |of| of.behind);
    let behind = behind.expect("the window has this procedure as long as it is known");
    // SAFETY: winit's procedure with what this one was given.
    let passes = || unsafe { CallWindowProcW(behind, hwnd, what, w, l) };
    match what {
        WM_WTSSESSION_CHANGE if w as u32 == WTS_SESSION_LOCK => {
            crate::windows_keys::hears_of(hwnd, Input::Away);
            passes()
        }
        WM_POWERBROADCAST if w as u32 == PBT_APMSUSPEND => {
            crate::windows_keys::hears_of(hwnd, Input::Away);
            passes()
        }
        WM_NCDESTROY => {
            // SAFETY: a window that registered as it was made.
            unsafe { WTSUnRegisterSessionNotification(hwnd) };
            let result = passes();
            FRAMED.with_borrow_mut(|all| all.remove(&(hwnd as isize)));
            crate::windows_keys::forgets(hwnd);
            result
        }
        WM_NCCALCSIZE => {
            // SAFETY: the system gives its record where `w` is not 0, whose first rectangle is the window's, and else that alone.
            unsafe {
                let of = match w {
                    0 => l as *mut RECT,
                    _ => &raw mut (*(l as *mut NCCALCSIZE_PARAMS)).rgrc[0],
                };
                *of = inner(hwnd, *of);
            }
            0
        }
        WM_NCHITTEST => hits(hwnd, l),
        WM_NCMOUSEMOVE => {
            let on = button(w);
            let was = with(hwnd, |of| of.pointed).flatten();
            points(
                hwnd,
                on.map(|part| (part, was.is_some_and(|was| was == (part, true)))),
            );
            let mut leaves = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: a record of the size that it states.
            unsafe { TrackMouseEvent(&mut leaves) };
            passes()
        }
        WM_NCMOUSELEAVE => {
            points(hwnd, None);
            passes()
        }
        // The system would draw buttons of its own there.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button(w).is_some() => {
            points(hwnd, button(w).map(|part| (part, true)));
            0
        }
        WM_NCLBUTTONUP if button(w).is_some() => {
            let part = button(w).expect("just seen");
            let was = with(hwnd, |of| of.pointed).flatten();
            points(hwnd, Some((part, false)));
            if was == Some((part, true)) {
                acts(hwnd, part);
            }
            0
        }
        WM_NCRBUTTONUP if w as u32 == HTCAPTION => {
            menu(
                hwnd,
                POINT {
                    x: i32::from(l as u16 as i16),
                    y: i32::from((l >> 16) as u16 as i16),
                },
            );
            0
        }
        // No page hears of it. The menu opens with the character that it makes, which would close one that is open already.
        WM_SYSKEYDOWN if w == usize::from(VK_SPACE) && is_framed(hwnd) => 0,
        WM_SYSCHAR if w == usize::from(b' ') && is_framed(hwnd) => {
            menu_by_keys(hwnd);
            0
        }
        WM_SYSCOMMAND => {
            points(hwnd, None);
            passes()
        }
        WM_DPICHANGED => {
            // SAFETY: the rectangle that the system proposes.
            let to = unsafe { *(l as *const RECT) };
            let result = passes();
            // winit reckons with a title of the system's.
            if is_framed(hwnd) && !is_large(hwnd) {
                let (width, height) = (to.right - to.left, to.bottom - to.top);
                let how = SWP_NOZORDER | SWP_NOACTIVATE;
                // SAFETY: a window of this thread.
                unsafe { SetWindowPos(hwnd, null_mut(), to.left, to.top, width, height, how) };
            }
            result
        }
        _ => crate::windows_keys::hears(hwnd, what, w, l).unwrap_or_else(passes),
    }
}
