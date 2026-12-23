//! Starting a sandboxed process on Linux: the spawner's side. The child is cloned into new user, PID, mount, IPC,
//! UTS, cgroup and network namespaces (the network one with no interface but a loopback that is down), execs
//! this host's binary as the namespace's init (`reaper_main`), which forks and execs the program. The init
//! reaps every process of the namespace and ends with the program's status, so a program that dies by a
//! signal is reported as such and never runs as PID 1, which the kernel shields from its own signals.
//!
//! Only the descriptors the spec names reach the program, at the numbers it names; the environment is the
//! one the spec names and nothing else.

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_long};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::Priority;

/// The switch that makes a host binary the init of a sandbox's PID namespace.
pub const REAPER_SWITCH: &str = "--type=sandbox-init";
/// Where the program's executable sits in the init, as an O_PATH descriptor.
const REAPER_PROGRAM_FD: RawFd = 255;
/// The init's exit status for a sandbox step that failed before the program ran.
pub const STATUS_NOT_STARTED: i32 = 127;
/// The init ends with 128 + the signal that ended the program, as a shell reports one.
const STATUS_SIGNAL_BASE: i32 = 128;

pub struct Launch<'a> {
    pub program: &'a Path,
    /// argv, its first element included.
    pub args: &'a [&'a OsStr],
    pub env: &'a [&'a OsStr],
    /// `(descriptor in this process, number in the program)`; every other descriptor is closed. Numbers are
    /// distinct and below `REAPER_PROGRAM_FD`.
    pub fds: &'a [(RawFd, RawFd)],
    pub priority: Priority,
}

pub struct Process {
    pid: libc::pid_t,
    pidfd: OwnedFd,
    reaped: bool,
    /// Whether `pid` is a sandbox's init, whose status reports the program's; false for a development vehicle
    /// started outside any sandbox (`spawn_unconfined`), whose own status is the program's.
    confined: bool,
    /// Whether this process sent the SIGKILL that ended an unconfined program.
    killed: std::cell::Cell<bool>,
}

fn c(s: &OsStr) -> CString {
    CString::new(s.as_bytes()).expect("a sandboxed program's argument holds no NUL")
}

/// A NULL-terminated array of pointers into `v`, which outlives it.
fn pointers(v: &[CString]) -> Vec<*const c_char> {
    v.iter()
        .map(|s| s.as_ptr())
        .chain(std::iter::once(std::ptr::null()))
        .collect()
}

/// Everything the cloned child uses, made before the clone so the child allocates nothing.
struct Prepared {
    reaper_exe: OwnedFd,
    program: OwnedFd,
    _strings: Vec<CString>,
    argv: Vec<*const c_char>,
    envp: Vec<*const c_char>,
    uid_map: CString,
    gid_map: CString,
    fds: Vec<(RawFd, RawFd)>,
    /// The descriptors the init keeps, ascending: the targets and REAPER_PROGRAM_FD.
    keep: Vec<RawFd>,
    priority: Priority,
}

fn open_path(p: &CStr) -> OwnedFd {
    // SAFETY: `p` is NUL-terminated; O_PATH opens no content.
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
    assert!(
        fd >= 0,
        "{} could not be opened to be executed in a sandbox: {}",
        p.to_string_lossy(),
        std::io::Error::last_os_error()
    );
    // SAFETY: `fd` is a new descriptor this function owns.
    unsafe { OwnedFd::from_raw_fd(fd) }
}

/// The child's failure path before exec: a static record on the stderr it still holds, then the not-started
/// status. Async-signal-safe.
fn fail(msg: &'static [u8]) -> ! {
    // SAFETY: `msg` is a live static buffer; exit_group does not return.
    unsafe {
        libc::syscall(libc::SYS_write, 2, msg.as_ptr(), msg.len());
        libc::syscall(libc::SYS_exit_group, STATUS_NOT_STARTED);
    }
    unreachable!("exit_group returned")
}

fn write_file(path: &CStr, bytes: &[u8], msg: &'static [u8]) {
    // SAFETY: raw syscalls over a NUL-terminated path and a live buffer.
    unsafe {
        let fd = libc::syscall(
            libc::SYS_openat,
            libc::AT_FDCWD,
            path.as_ptr(),
            libc::O_WRONLY | libc::O_CLOEXEC,
        );
        if fd < 0 {
            fail(msg);
        }
        let n = libc::syscall(libc::SYS_write, fd, bytes.as_ptr(), bytes.len());
        libc::syscall(libc::SYS_close, fd);
        if n != bytes.len() as c_long {
            fail(msg);
        }
    }
}

/// The nice value of `Priority::BestEffort`, Chromium's kBackgroundPriority (base/process/process_linux.cc), and its text.
const BEST_EFFORT: (c_long, &[u8]) = (5, b"5");

/// Lowers a child that has its own session to `BEST_EFFORT`; raw syscalls only. The nice value orders the threads of one
/// scheduling group, and where the kernel groups each session (sched(7), The autogroup feature) the group's own value
/// orders it against the others. A kernel without that feature has no such file. An unprivileged writer is refused with
/// EAGAIN until 100 ms after the last write on the system (kernel/sched/autogroup.c), so that one refusal is waited out.
fn lower_priority() {
    // SAFETY: raw syscalls over a NUL-terminated path and live buffers.
    unsafe {
        libc::syscall(libc::SYS_setpriority, libc::PRIO_PROCESS, 0, BEST_EFFORT.0);
        let fd = libc::syscall(
            libc::SYS_openat,
            libc::AT_FDCWD,
            c"/proc/self/autogroup".as_ptr(),
            libc::O_WRONLY | libc::O_CLOEXEC,
        );
        if fd < 0 {
            return;
        }
        while libc::syscall(
            libc::SYS_write,
            fd,
            BEST_EFFORT.1.as_ptr(),
            BEST_EFFORT.1.len(),
        ) < 0
            && *libc::__errno_location() == libc::EAGAIN
        {
            let wait = libc::timespec {
                tv_sec: 0,
                tv_nsec: 10_000_000,
            };
            libc::syscall(
                libc::SYS_nanosleep,
                &wait,
                std::ptr::null::<libc::timespec>(),
            );
        }
        libc::syscall(libc::SYS_close, fd);
    }
}

/// The cloned child, before it execs the init. It runs in a copy of a possibly multithreaded parent, so it
/// makes raw syscalls only and allocates nothing.
fn child(p: &Prepared) -> ! {
    // SAFETY: every call is a raw syscall over values prepared before the clone.
    unsafe {
        if libc::syscall(
            libc::SYS_prctl,
            libc::PR_SET_PDEATHSIG,
            libc::SIGKILL,
            0,
            0,
            0,
        ) != 0
        {
            fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"PR_SET_PDEATHSIG failed\"}\n");
        }
        // A session of its own, with no controlling terminal: a signal for the spawner's process group (a
        // terminal's Ctrl-C) reaches the spawner alone, which ends its sandboxes in its own order.
        if libc::syscall(libc::SYS_setsid) < 0 {
            fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"setsid failed\"}\n");
        }
        if p.priority == Priority::BestEffort {
            lower_priority();
        }
        // user_namespaces(7): an unprivileged writer maps only its own ids, after denying setgroups.
        write_file(
            c"/proc/self/setgroups",
            b"deny",
            b"@E {\"phase\":\"sandbox\",\"reason\":\"setgroups deny failed\"}\n",
        );
        write_file(
            c"/proc/self/uid_map",
            p.uid_map.as_bytes(),
            b"@E {\"phase\":\"sandbox\",\"reason\":\"uid_map failed\"}\n",
        );
        write_file(
            c"/proc/self/gid_map",
            p.gid_map.as_bytes(),
            b"@E {\"phase\":\"sandbox\",\"reason\":\"gid_map failed\"}\n",
        );
        // Move every descriptor the child keeps above every target first, so no placement overwrites a source.
        let up = |fd: RawFd| {
            libc::syscall(
                libc::SYS_fcntl,
                fd,
                libc::F_DUPFD_CLOEXEC,
                REAPER_PROGRAM_FD + 1,
            )
        };
        let mut moved = [0 as c_long; 64];
        for (i, &(src, _)) in p.fds.iter().enumerate() {
            moved[i] = up(src);
            if moved[i] < 0 {
                fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"moving a descriptor failed\"}\n");
            }
        }
        let program = up(p.program.as_raw_fd());
        let exe = up(p.reaper_exe.as_raw_fd());
        if program < 0 || exe < 0 {
            fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"moving an executable failed\"}\n");
        }
        for (i, &(_, dst)) in p.fds.iter().enumerate() {
            if libc::syscall(libc::SYS_dup3, moved[i], dst, 0) != dst as c_long {
                fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"placing a descriptor failed\"}\n");
            }
        }
        if libc::syscall(libc::SYS_dup3, program, REAPER_PROGRAM_FD, 0)
            != REAPER_PROGRAM_FD as c_long
        {
            fail(b"@E {\"phase\":\"sandbox\",\"reason\":\"placing the program failed\"}\n");
        }
        // Every descriptor but the kept ones and `exe` (which is close-on-exec) is closed.
        let mut lo: c_long = 0;
        for &k in &p.keep {
            if (k as c_long) > lo {
                libc::syscall(libc::SYS_close_range, lo, k as c_long - 1, 0);
            }
            lo = k as c_long + 1;
        }
        if exe > lo {
            libc::syscall(libc::SYS_close_range, lo, exe - 1, 0);
        }
        libc::syscall(libc::SYS_close_range, exe + 1, c_long::from(u32::MAX), 0);
        let empty: libc::sigset_t = std::mem::zeroed();
        libc::syscall(
            libc::SYS_rt_sigprocmask,
            libc::SIG_SETMASK,
            &empty as *const libc::sigset_t,
            0,
            8,
        );
        libc::syscall(
            libc::SYS_execveat,
            exe,
            c"".as_ptr(),
            p.argv.as_ptr(),
            p.envp.as_ptr(),
            libc::AT_EMPTY_PATH,
        );
    }
    // stderr may be closed by now; the status alone reports it.
    // SAFETY: exit_group does not return.
    unsafe { libc::syscall(libc::SYS_exit_group, STATUS_NOT_STARTED) };
    unreachable!("exit_group returned")
}

/// Whether this process may create a user namespace and map its own ids in it, answered once by a child that
/// tries, as Chromium's Credentials::CanCreateProcessInNewUserNS (sandbox/linux/services/credentials.cc) does.
pub fn user_namespaces_usable() -> bool {
    static USABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *USABLE.get_or_init(|| {
        // SAFETY: getuid and getgid cannot fail.
        let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
        let uid_map = CString::new(format!("0 {uid} 1\n")).expect("no NUL");
        let gid_map = CString::new(format!("0 {gid} 1\n")).expect("no NUL");
        // SAFETY: clone with no stack behaves as fork; the child makes raw syscalls over values made before
        // it and exits.
        let pid = unsafe {
            libc::syscall(
                libc::SYS_clone,
                (libc::CLONE_NEWUSER | libc::SIGCHLD) as c_long,
                0usize,
                0usize,
                0usize,
                0usize,
            )
        };
        if pid == 0 {
            let ok = try_write(c"/proc/self/setgroups", b"deny")
                && try_write(c"/proc/self/uid_map", uid_map.as_bytes())
                && try_write(c"/proc/self/gid_map", gid_map.as_bytes());
            // SAFETY: exit_group does not return.
            unsafe { libc::syscall(libc::SYS_exit_group, c_int::from(!ok)) };
            unreachable!("exit_group returned");
        }
        if pid < 0 {
            return false;
        }
        let mut status: c_int = 0;
        let r = loop {
            // SAFETY: `status` is writable; the pid is this process's own child.
            let r = unsafe { libc::waitpid(pid as libc::pid_t, &mut status, 0) };
            if r >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                break r;
            }
        };
        assert!(
            r == pid as libc::pid_t && libc::WIFEXITED(status),
            "the user namespace check's child neither exited nor was reaped"
        );
        libc::WEXITSTATUS(status) == 0
    })
}

/// write(2) of `bytes` to `path`, answering whether all of it was written. Raw syscalls only, for a cloned child.
fn try_write(path: &CStr, bytes: &[u8]) -> bool {
    // SAFETY: raw syscalls over a NUL-terminated path and a live buffer.
    unsafe {
        let fd = libc::syscall(
            libc::SYS_openat,
            libc::AT_FDCWD,
            path.as_ptr(),
            libc::O_WRONLY | libc::O_CLOEXEC,
        );
        if fd < 0 {
            return false;
        }
        let n = libc::syscall(libc::SYS_write, fd, bytes.as_ptr(), bytes.len());
        libc::syscall(libc::SYS_close, fd);
        n == bytes.len() as c_long
    }
}

impl Process {
    /// Starts `spec.program` in a sandbox. A step the kernel refuses is fatal: nothing runs unsandboxed.
    pub fn spawn(spec: &Launch<'_>) -> Process {
        let mut targets: Vec<RawFd> = spec.fds.iter().map(|&(_, d)| d).collect();
        targets.sort_unstable();
        assert!(
            targets.windows(2).all(|w| w[0] != w[1]),
            "a sandboxed program's descriptor numbers are distinct: {targets:?}"
        );
        assert!(
            targets.last().is_none_or(|&t| t < REAPER_PROGRAM_FD) && spec.fds.len() <= 64,
            "a sandboxed program takes at most 64 descriptors, numbered below {REAPER_PROGRAM_FD}"
        );
        assert!(!spec.args.is_empty(), "argv holds the program's name");
        let mut keep = targets.clone();
        keep.push(REAPER_PROGRAM_FD);
        // The init's argv: this binary's switch, the program descriptor's number, then the program's argv.
        let mut strings = vec![
            CString::new("apiclient-sandbox-init").expect("no NUL"),
            CString::new(REAPER_SWITCH).expect("no NUL"),
            CString::new(REAPER_PROGRAM_FD.to_string()).expect("no NUL"),
        ];
        strings.extend(spec.args.iter().map(|a| c(a)));
        let n_args = strings.len();
        strings.extend(spec.env.iter().map(|e| c(e)));
        let argv = pointers(&strings[..n_args]);
        let envp = pointers(&strings[n_args..]);
        // SAFETY: getuid and getgid cannot fail.
        let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
        let p = Prepared {
            reaper_exe: open_path(c"/proc/self/exe"),
            program: open_path(&c(spec.program.as_os_str())),
            argv,
            envp,
            _strings: strings,
            uid_map: CString::new(format!("0 {uid} 1\n")).expect("no NUL"),
            gid_map: CString::new(format!("0 {gid} 1\n")).expect("no NUL"),
            fds: spec.fds.to_vec(),
            keep,
            priority: spec.priority,
        };
        let flags = libc::CLONE_NEWUSER
            | libc::CLONE_NEWPID
            | libc::CLONE_NEWNS
            | libc::CLONE_NEWIPC
            | libc::CLONE_NEWUTS
            | libc::CLONE_NEWCGROUP
            | libc::CLONE_NEWNET
            | libc::CLONE_PIDFD;
        let mut pidfd: c_int = -1;
        // SAFETY: clone with no stack behaves as fork; the child runs `child`, which makes raw syscalls over
        // `p` only and never returns, and `pidfd` receives the child's pidfd (CLONE_PIDFD).
        let pid = unsafe {
            libc::syscall(
                libc::SYS_clone,
                flags as c_long | libc::SIGCHLD as c_long,
                0usize,
                &mut pidfd as *mut c_int,
                0usize,
                0usize,
            )
        };
        if pid == 0 {
            child(&p);
        }
        assert!(
            pid > 0,
            "the kernel refused the sandbox's namespaces (clone: {})",
            std::io::Error::last_os_error()
        );
        assert!(pidfd >= 0, "clone answered a pid and no pidfd");
        Process {
            pid: pid as libc::pid_t,
            // SAFETY: CLONE_PIDFD gave this process the new descriptor.
            pidfd: unsafe { OwnedFd::from_raw_fd(pidfd) },
            reaped: false,
            confined: true,
            killed: std::cell::Cell::new(false),
        }
    }

    /// Starts `program` outside any sandbox, a development vehicle: `chan` at descriptor `at`, this process's
    /// stdout, stderr and environment, stdin at /dev/null, and a SIGKILL when this process ends.
    pub fn spawn_unconfined(
        program: &Path,
        args: &[&OsStr],
        chan: RawFd,
        at: RawFd,
        priority: Priority,
    ) -> Process {
        use std::os::unix::process::CommandExt;
        assert!(!args.is_empty(), "argv holds the program's name");
        let mut cmd = std::process::Command::new(program);
        cmd.arg0(args[0])
            .args(&args[1..])
            .stdin(std::process::Stdio::null());
        // SAFETY: the closure runs between fork and exec and makes async-signal-safe calls only.
        unsafe {
            cmd.pre_exec(move || {
                let r = if chan == at {
                    libc::fcntl(at, libc::F_SETFD, 0)
                } else {
                    libc::dup2(chan, at)
                };
                // A session of its own, as a sandboxed program's (`child`).
                if r < 0
                    || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0
                    || libc::setsid() < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                if priority == Priority::BestEffort {
                    lower_priority();
                }
                Ok(())
            });
        }
        let child = cmd
            .spawn()
            .unwrap_or_else(|e| panic!("{} could not be started: {e}", program.display()));
        let pid = child.id() as libc::pid_t;
        // Dropping std's handle neither waits nor kills; this Process reaps the pid, which stays this
        // process's unreaped child, so pidfd_open names it.
        drop(child);
        // SAFETY: integer arguments only.
        let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        assert!(
            pidfd >= 0,
            "pidfd_open of a started program failed: {}",
            std::io::Error::last_os_error()
        );
        Process {
            pid,
            // SAFETY: pidfd_open gave this process the new descriptor.
            pidfd: unsafe { OwnedFd::from_raw_fd(pidfd as RawFd) },
            reaped: false,
            confined: false,
            killed: std::cell::Cell::new(false),
        }
    }

    /// Ends the sandbox: SIGKILL to its init ends every process in its PID namespace.
    pub fn kill(&self) {
        self.killed.set(true);
        // SAFETY: a pidfd signal names exactly this child, reaped or not.
        let rc = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.pidfd.as_raw_fd(),
                libc::SIGKILL,
                0usize,
                0u32,
            )
        };
        let e = std::io::Error::last_os_error();
        assert!(
            rc == 0 || e.raw_os_error() == Some(libc::ESRCH),
            "SIGKILL to a sandbox's init failed: {e}"
        );
    }

    /// The least the sandbox's processes may still commit (platform.rs).
    pub fn commit_room(&self) -> u64 {
        self.pids()
            .into_iter()
            .map(super::platform::process_commit_room)
            .fold(u64::MAX, u64::min)
    }

    /// The sandbox's processes as this process's PID namespace numbers them: its init, then the init's
    /// children (the program, once forked), read from /proc/<init>/task/<init>/children.
    pub fn pids(&self) -> Vec<u32> {
        let mut out = vec![self.pid as u32];
        let children = format!("/proc/{0}/task/{0}/children", self.pid);
        if let Ok(text) = std::fs::read_to_string(children) {
            out.extend(
                text.split_whitespace()
                    .filter_map(|p| p.parse::<u32>().ok()),
            );
        }
        out
    }

    /// The descriptor that becomes readable once the sandbox's init has ended (pidfd_open(2)).
    pub fn pidfd(&self) -> RawFd {
        self.pidfd.as_raw_fd()
    }

    /// Reaps the init if it has ended, answering how the program ended; None while it runs. Never blocks.
    pub fn try_reap(&mut self) -> Option<crate::Exit> {
        assert!(!self.reaped, "a sandbox's init is reaped once");
        let mut status: c_int = 0;
        let r = loop {
            // SAFETY: `status` is writable; the pid is this process's own child.
            let r = unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
            if r >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                break r;
            }
        };
        if r == 0 {
            return None;
        }
        assert!(
            r == self.pid,
            "waitpid on a sandbox's init failed: {}",
            std::io::Error::last_os_error()
        );
        self.reaped = true;
        Some(if self.confined {
            exit_of(status)
        } else {
            unconfined_exit_of(status, self.killed.get())
        })
    }

    /// Whether the init ends within `within` (None: however long that takes), by poll(2) on its pidfd.
    fn ends_within(&self, within: Option<Duration>) -> bool {
        let until = within.map(|d| Instant::now() + d);
        loop {
            let ms = match until {
                None => -1,
                Some(t) => remaining_ms(t),
            };
            let mut p = libc::pollfd {
                fd: self.pidfd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one live pollfd.
            let r = unsafe { libc::poll(&mut p, 1, ms) };
            if r > 0 {
                return true;
            }
            if r == 0 {
                return false;
            }
            let e = std::io::Error::last_os_error();
            assert!(
                e.raw_os_error() == Some(libc::EINTR),
                "poll on a sandbox's pidfd failed: {e}"
            );
        }
    }

    /// Lets the program end itself for at most `grace`, then kills the sandbox, and reaps it. The wait after
    /// the kill is the kernel's teardown of the namespace, which no process in it can delay.
    pub fn end(mut self, grace: Duration) -> crate::Exit {
        if !self.ends_within(Some(grace)) {
            self.kill();
            assert!(
                self.ends_within(None),
                "a killed sandbox's pidfd became readable"
            );
        }
        self.try_reap()
            .expect("a sandbox whose pidfd is readable has ended")
    }
}

/// The milliseconds poll(2) waits until `t`, rounded up so a wait never ends before it.
pub(crate) fn remaining_ms(t: Instant) -> c_int {
    let left = t.saturating_duration_since(Instant::now());
    c_int::try_from(left.as_micros().div_ceil(1000)).unwrap_or(c_int::MAX)
}

/// How an unconfined program ended, from its own wait status; `killed` when this process sent its SIGKILL.
fn unconfined_exit_of(status: c_int, killed: bool) -> crate::Exit {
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

/// How the program ended, from its init's wait status.
fn exit_of(status: c_int) -> crate::Exit {
    if libc::WIFSIGNALED(status) {
        // A signal from outside the namespace is the only one that reaches its init.
        return crate::Exit::Killed;
    }
    assert!(
        libc::WIFEXITED(status),
        "a reaped init either exited or was signaled"
    );
    match libc::WEXITSTATUS(status) {
        STATUS_NOT_STARTED => crate::Exit::NotStarted,
        s if s > STATUS_SIGNAL_BASE => crate::Exit::Terminated(s - STATUS_SIGNAL_BASE),
        s => crate::Exit::Code(s),
    }
}

impl Drop for Process {
    /// A sandbox nobody reaped is killed and reaped, so no namespace outlives its owner.
    fn drop(&mut self) {
        if !self.reaped {
            self.kill();
            let mut status: c_int = 0;
            // SAFETY: `status` is writable; the pid is this process's own child.
            unsafe { libc::waitpid(self.pid, &mut status, 0) };
        }
    }
}

/// The init's PID-namespace loop: forks the program, confines itself to waiting, reaps every process of the
/// namespace, and ends with the program's status. Called from `enter_reaper_if_requested`.
fn reaper_main(args: &[CString]) -> ! {
    let fd: RawFd = args[0]
        .to_str()
        .ok()
        .and_then(|s| s.parse().ok())
        .expect("the init's first argument is the program's descriptor number");
    let argv = pointers(&args[1..]);
    let envp: Vec<CString> = std::env::vars_os()
        .map(|(k, v)| {
            let mut b = k.as_bytes().to_vec();
            b.push(b'=');
            b.extend_from_slice(v.as_bytes());
            CString::new(b).expect("an environment entry holds no NUL")
        })
        .collect();
    let envp_ptrs = pointers(&envp);
    // The program's executable is closed by its own exec, so the program holds only the descriptors placed.
    // SAFETY: integer arguments only.
    let r = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    assert!(
        r == 0,
        "the program's descriptor {fd} is not open in the sandbox's init"
    );
    // SAFETY: this process is single-threaded at main, so fork is safe; the child execs at once.
    let program = unsafe { libc::fork() };
    if program == 0 {
        // SAFETY: raw syscalls over live arrays; on failure the child exits.
        unsafe {
            libc::syscall(
                libc::SYS_execveat,
                fd,
                c"".as_ptr(),
                argv.as_ptr(),
                envp_ptrs.as_ptr(),
                libc::AT_EMPTY_PATH,
            );
            libc::syscall(libc::SYS_exit_group, STATUS_NOT_STARTED);
        }
        unreachable!("exit_group returned");
    }
    assert!(
        program > 0,
        "the sandbox's init could not fork its program: {}",
        std::io::Error::last_os_error()
    );
    // prctl(2): an exec that changes credentials clears the parent-death signal, so the init states it again.
    // SAFETY: integer arguments only.
    let rc = unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) };
    assert!(rc == 0, "PR_SET_PDEATHSIG failed in the sandbox's init");
    // SAFETY: closing every descriptor this process holds; it needs none to wait.
    unsafe { libc::close_range(0, u32::MAX, 0) };
    let mut f = super::seccomp::Filter::new();
    f.allow(libc::SYS_wait4)
        .allow(libc::SYS_exit_group)
        .allow(libc::SYS_rt_sigreturn)
        .allow(libc::SYS_restart_syscall);
    f.install();
    loop {
        let mut status: c_int = 0;
        // SAFETY: `status` is writable.
        let r = unsafe {
            libc::syscall(
                libc::SYS_wait4,
                -1,
                &mut status as *mut c_int,
                libc::__WALL,
                0usize,
            )
        };
        if r as libc::pid_t == program {
            let code = if libc::WIFSIGNALED(status) {
                STATUS_SIGNAL_BASE + libc::WTERMSIG(status)
            } else {
                libc::WEXITSTATUS(status)
            };
            // SAFETY: exit_group does not return.
            unsafe { libc::syscall(libc::SYS_exit_group, code) };
        }
        if r < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            // SAFETY: as above; no child is left, which means the program is gone without a status.
            unsafe { libc::syscall(libc::SYS_exit_group, STATUS_NOT_STARTED) };
        }
    }
}

/// Called first in the main of every binary that spawns sandboxes: when this process is a sandbox's init it
/// runs `reaper_main` and never returns.
pub fn enter_reaper_if_requested() {
    let args: Vec<CString> = std::env::args_os().map(|a| c(&a)).collect();
    if args.len() > 1 && args[1].as_bytes() == REAPER_SWITCH.as_bytes() {
        reaper_main(&args[2..]);
    }
}
