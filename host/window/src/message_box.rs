//! What the system shows of a text where no window of the browser's own can: Windows' message box. Elsewhere who started the program reads it.

#[cfg(windows)]
pub fn tells(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let wide = |of: &str| -> Vec<u16> { of.encode_utf16().chain([0]).collect() };
    let (title, text) = (wide(title), wide(text));
    // SAFETY: two NUL-terminated strings, which live until the person closes it.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub fn tells(_: &str, _: &str) {}
