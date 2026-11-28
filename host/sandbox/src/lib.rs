//! The OS sandbox every host process that handles untrusted bytes runs in (CLAUDE.md Architecture: each engine
//! instance in an OS-sandboxed process, WASM an added wall), and the channel the zone speaks to it over. The
//! API names no OS type: a process is spawned for a `Role`, and each backend turns the role into its own
//! policy (on Linux namespaces, an empty root, no capabilities, Landlock and a seccomp-bpf allowlist; on
//! Windows Chromium's restricted token, job object, low integrity or AppContainer, alternate desktop and
//! mitigation policies).
//!
//! Named residual. Not covered: the Windows backend (windows.rs), whose every entry is a CHECK naming that.
//! Next diff: windows.rs built to Chromium's sandbox/win model for the three roles. Its absence shows as a
//! Windows build of the host ending at the first spawn.
//!
//! The spawner calls `channel` and `Sandboxed::spawn`; the program calls `lockdown` first in main, takes its
//! end with `Locked::channel`, and calls `Locked::seal` once its threads and mappings exist; every binary that
//! spawns calls `enter_reaper_if_requested` first in main.

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
use linux as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(not(any(target_os = "linux", windows)))]
compile_error!(
    "host/sandbox has a Linux and a Windows backend, the two targets the host ships for"
);

/// What a sandboxed process is for, which decides everything its backend grants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// One engine instance (one origin-keyed agent cluster): no file, no network, no other process.
    Engine,
    /// The network stack: TCP connect, the resolver's configuration and the CA files it is given.
    Network,
    /// The browser chrome's drawing: no file and no network.
    Chrome,
}

/// One end of a bidirectional byte stream between the zone and a sandboxed process.
pub struct Channel(backend::Stream);

/// The end a spawned process receives, handed to `Spec`.
pub struct ChildEnd(backend::Stream);

/// A connected pair: the caller's end and the end a spawned process holds.
pub fn channel() -> (Channel, ChildEnd) {
    let (a, b) = backend::stream_pair();
    (Channel(a), ChildEnd(b))
}

impl Read for &Channel {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        (&self.0).read(buf)
    }
}

impl Write for &Channel {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        (&self.0).write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        (&self.0).flush()
    }
}

impl Read for Channel {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        (&*self).read(buf)
    }
}

impl Write for Channel {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        (&*self).write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        (&*self).flush()
    }
}

pub struct Spec<'a> {
    pub role: Role,
    pub program: &'a Path,
    /// The program's arguments, its name first.
    pub args: &'a [&'a OsStr],
    /// `NAME=value` entries: the program's whole environment.
    pub env: &'a [&'a OsStr],
    pub channel: ChildEnd,
}

/// How a sandboxed process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    /// The OS ended it: a signal's number on Linux.
    Terminated(i32),
    /// A sandbox step failed before the program ran; the backend reported which on the spawner's stderr.
    NotStarted,
}

/// How a process ends when its role's final policy refuses what it attempted (SIGSYS on Linux).
pub fn policy_kill() -> Exit {
    backend::policy_kill()
}

/// A running sandboxed process. Dropping one that was not waited for kills and reaps it.
pub struct Sandboxed(backend::Process);

impl Sandboxed {
    /// Starts `spec.program` in `spec.role`'s sandbox. A step the OS refuses is fatal: nothing runs
    /// unsandboxed.
    pub fn spawn(spec: Spec<'_>) -> Sandboxed {
        Sandboxed(backend::spawn(spec))
    }

    /// Ends the sandbox and every process in it.
    pub fn kill(&self) {
        self.0.kill();
    }

    pub fn wait(self) -> Exit {
        self.0.wait()
    }
}

/// Proof that `lockdown` ran in this process, holding its channel until the program takes it.
pub struct Locked {
    role: Role,
    channel: Option<Channel>,
}

/// Proof that the role's final policy is in force on every thread.
pub struct Sealed {
    _private: (),
}

/// Confines this process to `role`'s sandbox, granting reads of `read` (files, or directories and everything
/// beneath) besides what the role's backend policy grants. Called first in main, while the process has one
/// thread.
pub fn lockdown(role: Role, read: &[&Path]) -> Locked {
    let stream = backend::lockdown(role, read);
    Locked {
        role,
        channel: Some(Channel(stream)),
    }
}

impl Locked {
    /// This process's end of the channel the spawner made; taken once.
    pub fn channel(&mut self) -> Channel {
        self.channel
            .take()
            .expect("a sandboxed process takes its channel once")
    }

    /// Puts the role's final policy in force on every thread; nothing after it leaves the sandbox.
    pub fn seal(self) -> Sealed {
        backend::seal(self.role);
        Sealed { _private: () }
    }
}

impl Sealed {
    /// Test only, the sandbox's armed control: attempts to run another program, which every role's policy
    /// refuses by ending the process (SIGSYS on Linux). Returning would mean the sandbox let it through.
    pub fn attempt_exec_for_test(&self) -> ! {
        backend::attempt_exec();
        panic!("a sealed sandbox ran another program");
    }
}

/// Called first in the main of every binary that spawns sandboxes: where the backend starts each sandbox
/// through an init of this binary, that init runs here and never returns.
pub fn enter_reaper_if_requested() {
    backend::enter_reaper_if_requested();
}
