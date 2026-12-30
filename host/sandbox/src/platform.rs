//! The OS services host code outside the sandbox reads, behind one portable API so no OS call sits outside
//! this crate: the monotonic clock, the OS's randomness, the token naming this process to the object store's
//! protocol, a file's or directory's last-use time, and the nameless files the zone's disk tier keeps.

use crate::backend;

/// The monotonic clock in nanoseconds since an unspecified point (CLOCK_MONOTONIC on Linux).
pub fn monotonic_ns() -> u64 {
    backend::platform::monotonic_ns()
}

/// Has the thread that calls it go before others, as Chromium's `ThreadType::kRealtimeAudio` does (base/threading): it does little at a time, and a person hears where
/// it is late. Where the system lets this program have no such thread, it stays as it was.
pub fn goes_first() {
    backend::platform::goes_first();
}

/// Fills `out` from the OS's cryptographically secure randomness.
pub fn fill_random(out: &mut [u8]) {
    backend::platform::fill_random(out);
}

/// The IANA name of the machine's time zone, or "UTC" where it states none.
pub fn time_zone() -> String {
    let is_name = |name: &String| {
        let is_part = |b: u8| b.is_ascii_alphanumeric() || b"/_+-".contains(&b);
        !name.is_empty() && name.len() <= 64 && name.bytes().all(is_part)
    };
    let name = backend::platform::time_zone().filter(is_name);
    name.unwrap_or_else(|| "UTC".to_owned())
}

/// The person's own directory for downloads, where the system or their settings name one.
pub fn downloads() -> Option<std::path::PathBuf> {
    backend::platform::downloads().filter(|of| of.is_absolute())
}

/// The machine's memory in bytes.
pub fn machine_memory() -> u64 {
    backend::platform::machine_memory()
}

/// The bytes the system could still commit to this host's processes beside what they hold now.
pub fn commit_room() -> u64 {
    backend::platform::commit_room()
}

/// How many bytes the disk that this directory is on has in all, and how many of them this user may still take: Chromium's
/// `SysInfo::AmountOfTotalDiskSpace` and `AmountOfFreeDiskSpace`.
pub fn disk(dir: &std::path::Path) -> std::io::Result<(u64, u64)> {
    backend::platform::disk(dir)
}

/// Has what this process says reach the console of who started it, where it was given nowhere to say it. A program with windows has no console of its
/// own on Windows, and there alone. Whether it has that one now, which ends every program that has it as it is closed: see `leaves_console`.
pub fn meets_console() -> bool {
    backend::platform::meets_console()
}

/// Whether anything hears what this process says.
pub fn is_heard() -> bool {
    backend::platform::is_heard()
}

/// Lets go of the console that `meets_console` found: what this process says is heard by nobody.
pub fn leaves_console() {
    backend::platform::leaves_console();
}

/// Writes what this process says from now on over this file.
pub fn says_to(file: &std::path::Path) -> std::io::Result<()> {
    backend::platform::says_to(std::fs::File::create(file)?)
}

/// Writes a file of the person's in place of the one that is there, which they alone read from its first byte on. What a crash or a loss of power
/// leaves is the old one or the new one, whole. It waits for the disk.
pub fn replaces(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    let new = path.with_extension("new");
    // One that was left half written has no name.
    let _ = std::fs::remove_file(&new);
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut to = options.write(true).create_new(true).open(&new)?;
    to.write_all(bytes)?;
    to.sync_all()?;
    std::fs::rename(&new, path)
}

/// Arms the OS's requests to the host: a request to close the browser (SIGINT or SIGHUP on Linux and macOS, Ctrl+C
/// or break on Windows), which `close_requests` counts, and the session's end (SIGTERM on Linux and macOS, a console
/// close, logoff or shutdown on Windows), which `session_ending` reads. Each wakes every pump waiting in
/// `Pump::next_any` and ends nothing itself.
pub fn arm_stop_request() {
    backend::platform::arm_stop_request();
}

/// Delivers a request to close the browser to this process as the OS does (SIGINT on Linux and macOS, a Ctrl+C
/// console control event on its own thread on Windows): the host window's close is one, and so is a probe of what
/// `arm_stop_request` arms.
pub fn raise_close_request() {
    backend::platform::raise_close_request();
}

/// How many requests to close the browser arrived since `arm_stop_request`. Chromium 155 answers each with its quit
/// (chrome_browser_main_posix.cc's ExitHandler: SIGINT and SIGHUP call chrome::AttemptExit), whose unload prompts
/// wait for the person and whose Cancel keeps the browser running, so a later request asks again.
pub fn close_requests() -> u64 {
    CLOSE_REQUESTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether there were any since this was asked last. Behind it `stop_requested` waits for the next.
pub fn takes_close_requests() -> bool {
    let all = close_requests();
    CLOSES_TAKEN.swap(all, std::sync::atomic::Ordering::Relaxed) < all
}

/// Whether the session is ending since `arm_stop_request`. Chromium 155 answers SIGTERM with
/// chrome::SessionEnding(), which writes what persists and exits with no page's beforeunload or pagehide.
pub fn session_ending() -> bool {
    SESSION_END.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether either request arrived since `arm_stop_request` that nobody took: what wakes a pump.
pub fn stop_requested() -> bool {
    close_requests() > CLOSES_TAKEN.load(std::sync::atomic::Ordering::Relaxed) || session_ending()
}

static CLOSES_TAKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counted and set by the backend's handler, which may run on a signal or a console thread.
pub(crate) static CLOSE_REQUESTS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static SESSION_END: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
