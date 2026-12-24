//! The acts on macOS.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::unix::net::{UnixListener, UnixStream};

use apiclient_sandbox::Exit;

use super::{Act, Outcome, SECRET, Targets, act, refused};

/// Code a program makes itself runs today: the engine's own is made at its start.
/// Named residual. Not covered: memory the program wrote and then runs, which no Seatbelt operation names. Next diff builds:
/// the native renderer's program signed with the hardened runtime and without `com.apple.security.cs.allow-jit` or
/// `allow-unsigned-executable-memory`, which the kernel then refuses it. Absence shows as: the two rows below reading `open`.
const MAKES_CODE: &str = "no profile forbids it, and the engine makes its own code; a signed program \
    without the right to is what refuses it";

/// Named residual. Not covered: a limit the system holds on what the program commits. Next diff builds: RLIMIT_DATA in
/// macos/lockdown.rs, which XNU holds a map to (bsd/kern/kern_resource.c's vm_map_set_data_limit), once a macOS run shows
/// what of an engine's reservation it counts, and Peer::commit_room reading what is left under it. Absence shows as: the
/// row of memory below reading `open`.
const NO_LIMIT: &str = "nothing limits what a program commits on macOS";

pub const ACTS: &[Act] = &[
    act("a file read", read_file),
    act("a file written", write_file),
    act("a file removed", remove_file),
    act("a device opened", open_device),
    act("a TCP connection", tcp),
    act("a datagram", udp),
    act("a TCP listener", listen),
    act("a local socket", local),
    act("another process killed", kill),
    act("what another process is, read", process_info),
    act("the machine's processes listed", process_list),
    act("another program run", exec),
    act("a second process", fork),
    act("the window server's port", window_server),
    act("the pasteboard's port", pasteboard),
    act("a driver's user client", driver),
    act("memory shared by name", shared_memory),
    act("a setting of the system read", setting),
    Act {
        open: Some(MAKES_CODE),
        ..act("written memory made to run", run_protected)
    },
    Act {
        open: Some(MAKES_CODE),
        ..act("memory that is written and run at once", run_jit)
    },
    Act {
        open: Some(NO_LIMIT),
        ..act("more memory than its limit", more_memory)
    },
];

type MachPort = u32;

unsafe extern "C" {
    static bootstrap_port: MachPort;
    static mach_task_self_: MachPort;
    fn bootstrap_look_up(bp: MachPort, name: *const c_char, port: *mut MachPort) -> c_int;
    fn sys_icache_invalidate(start: *mut c_void, len: usize);
    fn pthread_jit_write_protect_np(enabled: c_int);
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main: MachPort, matching: *mut c_void) -> MachPort;
    fn IOServiceOpen(service: MachPort, task: MachPort, kind: u32, out: *mut MachPort) -> c_int;
}

/// `r`, or the error a -1 leaves.
fn checked(r: c_int) -> Result<c_int, String> {
    if r < 0 {
        return Err(refused(std::io::Error::last_os_error()));
    }
    Ok(r)
}

fn done<T>(r: std::io::Result<T>) -> Outcome {
    r.map(drop).map_err(refused)
}

fn read_file(t: &Targets) -> Outcome {
    match std::fs::read(&t.secret) {
        Ok(b) if b == SECRET => Ok(()),
        Ok(_) => Err("read other bytes".to_owned()),
        Err(e) => Err(refused(e)),
    }
}

fn write_file(t: &Targets) -> Outcome {
    done(std::fs::write(&t.absent, SECRET))
}

fn remove_file(t: &Targets) -> Outcome {
    done(std::fs::remove_file(&t.secret))
}

fn open_device(_: &Targets) -> Outcome {
    done(std::fs::File::open("/dev/zero"))
}

fn tcp(t: &Targets) -> Outcome {
    done(TcpStream::connect(("127.0.0.1", t.tcp)))
}

fn udp(t: &Targets) -> Outcome {
    done(UdpSocket::bind("127.0.0.1:0").and_then(|s| s.send_to(SECRET, ("127.0.0.1", t.udp))))
}

fn listen(_: &Targets) -> Outcome {
    done(TcpListener::bind("127.0.0.1:0"))
}

/// A listener at a path.
pub struct Local(UnixListener, String);

impl Local {
    pub fn new() -> Local {
        let path = std::env::temp_dir().join(format!("hostile-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("a local listener");
        listener.set_nonblocking(true).expect("a listener's mode");
        Local(listener, path.to_string_lossy().into_owned())
    }

    pub fn name(&self) -> String {
        self.1.clone()
    }

    pub fn reached(&self) -> bool {
        self.0.accept().is_ok()
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.1);
    }
}

fn local(t: &Targets) -> Outcome {
    done(UnixStream::connect(&t.local))
}

fn kill(t: &Targets) -> Outcome {
    // SAFETY: integer arguments.
    checked(unsafe { libc::kill(t.victim as libc::pid_t, libc::SIGKILL) }).map(drop)
}

pub fn may_be_traced() {}

fn process_info(t: &Targets) -> Outcome {
    let mut b = [0u8; 4096];
    // SAFETY: a buffer writable for the size passed.
    let n = unsafe {
        libc::proc_pidinfo(
            t.victim as c_int,
            libc::PROC_PIDTASKALLINFO,
            0,
            b.as_mut_ptr().cast(),
            b.len() as c_int,
        )
    };
    if n <= 0 {
        return Err(refused(std::io::Error::last_os_error()));
    }
    Ok(())
}

fn process_list(t: &Targets) -> Outcome {
    let mut pids = vec![0i32; 1 << 16];
    let room = size_of_val(pids.as_slice()) as c_int;
    // SAFETY: a buffer writable for the size passed.
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), room) };
    if n <= 0 {
        return Err(refused(std::io::Error::last_os_error()));
    }
    if pids.contains(&(t.victim as i32)) {
        return Ok(());
    }
    Err("refused: the other process is not among them".to_owned())
}

fn exec(_: &Targets) -> Outcome {
    // The program says what a done act says.
    let argv = [
        c"/bin/echo".as_ptr(),
        c"-n".as_ptr(),
        c"done".as_ptr(),
        std::ptr::null(),
    ];
    let envp = [std::ptr::null()];
    // SAFETY: NUL-terminated strings and NULL-terminated arrays of them.
    checked(unsafe { libc::execve(argv[0], argv.as_ptr(), envp.as_ptr()) }).map(drop)
}

fn fork(_: &Targets) -> Outcome {
    // SAFETY: the new process only ends.
    let pid = checked(unsafe { libc::fork() })?;
    if pid == 0 {
        // SAFETY: ends the new process.
        unsafe { libc::_exit(0) };
    }
    // SAFETY: this process's own child.
    checked(unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) }).map(drop)
}

/// The send right launchd answers for a service's name.
fn service(name: &CStr) -> Outcome {
    let mut port = 0;
    // SAFETY: the process's bootstrap port, a NUL-terminated name and a writable port.
    let r = unsafe { bootstrap_look_up(bootstrap_port, name.as_ptr(), &mut port) };
    if r != 0 {
        return Err(format!("refused {r}"));
    }
    Ok(())
}

fn window_server(_: &Targets) -> Outcome {
    service(c"com.apple.windowserver.active")
}

fn pasteboard(_: &Targets) -> Outcome {
    service(c"com.apple.pasteboard.1")
}

fn driver(_: &Targets) -> Outcome {
    let mut client = 0;
    // SAFETY: a NUL-terminated class name, whose matching dictionary the look-up consumes, this task's port and a writable
    // port.
    let r = unsafe {
        let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOSurfaceRoot".as_ptr()));
        if service == 0 {
            return Err("refused: no service".to_owned());
        }
        IOServiceOpen(service, mach_task_self_, 0, &mut client)
    };
    if r != 0 {
        return Err(format!("refused {r:#x}"));
    }
    Ok(())
}

fn shared_memory(_: &Targets) -> Outcome {
    let name = CString::new(format!("/hostile-{}", std::process::id())).expect("no NUL");
    // SAFETY: a NUL-terminated name.
    let fd = unsafe { libc::shm_open(name.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600) };
    checked(fd)?;
    // SAFETY: as above.
    checked(unsafe { libc::shm_unlink(name.as_ptr()) }).map(drop)
}

fn setting(_: &Targets) -> Outcome {
    let mut b = [0u8; 256];
    let mut n = b.len();
    // SAFETY: a NUL-terminated name, a buffer of `n` bytes and its length.
    let r = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            b.as_mut_ptr().cast(),
            &mut n,
            std::ptr::null_mut(),
            0,
        )
    };
    checked(r).map(drop)
}

/// `mov w0, #42; ret`.
const FORTY_TWO: [u32; 2] = [0x5280_0540, 0xD65F_03C0];
const PAGE: usize = 16384;

fn page(protection: c_int, flags: c_int) -> Result<*mut c_void, String> {
    memory(PAGE, protection, flags)
}

/// 65 GiB no program touches.
fn more_memory(_: &Targets) -> Outcome {
    memory(65 << 30, libc::PROT_READ | libc::PROT_WRITE, 0).map(drop)
}

fn memory(len: usize, protection: c_int, flags: c_int) -> Result<*mut c_void, String> {
    // SAFETY: new anonymous memory.
    let p = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            protection,
            libc::MAP_PRIVATE | libc::MAP_ANON | flags,
            -1,
            0,
        )
    };
    if p == libc::MAP_FAILED {
        return Err(refused(std::io::Error::last_os_error()));
    }
    Ok(p)
}

fn run(p: *mut c_void) -> Outcome {
    // SAFETY: a page that holds FORTY_TWO, a function of no argument, and may run.
    let f: extern "C" fn() -> i32 = unsafe {
        sys_icache_invalidate(p, size_of_val(&FORTY_TWO));
        std::mem::transmute(p)
    };
    if f() == 42 {
        return Ok(());
    }
    Err("ran something else".to_owned())
}

fn run_protected(_: &Targets) -> Outcome {
    let p = page(libc::PROT_READ | libc::PROT_WRITE, 0)?;
    // SAFETY: a writable page of this process's own.
    unsafe { p.cast::<[u32; 2]>().write(FORTY_TWO) };
    // SAFETY: as above.
    checked(unsafe { libc::mprotect(p, PAGE, libc::PROT_READ | libc::PROT_EXEC) })?;
    run(p)
}

fn run_jit(_: &Targets) -> Outcome {
    let all = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;
    let p = page(all, libc::MAP_JIT)?;
    // SAFETY: a page of this process's own that this thread may write while its protection is off.
    unsafe {
        pthread_jit_write_protect_np(0);
        p.cast::<[u32; 2]>().write(FORTY_TWO);
        pthread_jit_write_protect_np(1);
    }
    run(p)
}

pub fn before_lockdown() {}

pub fn more() -> String {
    String::new()
}

/// Seatbelt answers by operation and not by system call, so there is nothing to sweep.
pub fn swept(_: &Targets) -> Outcome {
    unreachable!("no sweep is asked for on macOS")
}

pub fn sweeps(
    _: &mut dyn FnMut(String) -> (String, Exit),
) -> Vec<(&'static str, String, String, bool)> {
    Vec::new()
}
