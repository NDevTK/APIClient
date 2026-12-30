//! The macOS backend, on Chromium's sandbox/mac model: each role's Seatbelt profile (seatbelt.rs, profiles/),
//! which the program applies to itself in `lockdown` before it reads a byte it did not make. A sandboxed program
//! holds its channel on descriptor 3 (and, for the network role, an end of `words` on 2), /dev/null on the
//! other standard descriptors, and nothing else.

mod lockdown;
pub(crate) mod os_crypt;
pub(crate) mod platform;
mod pump;
mod seatbelt;
mod spawn;
pub(crate) use crate::unix_local_socket as local_socket;
pub(crate) use crate::unix_read_only::{ReadOnly, map_read_only, unmap_read_only};
pub(crate) use crate::unix_region::{Shared, handed as handed_region, take as take_region};
pub(crate) use crate::unix_socket as socket;

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub(crate) use pump::{Pump, Waker};
pub(crate) use spawn::Process;

use crate::unix_region::REGION_FD;
use crate::{Exit, Role};

pub(crate) type Stream = UnixStream;

/// The descriptor a sandboxed program's channel sits at.
const CHANNEL_FD: RawFd = 3;
const STDERR_FD: RawFd = 2;

/// The status a program ends with when its profile refused what it attempted. Seatbelt refuses with EPERM
/// rather than ending the process, so `attempt_exec` ends it with this status, the one sh(1) reports for a
/// command it found and could not run, and `policy_kill` names it.
const POLICY_REFUSED: i32 = 126;

/// Seatbelt is part of every macOS the host ships for, and needs no privilege.
pub(crate) fn available() -> Result<(), crate::Refused> {
    Ok(())
}

/// A connected AF_UNIX stream pair, both ends close-on-exec in this process, each answering EPIPE rather than
/// raising SIGPIPE when written after its peer closed (SO_NOSIGPIPE, which macOS keeps per socket).
pub(crate) fn stream_pair() -> (UnixStream, UnixStream) {
    let (a, b) = UnixStream::pair().unwrap_or_else(|e| panic!("socketpair failed: {e}"));
    for s in [&a, &b] {
        let on: libc::c_int = 1;
        // SAFETY: a live socket and an int option of its size.
        let r = unsafe {
            libc::setsockopt(
                s.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_NOSIGPIPE,
                (&on as *const libc::c_int).cast(),
                size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        assert!(
            r == 0,
            "SO_NOSIGPIPE failed: {}",
            std::io::Error::last_os_error()
        );
    }
    (a, b)
}

/// A new shared memory object of this size, and what `also` opens by its name before that is gone.
fn shared_memory<T>(
    len: usize,
    also: impl FnOnce(&std::ffi::CStr) -> std::io::Result<T>,
) -> std::io::Result<(OwnedFd, T)> {
    let mut nonce = [0; 8];
    platform::fill_random(&mut nonce);
    // PSHMNAMLEN has 31 characters.
    let name = format!("/apiclient.{:016x}", u64::from_le_bytes(nonce));
    let name = std::ffi::CString::new(name).expect("no NUL");
    let checked = |r: libc::c_int| match r {
        0.. => Ok(r),
        _ => Err(std::io::Error::last_os_error()),
    };
    let how = libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
    // SAFETY: a NUL-terminated name; the mode is the variadic argument that O_CREAT takes.
    let fd = checked(unsafe { libc::shm_open(name.as_ptr(), how, 0o600) })?;
    // SAFETY: a new descriptor, whose one owner this is. shm_open sets FD_CLOEXEC.
    let object = unsafe { OwnedFd::from_raw_fd(fd) };
    let also = also(&name);
    // SAFETY: the name from above.
    checked(unsafe { libc::shm_unlink(name.as_ptr()) })?;
    let size = libc::off_t::try_from(len).expect("a size in memory");
    // SAFETY: integer arguments on a live descriptor.
    checked(unsafe { libc::ftruncate(fd, size) })?;
    Ok((object, also?))
}

/// Another descriptor of the shared memory of this name.
fn for_reading(name: &std::ffi::CStr) -> std::io::Result<OwnedFd> {
    // SAFETY: a NUL-terminated name.
    match unsafe { libc::shm_open(name.as_ptr(), libc::O_RDONLY) } {
        // SAFETY: a new descriptor, whose one owner this is. shm_open sets FD_CLOEXEC.
        fd @ 0.. => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// A shared memory object without a name that has these bytes, by a descriptor that was opened for reading alone, while the only other one is closed
/// here. XNU maps such a one with a largest protection that has no writing (`pshm_mmap` of bsd/kern/posix_shm.c), which mprotect and vm_protect do
/// not go beyond; /dev/fd gives no more than a descriptor has, and without a name nobody opens the object again.
pub(crate) fn frozen_memory(bytes: &[u8]) -> std::io::Result<OwnedFd> {
    let len = bytes.len();
    let (object, reads) = shared_memory(len, for_reading)?;
    // SAFETY: a new mapping of the whole object, written and then unmapped.
    unsafe {
        let write = libc::PROT_READ | libc::PROT_WRITE;
        let fd = object.as_raw_fd();
        let start = libc::mmap(std::ptr::null_mut(), len, write, libc::MAP_SHARED, fd, 0);
        if start == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast(), len);
        let r = libc::munmap(start, len);
        debug_assert_eq!(r, 0, "a mapping is unmapped as it was made");
    }
    Ok(reads)
}

/// A shared memory object whose name is gone at once, for a region. XNU sets the size of one once (kern/posix_shm.c's pshm_truncate), so
/// the program that shares it cannot cut it.
pub(crate) fn nameless_memory(len: usize) -> OwnedFd {
    let made = shared_memory(len, |_| Ok(()));
    let (object, ()) = made.unwrap_or_else(|e| panic!("no memory for a region: {e}"));
    object
}

/// The same with a descriptor of it that was opened for reading alone, of which `frozen_memory` says what it gives.
pub(crate) fn lent_memory(len: usize) -> [OwnedFd; 2] {
    let made = shared_memory(len, for_reading);
    let (object, reads) = made.unwrap_or_else(|e| panic!("no memory for a region: {e}"));
    [object, reads]
}

/// The descriptors `role`'s program holds: its channel, and for the network process an end of `words`.
fn kept(role: Role) -> &'static [RawFd] {
    match role {
        Role::Network => &[STDERR_FD, CHANNEL_FD],
        Role::Renderer | Role::Fonts | Role::Cookies | Role::Films => &[CHANNEL_FD],
    }
}

/// The canonical path, which lockdown grants (realpath(3)).
pub(crate) fn granted_path(p: &Path) -> std::io::Result<std::path::PathBuf> {
    std::fs::canonicalize(p)
}

pub(crate) fn spawn(spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    available()?;
    // `spec.read` is granted by the program's own lockdown, which names the same paths to its profile.
    let chan = spec.channel.0;
    let mut fds = vec![(chan.as_raw_fd(), CHANNEL_FD)];
    let words = kept(spec.role).contains(&STDERR_FD);
    let words = words.then(crate::words::passes_on);
    if let Some(words) = &words {
        fds.push((words.as_raw_fd(), STDERR_FD));
    }
    if let Some(region) = spec.region {
        fds.push((region.memory.fd(), REGION_FD));
    }
    Ok(Process::spawn(&spawn::Launch {
        program: spec.program,
        args: spec.args,
        env: spec.env,
        fds: &fds,
        priority: spec.priority,
    }))
}

/// How much private memory this process may commit. No limit is set (profiles/common.sb).
pub(crate) fn own_limit() -> Option<u64> {
    None
}

pub(crate) fn lockdown(role: Role, read: &[&Path]) -> UnixStream {
    lockdown::lockdown(role, kept(role), read);
    // SAFETY: lockdown checked descriptor 3 is open and placed by the spawner; this is its one owner.
    unsafe { UnixStream::from_raw_fd(CHANNEL_FD) }
}

/// The profile lockdown applied is the role's final policy, already in force on every thread.
pub(crate) fn seal(_role: Role) {
    assert!(
        seatbelt::sandboxed(),
        "a sealed process is the one its lockdown confined"
    );
}

/// Each sandbox is the program alone, with no init to start.
pub(crate) fn enter_reaper_if_requested() {}

/// abort(3)'s SIGABRT.
pub(crate) fn abort_exit() -> Exit {
    Exit::Terminated(libc::SIGABRT)
}

pub(crate) fn policy_kill() -> Exit {
    Exit::Code(POLICY_REFUSED)
}

/// execve(2) of /usr/bin/true, which every role's profile refuses with EPERM; the refusal ends this process
/// with POLICY_REFUSED.
pub(crate) fn attempt_exec() {
    let argv = [c"/usr/bin/true".as_ptr(), std::ptr::null()];
    let envp = [std::ptr::null()];
    // SAFETY: a NUL-terminated path and NULL-terminated argument and environment arrays.
    unsafe { libc::execve(c"/usr/bin/true".as_ptr(), argv.as_ptr(), envp.as_ptr()) };
    let e = std::io::Error::last_os_error();
    assert!(
        e.raw_os_error() == Some(libc::EPERM),
        "exec in a sandbox failed other than by the profile's refusal: {e}"
    );
    // SAFETY: ends this process.
    unsafe { libc::_exit(POLICY_REFUSED) };
}
