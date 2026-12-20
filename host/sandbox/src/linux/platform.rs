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

/// Every memory cgroup level this process sits under, deepest first, with whether it is cgroup v2: the walk
/// engine/host/solver/ram_limit.c's rl_levels_read makes.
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

/// The bytes process `pid` may still commit under its own soft RLIMIT_DATA, which the kernel checks against the
/// process's private writable mappings (may_expand_vm over mm->data_vm, which /proc/<pid>/status states as
/// VmData), so a wasm instance's linear memory, its runtime's GC heap and the process's own allocator share it.
/// u64::MAX where no such limit binds: the limit is unlimited, or the process has ended (its /proc entry gone).
pub(crate) fn process_commit_room(pid: u32) -> u64 {
    let read = |file: &str| match std::fs::read_to_string(format!("/proc/{pid}/{file}")) {
        Ok(text) => Some(text),
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                || e.raw_os_error() == Some(libc::ESRCH) =>
        {
            None
        }
        Err(e) => panic!("/proc/{pid}/{file} is unreadable: {e}"),
    };
    let (Some(limits), Some(status)) = (read("limits"), read("status")) else {
        return u64::MAX;
    };
    let soft = limits
        .lines()
        .find_map(|l| l.strip_prefix("Max data size"))
        .and_then(|r| r.split_whitespace().next())
        .unwrap_or_else(|| panic!("/proc/{pid}/limits states no soft `Max data size`"));
    if soft == "unlimited" {
        return u64::MAX;
    }
    let soft: u64 = soft
        .parse()
        .unwrap_or_else(|_| panic!("/proc/{pid}/limits states `Max data size` as {soft:?}"));
    let data = status
        .lines()
        .find_map(|l| l.strip_prefix("VmData:"))
        .and_then(|v| v.trim().strip_suffix("kB"))
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or_else(|| panic!("/proc/{pid}/status states no VmData in kB"));
    soft.saturating_sub(data * 1024)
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

/// open(2) with O_TMPFILE: an inode that never has a name, so there is no instant at which a killed process
/// leaves one behind.
pub(crate) fn anonymous_file(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_TMPFILE)
        .mode(0o600)
        .open(dir)
}

/// fallocate(2) punching a hole, keeping the size.
pub(crate) fn release_range(file: &std::fs::File, off: u64, len: u64) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let (off, len) = (
        libc::off_t::try_from(off).expect("a spill offset fits off_t"),
        libc::off_t::try_from(len).expect("a spill length fits off_t"),
    );
    // SAFETY: a descriptor `file` owns, and integer arguments.
    let rc = unsafe {
        libc::fallocate(
            file.as_raw_fd(),
            libc::FALLOC_FL_PUNCH_HOLE | libc::FALLOC_FL_KEEP_SIZE,
            off,
            len,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::process_commit_room;
    use std::os::unix::process::CommandExt;

    /// A child started under a soft RLIMIT_DATA of `limit` bytes (None: unlimited), holding its stdin open.
    fn child_under(limit: Option<u64>) -> std::process::Child {
        let mut c = std::process::Command::new("cat");
        c.stdin(std::process::Stdio::piped());
        if let Some(bytes) = limit {
            // SAFETY: setrlimit is async-signal-safe and touches nothing the fork shares.
            unsafe {
                c.pre_exec(move || {
                    let r = libc::rlimit {
                        rlim_cur: bytes,
                        rlim_max: libc::RLIM_INFINITY,
                    };
                    if libc::setrlimit(libc::RLIMIT_DATA, &r) == 0 {
                        Ok(())
                    } else {
                        Err(std::io::Error::last_os_error())
                    }
                });
            }
        }
        c.spawn().expect("cat starts")
    }

    /// The room is the soft limit less what the process holds, and no limit or an ended process binds nothing.
    #[test]
    fn process_room_is_the_soft_data_limit_less_its_holdings() {
        const LIMIT: u64 = 256 << 20;
        let mut bound = child_under(Some(LIMIT));
        let mut free = child_under(None);
        let room = process_commit_room(bound.id());
        assert!(
            room > 0 && room < LIMIT,
            "a process under a {LIMIT}-byte data limit has {room} bytes of room"
        );
        assert_eq!(process_commit_room(free.id()), u64::MAX);
        for c in [&mut bound, &mut free] {
            drop(c.stdin.take());
            c.wait().expect("cat ends");
        }
        assert_eq!(process_commit_room(bound.id()), u64::MAX);
    }
}
