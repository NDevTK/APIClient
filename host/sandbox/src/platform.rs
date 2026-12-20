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

/// The bytes the process `pid` may still commit under the limits the OS holds that one process to, beside what
/// it holds now; u64::MAX where none binds, or where the process has ended.
pub fn process_commit_room(pid: u32) -> u64 {
    backend::platform::process_commit_room(pid)
}

/// Arms the person's request to stop the host (SIGTERM, SIGINT or SIGHUP on Linux and macOS, a console control
/// event on Windows): from then on the request is recorded, for `stop_requested` and `session_ending` to read,
/// wakes every pump waiting in `Pump::next_any`, and ends nothing itself.
pub fn arm_stop_request() {
    backend::platform::arm_stop_request();
}

/// Delivers the person's request to close the browser to this process as the OS does (SIGINT on Linux and macOS,
/// a Ctrl+C console control event on its own thread on Windows): the host window's close is one, and so is a probe
/// of what `arm_stop_request` arms.
pub fn raise_stop() {
    backend::platform::raise_stop();
}

/// Whether the person asked the host to stop since `arm_stop_request`.
pub fn stop_requested() -> bool {
    STOP.load(std::sync::atomic::Ordering::Relaxed)
}

/// Set by the backend's handler, which may run on a signal or a console thread.
pub(crate) static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a stop request since `arm_stop_request` ends the session (SIGTERM on Linux and macOS, a console close,
/// logoff or shutdown on Windows) rather than asking to close the browser (the window's close, SIGINT, SIGHUP,
/// Ctrl+C, break). Chrome 155 exits on SIGTERM with no page's beforeunload or pagehide, and closes its windows on
/// the others, each page's unload prompt waiting for the person (ui20's Xvfb readings).
pub fn session_ending() -> bool {
    SESSION_END.load(std::sync::atomic::Ordering::Relaxed)
}

/// Set with STOP by the backend's handler for a stop that ends the session.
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
