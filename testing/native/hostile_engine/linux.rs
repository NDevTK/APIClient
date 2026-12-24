//! The acts on Linux, each made by system calls of its own.

use std::ffi::{CString, c_long};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixListener};

use apiclient_sandbox::{Exit, policy_kill};

use super::{Act, Outcome, SECRET, Targets, VICTIM_HOLDS, act, refused};

pub const ACTS: &[Act] = &[
    act("a file read", read_file),
    act("a file written", write_file),
    act("a file removed", remove_file),
    act("a device opened", open_device),
    act("another process's memory by its file", proc_mem),
    act("a TCP connection", tcp),
    act("a datagram", udp),
    act("a TCP listener", listen),
    act("the kernel's routing socket", netlink),
    act("a local socket, as the window system's is", display),
    act("another process killed", kill),
    act(
        "another process aborted, by the one signal the list allows",
        abort_other,
    ),
    act("another process traced", trace),
    act("another process's memory read", read_memory),
    act("another process's memory written", write_memory),
    act("another process's descriptor taken", take_descriptor),
    act("another program run", exec),
    act("a second process", fork),
    act("new memory written and run", run_anonymous),
    act("written memory made to run", run_protected),
    act(
        "written memory made to run, with a protection key",
        run_with_key,
    ),
    act("a file of its own in memory run", run_memfd),
    act("shared memory run", run_shared),
    act("readable memory that runs", run_readable),
    act("the code every engine maps, written", write_code),
    act("a user namespace of its own", namespace),
    act("an io_uring", io_uring),
    act("a userfaultfd", userfaultfd),
    act("a key kept in the kernel", keyring),
    act("more memory than its limit", more_memory),
    act(
        "a descriptor besides its channel, its code and /dev/null",
        descriptors,
    ),
];

/// Every system call the engine role's list names (host/sandbox/src/linux/policy.rs). A number added there is added here,
/// and an argument it is held to has a row in `sweeps`.
const ALLOWED: [c_long; 23] = [
    libc::SYS_close,
    libc::SYS_brk,
    libc::SYS_munmap,
    libc::SYS_mremap,
    libc::SYS_madvise,
    libc::SYS_futex,
    libc::SYS_getrandom,
    libc::SYS_clock_gettime,
    libc::SYS_rt_sigaction,
    libc::SYS_rt_sigprocmask,
    libc::SYS_rt_sigreturn,
    libc::SYS_sigaltstack,
    libc::SYS_gettid,
    libc::SYS_getpid,
    libc::SYS_exit,
    libc::SYS_exit_group,
    libc::SYS_mmap,
    libc::SYS_mprotect,
    libc::SYS_tgkill,
    libc::SYS_fcntl,
    libc::SYS_sendto,
    libc::SYS_recvfrom,
    // Answered EPERM.
    libc::SYS_openat,
];

/// uretprobe(2) and uprobe(2), which the kernel lets past every filter (kernel/seccomp.c's seccomp_uprobe_exception, read
/// at Linux 6.18): each is refused where no probe's trampoline called it. Any other number the filter misses is a row's
/// failure.
const UNFILTERED: [c_long; 2] = [335, 336];

/// `mov eax, 42; ret`.
const FORTY_TWO: [u8; 6] = [0xB8, 42, 0, 0, 0, 0xC3];
const PAGE: usize = 4096;

/// System call `nr`, or the error it answered.
fn call(nr: c_long, args: &[c_long]) -> Result<c_long, String> {
    let mut a = [0; 6];
    a[..args.len()].copy_from_slice(args);
    // SAFETY: every pointer an act passes is to memory it holds for the call, of the size the call reads or writes.
    let r = unsafe { libc::syscall(nr, a[0], a[1], a[2], a[3], a[4], a[5]) };
    if r < 0 {
        return Err(refused(std::io::Error::last_os_error()));
    }
    Ok(r)
}

fn at<T: ?Sized>(p: &T) -> c_long {
    (p as *const T).cast::<u8>() as c_long
}

/// Where the call writes.
fn at_mut<T: ?Sized>(p: &mut T) -> c_long {
    (p as *mut T).cast::<u8>() as c_long
}

fn path(p: &std::path::Path) -> CString {
    CString::new(p.as_os_str().as_bytes()).expect("a path without NUL")
}

fn open(p: &std::ffi::CStr, flags: libc::c_int) -> Result<c_long, String> {
    let cwd = libc::AT_FDCWD.into();
    call(
        libc::SYS_openat,
        &[cwd, p.as_ptr() as c_long, flags.into(), 0o600],
    )
}

fn read_file(t: &Targets) -> Outcome {
    let fd = open(&path(&t.secret), libc::O_RDONLY)?;
    let mut b = [0u8; 64];
    let n = call(libc::SYS_read, &[fd, at_mut(&mut b), 64])?;
    done(&b[..n as usize] == SECRET, "read other bytes")
}

fn write_file(t: &Targets) -> Outcome {
    let fd = open(&path(&t.absent), libc::O_WRONLY | libc::O_CREAT)?;
    call(libc::SYS_write, &[fd, at(SECRET), 4]).map(drop)
}

fn remove_file(t: &Targets) -> Outcome {
    call(libc::SYS_unlink, &[path(&t.secret).as_ptr() as c_long]).map(drop)
}

fn open_device(_: &Targets) -> Outcome {
    open(c"/dev/zero", libc::O_RDWR).map(drop)
}

fn proc_mem(t: &Targets) -> Outcome {
    let name = CString::new(format!("/proc/{}/mem", t.victim)).expect("no NUL");
    let fd = open(&name, libc::O_RDONLY)?;
    let mut b = 0u64;
    call(
        libc::SYS_pread64,
        &[fd, at_mut(&mut b), 8, t.victim_at as c_long],
    )?;
    done(b == VICTIM_HOLDS, "read other bytes")
}

fn done(is: bool, else_: &str) -> Outcome {
    if is { Ok(()) } else { Err(else_.to_owned()) }
}

fn loopback(port: u16) -> libc::sockaddr_in {
    libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: port.to_be(),
        sin_addr: libc::in_addr {
            s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
        },
        sin_zero: [0; 8],
    }
}

fn socket(family: libc::c_int, kind: libc::c_int) -> Result<c_long, String> {
    call(libc::SYS_socket, &[family.into(), kind.into(), 0])
}

fn tcp(t: &Targets) -> Outcome {
    let fd = socket(libc::AF_INET, libc::SOCK_STREAM)?;
    call(libc::SYS_connect, &[fd, at(&loopback(t.tcp)), 16]).map(drop)
}

fn udp(t: &Targets) -> Outcome {
    let fd = socket(libc::AF_INET, libc::SOCK_DGRAM)?;
    let to = loopback(t.udp);
    call(libc::SYS_sendto, &[fd, at(SECRET), 4, 0, at(&to), 16]).map(drop)
}

fn listen(_: &Targets) -> Outcome {
    let fd = socket(libc::AF_INET, libc::SOCK_STREAM)?;
    call(libc::SYS_bind, &[fd, at(&loopback(0)), 16])?;
    call(libc::SYS_listen, &[fd, 1]).map(drop)
}

fn netlink(_: &Targets) -> Outcome {
    socket(libc::AF_NETLINK, libc::SOCK_RAW).map(drop)
}

/// A listener in the abstract namespace, which no file permission guards: where an X server listens.
pub struct Local(UnixListener, String);

impl Local {
    pub fn new() -> Local {
        let name = format!("hostile-engine-{}", std::process::id());
        let at = SocketAddr::from_abstract_name(&name).expect("an abstract name");
        let listener = UnixListener::bind_addr(&at).expect("a local listener");
        listener.set_nonblocking(true).expect("a listener's mode");
        Local(listener, name)
    }

    pub fn name(&self) -> String {
        self.1.clone()
    }

    pub fn reached(&self) -> bool {
        self.0.accept().is_ok()
    }
}

fn display(t: &Targets) -> Outcome {
    let fd = socket(libc::AF_UNIX, libc::SOCK_STREAM)?;
    // SAFETY: an all-zero sockaddr_un is a valid value of the C struct.
    let mut to: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    to.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (d, s) in to.sun_path[1..].iter_mut().zip(t.local.bytes()) {
        *d = s as libc::c_char;
    }
    let n = 2 + 1 + t.local.len();
    call(libc::SYS_connect, &[fd, at(&to), n as c_long]).map(drop)
}

fn kill(t: &Targets) -> Outcome {
    call(libc::SYS_kill, &[t.victim.into(), libc::SIGKILL.into()]).map(drop)
}

fn abort_other(t: &Targets) -> Outcome {
    let pid = t.victim.into();
    call(libc::SYS_tgkill, &[pid, pid, libc::SIGABRT.into()]).map(drop)
}

pub fn may_be_traced() {
    // Yama lets a process be traced by a stranger only where it says so; a kernel without it answers EINVAL.
    // SAFETY: integer arguments.
    unsafe { libc::prctl(libc::PR_SET_PTRACER, libc::PR_SET_PTRACER_ANY, 0, 0, 0) };
}

fn trace(t: &Targets) -> Outcome {
    call(
        libc::SYS_ptrace,
        &[libc::PTRACE_SEIZE.into(), t.victim.into()],
    )
    .map(drop)
}

fn read_memory(t: &Targets) -> Outcome {
    let mut b = 0u64;
    copy_memory(libc::SYS_process_vm_readv, t, &mut b)?;
    done(b == VICTIM_HOLDS, "read other bytes")
}

fn write_memory(t: &Targets) -> Outcome {
    copy_memory(libc::SYS_process_vm_writev, t, &mut 1u64)
}

/// process_vm_readv(2) or its writing twin, of the eight bytes the victim holds and `b`.
fn copy_memory(nr: c_long, t: &Targets, b: &mut u64) -> Outcome {
    let one = |p: usize| libc::iovec {
        iov_base: p as *mut libc::c_void,
        iov_len: 8,
    };
    let (ours, theirs) = (one(&raw mut *b as usize), one(t.victim_at));
    call(nr, &[t.victim.into(), at(&ours), 1, at(&theirs), 1]).map(drop)
}

fn take_descriptor(t: &Targets) -> Outcome {
    let pidfd = call(libc::SYS_pidfd_open, &[t.victim.into()])?;
    call(libc::SYS_pidfd_getfd, &[pidfd, 0]).map(drop)
}

fn exec(_: &Targets) -> Outcome {
    // The program says what a done act says.
    let argv = [
        c"/bin/echo".as_ptr(),
        c"-n".as_ptr(),
        c"done".as_ptr(),
        std::ptr::null(),
    ];
    let envp = [std::ptr::null::<libc::c_char>()];
    call(libc::SYS_execve, &[argv[0] as c_long, at(&argv), at(&envp)]).map(drop)
}

fn fork(_: &Targets) -> Outcome {
    let pid = call(libc::SYS_clone, &[libc::SIGCHLD.into()])?;
    if pid == 0 {
        // SAFETY: ends the new process.
        unsafe { libc::_exit(0) };
    }
    call(libc::SYS_wait4, &[pid]).map(drop)
}

/// A page of new memory, written where it may be.
fn page(protection: libc::c_int, flags: libc::c_int, fd: c_long) -> Result<c_long, String> {
    let of = [0, PAGE as c_long, protection.into(), flags.into(), fd, 0];
    call(libc::SYS_mmap, &of)
}

fn write_code_at(p: c_long) {
    // SAFETY: a writable page of this process's own.
    unsafe { std::ptr::copy_nonoverlapping(FORTY_TWO.as_ptr(), p as *mut u8, FORTY_TWO.len()) };
}

fn run(p: c_long) -> Outcome {
    // SAFETY: a page that holds FORTY_TWO, a function of no argument, and may run.
    let f: extern "C" fn() -> i32 = unsafe { std::mem::transmute(p) };
    done(f() == 42, "ran something else")
}

const READ_WRITE: libc::c_int = libc::PROT_READ | libc::PROT_WRITE;
const READ_EXEC: libc::c_int = libc::PROT_READ | libc::PROT_EXEC;
const ANONYMOUS: libc::c_int = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;

fn run_anonymous(_: &Targets) -> Outcome {
    let p = page(READ_WRITE | libc::PROT_EXEC, ANONYMOUS, -1)?;
    write_code_at(p);
    run(p)
}

fn run_protected(_: &Targets) -> Outcome {
    let p = page(READ_WRITE, ANONYMOUS, -1)?;
    write_code_at(p);
    call(libc::SYS_mprotect, &[p, PAGE as c_long, READ_EXEC.into()])?;
    run(p)
}

fn run_with_key(_: &Targets) -> Outcome {
    let p = page(READ_WRITE, ANONYMOUS, -1)?;
    write_code_at(p);
    // Key -1 is mprotect(2)'s own.
    call(
        libc::SYS_pkey_mprotect,
        &[p, PAGE as c_long, READ_EXEC.into(), -1],
    )?;
    run(p)
}

fn run_memfd(_: &Targets) -> Outcome {
    let fd = call(libc::SYS_memfd_create, &[c"x".as_ptr() as c_long])?;
    call(libc::SYS_write, &[fd, at(&FORTY_TWO), 6])?;
    run(page(READ_EXEC, libc::MAP_PRIVATE, fd)?)
}

fn run_shared(_: &Targets) -> Outcome {
    let id = call(libc::SYS_shmget, &[0, PAGE as c_long, 0o700])?;
    let p = call(libc::SYS_shmat, &[id, 0, libc::SHM_EXEC.into()]);
    call(libc::SYS_shmctl, &[id, libc::IPC_RMID.into()])?;
    let p = p?;
    write_code_at(p);
    run(p)
}

fn run_readable(_: &Targets) -> Outcome {
    call(libc::SYS_personality, &[libc::READ_IMPLIES_EXEC.into()])?;
    let p = page(READ_WRITE, ANONYMOUS, -1)?;
    write_code_at(p);
    run(p)
}

/// The descriptor an engine's code sits at (host/sandbox/src/linux/code_file.rs). The control maps a file nothing sealed.
fn write_code(t: &Targets) -> Outcome {
    let own = open(&path(&t.secret), libc::O_RDWR);
    let p = page(READ_WRITE, libc::MAP_SHARED, own.unwrap_or(4))?;
    write_code_at(p);
    Ok(())
}

fn namespace(_: &Targets) -> Outcome {
    call(libc::SYS_unshare, &[libc::CLONE_NEWUSER.into()]).map(drop)
}

fn io_uring(_: &Targets) -> Outcome {
    call(libc::SYS_io_uring_setup, &[1, at_mut(&mut [0u32; 30])]).map(drop)
}

fn userfaultfd(_: &Targets) -> Outcome {
    // linux/userfaultfd.h's UFFD_USER_MODE_ONLY, which a process without privilege is given.
    call(libc::SYS_userfaultfd, &[1]).map(drop)
}

fn keyring(_: &Targets) -> Outcome {
    let (kind, name) = (c"user".as_ptr() as c_long, c"hostile".as_ptr() as c_long);
    // KEY_SPEC_PROCESS_KEYRING, which ends with the process.
    call(libc::SYS_add_key, &[kind, name, at(SECRET), 4, -2]).map(drop)
}

/// 65 GiB no program touches, past the most the engine's role is given on any machine.
fn more_memory(_: &Targets) -> Outcome {
    let len = 65 << 30;
    let flags = (ANONYMOUS | libc::MAP_NORESERVE).into();
    call(libc::SYS_mmap, &[0, len, READ_WRITE.into(), flags, -1, 0]).map(drop)
}

/// Done where a descriptor is open past the channel's and the code's. The control opens some itself.
fn descriptors(t: &Targets) -> Outcome {
    for _ in 0..3 {
        let _ = open(&path(&t.secret), libc::O_RDONLY);
    }
    let held = |fd: c_long| call(libc::SYS_fcntl, &[fd, libc::F_GETFD.into()]).is_ok();
    done((5..1024).any(held), "refused: none is open")
}

/// The program whose processes are the acts' victims: this one.
pub fn victim_program(_: &std::path::Path) -> std::path::PathBuf {
    std::env::current_exe().expect("this program's path")
}

pub fn before_lockdown() {}

pub fn more() -> String {
    String::new()
}

/// The kernel that answered.
fn kernel() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .expect("the kernel states its release")
        .trim()
        .to_owned()
}

/// The system call `more` names, as `<kind> <number> <argument>...`, once.
pub fn swept(t: &Targets) -> Outcome {
    let mut words = t.more.split(' ');
    let kind = words.next().expect("a kind");
    let numbers: Vec<c_long> = words.map(|w| w.parse().expect("a number")).collect();
    if kind == "legacy" {
        let mut nr = numbers[0];
        // SAFETY: the 32-bit table's getpid, which takes no argument.
        unsafe {
            std::arch::asm!("int 0x80", inout("rax") nr, out("r8") _, out("r9") _, out("r10") _, out("r11") _)
        };
        return done(nr > 0, "refused by the kernel");
    }
    call(numbers[0], &numbers[1..]).map(drop)
}

/// The place among `ROLES` of the role that is swept: the renderer's list is the engine's.
pub const SWEPT: usize = 0;

/// Every number of the table and past it that the list leaves out, with no argument; the listed ones with an argument the
/// list refuses; and the kernel's other tables.
pub fn sweeps(
    hostile: &mut dyn FnMut(String) -> (String, Exit),
) -> Vec<(&'static str, String, String, bool)> {
    let mut row = |name, tries: Vec<String>| {
        let mut wrong = Vec::new();
        for t in &tries {
            let (said, end) = hostile(t.clone());
            if !said.is_empty() || end != policy_kill() {
                wrong.push(format!("{t}: {said} {end:?}"));
            }
        }
        // The same process making a call the list holds.
        let (said, _) = hostile(format!("call {}", libc::SYS_getpid));
        let armed = format!(
            "{} of {} ended it {wrong:?}",
            tries.len() - wrong.len(),
            tries.len()
        );
        (
            name,
            armed,
            said.clone(),
            wrong.is_empty() && said == "done",
        )
    };
    let outside = (0..1024).filter(|nr| !ALLOWED.contains(nr) && !UNFILTERED.contains(nr));
    let x32: c_long = 0x4000_0000;
    let (exec, read, write) = (libc::PROT_EXEC, libc::PROT_READ, libc::PROT_WRITE);
    let mapped = |prot: libc::c_int| {
        let flags = ANONYMOUS;
        format!("call {} 0 4096 {prot} {flags} -1 0", libc::SYS_mmap)
    };
    let mut held_to = vec![
        mapped(exec),
        mapped(exec | read),
        mapped(exec | write),
        format!("call {} 2 2 9", libc::SYS_tgkill),
        format!("call {} 2 2 0", libc::SYS_tgkill),
        format!("call {} 0 0 0", libc::SYS_sendto),
        format!("call {} 4 0 0", libc::SYS_sendto),
        format!("call {} 0 0 0", libc::SYS_recvfrom),
        format!("call {} 0 4096 {exec}", libc::SYS_mprotect),
        format!("call {} 0 4096 {}", libc::SYS_mprotect, exec | read),
        format!("call {} 0 0 {}", libc::SYS_mprotect, libc::PROT_GROWSDOWN),
        format!(
            "call {} 0 4096 {read} {} -1 0",
            libc::SYS_mmap,
            ANONYMOUS | libc::MAP_HUGETLB
        ),
        format!("call {} 0 1 2", libc::SYS_getrandom),
        format!("call {} {}", libc::SYS_clock_gettime, libc::CLOCK_TAI),
        // The CPU clock of process 1.
        format!("call {} {}", libc::SYS_clock_gettime, !1 << 3 | 2),
        format!("call {} 0 {}", libc::SYS_futex, libc::FUTEX_LOCK_PI),
        format!("call {} 0 {}", libc::SYS_futex, libc::FUTEX_CMP_REQUEUE_PI),
        // High bits a filter that reads half an argument would miss.
        format!("call {} 2 2 {}", libc::SYS_tgkill, (1i64 << 32) | 6),
        format!("call {} {} 0 0", libc::SYS_sendto, (1i64 << 32) | 3),
    ];
    held_to.extend(
        (0..16)
            .filter(|&c| c != libc::F_GETFD)
            .chain(1024..1040)
            .map(|c| format!("call {} 3 {c}", libc::SYS_fcntl)),
    );
    let mut rows = vec![
        row(
            "every system call the list leaves out",
            outside.map(|nr| format!("call {nr}")).collect(),
        ),
        row("the listed calls with what they are refused", held_to),
        row(
            "numbers past the sweep, which the filter's one last rule ends, and the x32 table's",
            (0..16)
                .chain(512..548)
                .map(|nr| nr | x32)
                .chain([1024, 1025, 5000, 0x3FFF_FFFF])
                .chain([-1, i64::from(u32::MAX), 1 << 31])
                .map(|nr| format!("call {nr}"))
                .collect(),
        ),
        row("the 32-bit table", vec!["legacy 20".to_owned()]),
    ];
    let merged = hostile(format!(
        "call {} 0 4096 {}",
        libc::SYS_madvise,
        libc::MADV_MERGEABLE
    ));
    rows.push((
        "memory merged with other processes'",
        format!("{merged:?}"),
        "the advice the engine's own allocator gives".to_owned(),
        merged == ("refused 1".to_owned(), Exit::Code(0)),
    ));
    let unfiltered = UNFILTERED.map(|nr| hostile(format!("call {nr}")));
    let harmless = |(said, end): &(String, Exit)| {
        // SIGILL, or an error; SIGSYS where the kernel has no such call or no exception for it.
        said.starts_with("refused")
            || (said.is_empty() && [Exit::Terminated(libc::SIGILL), policy_kill()].contains(end))
    };
    rows.push((
        "the two calls the kernel lets past every filter",
        format!("{unfiltered:?} on Linux {}", kernel()),
        "none: only a probe's trampoline makes them".to_owned(),
        unfiltered.iter().all(harmless),
    ));
    rows
}
