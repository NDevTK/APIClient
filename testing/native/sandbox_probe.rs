//! What this kernel lets host/sandbox build, one row per layer. Each row runs an armed case, which the layer
//! must refuse, beside a control, the same act with the layer not engaged (or with an invented target the
//! layer does not name), which must succeed; a row whose two cases agree is a probe that measured nothing.
//!
//!   cargo run --profile host-dev -p apiclient-sandbox --example sandbox_probe
//!
//! Prints `<layer>\t<armed outcome>\t<control outcome>\t<verdict>` per row and exits 1 if any row is not
//! `holds`. The namespace rows spawn this binary through `Sandboxed::spawn`, as the zone spawns a process.

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

use apiclient_sandbox::{
    Exit, Filter, Grants, Sandboxed, Spec, enter_reaper_if_requested, landlock, lockdown,
};

/// How a forked case ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Exit(i32),
    Signal(i32),
}

/// Runs `f` in a forked child (this binary is single-threaded at each call) and answers how it ended.
fn forked(f: impl FnOnce() -> i32) -> End {
    // SAFETY: the process is single-threaded here; the child runs `f` and exits.
    let pid = unsafe { libc::fork() };
    assert!(pid >= 0, "fork failed");
    if pid == 0 {
        let code = f();
        // SAFETY: ends the child without running the parent's exit handlers.
        unsafe { libc::_exit(code) };
    }
    let mut st = 0;
    // SAFETY: `st` is writable and `pid` this process's child.
    let r = unsafe { libc::waitpid(pid, &mut st, 0) };
    assert!(r == pid, "waitpid failed");
    if libc::WIFSIGNALED(st) {
        End::Signal(libc::WTERMSIG(st))
    } else {
        End::Exit(libc::WEXITSTATUS(st))
    }
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// 0 where `open` of `p` succeeds, else its errno.
fn open_errno(p: &Path) -> i32 {
    match std::fs::File::open(p) {
        Ok(_) => 0,
        Err(e) => e.raw_os_error().unwrap_or(-1),
    }
}

struct Row {
    layer: &'static str,
    armed: String,
    control: String,
    holds: bool,
}

fn row(
    layer: &'static str,
    armed: impl std::fmt::Debug,
    control: impl std::fmt::Debug,
    holds: bool,
) -> Row {
    Row {
        layer,
        armed: format!("{armed:?}"),
        control: format!("{control:?}"),
        holds,
    }
}

const NOT_PRIVS: Grants<'static> = Grants {
    read: &[],
    tcp_connect: false,
};

fn probe_no_new_privs() -> Row {
    // SAFETY: integer arguments only.
    let get = || unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) };
    let armed = forked(|| {
        apiclient_sandbox::no_new_privs();
        get()
    });
    let control = forked(get);
    row(
        "no_new_privs",
        &armed,
        &control,
        armed == End::Exit(1) && control == End::Exit(0),
    )
}

fn probe_seccomp() -> Row {
    let mut kill_getppid = Filter::new();
    kill_getppid
        .allow(libc::SYS_exit_group)
        .allow(libc::SYS_exit);
    // An allowlist without getppid: the armed case calls it and must die by SIGSYS.
    let armed = forked(|| {
        kill_getppid.install();
        // SAFETY: getppid takes no argument.
        unsafe { libc::syscall(libc::SYS_getppid) };
        0
    });
    // The same allowlist with getppid added: the call returns and the case exits 0.
    let mut with_getppid = Filter::new();
    with_getppid
        .allow(libc::SYS_exit_group)
        .allow(libc::SYS_exit)
        .allow(libc::SYS_getppid);
    let control = forked(|| {
        with_getppid.install();
        // SAFETY: as above.
        unsafe { libc::syscall(libc::SYS_getppid) };
        0
    });
    row(
        "seccomp-bpf allowlist",
        &armed,
        &control,
        armed == End::Signal(libc::SIGSYS) && control == End::Exit(0),
    )
}

fn probe_seccomp_args() -> Row {
    // A rule on an argument: getpriority(PRIO_PROCESS, 0) allowed, any other `which` killed.
    let mut f = Filter::new();
    f.allow(libc::SYS_exit_group).allow_if(
        libc::SYS_getpriority,
        &[apiclient_sandbox::ArgMask::eq(0, libc::PRIO_PROCESS as u64)],
    );
    let armed = forked(|| {
        f.install();
        // SAFETY: integer arguments.
        unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_USER, 0) };
        0
    });
    let control = forked(|| {
        f.install();
        // SAFETY: as above.
        unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_PROCESS, 0) };
        0
    });
    row(
        "seccomp-bpf argument rule",
        &armed,
        &control,
        armed == End::Signal(libc::SIGSYS) && control == End::Exit(0),
    )
}

fn probe_landlock_fs(file: &Path) -> Row {
    let armed = forked(|| {
        landlock::restrict(&NOT_PRIVS);
        open_errno(file)
    });
    let control = forked(|| {
        landlock::restrict(&Grants {
            read: &[file],
            tcp_connect: false,
        });
        open_errno(file)
    });
    row(
        "landlock filesystem",
        &armed,
        &control,
        armed == End::Exit(libc::EACCES) && control == End::Exit(0),
    )
}

fn probe_landlock_tcp() -> Row {
    let l = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let at = l.local_addr().expect("its address");
    let connect = || match TcpStream::connect(at) {
        Ok(_) => 0,
        Err(e) => e.raw_os_error().unwrap_or(-1),
    };
    let armed = forked(|| {
        landlock::restrict(&NOT_PRIVS);
        connect()
    });
    let control = forked(|| {
        landlock::restrict(&Grants {
            read: &[],
            tcp_connect: true,
        });
        connect()
    });
    row(
        "landlock TCP connect",
        &armed,
        &control,
        armed == End::Exit(libc::EACCES) && control == End::Exit(0),
    )
}

fn probe_landlock_signal() -> Row {
    // SAFETY: getpid cannot fail.
    let parent = unsafe { libc::getpid() };
    let probe = || {
        // SAFETY: signal 0 checks permission and delivers nothing.
        let r = unsafe { libc::kill(parent, 0) };
        if r == 0 { 0 } else { errno() }
    };
    let armed = forked(|| {
        landlock::restrict(&NOT_PRIVS);
        probe()
    });
    let control = forked(probe);
    row(
        "landlock signal scope",
        &armed,
        &control,
        armed == End::Exit(libc::EPERM) && control == End::Exit(0),
    )
}

/// The facts a spawned probe child reports over its socket, one line.
fn child_facts() {
    let mut ipc = {
        // SAFETY: descriptor 3 is the socket the spawner placed.
        UnixStream::from(unsafe { OwnedFd::from_raw_fd(3) })
    };
    let mut port = String::new();
    let mut b = [0u8; 16];
    let n = ipc.read(&mut b).expect("the port");
    port.push_str(std::str::from_utf8(&b[..n]).expect("ascii"));
    let empty_root = std::env::args().any(|a| a == "--empty-root");
    // SAFETY: getpid and getuid cannot fail.
    let (pid, uid) = unsafe { (libc::getpid(), libc::getuid()) };
    let before = open_errno(Path::new("/etc/hostname"));
    let grants_path = [Path::new("/etc/hostname")];
    let _locked = lockdown(
        &[2, 3],
        &Grants {
            read: if empty_root { &[] } else { &grants_path },
            tcp_connect: true,
        },
    );
    let after = open_errno(Path::new("/etc/hostname"));
    let tcp = match TcpStream::connect(("127.0.0.1", port.trim().parse::<u16>().expect("a port"))) {
        Ok(_) => 0,
        Err(e) => e.raw_os_error().unwrap_or(-1),
    };
    // capget(2) v3: the effective and permitted sets, two 32-bit words each, read after lockdown.
    let header: [u32; 2] = [0x2008_0522, 0];
    let mut data = [0u32; 6];
    // SAFETY: a live v3 header and room for its two data structs.
    let r = unsafe { libc::syscall(libc::SYS_capget, header.as_ptr(), data.as_mut_ptr()) };
    assert!(r == 0, "capget failed");
    let caps = format!("{:x}", data[0] | data[1] | data[3] | data[4]);
    writeln!(
        ipc,
        "pid={pid} uid={uid} open_before={before} open_after={after} tcp={tcp} capeff={caps}"
    )
    .expect("the report");
}

fn spawned(network: bool, empty_root: bool, port: u16) -> (String, Exit) {
    let (zone, child) = UnixStream::pair().expect("a socketpair");
    let exe = std::env::current_exe().expect("this binary's path");
    let mut args: Vec<&OsStr> = vec![OsStr::new("sandbox_probe"), OsStr::new("--child")];
    if empty_root {
        args.push(OsStr::new("--empty-root"));
    }
    let s = Sandboxed::spawn(&Spec {
        program: &exe,
        args: &args,
        env: &[],
        fds: &[(child.as_raw_fd(), 3), (2, 2)],
        network,
    });
    drop(child);
    let mut zone = zone;
    write!(zone, "{port}").expect("the port");
    let mut out = String::new();
    zone.read_to_string(&mut out).expect("the report");
    (out.trim().to_owned(), s.wait())
}

fn main() {
    enter_reaper_if_requested();
    apiclient_check::install();
    if std::env::args().any(|a| a == "--abort") {
        std::process::abort();
    }
    if std::env::args().any(|a| a == "--child") {
        child_facts();
        return;
    }
    let me = std::env::current_exe().expect("this binary's path");
    println!("landlock ABI\t{:?}", landlock::abi());
    let mut rows = vec![
        probe_no_new_privs(),
        probe_seccomp(),
        probe_seccomp_args(),
        probe_landlock_fs(&me),
        probe_landlock_tcp(),
        probe_landlock_signal(),
    ];
    let l = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let port = l.local_addr().expect("its address").port();
    // Armed: no network granted and an empty root. Control: the network granted and /etc/hostname granted.
    let (armed, armed_exit) = spawned(false, true, port);
    let (control, control_exit) = spawned(true, false, port);
    let has = |s: &str, k: &str| s.split(' ').any(|f| f == k);
    rows.push(row(
        "namespaces: pid 2 under an init, uid 0 mapped, no capabilities",
        &armed,
        &control,
        has(&armed, "pid=2")
            && has(&armed, "uid=0")
            && has(&armed, "capeff=0")
            && has(&control, "pid=2"),
    ));
    rows.push(row(
        "network namespace",
        &armed,
        &control,
        has(&armed, &format!("tcp={}", libc::ENETUNREACH)) && has(&control, "tcp=0"),
    ));
    rows.push(row(
        "empty root",
        &armed,
        &control,
        has(&armed, "open_before=0")
            && has(&armed, &format!("open_after={}", libc::ENOENT))
            && has(&control, "open_after=0"),
    ));
    rows.push(row(
        "init reports the program's exit",
        armed_exit,
        control_exit,
        armed_exit == Exit::Code(0) && control_exit == Exit::Code(0),
    ));
    // The init reports a program that died by a signal as that signal, not as its own exit.
    let exe = std::env::current_exe().expect("this binary's path");
    let aborted = Sandboxed::spawn(&Spec {
        program: &exe,
        args: &[OsStr::new("sandbox_probe"), OsStr::new("--abort")],
        env: &[],
        fds: &[],
        network: false,
    })
    .wait();
    rows.push(row(
        "init reports the program's signal",
        aborted,
        control_exit,
        aborted == Exit::Signal(libc::SIGABRT) && control_exit == Exit::Code(0),
    ));
    let mut ok = true;
    for r in &rows {
        println!(
            "{}\t{}\t{}\t{}",
            r.layer,
            r.armed,
            r.control,
            if r.holds { "holds" } else { "REFUSED" }
        );
        ok &= r.holds;
    }
    std::io::stdout().flush().expect("stdout");
    std::process::exit(i32::from(!ok));
}
