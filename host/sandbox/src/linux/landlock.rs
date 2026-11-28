//! Landlock (Documentation/userspace-api/landlock.rst, include/uapi/linux/landlock.h): every filesystem and
//! TCP access right the running kernel's ABI knows is handled, so each is denied except where a rule grants it,
//! and the process is scoped so it can neither connect to an abstract unix socket nor signal a process outside
//! its own domain.

use std::ffi::{CString, c_int, c_long, c_void};
use std::path::Path;

const CREATE_RULESET_VERSION: u32 = 1 << 0;
const RULE_PATH_BENEATH: c_int = 1;

pub const ACCESS_FS_EXECUTE: u64 = 1 << 0;
pub const ACCESS_FS_READ_FILE: u64 = 1 << 2;
pub const ACCESS_FS_READ_DIR: u64 = 1 << 3;
/// ABI 1's thirteen rights, EXECUTE through MAKE_SYM.
const ACCESS_FS_ABI1: u64 = (1 << 13) - 1;
const ACCESS_FS_REFER: u64 = 1 << 13;
const ACCESS_FS_TRUNCATE: u64 = 1 << 14;
const ACCESS_FS_IOCTL_DEV: u64 = 1 << 15;
const ACCESS_NET_BIND_TCP: u64 = 1 << 0;
const ACCESS_NET_CONNECT_TCP: u64 = 1 << 1;
const SCOPE_ABSTRACT_UNIX_SOCKET: u64 = 1 << 0;
const SCOPE_SIGNAL: u64 = 1 << 1;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
    handled_access_net: u64,
    scoped: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

/// The kernel's Landlock ABI version, or None where Landlock is not built or not enabled.
pub fn abi() -> Option<u32> {
    // SAFETY: the version query takes no attribute and creates no descriptor.
    let v = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<c_void>(),
            0usize,
            CREATE_RULESET_VERSION,
        )
    };
    u32::try_from(v).ok().filter(|&v| v > 0)
}

/// The filesystem rights ABI `abi` defines.
fn fs_rights(abi: u32) -> u64 {
    let mut r = ACCESS_FS_ABI1;
    if abi >= 2 {
        r |= ACCESS_FS_REFER;
    }
    if abi >= 3 {
        r |= ACCESS_FS_TRUNCATE;
    }
    if abi >= 5 {
        r |= ACCESS_FS_IOCTL_DEV;
    }
    r
}

/// What a confined process may still reach.
pub struct Grants<'a> {
    /// Paths whose files (and, for a directory, every file beneath it) the process may read. A path that does not
    /// exist grants nothing.
    pub read: &'a [&'a Path],
    /// Whether the process may connect TCP to any port. Binding is never granted.
    pub tcp_connect: bool,
}

/// The ABI this crate's confinement needs: TCP rights (4) and scoping (6).
pub const REQUIRED_ABI: u32 = 6;

fn check_rc(rc: c_long, what: &str) {
    assert!(
        rc == 0,
        "{what} failed: {}",
        std::io::Error::last_os_error()
    );
}

/// Restricts the calling thread, and every thread and process it later creates, to `grants`. Must run before
/// the process creates the threads it confines. A kernel below `REQUIRED_ABI` is fatal: the process does not
/// run with a weaker wall than its policy states. landlock_restrict_self(2) refuses a thread without
/// no_new_privs unless it holds CAP_SYS_ADMIN, so it is set here, as seccomp's install sets it.
pub fn restrict(grants: &Grants<'_>) {
    super::no_new_privs();
    let abi = abi().unwrap_or(0);
    assert!(
        abi >= REQUIRED_ABI,
        "the sandbox needs Landlock ABI {REQUIRED_ABI} (TCP rights and scoping), and the kernel offers {abi}"
    );
    let handled_fs = fs_rights(abi);
    let attr = RulesetAttr {
        handled_access_fs: handled_fs,
        // Connecting is granted by leaving the right unhandled; a port rule per port would say the same.
        handled_access_net: if grants.tcp_connect {
            ACCESS_NET_BIND_TCP
        } else {
            ACCESS_NET_BIND_TCP | ACCESS_NET_CONNECT_TCP
        },
        scoped: SCOPE_ABSTRACT_UNIX_SOCKET | SCOPE_SIGNAL,
    };
    // SAFETY: `attr` is a live landlock_ruleset_attr of the size passed.
    let ruleset = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            size_of::<RulesetAttr>(),
            0u32,
        )
    };
    assert!(
        ruleset >= 0,
        "landlock_create_ruleset failed: {}",
        std::io::Error::last_os_error()
    );
    let ruleset = ruleset as c_int;
    for path in grants.read {
        let c = CString::new(path.as_os_str().as_encoded_bytes()).expect("a path holds no NUL");
        // SAFETY: `c` is a NUL-terminated path; O_PATH opens no file content.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
        if fd < 0 {
            continue;
        }
        // SAFETY: an all-zero stat is a valid value of the C struct.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: `fd` is open and `st` a writable stat.
        check_rc(
            unsafe { libc::fstat(fd, &mut st) }.into(),
            "fstat of a granted path",
        );
        let access = if st.st_mode & libc::S_IFMT == libc::S_IFDIR {
            ACCESS_FS_READ_FILE | ACCESS_FS_READ_DIR
        } else {
            ACCESS_FS_READ_FILE
        };
        let rule = PathBeneathAttr {
            allowed_access: access,
            parent_fd: fd,
        };
        // SAFETY: `rule` is a live landlock_path_beneath_attr and `ruleset` a ruleset descriptor.
        let rc = unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                ruleset,
                RULE_PATH_BENEATH,
                &rule as *const PathBeneathAttr,
                0u32,
            )
        };
        check_rc(rc, "landlock_add_rule (path beneath)");
        // SAFETY: `fd` is this function's own descriptor, closed once.
        unsafe { libc::close(fd) };
    }
    // SAFETY: `ruleset` is a ruleset descriptor; restricting this thread is the point.
    let rc = unsafe { libc::syscall(libc::SYS_landlock_restrict_self, ruleset, 0u32) };
    check_rc(rc, "landlock_restrict_self");
    // SAFETY: as above.
    unsafe { libc::close(ruleset) };
}
