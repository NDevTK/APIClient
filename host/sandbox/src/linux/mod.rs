//! The Linux backend. A sandboxed program holds its channel on descriptor 3 (and, for the network role, the
//! spawner's stderr on 2, and for an engine's its code on 4) and nothing else; `policy.rs` states each role's grants and seccomp allowlist.

mod code_file;
pub mod landlock;
mod lockdown;
pub(crate) mod platform;
mod policy;
mod pump;
pub mod seccomp;
mod spawn;
pub(crate) use crate::unix_local_socket as local_socket;
pub(crate) use crate::unix_socket as socket;

use std::ffi::OsStr;
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub(crate) use code_file::CodeFile;
pub(crate) use pump::{Pump, Waker};
pub(crate) use spawn::{Process, enter_reaper_if_requested};

use crate::Role;

pub(crate) type Stream = UnixStream;

/// The descriptor a sandboxed program's channel sits at.
const CHANNEL_FD: RawFd = 3;
const STDERR_FD: RawFd = 2;

/// A connected AF_UNIX stream pair, both ends close-on-exec in this process.
pub(crate) fn stream_pair() -> (UnixStream, UnixStream) {
    UnixStream::pair().unwrap_or_else(|e| panic!("socketpair failed: {e}"))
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

/// The descriptors `role`'s program holds: its channel, the spawner's stderr for the network process, whose records the
/// zone does not relay, and an engine's code where its spawner has some.
fn kept(role: Role, code: bool) -> &'static [RawFd] {
    match role {
        Role::Network => &[STDERR_FD, CHANNEL_FD],
        Role::Engine | Role::Chrome if code => &[CHANNEL_FD, code_file::CODE_FD],
        Role::Engine | Role::Chrome | Role::Renderer | Role::Fonts => &[CHANNEL_FD],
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
    if kept(spec.role, false).contains(&STDERR_FD) {
        fds.push((STDERR_FD, STDERR_FD));
    }
    if let Some(c) = spec.code {
        assert!(
            matches!(spec.role, Role::Engine | Role::Chrome),
            "only an engine maps code of its spawner's"
        );
        fds.push((c.0.fd(), code_file::CODE_FD));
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

/// A development vehicle's process, outside any sandbox, holding its channel where a sandboxed one does. It may hold what a
/// WASM instance's linear memory can (solver/ram_limit.h reads the limit), so it sells as the product does; a sanitizer's
/// program maps a shadow that no limit leaves room for, and has none.
pub(crate) fn spawn_unconfined(spec: crate::Spec<'_>) -> Process {
    const WASM_MEMORY: u64 = 4 << 30;
    let name = spec.program.to_string_lossy();
    let sanitized = ["address", "memory", "thread", "leak"]
        .iter()
        .any(|kind| name.contains(&format!("qjs-native-{kind}")));
    let start = || {
        Process::spawn_unconfined(
            spec.program,
            spec.args,
            spec.channel.0.as_raw_fd(),
            CHANNEL_FD,
            spec.priority,
        )
    };
    let own = data_limit().rlim_cur;
    if sanitized {
        start()
    } else {
        within(own.min(WASM_MEMORY), start)
    }
}

pub(crate) fn lockdown(role: Role, read: &[&Path]) -> (UnixStream, Option<File>) {
    let code = matches!(role, Role::Engine | Role::Chrome) && code_file::is_placed();
    lockdown::lockdown(
        kept(role, code),
        matches!(role, Role::Engine | Role::Chrome | Role::Renderer),
        &landlock::Grants {
            read,
            tcp_connect: false,
        },
    );
    // SAFETY: lockdown checked descriptor 3 is open and placed by the spawner; this is its one owner.
    let channel = unsafe { UnixStream::from_raw_fd(CHANNEL_FD) };
    (channel, code.then(code_file::placed))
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
