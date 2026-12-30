//! The Windows backend, on Chromium's sandbox/win model, each role's grants in one table (policy.rs). A sandboxed
//! program starts at low integrity under a restricted token (token.rs) or, for the network role, in a
//! low-privilege AppContainer (appcontainer.rs), created under mitigation policies (mitigations.rs), in a job
//! object that kills it when the zone's handle closes, forbids breakaway and a second process, limits what it
//! commits, and withholds the desktop, clipboard, global atoms and other processes' USER handles, on an alternate
//! window station and desktop (desktop.rs). Its lockdown gives up the token it started with, closes the handles system DLLs opened under it
//! (handle_closer.rs) and takes the remaining mitigations; its seal prohibits dynamic code. Its channel is one end
//! of an overlapped named pipe, which it holds as its standard input; the
//! memory that it shares with the zone (region.rs) comes as its standard output; nothing else.

mod appcontainer;
mod desktop;
mod handle_closer;
pub(crate) mod local_socket;
mod mitigations;
pub(crate) mod os_crypt;
pub(crate) mod platform;
mod policy;
mod pump;
mod read_only;
mod region;
pub(crate) mod socket;
mod spawn;
mod token;

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_ANONYMOUS, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE, SetStdHandle};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateProcessW, GetCurrentProcess, PROCESS_INFORMATION, STARTUPINFOW,
};

use crate::{Exit, Role};

#[cfg(feature = "probe")]
pub(crate) use handle_closer::open_objects;
pub(crate) use pump::{Pump, Waker};
pub(crate) use read_only::{ReadOnly, map_read_only, unmap_read_only};
pub(crate) use region::{Shared, handed as handed_region, take as take_region};
#[cfg(feature = "probe")]
pub(crate) use spawn::spawn_without_win32k_lockdown;
pub(crate) use spawn::{Process, spawn, spawn_within};

/// The exit status a sandboxed program ends with when its policy refused what it attempted: NTSTATUS
/// STATUS_ACCESS_DENIED. Windows refuses with an error rather than a kill, so `attempt_exec` ends the process
/// with it, and `policy_kill` names it.
const POLICY_REFUSED: u32 = 0xC000_0022;

/// The exit status the zone's kill gives a job's processes; `Process` records that it asked for it.
const KILLED: u32 = 0xC000_013A;

/// A wide, NUL-terminated copy of `s`.
pub(crate) fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

/// A system DLL loaded at run time from System32 alone, never imported: every role is this same binary, and an
/// import loads before main in each, where win32k lockdown fails a process whose imports pull in user32. It
/// stays loaded for the process.
pub(crate) struct SystemModule {
    handle: windows_sys::Win32::Foundation::HMODULE,
    name: &'static str,
}

impl SystemModule {
    pub(crate) fn load(name: &'static str) -> SystemModule {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        let wide_name = wide(std::ffi::OsStr::new(name));
        // SAFETY: a NUL-terminated name and no file handle.
        let handle = unsafe {
            LoadLibraryExW(
                wide_name.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        assert!(!handle.is_null(), "{name} did not load: {}", last_error());
        SystemModule { handle, name }
    }

    /// The export `sym` (NUL-terminated) as the function pointer type `T`.
    ///
    /// # Safety
    /// `T` is the export's own signature.
    pub(crate) unsafe fn export<T: Copy>(&self, sym: &[u8]) -> T {
        use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
        assert!(sym.last() == Some(&0), "an export name is NUL-terminated");
        // SAFETY: `sym` is NUL-terminated and `handle` a loaded module.
        let p = unsafe { GetProcAddress(self.handle, sym.as_ptr()) }.unwrap_or_else(|| {
            panic!(
                "{} exports no {}",
                self.name,
                String::from_utf8_lossy(&sym[..sym.len() - 1])
            )
        });
        assert!(
            size_of::<T>() == size_of_val(&p),
            "a function pointer type the size of GetProcAddress's"
        );
        // SAFETY: the caller states `T` is the export's signature, a function pointer of the same size.
        unsafe { std::mem::transmute_copy::<unsafe extern "system" fn() -> isize, T>(&p) }
    }
}

/// One end of an overlapped byte-mode named pipe.
pub(crate) struct Stream(OwnedHandle);

impl Stream {
    pub(crate) fn handle(&self) -> HANDLE {
        self.0.as_raw_handle() as HANDLE
    }

    /// One overlapped read or write, waited for on its own event: the blocking form of the pipe's I/O.
    fn transfer(&self, buf: *mut u8, len: usize, write: bool) -> std::io::Result<usize> {
        let len = u32::try_from(len).unwrap_or(u32::MAX);
        // SAFETY: an unnamed manual-reset event, owned below.
        let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        assert!(!ev.is_null(), "CreateEventW failed: {}", last_error());
        // SAFETY: `ev` is a new handle this function owns.
        let _ev = unsafe { OwnedHandle::from_raw_handle(ev) };
        // SAFETY: an all-zero OVERLAPPED is its documented initial state.
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev;
        let mut n = 0u32;
        // SAFETY: `buf` is live for `len` bytes and `ov` outlives the operation, which is waited for below.
        let ok = unsafe {
            if write {
                WriteFile(self.handle(), buf, len, std::ptr::null_mut(), &mut ov)
            } else {
                ReadFile(self.handle(), buf, len, std::ptr::null_mut(), &mut ov)
            }
        };
        if ok == 0 {
            let e = last_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) {
                    Ok(0)
                } else {
                    Err(e)
                };
            }
        }
        // SAFETY: `ov` names the operation just started; waiting completes it.
        if unsafe { GetOverlappedResult(self.handle(), &ov, &mut n, 1) } == 0 {
            let e = last_error();
            return if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) {
                Ok(0)
            } else {
                Err(e)
            };
        }
        Ok(n as usize)
    }
}

impl std::io::Read for &Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.transfer(buf.as_mut_ptr(), buf.len(), false)
    }
}

impl std::io::Write for &Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.transfer(buf.as_ptr().cast_mut(), buf.len(), true)?;
        if n == 0 && !buf.is_empty() {
            return Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A connected pipe pair: a server end and a client end, both overlapped, the pipe refusing remote clients
/// and a second instance of its name.
pub(crate) fn stream_pair() -> (Stream, Stream) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut nonce = [0u8; 8];
    platform::fill_random(&mut nonce);
    let name = format!(
        r"\\.\pipe\apiclient.{}.{}.{:016x}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
        u64::from_le_bytes(nonce)
    );
    let name = wide(std::ffi::OsStr::new(&name));
    // SAFETY: `name` is NUL-terminated; default security, which grants the creating user alone.
    let server = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            1 << 16,
            1 << 16,
            0,
            std::ptr::null(),
        )
    };
    assert!(
        server != INVALID_HANDLE_VALUE,
        "CreateNamedPipeW failed: {}",
        last_error()
    );
    // SAFETY: a new handle this function owns.
    let server = Stream(unsafe { OwnedHandle::from_raw_handle(server) });
    // SAFETY: as above; SECURITY_ANONYMOUS lets the server impersonate nothing of the client.
    let client = unsafe {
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
    assert!(
        client != INVALID_HANDLE_VALUE,
        "opening the pipe's client end failed: {}",
        last_error()
    );
    // SAFETY: a new handle this function owns.
    let client = Stream(unsafe { OwnedHandle::from_raw_handle(client) });
    // SAFETY: an all-zero OVERLAPPED; the client is connected already, which the call answers.
    let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
    // SAFETY: `ov` outlives the call, which completes at once with ERROR_PIPE_CONNECTED.
    let r = unsafe { ConnectNamedPipe(server.handle(), &mut ov) };
    let e = last_error();
    assert!(
        r == 0 && e.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32),
        "the pipe's server end did not see its client connected: {e}"
    );
    (server, client)
}

/// This process's end of its channel, which the spawner placed as its standard input.
fn channel() -> Stream {
    // SAFETY: reading and clearing a standard handle slot.
    let h = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    assert!(
        !h.is_null() && h != INVALID_HANDLE_VALUE,
        "the spawner placed no channel on standard input"
    );
    // SAFETY: as above; the slot no longer names the channel this function takes.
    let cleared = unsafe { SetStdHandle(STD_INPUT_HANDLE, std::ptr::null_mut()) };
    assert!(cleared != 0, "clearing standard input failed");
    // SAFETY: the inherited channel handle, whose one owner this is.
    Stream(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// How much private memory this process may commit. The job's limit is far above what a machine has (policy.rs).
pub(crate) fn own_limit() -> Option<u64> {
    None
}

/// The program's side of its role's policy, in the order of target_services.cc's LowerToken: the token lowered, the
/// handles opened under the token it started with closed, then the mitigations its start-up would not survive.
/// Answers its end of the channel, taken first. `read` is the spawner's `Spec::read`, which it granted: each is
/// checked readable under the final token.
pub(crate) fn lockdown(role: Role, read: &[&Path]) -> Stream {
    let mut in_job = 0;
    // SAFETY: the pseudo-handle of this process and a writable BOOL.
    let r = unsafe {
        windows_sys::Win32::System::JobObjects::IsProcessInJob(
            GetCurrentProcess(),
            std::ptr::null_mut(),
            &mut in_job,
        )
    };
    assert!(
        r != 0 && in_job != 0,
        "a sandboxed program runs in its sandbox's job object"
    );
    let channel = channel();
    let policy = policy::of(role);
    token::lower(&policy, &channel);
    handle_closer::close(policy.close);
    mitigations::lock_down();
    for p in read {
        let readable = if p.is_dir() {
            std::fs::read_dir(p).map(drop)
        } else {
            std::fs::File::open(p).map(drop)
        };
        debug_assert!(
            readable.is_ok(),
            "the spawner grants the program each file it names to lockdown, and {} reads {readable:?}",
            p.display()
        );
    }
    channel
}

/// The final policy: no executable memory after the program's own, as the Linux allowlist refuses PROT_EXEC.
pub(crate) fn seal(_role: Role) {
    mitigations::prohibit_dynamic_code();
}

/// The token's grants hold for a path's object however it is reached, so a program opens a granted path as it
/// was named.
pub(crate) fn granted_path(p: &Path) -> std::io::Result<std::path::PathBuf> {
    Ok(p.to_path_buf())
}

pub(crate) fn available() -> Result<(), crate::Refused> {
    Ok(())
}

pub(crate) fn enter_reaper_if_requested() {}

/// NTSTATUS STATUS_STACK_BUFFER_OVERRUN, which __fastfail ends a process with (measured on windows-latest as
/// the exit of a sandboxed program that aborted).
pub(crate) fn abort_exit() -> Exit {
    Exit::Terminated(0xC000_0409_u32 as i32)
}

pub(crate) fn policy_kill() -> Exit {
    Exit::Terminated(POLICY_REFUSED as i32)
}

/// CreateProcessW of cmd.exe, which the job's one-process limit refuses; the refusal ends this process with
/// POLICY_REFUSED.
pub(crate) fn attempt_exec() {
    let mut cmd = wide(std::ffi::OsStr::new(
        r"C:\Windows\System32\cmd.exe /c exit 0",
    ));
    let si = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: a writable command line and live startup and process structs.
    let r = unsafe {
        CreateProcessW(
            std::ptr::null(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            0,
            std::ptr::null(),
            std::ptr::null(),
            &si,
            &mut pi,
        )
    };
    if r == 0 {
        // SAFETY: ends this process.
        unsafe { windows_sys::Win32::System::Threading::ExitProcess(POLICY_REFUSED) };
    }
}
