//! The Linux arms of crate::platform.

pub(crate) use crate::unix_console::{is_heard, leaves_console, meets_console, says_to};
pub(crate) use crate::unix_time_zone::time_zone;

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

/// sched(7): in turn before all that are not so, which RLIMIT_RTPRIO has to allow, or by a nice value, for which there is RLIMIT_NICE. What it starts is as others are.
pub(crate) fn goes_first() {
    const FIRST: libc::c_int = 8;
    const NICE: libc::c_int = -10;
    // SAFETY: all of it is plain numbers, of which zeros are some.
    let mut turn: libc::sched_param = unsafe { std::mem::zeroed() };
    turn.sched_priority = FIRST;
    // SAFETY: it is this thread, by the number 0, and `turn` is read before the call returns.
    let is = |policy: libc::c_int, turn: &libc::sched_param| unsafe {
        libc::sched_setscheduler(0, policy | libc::SCHED_RESET_ON_FORK, turn) == 0
    };
    if !is(libc::SCHED_RR, &turn) {
        turn.sched_priority = 0;
        is(libc::SCHED_OTHER, &turn);
        // SAFETY: Linux has a nice value for each thread, and 0 is this one.
        unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, NICE) };
    }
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

/// The first unsigned number in `path`, or None when the file is absent or states none (cgroup v2's "max").
fn read_u64(path: &str) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    let digits: String = text
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// A memory.stat key's value, 0 where the hierarchy keeps no such count.
fn stat_key(stat: &str, key: &str) -> u64 {
    stat.lines()
        .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(' ')))
        .map_or(0, |v| v.trim().parse().unwrap_or(0))
}

/// Every memory cgroup level this process sits under, deepest first, with whether it is cgroup v2.
fn cgroup_levels() -> Vec<(String, bool)> {
    let Ok(text) = std::fs::read_to_string("/proc/self/cgroup") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let mut f = line.splitn(3, ':');
        let (_, controllers, path) = match (f.next(), f.next(), f.next()) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => continue,
        };
        let (root, v2) = if controllers.is_empty() {
            ("/sys/fs/cgroup", true)
        } else if controllers.split(',').any(|c| c == "memory") {
            ("/sys/fs/cgroup/memory", false)
        } else {
            continue;
        };
        let mut p = path.trim_end_matches('/').to_owned();
        loop {
            out.push((format!("{root}{p}"), v2));
            match p.rfind('/') {
                Some(i) => p.truncate(i),
                None => break,
            }
        }
    }
    out
}

/// The machine's memory in bytes.
pub(crate) fn machine_memory() -> u64 {
    // SAFETY: an all-zero sysinfo is a valid value of the C struct.
    let mut machine: libc::sysinfo = unsafe { std::mem::zeroed() };
    // SAFETY: a writable struct.
    let r = unsafe { libc::sysinfo(&mut machine) };
    assert!(
        r == 0,
        "sysinfo failed: {}",
        std::io::Error::last_os_error()
    );
    machine.totalram * u64::from(machine.mem_unit)
}

/// statvfs(3) of a directory: all blocks, and those that are free for who is not root.
pub(crate) fn disk(dir: &std::path::Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;

    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes())?;
    // SAFETY: a zeroed statvfs is one, the path ends with a zero, and the call writes the struct alone.
    let (rc, of) = unsafe {
        let mut of: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(dir.as_ptr(), &mut of), of)
    };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let block = of.f_frsize;
    Ok((of.f_blocks * block, of.f_bavail * block))
}

/// The bytes the system could still commit to this host's processes: the least of the kernel's MemAvailable
/// and every memory cgroup level's headroom, where a level's headroom is ram_limit.c's rl_cgroup_headroom
/// (its limit less its usage, less the file cache reclaim would take first, the shared, dirty and writeback
/// pages of which it cannot).
pub(crate) fn commit_room() -> u64 {
    let meminfo = std::fs::read_to_string("/proc/meminfo")
        .unwrap_or_else(|e| panic!("/proc/meminfo is unreadable: {e}"));
    let available = meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemAvailable:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        .expect("/proc/meminfo states MemAvailable in kB")
        * 1024;
    let mut room = available;
    for (dir, v2) in cgroup_levels() {
        let (limit_file, usage_file) = if v2 {
            ("memory.max", "memory.current")
        } else {
            ("memory.limit_in_bytes", "memory.usage_in_bytes")
        };
        let Some(limit) = read_u64(&format!("{dir}/{limit_file}")) else {
            continue;
        };
        let usage = read_u64(&format!("{dir}/{usage_file}"))
            .unwrap_or_else(|| panic!("the memory cgroup {dir} states a limit and no usage"));
        let stat = std::fs::read_to_string(format!("{dir}/memory.stat")).unwrap_or_default();
        let (cache, kept) = if v2 {
            (
                stat_key(&stat, "file"),
                stat_key(&stat, "shmem")
                    + stat_key(&stat, "file_dirty")
                    + stat_key(&stat, "file_writeback"),
            )
        } else {
            (
                stat_key(&stat, "total_cache"),
                stat_key(&stat, "total_shmem")
                    + stat_key(&stat, "total_dirty")
                    + stat_key(&stat, "total_writeback"),
            )
        };
        let charged = usage.saturating_sub(cache.saturating_sub(kept));
        room = room.min(limit.saturating_sub(charged));
    }
    room
}

/// The stop request's eventfd(2), which every pump's epoll set watches edge-triggered: each write wakes each
/// pump once, and since nothing reads it a pump made after a request is woken by it at once.
static STOP_EVENT: std::sync::OnceLock<std::os::fd::OwnedFd> = std::sync::OnceLock::new();
/// Its descriptor for the signal handler, which may not touch the OnceLock; -1 until it exists.
static STOP_EVENT_FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// The stop request's eventfd, made on first use.
pub(crate) fn stop_event() -> std::os::fd::RawFd {
    use std::os::fd::{AsRawFd, FromRawFd};
    STOP_EVENT
        .get_or_init(|| {
            // SAFETY: integer arguments only.
            let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
            assert!(
                fd >= 0,
                "eventfd failed: {}",
                std::io::Error::last_os_error()
            );
            STOP_EVENT_FD.store(fd, std::sync::atomic::Ordering::SeqCst);
            // SAFETY: a new descriptor the process keeps for its lifetime.
            unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) }
        })
        .as_raw_fd()
}

extern "C" fn on_stop(sig: libc::c_int) {
    if sig == libc::SIGTERM {
        crate::platform::SESSION_END.store(true, std::sync::atomic::Ordering::Relaxed);
    } else {
        crate::platform::CLOSE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let fd = STOP_EVENT_FD.load(std::sync::atomic::Ordering::SeqCst);
    if fd >= 0 {
        let one: u64 = 1;
        // SAFETY: write(2) and errno's location are async-signal-safe; errno is restored for the code the
        // signal interrupted. A full counter (EAGAIN) still leaves the descriptor readable, so nothing is lost.
        unsafe {
            let errno = *libc::__errno_location();
            libc::write(fd, (&one as *const u64).cast(), 8);
            *libc::__errno_location() = errno;
        }
    }
}

/// `XDG_DOWNLOAD_DIR` of xdg-user-dirs' `user-dirs.dirs`, as base::nix::GetXDGUserDirectory reads it, or `Downloads` at home.
pub(crate) fn downloads() -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").filter(|home| !home.is_empty())?);
    let settings = std::env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty());
    let settings = settings.map_or_else(|| home.join(".config"), std::path::PathBuf::from);
    let stated = std::fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default();
    let stated = stated.lines().find_map(|line| {
        let value = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=")?;
        value.strip_prefix('"')?.strip_suffix('"')
    });
    Some(
        match stated.map(|value| (value.strip_prefix("$HOME/"), value)) {
            Some((Some(inside), _)) => home.join(inside),
            Some((None, whole)) if whole.starts_with('/') => whole.into(),
            _ => home.join("Downloads"),
        },
    )
}

/// SIGTERM ends the session, SIGINT and SIGHUP count a close request, and each wakes the pumps; the handler writes
/// one lock-free atomic and the eventfd, all async-signal-safe.
pub(crate) fn arm_stop_request() {
    stop_event();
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

/// Whether these pages are left out of a core dump: madvise(2), MADV_DONTDUMP. A kernel that has no such thing has them in it.
pub(crate) fn leaves_out(pages: *mut std::ffi::c_void, length: usize, is_out: bool) {
    let advice = if is_out {
        libc::MADV_DONTDUMP
    } else {
        libc::MADV_DODUMP
    };
    // SAFETY: whole pages of the caller's, whose contents the call leaves as they are.
    unsafe { libc::madvise(pages, length, advice) };
}
