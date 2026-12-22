//! local_socket.rs on Windows: a named pipe of any number of instances, each serving one client.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, SECURITY_ANONYMOUS, SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::CreateEventW;

use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};

use super::{Stream, last_error, platform, wide};

const PREFIX: &str = r"\\.\pipe\apiclient.singleton.";

pub(crate) struct Listener {
    name: String,
    /// The instance the next client connects to, which stands from the bind, so the address always answers.
    next: Mutex<Stream>,
}

/// A new instance of the pipe `name`; the `first` one is refused where another process made the name.
fn instance(name: &str, first: bool) -> std::io::Result<Stream> {
    let name = wide(std::ffi::OsStr::new(name));
    let first = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        0
    };
    // SAFETY: `name` is NUL-terminated; default security, whose write access is the creating user's alone.
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            1 << 12,
            1 << 16,
            0,
            std::ptr::null(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(last_error());
    }
    // SAFETY: a new handle this function owns.
    Ok(Stream(unsafe { OwnedHandle::from_raw_handle(h) }))
}

impl Listener {
    pub(crate) fn bind() -> std::io::Result<Listener> {
        let mut nonce = [0u8; 16];
        platform::fill_random(&mut nonce);
        let name = format!("{PREFIX}{:032x}", u128::from_le_bytes(nonce));
        let next = Mutex::new(instance(&name, true)?);
        Ok(Listener { name, next })
    }

    pub(crate) fn address(&self) -> &str {
        &self.name
    }

    pub(crate) fn accept(&self) -> std::io::Result<Stream> {
        let mut next = self.next.lock().expect("no accept panics");
        // SAFETY: an unnamed manual-reset event, owned below.
        let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if ev.is_null() {
            return Err(last_error());
        }
        // SAFETY: `ev` is a new handle this function owns.
        let ev = unsafe { OwnedHandle::from_raw_handle(ev) };
        // SAFETY: an all-zero OVERLAPPED is its documented initial state.
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev.as_raw_handle();
        // SAFETY: `ov` outlives the operation, which is waited for below.
        if unsafe { ConnectNamedPipe(next.handle(), &mut ov) } == 0 {
            let e = last_error();
            match e.raw_os_error().map(|c| c as u32) {
                Some(ERROR_PIPE_CONNECTED) => {}
                Some(ERROR_IO_PENDING) => {
                    let mut n = 0u32;
                    // SAFETY: `ov` names the operation just started; waiting completes it.
                    if unsafe { GetOverlappedResult(next.handle(), &ov, &mut n, 1) } == 0 {
                        return Err(last_error());
                    }
                }
                // A client that came and went leaves its instance unfit for the next one.
                _ => {
                    *next = instance(&self.name, false)?;
                    return Err(e);
                }
            }
        }
        let after = instance(&self.name, false)?;
        Ok(std::mem::replace(&mut next, after))
    }
}

pub(crate) fn connect(address: &str) -> std::io::Result<Stream> {
    if !address.starts_with(PREFIX) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let name = wide(std::ffi::OsStr::new(address));
    // SAFETY: `name` is NUL-terminated; SECURITY_ANONYMOUS lets the server impersonate nothing of this process.
    let h = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS,
            std::ptr::null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(last_error());
    }
    // SAFETY: a new handle this function owns.
    Ok(Stream(unsafe { OwnedHandle::from_raw_handle(h) }))
}
