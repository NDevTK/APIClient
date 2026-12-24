//! The OS services host code outside the sandbox reads, behind one portable API so no OS call sits outside
//! this crate: the monotonic clock, the OS's randomness, the token naming this process to the object store's
//! protocol, a file's or directory's last-use time, and the nameless files the zone's disk tier keeps.

use crate::backend;

/// The monotonic clock in nanoseconds since an unspecified point (CLOCK_MONOTONIC on Linux).
pub fn monotonic_ns() -> u64 {
    backend::platform::monotonic_ns()
}

/// Fills `out` from the OS's cryptographically secure randomness.
pub fn fill_random(out: &mut [u8]) {
    backend::platform::fill_random(out);
}

/// engine/obj_store.mjs's owner token for this process: `<pid>@<boot>.<start>`, which no other process,
/// including a later one given the same pid, holds.
pub fn owner_token() -> String {
    backend::platform::owner_token()
}

/// Sets the modification time of the file or directory at `path` to now, as utimes(2) with a null time does.
pub fn touch(path: &std::path::Path) -> std::io::Result<()> {
    backend::platform::touch(path)
}

/// The bytes the system could still commit to this host's processes beside what they hold now.
pub fn commit_room() -> u64 {
    backend::platform::commit_room()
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

/// Whether the session is ending since `arm_stop_request`. Chromium 155 answers SIGTERM with
/// chrome::SessionEnding(), which writes what persists and exits with no page's beforeunload or pagehide.
pub fn session_ending() -> bool {
    SESSION_END.load(std::sync::atomic::Ordering::Relaxed)
}

/// The person keeps the browser: a page's question took back the requests to close it that arrived until now.
pub fn withdraw_close_requests() {
    CLOSES_WITHDRAWN.store(close_requests(), std::sync::atomic::Ordering::Relaxed);
}

/// Whether the browser is to end: the session does, or a request to close it stands.
pub fn closing() -> bool {
    closing_since().is_some()
}

/// When the browser was first seen to end, which every wait of its last seconds counts from.
pub fn closing_since() -> Option<std::time::Instant> {
    let withdrawn = CLOSES_WITHDRAWN.load(std::sync::atomic::Ordering::Relaxed);
    let mut since = CLOSING_SINCE.lock().expect("no holder panics");
    if session_ending() || close_requests() != withdrawn {
        since.get_or_insert_with(std::time::Instant::now);
    } else {
        *since = None;
    }
    *since
}

/// Whether either request arrived since `arm_stop_request`: what wakes a pump.
pub fn stop_requested() -> bool {
    close_requests() > 0 || session_ending()
}

/// Counted and set by the backend's handler, which may run on a signal or a console thread.
pub(crate) static CLOSE_REQUESTS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
static CLOSING_SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
static CLOSES_WITHDRAWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static SESSION_END: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The bytes the file system holding `path` could still take from this process.
pub fn disk_room(path: &std::path::Path) -> u64 {
    backend::platform::disk_room(path)
}

/// The granule `release_range` frees in: a block of every file system the host runs on.
pub const RELEASE_GRANULE: u64 = 4096;

/// A new, empty file on the file system holding the directory `dir`, read and written through its handle alone:
/// no path names it once this returns, and the OS reclaims it when its last handle closes, however the process
/// ends. No child process inherits the handle.
pub fn anonymous_file(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    backend::platform::anonymous_file(dir)
}

/// Gives `file`'s file system back the blocks under the `len` bytes at `off`, which read as zeros after; the
/// file's length is unchanged. `off` and `len` are multiples of RELEASE_GRANULE.
pub fn release_range(file: &std::fs::File, off: u64, len: u64) -> std::io::Result<()> {
    debug_assert!(
        off.is_multiple_of(RELEASE_GRANULE) && len.is_multiple_of(RELEASE_GRANULE),
        "a release of {len} bytes at {off}, not whole granules"
    );
    backend::platform::release_range(file, off, len)
}
