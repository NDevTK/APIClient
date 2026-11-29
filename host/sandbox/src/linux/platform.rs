//! The Linux arms of crate::platform.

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

/// getrandom(2) from the urandom source, which blocks only until the pool is first initialized.
pub(crate) fn fill_random(out: &mut [u8]) {
    let mut got = 0;
    while got < out.len() {
        let rest = &mut out[got..];
        // SAFETY: `rest` is a valid, writable region of `rest.len()` bytes for the call's duration.
        let k = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
        if k > 0 {
            got += k as usize;
            continue;
        }
        let err = std::io::Error::last_os_error();
        assert!(
            err.kind() == std::io::ErrorKind::Interrupted,
            "the OS refused randomness: {err}"
        );
    }
}

/// `<pid>@<boot id's first 8 hex>.<start time>`, the start time being field 22 of /proc/self/stat.
pub(crate) fn owner_token() -> String {
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_else(|e| panic!("the boot id is unreadable: {e}"));
    let boot: String = boot.trim().replace('-', "").chars().take(8).collect();
    let stat = std::fs::read_to_string("/proc/self/stat")
        .unwrap_or_else(|e| panic!("/proc/self/stat is unreadable: {e}"));
    let after = &stat[stat
        .rfind(')')
        .expect("a stat line names its command in parentheses")
        + 2..];
    let start = after
        .split(' ')
        .nth(19)
        .expect("/proc/self/stat has field 22");
    assert!(
        boot.len() == 8 && start.bytes().all(|b| b.is_ascii_digit()),
        "the owner token's parts read {boot:?} and {start:?}"
    );
    format!("{}@{boot}.{start}", std::process::id())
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
