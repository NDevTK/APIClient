//! Seatbelt, macOS's sandbox: a role's profile (profiles/) applied to this process by libsandbox's
//! sandbox_init_with_parameters, as Chromium's Seatbelt::InitWithParams (sandbox/mac/seatbelt.cc) applies a
//! source-mode policy (SandboxSerializer's kSource, which ChildProcessLauncherHelper uses for every sandbox type
//! CanCacheSandboxPolicy does not list, the network service's among them). A profile is the profile text of
//! common.sb followed by the role's own, as sandbox_mac.mm's GetSandboxProfile joins them. It confines every
//! thread of the process at once and is never lifted.

use std::ffi::{CStr, CString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::Role;

#[link(name = "sandbox")]
unsafe extern "C" {
    /// seatbelt.cc's declaration: `parameters` is a NULL-terminated array of key, value pairs.
    fn sandbox_init_with_parameters(
        profile: *const c_char,
        flags: u64,
        parameters: *const *const c_char,
        errorbuf: *mut *mut c_char,
    ) -> c_int;
    fn sandbox_free_error(errorbuf: *mut c_char);
    /// seatbelt.cc: `sandbox_check(getpid(), NULL, 0)` answers 1 when the process is sandboxed.
    fn sandbox_check(pid: libc::pid_t, operation: *const c_char, kind: c_int, ...) -> c_int;
}

const COMMON: &str = include_str!("profiles/common.sb");

const NETWORK: &str = include_str!("profiles/network.sb");

const RENDERER: &str = include_str!("profiles/renderer.sb");

const PAGE: &str = include_str!("profiles/page.sb");

/// `role`'s profile. That of a renderer and of the font process adds denials to common.sb, and a page's renderer may read what the zone hands
/// it. The network role adds reads of the files its spawner names, and holds none of the network allowances of Chromium's network.sb: the zone
/// resolves and connects every socket it speaks over and hands it in (socket.rs), so it makes no socket, connect, bind or name lookup of its own,
/// and XNU checks a TCP socket's sends and receives against no Seatbelt operation once it is connected (the probe's row "network role sealed:
/// a handed socket sends and receives").
fn profile(role: Role) -> String {
    match role {
        Role::Network => [COMMON, NETWORK].concat(),
        Role::Renderer | Role::Films => [COMMON, RENDERER, PAGE].concat(),
        Role::Fonts | Role::Cookies => [COMMON, RENDERER].concat(),
    }
}

/// Whether Seatbelt confines this process.
pub(super) fn sandboxed() -> bool {
    // SAFETY: this process's pid and a null operation, which asks whether any profile applies.
    unsafe { sandbox_check(libc::getpid(), std::ptr::null(), 0) == 1 }
}

/// Applies `role`'s profile, granting reads of `read` (canonical paths, each with everything beneath).
pub(super) fn apply(role: Role, read: &[&Path]) {
    assert!(!sandboxed(), "a process applies its Seatbelt profile once");
    assert!(
        role == Role::Network || read.is_empty(),
        "the {role:?} role is granted no file: only the network role's profile takes a grant"
    );
    let mut params: Vec<CString> = vec![
        c"READ_PATH_COUNT".to_owned(),
        CString::new(read.len().to_string()).expect("no NUL"),
    ];
    for (i, p) in read.iter().enumerate() {
        assert!(
            p.is_absolute(),
            "a Seatbelt grant names a canonical path: {}",
            p.display()
        );
        params.push(CString::new(format!("READ_PATH_{i}")).expect("no NUL"));
        params.push(CString::new(p.as_os_str().as_bytes()).expect("a path holds no NUL"));
    }
    let ptrs: Vec<*const c_char> = params
        .iter()
        .map(|p| p.as_ptr())
        .chain(std::iter::once(std::ptr::null()))
        .collect();
    let text = CString::new(profile(role)).expect("a profile holds no NUL");
    let mut err: *mut c_char = std::ptr::null_mut();
    // SAFETY: a NUL-terminated profile, a NULL-terminated array of NUL-terminated strings that outlive the
    // call, and a writable error pointer, which libsandbox allocates and sandbox_free_error frees.
    let rc = unsafe { sandbox_init_with_parameters(text.as_ptr(), 0, ptrs.as_ptr(), &mut err) };
    if rc != 0 {
        let why = if err.is_null() {
            String::from("no error text")
        } else {
            // SAFETY: libsandbox's NUL-terminated error text, freed once after it is copied.
            let s = unsafe { CStr::from_ptr(err) }
                .to_string_lossy()
                .into_owned();
            // SAFETY: as above.
            unsafe { sandbox_free_error(err) };
            s
        };
        panic!("the {role:?} role's Seatbelt profile did not apply: {why}");
    }
    assert!(
        sandboxed(),
        "an applied Seatbelt profile confines this process"
    );
}
