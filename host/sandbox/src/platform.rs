//! The OS services host code outside the sandbox reads, behind one portable API so no OS call sits outside
//! this crate: the monotonic clock, the OS's randomness, the token naming this process to the object store's
//! protocol, and a file's or directory's last-use time.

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

/// Arms the person's request to stop the host (SIGTERM or SIGINT on Linux and macOS, a console close or break
/// on Windows): from then on the request is recorded, for `stop_requested` to read, wakes every pump waiting
/// in `Pump::next_any`, and ends nothing itself.
pub fn arm_stop_request() {
    backend::platform::arm_stop_request();
}

/// Delivers the person's stop request to this process as the OS does (SIGTERM on Linux and macOS, a console
/// control event on its own thread on Windows), for a probe of what `arm_stop_request` arms.
pub fn raise_stop_for_test() {
    backend::platform::raise_stop_for_test();
}

/// Whether the person asked the host to stop since `arm_stop_request`.
pub fn stop_requested() -> bool {
    STOP.load(std::sync::atomic::Ordering::Relaxed)
}

/// Set by the backend's handler, which may run on a signal or a console thread.
pub(crate) static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The bytes the file system holding `path` could still take from this process.
pub fn disk_room(path: &std::path::Path) -> u64 {
    backend::platform::disk_room(path)
}
