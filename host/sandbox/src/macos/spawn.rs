//! Starting a sandboxed process on macOS: the spawner's side, after Chromium's base/process/launch_mac.cc.
//! posix_spawn(2) with POSIX_SPAWN_CLOEXEC_DEFAULT closes every descriptor the launch does not name, places
//! the ones it names at their numbers, and puts /dev/null on each standard descriptor it leaves unnamed; the
//! environment is the launch's and nothing else, and no signal is blocked. The program leads a session of its
//! own, so a signal for the spawner's process group (a terminal's Ctrl-C) reaches the spawner alone, which ends
//! its sandboxes in its own order. The program confines itself in
//! `lockdown`, before it reads a byte it did not make, and is the sandbox's one process, so a SIGKILL to its
//! pid ends the sandbox.

use std::cell::Cell;
use std::ffi::{CString, OsStr, c_char, c_int};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::Priority;

unsafe extern "C" {
    /// libSystem's posix_spawn extension (spawn.h), which the libc crate does not declare: `fd` stays open in
    /// the program at its own number under POSIX_SPAWN_CLOEXEC_DEFAULT.
    fn posix_spawn_file_actions_addinherit_np(
        actions: *mut libc::posix_spawn_file_actions_t,
        fd: c_int,
    ) -> c_int;
}

/// spawn.h's Darwin flag (xnu bsd/sys/spawn.h), which the libc crate does not declare: the program starts a
/// session of its own, as setsid(2) would, so it has no controlling terminal.
const POSIX_SPAWN_SETSID: c_int = 0x0400;

pub(super) struct Launch<'a> {
    pub program: &'a Path,
    /// argv, its first element included.
    pub args: &'a [&'a OsStr],
    pub env: &'a [&'a OsStr],
    /// `(descriptor in this process, number in the program)`; numbers are distinct.
    pub fds: &'a [(RawFd, RawFd)],
    pub priority: Priority,
}

pub(crate) struct Process {
    pid: libc::pid_t,
    /// A kqueue readable once the program has ended, as a Linux pidfd is (exit_queue).
    ended: OwnedFd,
    reaped: bool,
    /// Whether this process sent the SIGKILL that ended the program.
    killed: Cell<bool>,
}

fn c(s: &OsStr) -> CString {
    CString::new(s.as_bytes()).expect("a sandboxed program's argument holds no NUL")
}

/// A NULL-terminated array of pointers into `v`, which outlives it.
fn pointers(v: &[CString]) -> Vec<*mut c_char> {
    v.iter()
        .map(|s| s.as_ptr().cast_mut())
        .chain(std::iter::once(std::ptr::null_mut()))
        .collect()
}

/// A posix_spawn family call's answer, which is an errno value rather than -1.
fn spawn_rc(r: c_int, what: &str) {
    assert!(
        r == 0,
        "{what} failed: {}",
        std::io::Error::from_raw_os_error(r)
    );
}

fn kevent_of(ident: usize, filter: i16, flags: u16, fflags: u32) -> libc::kevent {
    libc::kevent {
        ident,
        filter,
        flags,
        fflags,
        data: 0,
        udata: std::ptr::null_mut(),
    }
}

/// Applies `changes` to the kqueue `kq`, answering the errno of a change it refused.
pub(super) fn kevent_change(kq: RawFd, changes: &[libc::kevent]) -> Result<(), i32> {
    // SAFETY: a live kqueue and an array of its length; no event list.
    let r = unsafe {
        libc::kevent(
            kq,
            changes.as_ptr(),
            changes.len() as c_int,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        )
    };
    if r == 0 {
        return Ok(());
    }
    Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1))
}

/// A new close-on-exec kqueue.
pub(super) fn new_kqueue() -> OwnedFd {
    // SAFETY: no arguments.
    let kq = unsafe { libc::kqueue() };
    assert!(
        kq >= 0,
        "kqueue failed: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: a new descriptor this function owns.
    let kq = unsafe { OwnedFd::from_raw_fd(kq) };
    // SAFETY: integer arguments only.
    let r = unsafe { libc::fcntl(kq.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
    assert!(r == 0, "FD_CLOEXEC on a kqueue failed");
    kq
}

/// A kqueue that becomes readable once `pid` has ended: EVFILT_PROC's NOTE_EXIT, or, where the kernel no
/// longer lets the process be watched because it has ended or is ending (kqueue answers ESRCH, the "zombie
/// death race" of Chromium's base/process/kill_mac.cc), a user event triggered at once.
fn exit_queue(pid: libc::pid_t) -> OwnedFd {
    let kq = new_kqueue();
    let watch = kevent_of(
        pid as usize,
        libc::EVFILT_PROC,
        libc::EV_ADD,
        libc::NOTE_EXIT,
    );
    match kevent_change(kq.as_raw_fd(), &[watch]) {
        Ok(()) => {}
        Err(libc::ESRCH) => {
            let user = [
                kevent_of(0, libc::EVFILT_USER, libc::EV_ADD, 0),
                kevent_of(0, libc::EVFILT_USER, 0, libc::NOTE_TRIGGER),
            ];
            kevent_change(kq.as_raw_fd(), &user).unwrap_or_else(|e| {
                panic!(
                    "triggering an ended program's queue failed: {}",
                    std::io::Error::from_raw_os_error(e)
                )
            });
        }
        Err(e) => panic!(
            "watching a sandboxed program's exit failed: {}",
            std::io::Error::from_raw_os_error(e)
        ),
    }
    kq
}

impl Process {
    /// Starts `spec.program`. A step the OS refuses is fatal: nothing runs that was not asked for.
    pub(super) fn spawn(spec: &Launch<'_>) -> Process {
        let mut targets: Vec<RawFd> = spec.fds.iter().map(|&(_, d)| d).collect();
        targets.sort_unstable();
        assert!(
            targets.windows(2).all(|w| w[0] != w[1]),
            "a sandboxed program's descriptor numbers are distinct: {targets:?}"
        );
        assert!(!spec.args.is_empty(), "argv holds the program's name");
        let strings: Vec<CString> = spec.args.iter().chain(spec.env).map(|a| c(a)).collect();
        let argv = pointers(&strings[..spec.args.len()]);
        let envp = pointers(&strings[spec.args.len()..]);
        let program = c(spec.program.as_os_str());
        let mut actions: libc::posix_spawn_file_actions_t = std::ptr::null_mut();
        let mut attr: libc::posix_spawnattr_t = std::ptr::null_mut();
        let mut pid: libc::pid_t = 0;
        // SAFETY: the file actions and attributes are initialized before use and destroyed after the spawn;
        // every path, argv and envp pointer is NUL-terminated and outlives the call.
        unsafe {
            spawn_rc(
                libc::posix_spawn_file_actions_init(&mut actions),
                "posix_spawn_file_actions_init",
            );
            for &(src, dst) in spec.fds {
                if src == dst {
                    spawn_rc(
                        posix_spawn_file_actions_addinherit_np(&mut actions, dst),
                        "posix_spawn_file_actions_addinherit_np",
                    );
                } else {
                    spawn_rc(
                        libc::posix_spawn_file_actions_adddup2(&mut actions, src, dst),
                        "posix_spawn_file_actions_adddup2",
                    );
                }
            }
            for std_fd in 0..=2 {
                if !targets.contains(&std_fd) {
                    let mode = if std_fd == 0 {
                        libc::O_RDONLY
                    } else {
                        libc::O_WRONLY
                    };
                    spawn_rc(
                        libc::posix_spawn_file_actions_addopen(
                            &mut actions,
                            std_fd,
                            c"/dev/null".as_ptr(),
                            mode,
                            0,
                        ),
                        "posix_spawn_file_actions_addopen",
                    );
                }
            }
            spawn_rc(
                libc::posix_spawnattr_init(&mut attr),
                "posix_spawnattr_init",
            );
            // The highest class the program's threads can have, which the kernel reads from the spawn attributes: the
            // documented one for work the person is not waiting on (qos.h).
            if spec.priority == Priority::BestEffort {
                spawn_rc(
                    libc::posix_spawnattr_set_qos_class_np(
                        &mut attr,
                        libc::qos_class_t::QOS_CLASS_UTILITY,
                    ),
                    "posix_spawnattr_set_qos_class_np",
                );
            }
            let mut empty: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut empty);
            spawn_rc(
                libc::posix_spawnattr_setsigmask(&mut attr, &empty),
                "posix_spawnattr_setsigmask",
            );
            spawn_rc(
                libc::posix_spawnattr_setflags(
                    &mut attr,
                    (libc::POSIX_SPAWN_CLOEXEC_DEFAULT
                        | libc::POSIX_SPAWN_SETSIGMASK
                        | POSIX_SPAWN_SETSID) as i16,
                ),
                "posix_spawnattr_setflags",
            );
            let r = libc::posix_spawn(
                &mut pid,
                program.as_ptr(),
                &actions,
                &attr,
                argv.as_ptr(),
                envp.as_ptr(),
            );
            libc::posix_spawn_file_actions_destroy(&mut actions);
            libc::posix_spawnattr_destroy(&mut attr);
            assert!(
                r == 0,
                "{} could not be started in a sandbox: {}",
                spec.program.display(),
                std::io::Error::from_raw_os_error(r)
            );
        }
        Process {
            pid,
            ended: exit_queue(pid),
            reaped: false,
            killed: Cell::new(false),
        }
    }

    /// Ends the sandbox: SIGKILL to its one process. An unreaped child's pid names no other process.
    pub(crate) fn kill(&self) {
        assert!(!self.reaped, "a reaped program is not killed");
        self.killed.set(true);
        // SAFETY: integer arguments only.
        let rc = unsafe { libc::kill(self.pid, libc::SIGKILL) };
        let e = std::io::Error::last_os_error();
        assert!(
            rc == 0 || e.raw_os_error() == Some(libc::ESRCH),
            "SIGKILL to a sandboxed program failed: {e}"
        );
    }

    /// The sandbox's one process as this process sees it.
    pub(crate) fn pids(&self) -> Vec<u32> {
        vec![self.pid as u32]
    }

    /// No limit on what the program commits is read.
    /// Named residual. Not covered: a soft RLIMIT_DATA or RLIMIT_AS a launcher set, if XNU refuses the instance's
    /// mappings under one (not measured on this host). Next diff builds: the limit less the process's holdings, read
    /// through proc_pid_rusage, once a macOS run shows it binding. Absence shows as: an instance's `ramLimitSource`
    /// reading `growth-refused` on a macOS host started under such a limit.
    pub(crate) fn commit_room(&self) -> u64 {
        u64::MAX
    }

    /// The kqueue that becomes readable once the program has ended.
    pub(crate) fn ended_fd(&self) -> RawFd {
        self.ended.as_raw_fd()
    }

    /// Reaps a program whose ended queue was readable, answering how it ended. The kernel may still be tearing
    /// it down, which no code of the program delays, so the wait blocks, as kill_mac.cc's BlockingReap does.
    pub(crate) fn reap(&mut self) -> crate::Exit {
        assert!(!self.reaped, "a sandboxed program is reaped once");
        let mut status: c_int = 0;
        let r = loop {
            // SAFETY: `status` is writable; the pid is this process's own unreaped child.
            let r = unsafe { libc::waitpid(self.pid, &mut status, 0) };
            if r >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                break r;
            }
        };
        assert!(
            r == self.pid,
            "waitpid on a sandboxed program failed: {}",
            std::io::Error::last_os_error()
        );
        self.reaped = true;
        exit_of(status, self.killed.get())
    }

    /// Whether the program ends within `within` (None: however long that takes), read from its ended queue.
    fn ends_within(&self, within: Option<Duration>) -> bool {
        let until = within.map(|d| Instant::now() + d);
        loop {
            let ts = until.map(timespec_until);
            let mut out = kevent_of(0, 0, 0, 0);
            // SAFETY: a live kqueue, no changes, and one writable event.
            let r = unsafe {
                libc::kevent(
                    self.ended.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    &mut out,
                    1,
                    ts.as_ref().map_or(std::ptr::null(), |t| t as *const _),
                )
            };
            if r > 0 {
                return true;
            }
            if r == 0 {
                return false;
            }
            let e = std::io::Error::last_os_error();
            assert!(
                e.raw_os_error() == Some(libc::EINTR),
                "kevent on a sandboxed program's ended queue failed: {e}"
            );
        }
    }

    /// Lets the program end itself for at most `grace`, then kills it, and reaps it.
    pub(crate) fn end(mut self, grace: Duration) -> crate::Exit {
        if !self.ends_within(Some(grace)) {
            self.kill();
            assert!(
                self.ends_within(None),
                "a killed sandboxed program's ended queue became readable"
            );
        }
        self.reap()
    }
}

/// The time left until `t`, rounded up to the millisecond so a wait never ends before it.
pub(super) fn timespec_until(t: Instant) -> libc::timespec {
    let left = t.saturating_duration_since(Instant::now());
    let ms = left.as_micros().div_ceil(1000);
    libc::timespec {
        tv_sec: (ms / 1000) as libc::time_t,
        tv_nsec: ((ms % 1000) * 1_000_000) as libc::c_long,
    }
}

/// How the program ended, from its wait status; `killed` when this process sent its SIGKILL.
fn exit_of(status: c_int, killed: bool) -> crate::Exit {
    if libc::WIFSIGNALED(status) {
        let sig = libc::WTERMSIG(status);
        if killed && sig == libc::SIGKILL {
            return crate::Exit::Killed;
        }
        return crate::Exit::Terminated(sig);
    }
    assert!(
        libc::WIFEXITED(status),
        "a reaped program either exited or was signaled"
    );
    crate::Exit::Code(libc::WEXITSTATUS(status))
}

impl Drop for Process {
    /// A program nobody reaped is killed and reaped, so none outlives its handle.
    fn drop(&mut self) {
        if !self.reaped {
            self.kill();
            let mut status: c_int = 0;
            // SAFETY: `status` is writable; the pid is this process's own child.
            unsafe { libc::waitpid(self.pid, &mut status, 0) };
        }
    }
}
