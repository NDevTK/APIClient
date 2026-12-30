//! The OS sandbox every host process that handles untrusted bytes runs in (each page in
//! a process of its own), and the channel the zone speaks to it over. The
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
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use region::Region;

pub mod frame;
pub mod local_socket;
pub mod os_crypt;
pub mod platform;
pub mod pump;
pub mod read_only;
pub mod region;
pub mod secret;
pub mod socket;
#[cfg(unix)]
mod unix_console;
#[cfg(unix)]
mod unix_local_socket;
#[cfg(unix)]
mod unix_read_only;
#[cfg(unix)]
mod unix_region;
#[cfg(unix)]
mod unix_socket;
#[cfg(unix)]
mod unix_time_zone;
mod words;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
use linux as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as backend;
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
compile_error!(
    "host/sandbox has a Linux, a Windows and a macOS backend, the targets the host ships for"
);

/// What a sandboxed process is for, which decides everything its backend grants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The process of a page (docs/renderer-design.md §11): no file, no network, no other process.
    Renderer,
    /// The network stack: the sockets the zone connects and hands it (socket.rs) and the CA files it is given;
    /// no socket, connection or name lookup of its own.
    Network,
    /// The reader of the machine's font files, whose bytes it asks the zone for: under the renderer's policy.
    Fonts,
    /// What alone has the cookies of the profile, for which it answers the zone: under the renderer's policy.
    Cookies,
    /// What makes the pictures of a page's films from their files, which the zone hands it: under the policy of a page's renderer.
    Films,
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
    pub channel: ChildEnd,
    /// The memory that the program shares with its spawner, which it takes with `Locked::region`.
    pub region: Option<&'a Region>,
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
    /// A sandbox step failed before the program ran; the backend reported which on its stderr.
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
        Role::Renderer => "renderer",
        Role::Network => "network",
        Role::Fonts => "fonts",
        Role::Cookies => "cookies",
        Role::Films => "films",
    }
}

fn pid_list(pids: &[u32]) -> String {
    pids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// How many of this process's handles name `\Device\DeviceApi`, `\Device\KsecDD` and the shell's global counters,
/// which the renderer's lockdown closes (windows/handle_closer.rs). Only the `probe` feature builds it.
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

/// Proof that `lockdown` ran in this process, holding its channel until the program takes it.
pub struct Locked {
    role: Role,
    channel: Option<Channel>,
    region: Option<Region>,
    memory: u64,
}

/// Proof that the role's final policy is in force on every thread.
pub struct Sealed {
    _private: (),
}

/// Confines this process to `role`'s sandbox, granting reads of `read` (files, or directories and everything
/// beneath, the spawner's `Spec::read`) besides what the role's backend policy grants. Called first in main,
/// while the process has one thread.
pub fn lockdown(role: Role, read: &[&Path]) -> Locked {
    // Before anything confines the process, which has no other object of the kind afterwards.
    let region = backend::take_region();
    let machine = backend::platform::machine_memory();
    let stream = backend::lockdown(role, read);
    let limit = backend::own_limit().unwrap_or(u64::MAX);
    Locked {
        role,
        channel: Some(Channel(stream)),
        region,
        memory: data_size_limit(role, machine).min(limit).min(machine),
    }
}

/// The most private memory that a program may commit on a machine with so much: SandboxLinux's GetProcessDataSizeLimit at Chromium
/// 159.0.8154.112. A renderer has 8 GiB, 16 where the machine holds more than that and 32 where it holds more than 32; any other 4 but that of films.
fn data_size_limit(role: Role, machine: u64) -> u64 {
    const GIB: u64 = 1 << 30;
    match (role, machine / GIB) {
        (Role::Network | Role::Fonts | Role::Cookies, _) => 4 * GIB,
        // The zone counts what it gives one and what that may make of it: `DECODERS` and `MOST` in host/src/solving/films.rs.
        (Role::Films, _) => 2 * GIB,
        (Role::Renderer, 32..) => 32 * GIB,
        (Role::Renderer, 16..) => 16 * GIB,
        (Role::Renderer, _) => 8 * GIB,
    }
}

impl Locked {
    /// This process's end of the channel the spawner made; taken once.
    pub fn channel(&mut self) -> Channel {
        self.channel
            .take()
            .expect("a sandboxed process takes its channel once")
    }

    /// The memory that the spawner shares with it, where it does; taken once.
    pub fn region(&mut self) -> Option<Region> {
        self.region.take()
    }

    /// How much private memory this process may count on in bytes: what its limit allows, and no more than the machine has.
    pub fn memory(&self) -> u64 {
        self.memory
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
