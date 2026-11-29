//! The macOS backend. A sandboxed program holds its channel on descriptor 3 (and, for the network role, the
//! spawner's stderr on 2), /dev/null on the other standard descriptors, and nothing else.
//!
//! Named residual. Not covered: the confinement itself, so `available` refuses and no process starts. Next
//! diff: a Seatbelt profile per role, following Chromium's sandbox/mac, applied in `lockdown` before the
//! program reads a byte it did not make. Its absence shows as the macOS sandbox probe refusing.

pub(crate) mod platform;
mod pump;
mod spawn;

use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub(crate) use pump::Pump;
pub(crate) use spawn::Process;

use crate::{Exit, Role};

pub(crate) type Stream = UnixStream;

/// The descriptor a sandboxed program's channel sits at.
const CHANNEL_FD: RawFd = 3;
const STDERR_FD: RawFd = 2;

const UNBUILT: &str = "the macOS sandbox's confinement is unbuilt: build a Seatbelt profile per role, following \
                       Chromium's sandbox/mac";

/// Why no sandbox starts here.
const RESIDUAL: &str = "the macOS sandbox backend's confinement (a Seatbelt profile per role, following \
                        Chromium's sandbox/mac) is unbuilt, so no sandboxed process starts on macOS";

pub(crate) fn available() -> Result<(), crate::Refused> {
    Err(crate::Refused(RESIDUAL.to_owned()))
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

/// The descriptors `role`'s program holds: its channel, and the spawner's stderr for the network process,
/// whose records the zone does not relay.
fn kept(role: Role) -> &'static [RawFd] {
    match role {
        Role::Network => &[STDERR_FD, CHANNEL_FD],
        Role::Engine | Role::Chrome => &[CHANNEL_FD],
    }
}

pub(crate) fn spawn(spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    available()?;
    let chan = spec.channel.0;
    let mut fds = vec![(chan.as_raw_fd(), CHANNEL_FD)];
    if kept(spec.role).contains(&STDERR_FD) {
        fds.push((STDERR_FD, STDERR_FD));
    }
    Ok(Process::spawn(&spawn::Launch {
        program: spec.program,
        args: spec.args,
        env: spec.env,
        fds: &fds,
    }))
}

pub(crate) fn lockdown(_role: Role, _read: &[&Path]) -> Stream {
    panic!("{UNBUILT}");
}

pub(crate) fn seal(_role: Role) {
    panic!("{UNBUILT}");
}

/// Each sandbox is the program alone, with no init to start.
pub(crate) fn enter_reaper_if_requested() {}

/// abort(3)'s SIGABRT.
pub(crate) fn abort_exit() -> Exit {
    Exit::Terminated(libc::SIGABRT)
}

pub(crate) fn policy_kill() -> Exit {
    panic!("{UNBUILT}");
}

pub(crate) fn attempt_exec() {
    panic!("{UNBUILT}");
}
