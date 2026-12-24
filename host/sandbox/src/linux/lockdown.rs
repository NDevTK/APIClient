//! The sandboxed program's side: what it does first in main, before it reads a byte it did not make. In order:
//! the descriptor table is checked to be exactly the one the spawner placed; for a program granted no file, the
//! root becomes an empty read-only tmpfs; core dumps and ptrace attachment are refused and memory is limited; every capability is
//! dropped and cannot be regained; Landlock, which sets no_new_privs first, confines the process to its grants. The
//! seccomp filter comes last (`crate::Locked::seal`), once the program has made the threads and mappings it needs.

use std::ffi::CStr;
use std::os::fd::RawFd;

use super::landlock::{self, Grants};

fn rc(r: libc::c_long, what: &str) {
    assert!(r == 0, "{what} failed: {}", std::io::Error::last_os_error());
}

/// Every open descriptor's number, read from /proc/self/fd, without the one the listing itself holds.
fn open_fds() -> Vec<RawFd> {
    let dir =
        std::fs::read_dir("/proc/self/fd").expect("/proc/self/fd is listable before lockdown");
    let mut fds: Vec<RawFd> = dir
        .map(|e| {
            e.expect("a /proc/self/fd entry")
                .file_name()
                .to_str()
                .and_then(|n| n.parse().ok())
                .expect("a /proc/self/fd entry is a number")
        })
        .collect();
    fds.sort_unstable();
    // The listing's own descriptor was open while it was read and is closed now.
    // SAFETY: F_GETFD reads a flag and changes nothing.
    fds.retain(|&fd| unsafe { libc::fcntl(fd, libc::F_GETFD) } >= 0);
    fds
}

/// Whether `fd` is /dev/null (char device 1:3), which Rust's runtime opens on a closed standard descriptor.
fn is_dev_null(fd: RawFd) -> bool {
    // SAFETY: an all-zero stat is a valid value of the C struct.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `st` is writable.
    let r = unsafe { libc::fstat(fd, &mut st) };
    r == 0 && st.st_mode & libc::S_IFMT == libc::S_IFCHR && st.st_rdev == libc::makedev(1, 3)
}

fn threads() -> usize {
    let status = std::fs::read_to_string("/proc/self/status")
        .expect("/proc/self/status is readable before lockdown");
    status
        .lines()
        .find_map(|l| l.strip_prefix("Threads:"))
        .and_then(|n| n.trim().parse().ok())
        .expect("/proc/self/status states Threads")
}

/// mount(2) with C strings, or a CHECK naming the step.
fn mount(
    src: &CStr,
    target: &CStr,
    fstype: Option<&CStr>,
    flags: libc::c_ulong,
    data: Option<&CStr>,
    what: &str,
) {
    // SAFETY: every pointer is a NUL-terminated string or null.
    let r = unsafe {
        libc::mount(
            src.as_ptr(),
            target.as_ptr(),
            fstype.map_or(std::ptr::null(), CStr::as_ptr),
            flags,
            data.map_or(std::ptr::null(), |d| d.as_ptr().cast()),
        )
    };
    rc(r.into(), what);
}

/// pivot_root(2)'s "pivot_root(".", ".")" idiom: a read-only, empty tmpfs becomes the root and the old root is
/// detached, so no path names anything outside the process.
fn empty_root() {
    mount(
        c"none",
        c"/",
        None,
        libc::MS_REC | libc::MS_PRIVATE,
        None,
        "making the mount tree private",
    );
    mount(
        c"tmpfs",
        c"/proc",
        Some(c"tmpfs"),
        libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC,
        Some(c"size=4k,nr_inodes=2,mode=0555"),
        "mounting the empty root",
    );
    // SAFETY: NUL-terminated paths.
    unsafe {
        rc(
            libc::chdir(c"/proc".as_ptr()).into(),
            "chdir into the empty root",
        );
        rc(
            libc::syscall(libc::SYS_pivot_root, c".".as_ptr(), c".".as_ptr()),
            "pivot_root",
        );
        rc(
            libc::umount2(c".".as_ptr(), libc::MNT_DETACH).into(),
            "detaching the old root",
        );
        rc(libc::chdir(c"/".as_ptr()).into(), "chdir to the new root");
    }
}

/// linux/capability.h's _LINUX_CAPABILITY_VERSION_3 and its two-word data.
#[repr(C)]
struct CapHeader {
    version: u32,
    pid: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CapData {
    effective: u32,
    permitted: u32,
    inheritable: u32,
}

fn drop_capabilities(last_cap: u32) {
    // linux/securebits.h bit numbers: NOROOT 0, NO_SETUID_FIXUP 2, KEEP_CAPS 4, NO_CAP_AMBIENT_RAISE 6, each
    // locked by the next bit. All set and locked but KEEP_CAPS, which is locked off.
    const SECBITS: libc::c_ulong =
        (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 6) | (1 << 7);
    // SAFETY: integer arguments only.
    unsafe {
        for cap in 0..=last_cap {
            rc(
                libc::prctl(libc::PR_CAPBSET_DROP, cap, 0, 0, 0).into(),
                "dropping a bounding capability",
            );
        }
        rc(
            libc::prctl(
                libc::PR_CAP_AMBIENT,
                libc::PR_CAP_AMBIENT_CLEAR_ALL,
                0,
                0,
                0,
            )
            .into(),
            "clearing ambient capabilities",
        );
        rc(
            libc::prctl(libc::PR_SET_SECUREBITS, SECBITS, 0, 0, 0).into(),
            "locking the securebits",
        );
    }
    let h = CapHeader {
        version: 0x2008_0522,
        pid: 0,
    };
    let d = [CapData {
        effective: 0,
        permitted: 0,
        inheritable: 0,
    }; 2];
    // SAFETY: `h` and `d` are a live v3 header and its two data words.
    rc(
        unsafe { libc::syscall(libc::SYS_capset, &h as *const CapHeader, d.as_ptr()) },
        "capset to no capabilities",
    );
}

/// The most a program may commit of private memory it can write, and never again more: SandboxLinux's
/// GetProcessDataSizeLimit at Chromium 159.0.8154.112. A `page`'s program, as a renderer, has 8 GiB, 16 where the machine
/// holds more than that and 32 where it holds more than 32; any other 4. The zone reads the limit
/// (Peer::commit_room) and grants an instance less than what is left under it.
fn limit_memory(page: bool) {
    const GIB: u64 = 1 << 30;
    // SAFETY: an all-zero sysinfo is a valid value of the C struct.
    let mut machine: libc::sysinfo = unsafe { std::mem::zeroed() };
    // SAFETY: a writable struct.
    let r = unsafe { libc::sysinfo(&mut machine) };
    rc(r.into(), "sysinfo");
    let holds = machine.totalram * u64::from(machine.mem_unit);
    let most = match (page, holds / GIB) {
        (false, _) => 4 * GIB,
        (true, 32..) => 32 * GIB,
        (true, 16..) => 16 * GIB,
        (true, _) => 8 * GIB,
    };
    let mut own = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: an integer resource and a live rlimit, which the first call writes.
    unsafe {
        rc(
            libc::getrlimit(libc::RLIMIT_DATA, &mut own).into(),
            "reading RLIMIT_DATA",
        );
        // A spawner's own lower limit stands.
        own.rlim_cur = own.rlim_cur.min(most);
        own.rlim_max = own.rlim_max.min(most);
        rc(
            libc::setrlimit(libc::RLIMIT_DATA, &own).into(),
            "RLIMIT_DATA",
        );
    }
}

/// Confines this process to `grants`, a `page`'s program or another, keeping exactly the descriptors `kept` (each a target the spawner
/// placed). Must be called first in main, while the process has one thread, so every thread inherits it.
pub fn lockdown(kept: &[RawFd], page: bool, grants: &Grants<'_>) {
    assert!(
        threads() == 1,
        "lockdown runs before the process starts a thread, which would escape Landlock"
    );
    let fds = open_fds();
    for &fd in &fds {
        assert!(
            kept.contains(&fd) || (fd <= 2 && is_dev_null(fd)),
            "descriptor {fd} reached the sandboxed program, which keeps only {kept:?} and /dev/null on 0-2"
        );
    }
    for k in kept {
        assert!(
            fds.contains(k),
            "descriptor {k}, which the spawner places, is not open"
        );
    }
    let last_cap: u32 = std::fs::read_to_string("/proc/sys/kernel/cap_last_cap")
        .expect("cap_last_cap is readable before lockdown")
        .trim()
        .parse()
        .expect("cap_last_cap is a number");
    if grants.read.is_empty() {
        empty_root();
    }
    let core = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: integer arguments and a live rlimit.
    unsafe {
        rc(
            libc::setrlimit(libc::RLIMIT_CORE, &core).into(),
            "RLIMIT_CORE 0",
        );
        rc(
            libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0).into(),
            "PR_SET_DUMPABLE 0",
        );
    }
    limit_memory(page);
    drop_capabilities(last_cap);
    landlock::restrict(grants);
}
