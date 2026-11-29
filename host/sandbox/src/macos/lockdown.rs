//! The sandboxed program's side: what it does first in main, before it reads a byte it did not make. In order:
//! the descriptor table is checked to be exactly the one the spawner placed; the program arranges to end when
//! its spawner ends; core dumps are refused; the role's Seatbelt profile (seatbelt.rs) confines the process,
//! granting the canonical form of each path the spawner names.

use std::os::fd::{AsRawFd, RawFd};
use std::path::{Path, PathBuf};

use super::spawn::{kevent_change, new_kqueue};
use crate::Role;

/// Every open descriptor's number (proc_pidinfo's PROC_PIDLISTFDS).
fn open_fds() -> Vec<RawFd> {
    let mut buf: Vec<libc::proc_fdinfo> = Vec::new();
    loop {
        buf.resize(
            buf.len() + 64,
            libc::proc_fdinfo {
                proc_fd: 0,
                proc_fdtype: 0,
            },
        );
        let room = (buf.len() * size_of::<libc::proc_fdinfo>()) as libc::c_int;
        // SAFETY: this process's pid and a writable buffer of `room` bytes.
        let n = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDLISTFDS,
                0,
                buf.as_mut_ptr().cast(),
                room,
            )
        };
        assert!(
            n > 0,
            "listing this process's descriptors failed: {}",
            std::io::Error::last_os_error()
        );
        if n < room {
            buf.truncate(n as usize / size_of::<libc::proc_fdinfo>());
            let mut fds: Vec<RawFd> = buf.iter().map(|f| f.proc_fd).collect();
            fds.sort_unstable();
            return fds;
        }
    }
}

/// The device number of `fd` where it is a character device, else None.
fn char_device(fd: RawFd) -> Option<libc::dev_t> {
    // SAFETY: an all-zero stat is a valid value of the C struct, and fstat writes only it.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `st` is writable.
    let r = unsafe { libc::fstat(fd, &mut st) };
    (r == 0 && st.st_mode & libc::S_IFMT == libc::S_IFCHR).then_some(st.st_rdev)
}

/// /dev/null's device number, read before the profile applies.
fn dev_null() -> libc::dev_t {
    let f = std::fs::File::open("/dev/null").expect("/dev/null opens before lockdown");
    char_device(f.as_raw_fd()).expect("/dev/null is a character device")
}

/// Ends this process when the spawner that started it ends, as Linux's PR_SET_PDEATHSIG and Windows'
/// kill-on-close job end a sandbox whose zone died without ending it: a thread waits on the spawner's NOTE_EXIT,
/// registered before the profile applies.
fn end_with_spawner() {
    // SAFETY: getppid cannot fail.
    let spawner = unsafe { libc::getppid() };
    // XNU's proc_exit reparents a live child of an exiting process to launchd (pid 1), which never spawns a
    // sandbox: a spawner that ended before this read is gone, as Chromium's child ends when its parent died
    // before the Mach rendezvous (content/child/child_thread_impl.cc).
    if spawner == 1 {
        // SAFETY: ends this process.
        unsafe { libc::_exit(1) };
    }
    let kq = new_kqueue();
    let watch = libc::kevent {
        ident: spawner as usize,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let registered = kevent_change(kq.as_raw_fd(), &[watch]);
    // SAFETY: getppid cannot fail. A spawner that ended after the read and before the watch was registered
    // has left this process to launchd, or is no longer watchable (ESRCH).
    if registered == Err(libc::ESRCH) || unsafe { libc::getppid() } != spawner {
        // SAFETY: ends this process.
        unsafe { libc::_exit(1) };
    }
    if let Err(e) = registered {
        panic!(
            "watching the spawner's exit failed: {}",
            std::io::Error::from_raw_os_error(e)
        );
    }
    std::thread::Builder::new()
        .name("spawner-exit".into())
        .spawn(move || {
            loop {
                let mut out = libc::kevent {
                    ident: 0,
                    filter: 0,
                    flags: 0,
                    fflags: 0,
                    data: 0,
                    udata: std::ptr::null_mut(),
                };
                // SAFETY: a live kqueue, no changes, one writable event, and no timeout.
                let n = unsafe {
                    libc::kevent(
                        kq.as_raw_fd(),
                        std::ptr::null(),
                        0,
                        &mut out,
                        1,
                        std::ptr::null(),
                    )
                };
                if n > 0 {
                    // SAFETY: ends this process.
                    unsafe { libc::_exit(1) };
                }
                let e = std::io::Error::last_os_error();
                assert!(
                    e.raw_os_error() == Some(libc::EINTR),
                    "waiting on the spawner's exit failed: {e}"
                );
            }
        })
        .unwrap_or_else(|e| panic!("the spawner-exit thread did not start: {e}"));
}

/// Confines this process to `role`'s profile and `read`, keeping exactly the descriptors `kept` and /dev/null
/// on the other standard descriptors. Called first in main.
pub(super) fn lockdown(role: Role, kept: &[RawFd], read: &[&Path]) {
    let null = dev_null();
    let fds = open_fds();
    for &fd in &fds {
        assert!(
            kept.contains(&fd) || (fd <= 2 && char_device(fd) == Some(null)),
            "descriptor {fd} reached the sandboxed program, which keeps only {kept:?} and /dev/null on 0-2"
        );
    }
    for k in kept {
        assert!(
            fds.contains(k),
            "descriptor {k}, which the spawner places, is not open"
        );
    }
    // Seatbelt matches the path a vnode resolves to, so a grant names it as realpath(3) does (Chromium's
    // GetCanonicalPath in sandbox_mac.mm reads F_GETPATH for its parameters).
    let canonical: Vec<PathBuf> = read
        .iter()
        .map(|p| {
            std::fs::canonicalize(p)
                .unwrap_or_else(|e| panic!("a granted path {} resolves: {e}", p.display()))
        })
        .collect();
    end_with_spawner();
    let core = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: an integer resource and a live rlimit.
    let rc = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &core) };
    assert!(
        rc == 0,
        "RLIMIT_CORE 0 failed: {}",
        std::io::Error::last_os_error()
    );
    let grants: Vec<&Path> = canonical.iter().map(PathBuf::as_path).collect();
    super::seatbelt::apply(role, &grants);
    for p in &grants {
        let readable = if p.is_dir() {
            std::fs::read_dir(p).map(drop)
        } else {
            std::fs::File::open(p).map(drop)
        };
        debug_assert!(
            readable.is_ok(),
            "the profile grants the program each path it names to lockdown, and {} reads {readable:?}",
            p.display()
        );
    }
}
