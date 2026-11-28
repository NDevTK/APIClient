//! The OS sandbox every host process that handles untrusted bytes runs in (CLAUDE.md Architecture: each engine
//! instance in an OS-sandboxed process, WASM an added wall). Linux only: namespaces (user, PID, mount, IPC, UTS,
//! cgroup, and network unless granted), an empty root for a process granted no file, no capabilities,
//! no_new_privs, Landlock, and a default-deny seccomp-bpf allowlist the program states for itself.
//!
//! The spawner calls `Sandboxed::spawn`; the program calls `lockdown` first in main and `Locked::seal` once
//! its threads and mappings exist; every binary that spawns calls `enter_reaper_if_requested` first in main.

pub mod landlock;
pub mod lockdown;
pub mod seccomp;
pub mod spawn;

pub use landlock::Grants;
pub use lockdown::{Locked, Sealed, lockdown};
pub use seccomp::{ArgMask, Filter};
pub use spawn::{Exit, Sandboxed, Spec, enter_reaper_if_requested};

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
