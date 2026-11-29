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
