//! Where the pointer is in a window, in its pixels, as the system says it when it is asked: while another program drags something over it nothing else
//! does.

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[cfg(target_os = "linux")]
pub fn of(window: &Window) -> Option<(f64, f64)> {
    use std::sync::OnceLock;
    use x11rb::protocol::xproto::ConnectionExt;
    use x11rb::rust_connection::RustConnection;

    static SERVER: OnceLock<Option<RustConnection>> = OnceLock::new();
    let window = match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(of) => of.window as u32,
        RawWindowHandle::Xcb(of) => of.window.get(),
        _ => return None,
    };
    let server = SERVER.get_or_init(|| Some(x11rb::connect(None).ok()?.0));
    let said = server.as_ref()?.query_pointer(window).ok()?.reply().ok()?;
    Some((said.win_x.into(), said.win_y.into()))
}

#[cfg(windows)]
pub fn of(window: &Window) -> Option<(f64, f64)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let RawWindowHandle::Win32(of) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: `at` is written alone, and the window is the caller's.
    let is_said =
        unsafe { GetCursorPos(&mut at) != 0 && ScreenToClient(of.hwnd.get() as _, &mut at) != 0 };
    is_said.then(|| (at.x.into(), at.y.into()))
}

#[cfg(target_os = "macos")]
pub fn of(window: &Window) -> Option<(f64, f64)> {
    use objc2_app_kit::NSView;

    let RawWindowHandle::AppKit(of) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: winit's view, which lives as long as the window, on the first thread, which has the loop.
    let view = unsafe { of.ns_view.cast::<NSView>().as_ref() };
    // SAFETY: as above.
    let at = unsafe {
        let at = view.window()?.mouseLocationOutsideOfEventStream();
        view.convertPoint_fromView(at, None)
    };
    // The view has its origin at the top.
    let scale = window.scale_factor();
    Some((at.x * scale, at.y * scale))
}
