//! The Linux backend. A sandboxed program holds its channel on descriptor 3 (and, for the network role, the
//! spawner's stderr on 2) and nothing else; `policy.rs` states each role's grants and seccomp allowlist.

pub mod landlock;
mod lockdown;
pub(crate) mod os_crypt;
pub(crate) mod platform;
mod policy;
mod pump;
pub mod seccomp;
mod spawn;
pub(crate) use crate::unix_local_socket as local_socket;
pub(crate) use crate::unix_read_only::{ReadOnly, map_read_only, unmap_read_only};
pub(crate) use crate::unix_region::{Shared, handed as handed_region, take as take_region};
pub(crate) use crate::unix_socket as socket;

use std::ffi::OsStr;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub(crate) use pump::{Pump, Waker};
pub(crate) use spawn::{Process, enter_reaper_if_requested};

use crate::Role;
use crate::unix_region::REGION_FD;

pub(crate) type Stream = UnixStream;

/// The descriptor a sandboxed program's channel sits at.
const CHANNEL_FD: RawFd = 3;
const STDERR_FD: RawFd = 2;

/// A connected AF_UNIX stream pair, both ends close-on-exec in this process.
pub(crate) fn stream_pair() -> (UnixStream, UnixStream) {
    UnixStream::pair().unwrap_or_else(|e| panic!("socketpair failed: {e}"))
}

/// A file without a name for a region. It is sealed at its size, or the program that shares it could cut it, and the zone would be
/// ended by a signal where it read on.
pub(crate) fn nameless_memory(len: usize) -> OwnedFd {
    let checked = |r: libc::c_int, what: &str| {
        let error = std::io::Error::last_os_error();
        assert!(r >= 0, "{what} for a region failed: {error}");
        r
    };
    let flags = libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING;
    // SAFETY: a NUL-terminated name.
    let fd = checked(
        unsafe { libc::memfd_create(c"region".as_ptr(), flags) },
        "memfd_create",
    );
    // SAFETY: a new descriptor, whose one owner this is.
    let object = unsafe { OwnedFd::from_raw_fd(fd) };
    let size = libc::off_t::try_from(len).expect("a region's size");
    let seals = libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL;
    // SAFETY: integer arguments on a live descriptor.
    unsafe {
        checked(libc::ftruncate(fd, size), "ftruncate");
        checked(
            libc::fcntl(fd, libc::F_ADD_SEALS, seals),
            "sealing the size",
        );
    }
    object
}

/// The same with a descriptor of it that was opened for reading alone, of which no mapping is made that writes (mm/memfd.c, mm/mmap.c).
pub(crate) fn lent_memory(len: usize) -> [OwnedFd; 2] {
    let object = nameless_memory(len);
    let reads = std::fs::File::open(format!("/proc/self/fd/{}", object.as_raw_fd()));
    let reads = reads.unwrap_or_else(|e| panic!("a region cannot be opened for reading: {e}"));
    [object, reads.into()]
}

/// A file without a name that has these bytes, sealed: no descriptor of it writes, cuts or grows it, and none is mapped to be written. The seals are the
/// file's, so one that is opened anew by /proc/self/fd writes no more than this, and F_SEAL_SEAL has none of them changed (mm/memfd.c).
pub(crate) fn frozen_memory(bytes: &[u8]) -> std::io::Result<OwnedFd> {
    let flags = libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING;
    // SAFETY: a NUL-terminated name.
    let fd = unsafe { libc::memfd_create(c"read-only".as_ptr(), flags) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: a new descriptor, whose one owner this is.
    let mut file = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    std::io::Write::write_all(&mut file, bytes)?;
    let seals = libc::F_SEAL_WRITE | libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL;
    // SAFETY: integer arguments on a live descriptor.
    let r = unsafe { libc::fcntl(fd, libc::F_ADD_SEALS, seals) };
    let error = std::io::Error::last_os_error();
    assert!(
        r == 0,
        "sealing a file of this process's own failed: {error}"
    );
    Ok(file.into())
}

/// PR_SET_NO_NEW_PRIVS for the calling thread and its descendants; Landlock and seccomp both require it.
pub fn no_new_privs() {
    // SAFETY: integer arguments only.
    let r = unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
    assert!(
        r == 0,
        "PR_SET_NO_NEW_PRIVS failed: {}",
        std::io::Error::last_os_error()
    );
}

/// The descriptors `role`'s program holds: its channel, and for the network process an end of `words`.
fn kept(role: Role) -> &'static [RawFd] {
    match role {
        Role::Network => &[STDERR_FD, CHANNEL_FD],
        Role::Renderer | Role::Fonts | Role::Cookies | Role::Films => &[CHANNEL_FD],
    }
}

/// Why the sandbox cannot start where unprivileged user namespaces are refused, which Chromium's Linux sandbox
/// answers the same way ("No usable sandbox!") and Ubuntu answers for Chrome with /etc/apparmor.d/chrome.
const NO_USER_NAMESPACES: &str = "this system refuses unprivileged user namespaces, which the Linux sandbox's \
    namespaces are built on (Ubuntu 23.10 and later restrict them through AppArmor, \
    kernel.apparmor_restrict_unprivileged_userns=1). Install host/sandbox/apparmor/apiclient-host as \
    /etc/apparmor.d/apiclient-host with APICLIENT_HOST set to this binary's path and reload AppArmor \
    (host/sandbox/apparmor/install.sh does both), as Ubuntu's /etc/apparmor.d/chrome grants Chrome";

pub(crate) fn available() -> Result<(), crate::Refused> {
    if spawn::user_namespaces_usable() {
        Ok(())
    } else {
        Err(crate::Refused(NO_USER_NAMESPACES.to_owned()))
    }
}

/// Landlock grants a path's object however it is reached, so a program opens a granted path as it was named.
pub(crate) fn granted_path(p: &Path) -> std::io::Result<std::path::PathBuf> {
    Ok(p.to_path_buf())
}

pub(crate) fn spawn(spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    available()?;
    // `spec.read` is granted by the program's own lockdown, which names the same files to Landlock.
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
    let args: Vec<&OsStr> = spec.args.to_vec();
    Ok(Process::spawn(&spawn::Launch {
        program: spec.program,
        args: &args,
        env: spec.env,
        fds: &fds,
        priority: spec.priority,
    }))
}

/// This process's soft RLIMIT_DATA.
fn data_limit() -> libc::rlimit {
    let mut own = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: an integer resource and a writable rlimit.
    let rc = unsafe { libc::getrlimit(libc::RLIMIT_DATA, &mut own) };
    assert!(rc == 0, "RLIMIT_DATA is unreadable");
    own
}

/// How much private memory this process may commit.
pub(crate) fn own_limit() -> Option<u64> {
    Some(data_limit().rlim_cur)
}

/// What `start` starts, under a soft RLIMIT_DATA of `bytes`, which it inherits from this process, given it for that alone.
fn within<T>(bytes: u64, start: impl FnOnce() -> T) -> T {
    let set = |r: &libc::rlimit| {
        // SAFETY: an integer resource and a live rlimit.
        let rc = unsafe { libc::setrlimit(libc::RLIMIT_DATA, r) };
        assert!(
            rc == 0,
            "RLIMIT_DATA {} failed: {}",
            r.rlim_cur,
            std::io::Error::last_os_error()
        );
    };
    let own = data_limit();
    assert!(
        bytes <= own.rlim_cur,
        "a limit of {bytes} bytes tightens this process's own, {}",
        own.rlim_cur
    );
    set(&libc::rlimit {
        rlim_cur: bytes,
        rlim_max: own.rlim_max,
    });
    let started = start();
    set(&own);
    started
}

/// `spawn` under a soft RLIMIT_DATA of `bytes`.
pub(crate) fn spawn_within(spec: crate::Spec<'_>, bytes: u64) -> Result<Process, crate::Refused> {
    within(bytes, || spawn(spec))
}

pub(crate) fn lockdown(role: Role, read: &[&Path]) -> UnixStream {
    lockdown::lockdown(
        kept(role),
        crate::data_size_limit(role, platform::machine_memory()),
        &landlock::Grants {
            read,
            tcp_connect: false,
        },
    );
    // SAFETY: lockdown checked descriptor 3 is open and placed by the spawner; this is its one owner.
    unsafe { UnixStream::from_raw_fd(CHANNEL_FD) }
}

pub(crate) fn seal(role: Role) {
    policy::filter(role).install();
}

/// seccomp's SECCOMP_RET_KILL_PROCESS ends the process as SIGSYS does.
pub(crate) fn policy_kill() -> crate::Exit {
    crate::Exit::Terminated(libc::SIGSYS)
}

pub(crate) fn abort_exit() -> crate::Exit {
    crate::Exit::Terminated(libc::SIGABRT)
}

/// execve(2) of /bin/true, which every role's allowlist kills.
pub(crate) fn attempt_exec() {
    let argv = [c"/bin/true".as_ptr(), std::ptr::null()];
    let envp = [std::ptr::null()];
    // SAFETY: a NUL-terminated path and NULL-terminated argument and environment arrays.
    unsafe { libc::execve(c"/bin/true".as_ptr(), argv.as_ptr(), envp.as_ptr()) };
}
