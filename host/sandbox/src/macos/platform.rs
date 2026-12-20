//! The macOS arms of crate::platform.

pub(crate) fn monotonic_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid, writable timespec for the call's duration.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    assert!(
        rc == 0,
        "the monotonic clock failed: {}",
        std::io::Error::last_os_error()
    );
    (ts.tv_sec as u64) * 1_000_000_000 + ts.tv_nsec as u64
}

/// getentropy(2), which takes at most 256 bytes a call.
pub(crate) fn fill_random(out: &mut [u8]) {
    for chunk in out.chunks_mut(256) {
        // SAFETY: `chunk` is a valid, writable region of its length, at most 256 bytes.
        let rc = unsafe { libc::getentropy(chunk.as_mut_ptr().cast(), chunk.len()) };
        assert!(
            rc == 0,
            "the OS refused randomness: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// engine/obj_store.mjs's token for a system without /proc: `<pid>@pid`.
pub(crate) fn owner_token() -> String {
    format!("{}@pid", std::process::id())
}

/// utimensat(2) with a null time: both times now, on a file or a directory.
pub(crate) fn touch(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    // SAFETY: a NUL-terminated path; a null times pointer means now.
    let rc = unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), std::ptr::null(), 0) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// sysctlbyname(3) of a fixed-size integer `name`.
fn sysctl<T: Copy + Default>(name: &std::ffi::CStr) -> T {
    let mut v = T::default();
    let mut len = size_of::<T>();
    // SAFETY: a NUL-terminated name and a writable value of the size passed; no new value.
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut v as *mut T).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    assert!(
        rc == 0 && len == size_of::<T>(),
        "sysctl {} failed or answered {len} bytes: {}",
        name.to_string_lossy(),
        std::io::Error::last_os_error()
    );
    v
}

/// The bytes the system could still commit to this host's processes: the kernel's own available-memory figure,
/// kern.memorystatus_level, which XNU's vm_pressure_response (osfmk/vm/vm_pageout.c) sets to the memorystatus
/// available pages as a whole percentage of all pages, times hw.memsize. It is the macOS counterpart of Linux's
/// MemAvailable, read in steps of one percent.
pub(crate) fn commit_room() -> u64 {
    let level: u32 = sysctl(c"kern.memorystatus_level");
    let memsize: u64 = sysctl(c"hw.memsize");
    assert!(
        level <= 100,
        "kern.memorystatus_level is a percentage and reads {level}"
    );
    memsize / 100 * u64::from(level)
}

extern "C" fn on_stop(sig: libc::c_int) {
    if sig == libc::SIGTERM {
        crate::platform::SESSION_END.store(true, std::sync::atomic::Ordering::Relaxed);
    } else {
        crate::platform::CLOSE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// SIGTERM ends the session, SIGINT and SIGHUP count a close request; the handler writes one lock-free atomic, which
/// is async-signal-safe. Each pump's kqueue sees the same delivery (pump.rs), which wakes it.
pub(crate) fn arm_stop_request() {
    for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: a zeroed sigaction with a handler of the C signature, no flags beyond SA_RESTART.
        let rc = unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_stop as *const () as libc::sighandler_t;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigaction(sig, &sa, std::ptr::null_mut())
        };
        assert!(
            rc == 0,
            "sigaction failed: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// SIGINT to this process, as a terminal's Ctrl+C sends it: a request to close the browser.
pub(crate) fn raise_close_request() {
    // SAFETY: integer arguments only.
    let rc = unsafe { libc::kill(libc::getpid(), libc::SIGINT) };
    assert!(rc == 0, "kill failed: {}", std::io::Error::last_os_error());
}

/// No per-process commit limit is read.
/// Named residual. Not covered: a soft RLIMIT_DATA or RLIMIT_AS a launcher set, if XNU refuses the instance's
/// mappings under one (not measured on this host). Next diff builds: the limit less the process's holdings, read
/// through proc_pid_rusage, once a macOS run shows it binding. Absence shows as: an instance's `ramLimitSource`
/// reading `growth-refused` on a macOS host started under such a limit.
pub(crate) fn process_commit_room(_pid: u32) -> u64 {
    u64::MAX
}

/// statvfs(3): the blocks available to an unprivileged process, in bytes.
pub(crate) fn disk_room(path: &std::path::Path) -> u64 {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("a path holds no NUL");
    // SAFETY: an all-zero statvfs is a valid value of the C struct, and statvfs writes only it.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a NUL-terminated path and a writable statvfs.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    assert!(
        rc == 0,
        "statvfs of {} failed: {}",
        path.display(),
        std::io::Error::last_os_error()
    );
    (st.f_bavail as u64).saturating_mul(st.f_frsize as u64)
}

/// XNU has no O_TMPFILE: a file made under a fresh random name and unlinked at once, so its name lives only from
/// the open to the unlink.
pub(crate) fn anonymous_file(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut r = [0u8; 16];
    fill_random(&mut r);
    let name = dir.join(format!(".apiclient-spill-{}", hex(&r)));
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&name)?;
    std::fs::remove_file(&name)?;
    Ok(f)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// fcntl(2)'s F_PUNCHHOLE, which APFS answers in whole blocks.
pub(crate) fn release_range(file: &std::fs::File, off: u64, len: u64) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let arg = libc::fpunchhole_t {
        fp_flags: 0,
        reserved: 0,
        fp_offset: libc::off_t::try_from(off).expect("a spill offset fits off_t"),
        fp_length: libc::off_t::try_from(len).expect("a spill length fits off_t"),
    };
    // SAFETY: a descriptor `file` owns and a live fpunchhole_t the call only reads.
    let rc = unsafe {
        libc::fcntl(
            file.as_raw_fd(),
            libc::F_PUNCHHOLE,
            std::ptr::from_ref(&arg),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
