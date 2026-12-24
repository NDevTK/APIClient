//! The OS sandbox every host process that handles untrusted bytes runs in (CLAUDE.md Architecture: each engine
//! instance in an OS-sandboxed process, WASM an added wall), and the channel the zone speaks to it over. The
//! API names no OS type: a process is spawned for a `Role`, and each backend turns the role into its own
//! policy (on Linux namespaces, an empty root, no capabilities, Landlock and a seccomp-bpf allowlist; on
//! Windows Chromium's restricted token, job object, integrity level and mitigation policies; on macOS a Seatbelt
//! profile).
//!
//! The spawner calls `channel` and `Sandboxed::spawn`, and holds the process and its channel in a `Pump`
//! (pump.rs) or ends it with `Sandboxed::end`; the program calls `lockdown` first in main, takes its
//! end with `Locked::channel`, and calls `Locked::seal` once its threads and mappings exist; every binary that
//! spawns calls `enter_reaper_if_requested` first in main.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod code_file;
pub mod frame;
pub mod local_socket;
pub mod platform;
pub mod pump;
pub mod socket;
#[cfg(unix)]
mod unix_local_socket;
#[cfg(unix)]
mod unix_socket;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
use linux as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(windows)]
pub use windows::code_file::{make_code_executable, make_code_readable, map_code};
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as backend;
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
compile_error!(
    "host/sandbox has a Linux, a Windows and a macOS backend, the targets the host ships for"
);

pub use code_file::CodeFile;

/// What a sandboxed process is for, which decides everything its backend grants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// One engine instance (one origin-keyed agent cluster): no file, no network, no other process.
    Engine,
    /// The renderer in Rust (docs/renderer-design.md §11): as an engine, and it maps no code of its spawner's.
    Renderer,
    /// The network stack: the sockets the zone connects and hands it (socket.rs) and the CA files it is given;
    /// no socket, connection or name lookup of its own.
    Network,
    /// The browser chrome: one engine instance whose only document is the host's own chrome document,
    /// under the engine's policy. It is never handed page bytes.
    Chrome,
    /// The reader of the machine's font files: no file of its own to open and no network, but the files the zone hands it
    /// open, one at a time (socket.rs's FileInbox).
    #[cfg(target_os = "linux")]
    Fonts,
}

/// How the OS shares a busy machine's cores with a process, set as it starts and inherited by all of its threads
/// (Chromium's base::Process::Priority). It is never changed after: on Linux raising it back takes a privilege
/// (RLIMIT_NICE), so a process starts with the one its whole life needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    /// The person waits on its work: the spawner's own.
    UserBlocking,
    /// Work nobody waits on frame by frame, which yields a contended core to the person's.
    BestEffort,
}

/// One end of a bidirectional byte stream between the zone and a sandboxed process.
pub struct Channel(backend::Stream);

impl Channel {
    /// Closes this end; the peer reads the end of the stream.
    pub fn close(self) {}

    /// Ends the stream both ways while another thread still holds this end: the peer, and a read here, read its end.
    #[cfg(unix)]
    pub fn shut_down(&self) {
        // The peer may have ended it first (ENOTCONN).
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }

    /// Bounds each read and write from here on: one the peer leaves waiting past `within` fails (WouldBlock).
    #[cfg(unix)]
    pub fn answers_within(&self, within: Duration) {
        self.0
            .set_read_timeout(Some(within))
            .and_then(|()| self.0.set_write_timeout(Some(within)))
            .expect("a stream takes a timeout above zero");
    }
}

/// The end a spawned process receives, handed to `Spec`.
pub struct ChildEnd(backend::Stream);

/// A connected pair: the caller's end and the end a spawned process holds.
pub fn channel() -> (Channel, ChildEnd) {
    let (a, b) = backend::stream_pair();
    (Channel(a), ChildEnd(b))
}

/// What a read of a channel says of its end. A peer that ended with bytes of ours unread resets a Unix stream where
/// one that had read them closes it, and Windows breaks the pipe for both: either way the channel has ended.
pub(crate) fn read_or_end(read: std::io::Result<usize>) -> std::io::Result<usize> {
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => Ok(0),
        read => read,
    }
}

impl Read for &Channel {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        read_or_end((&self.0).read(buf))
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
    /// `NAME=value` entries: the program's whole environment, except that Windows adds the spawner's own values
    /// of the system variables Chromium's broker passes every sandboxed child (windows/spawn.rs's `INHERITED`).
    pub env: &'a [&'a OsStr],
    /// The files, or directories and everything beneath, the program reads besides its role's policy: the
    /// list it names to `lockdown`. The spawner grants them where an object's own ACL decides who reads it
    /// (Windows, to the role's AppContainer package); the program confines itself to them where the process
    /// confines itself (Landlock).
    pub read: &'a [&'a Path],
    /// The code the program maps to run, handed to it open; only an engine's role takes one.
    pub code: Option<&'a CodeFile>,
    pub channel: ChildEnd,
    pub priority: Priority,
}

/// How a sandboxed process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    /// The OS ended the program: a signal's number on Linux and macOS.
    Terminated(i32),
    /// The sandbox was ended from outside: its spawner killed it (`Sandboxed::end` or the pump, once a grace
    /// ran out or at once), or another party did where an init stands between them (Linux); on macOS another
    /// party's kill is the signal it sent.
    Killed,
    /// A sandbox step failed before the program ran; the backend reported which on the spawner's stderr.
    NotStarted,
}

/// How a process ends when its role's final policy refuses what it attempted (SIGSYS on Linux; on macOS, whose
/// Seatbelt answers EPERM, the status `Sealed::attempt_exec_for_test` ends with).
pub fn policy_kill() -> Exit {
    backend::policy_kill()
}

/// The `@PROCESS` line a spawner writes once a sandboxed process of `role` is running: the spawner's own pid
/// and the sandbox's `pids` (Peer::pids), so a process the OS kills by pid is attributed to its role.
pub fn process_record(role: Role, pids: &[u32]) -> String {
    format!(
        "@PROCESS {{\"role\":\"{}\",\"zone_pid\":{},\"pids\":[{}]}}\n",
        role_name(role),
        std::process::id(),
        pid_list(pids)
    )
}

/// The `@ENDED` line that pairs a `@PROCESS` line once that process is reaped: the same role and `pids`, and
/// how it ended, so a party that limits the process tree (an rlimit a test driver installs) reads which
/// process its limit ended. `exit` is `code` with its `status`, `terminated` with the OS's `status` (a
/// signal's number on Linux and macOS), `killed` or `not-started`.
pub fn ended_record(role: Role, pids: &[u32], exit: Exit) -> String {
    let exit = match exit {
        Exit::Code(c) => format!("\"exit\":\"code\",\"status\":{c}"),
        Exit::Terminated(s) => format!("\"exit\":\"terminated\",\"status\":{s}"),
        Exit::Killed => "\"exit\":\"killed\"".to_owned(),
        Exit::NotStarted => "\"exit\":\"not-started\"".to_owned(),
    };
    format!(
        "@ENDED {{\"role\":\"{}\",\"zone_pid\":{},\"pids\":[{}],{exit}}}\n",
        role_name(role),
        std::process::id(),
        pid_list(pids)
    )
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Engine => "engine",
        Role::Renderer => "renderer",
        Role::Network => "network",
        Role::Chrome => "chrome",
        #[cfg(target_os = "linux")]
        Role::Fonts => "fonts",
    }
}

fn pid_list(pids: &[u32]) -> String {
    pids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// How many of this process's handles name `\Device\DeviceApi`, `\Device\KsecDD` and the shell's global counters,
/// which the engine and chrome roles' lockdown closes (windows/handle_closer.rs). Only the `probe` feature builds it.
#[cfg(all(windows, feature = "probe"))]
pub fn open_objects_for_probe() -> [usize; 3] {
    backend::open_objects()
}

/// How a sandboxed program that aborts ends: abort(3)'s SIGABRT on Linux and macOS, the __fastfail that Rust's
/// abort raises on Windows (STATUS_STACK_BUFFER_OVERRUN).
pub fn abort_exit() -> Exit {
    backend::abort_exit()
}

/// How long a process whose conversation ended may take to end itself before its sandbox is killed: the two
/// seconds Chromium's EnsureProcessTerminated (base/process/kill_posix.cc) gives a child.
pub const END_GRACE: Duration = Duration::from_secs(2);

/// Why this system cannot start a sandbox, naming what would let it; nothing is started unsandboxed instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

/// Whether this system can start a sandbox, or why not: a test that needs one states the refusal and runs
/// nothing.
pub fn available() -> Result<(), Refused> {
    backend::available()
}

/// The path a sandboxed program opens `p` by once its spawn grants `p` in `Spec::read`: on macOS its canonical
/// path, since Seatbelt grants the path a vnode resolves to and a program reaching it through a symbolic link
/// (`/var` is one) is refused the link; `p` itself elsewhere. Err where `p` does not resolve.
pub fn granted_path(p: &Path) -> std::io::Result<PathBuf> {
    backend::granted_path(p)
}

/// A running sandboxed process. Dropping one that was not ended kills and reaps it.
pub struct Sandboxed {
    process: backend::Process,
}

impl Sandboxed {
    /// Starts `spec.program` in `spec.role`'s sandbox, or refuses where the system withholds what the sandbox
    /// is built on. Any other step the OS refuses is fatal: nothing runs unsandboxed.
    pub fn spawn(spec: Spec<'_>) -> Result<Sandboxed, Refused> {
        backend::spawn(spec).map(|process| Sandboxed { process })
    }

    /// Test only: `spawn` with the program's commit limit at `bytes`, under the role's own, so a test meets a limit
    /// that a role's own would need the whole machine for. macOS has no limit to set (macos/spawn.rs's commit_room).
    #[cfg(any(target_os = "linux", windows))]
    pub fn spawn_within_for_test(spec: Spec<'_>, bytes: u64) -> Result<Sandboxed, Refused> {
        backend::spawn_within(spec, bytes).map(|process| Sandboxed { process })
    }

    /// `spawn` with every layer of `spec.role` in force but win32k lockdown: the sandbox probe's control for
    /// that layer, as the Linux probe installs each layer alone. Only the `probe` feature builds it.
    #[cfg(all(windows, feature = "probe"))]
    pub fn spawn_without_win32k_lockdown_for_probe(spec: Spec<'_>) -> Result<Sandboxed, Refused> {
        backend::spawn_without_win32k_lockdown(spec).map(|process| Sandboxed { process })
    }

    /// A development vehicle started outside any sandbox, in `spec.role`'s place: the program holds its channel
    /// where a sandboxed one does, and this process's stdout, stderr and environment (`spec.env` is empty). Only
    /// the zone's `--engine-native` option starts one, and its run record states that it did.
    #[cfg(target_os = "linux")]
    pub fn spawn_unconfined_for_dev(spec: Spec<'_>) -> Sandboxed {
        assert!(
            spec.env.is_empty(),
            "an unconfined program keeps this process's environment"
        );
        Sandboxed {
            process: backend::spawn_unconfined(spec),
        }
    }

    /// The OS process ids of the sandbox as this process sees them, the program's last (`pump::Peer::pids`).
    pub fn pids(&self) -> Vec<u32> {
        self.process.pids()
    }

    /// Lets the program end itself for at most `grace`, then kills the sandbox and every process in it, and
    /// answers how it ended. This thread waits; a zone serving other peers ends one through its `Pump`.
    pub fn end(self, grace: Duration) -> Exit {
        self.process.end(grace)
    }
}

/// Proof that `lockdown` ran in this process, holding its channel and its code until the program takes them.
pub struct Locked {
    role: Role,
    channel: Option<Channel>,
    code: Option<File>,
}

/// Proof that the role's final policy is in force on every thread.
pub struct Sealed {
    _private: (),
}

/// Confines this process to `role`'s sandbox, granting reads of `read` (files, or directories and everything
/// beneath, the spawner's `Spec::read`) besides what the role's backend policy grants. Called first in main,
/// while the process has one thread.
pub fn lockdown(role: Role, read: &[&Path]) -> Locked {
    let (stream, code) = backend::lockdown(role, read);
    Locked {
        role,
        channel: Some(Channel(stream)),
        code,
    }
}

impl Locked {
    /// This process's end of the channel the spawner made; taken once.
    pub fn channel(&mut self) -> Channel {
        self.channel
            .take()
            .expect("a sandboxed process takes its channel once")
    }

    /// The spawner's `Spec::code`, which no process can write; None where it placed none, and once it was taken.
    pub fn code(&mut self) -> Option<File> {
        self.code.take()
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_peer_that_ends_with_bytes_unread_ends_the_channel() {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
        (&ours).write_all(b"unread").expect("the peer is open");
        drop(theirs);
        let mut raw = ours.try_clone().expect("a second handle");
        let mut chan = &Channel(ours);
        assert_eq!(chan.read(&mut [0; 8]).expect("the channel's end"), 0);
        // The reset is reported once, by the read above; what follows is the end of the stream.
        assert_eq!(raw.read(&mut [0; 8]).expect("the stream's end"), 0);
    }
}
