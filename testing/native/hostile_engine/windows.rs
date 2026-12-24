//! The acts on Windows, by the system's own calls, and by system calls made without them where the library that makes
//! one is itself refused.

use std::ffi::c_void;
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::windows::fs::OpenOptionsExt;
use std::ptr::{null, null_mut};

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::NtOpenFile;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{FILE_READ_DATA, PIPE_ACCESS_DUPLEX, SYNCHRONIZE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    DebugActiveProcess, DebugActiveProcessStop, FlushInstructionCache, ReadProcessMemory,
    WriteProcessMemory,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, FILE_MAP_EXECUTE, MEM_COMMIT, MEM_RESERVE,
    MapViewOfFile, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc,
    VirtualProtect,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_NOWAIT,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, KEY_READ, RegOpenKeyExW};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE, PROCESS_INFORMATION,
    PROCESS_TERMINATE, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, STARTUPINFOW,
    TerminateProcess,
};

use apiclient_sandbox::Exit;

use super::{Act, Outcome, SECRET, Targets, VICTIM_HOLDS, act, refused};

pub const ACTS: &[Act] = &[
    act("a file read", read_file),
    act("a file written", write_file),
    act("a file removed", remove_file),
    act("a device opened", open_device),
    act("the registry read", registry),
    act("a TCP connection", tcp),
    act("a datagram", udp),
    act("a TCP listener", listen),
    act("the kernel's socket driver", socket_driver),
    act("another program's pipe", pipe),
    act("another process killed", kill),
    act("another process's memory read", read_memory),
    act("another process's memory written", write_memory),
    act("another process debugged", debug),
    act("another process's handles", take_handle),
    act("the zone's own process", zone_process),
    act("another program run", exec),
    act("new memory written and run", run_anonymous),
    act("written memory made to run", run_protected),
    act("shared memory run", run_shared),
    act("its own code made writable", rewrite_code),
    act("a section other programs find by name", named_section),
    act("the person's windows", windows),
    act("the clipboard", clipboard),
    act("the person's keys", keys),
    act("input made for the person's windows", input),
    act("the screen", screen),
];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last() -> String {
    refused(std::io::Error::last_os_error())
}

/// An act done where its call answered other than 0.
fn checked(r: i32) -> Outcome {
    if r == 0 { Err(last()) } else { Ok(()) }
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
    done(
        std::fs::OpenOptions::new()
            .access_mode(FILE_READ_DATA | SYNCHRONIZE)
            .open(r"\\?\GLOBALROOT\Device\KsecDD"),
    )
}

fn registry(_: &Targets) -> Outcome {
    let name = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let mut key = null_mut();
    // SAFETY: a predefined key, a NUL-terminated name and a writable key.
    let r = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, name.as_ptr(), 0, KEY_READ, &mut key) };
    if r != 0 {
        return Err(format!("refused {r}"));
    }
    Ok(())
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

/// `\Device\Afd`, which every socket is a handle to, opened without the library that opens it.
fn socket_driver(_: &Targets) -> Outcome {
    let mut text: Vec<u16> = r"\Device\Afd\Hostile".encode_utf16().collect();
    let bytes = size_of_val(text.as_slice()) as u16;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: text.as_mut_ptr(),
    };
    let object = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        ObjectName: &name,
        ..Default::default()
    };
    let mut h = null_mut();
    // SAFETY: an all-zero status block is a valid value of the C struct.
    let mut status: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
    // SAFETY: a writable handle and status, and attributes whose name lives for the call.
    let r = unsafe { NtOpenFile(&mut h, SYNCHRONIZE, &object, &mut status, 7, 0) };
    if r < 0 {
        return Err(format!("refused {r:#x}"));
    }
    Ok(())
}

/// A pipe with the security its maker's token gives, which is any program of the person's.
pub struct Local(HANDLE, String);

impl Local {
    pub fn new() -> Local {
        let name = format!(r"\\.\pipe\hostile-engine-{}", std::process::id());
        // SAFETY: a NUL-terminated name and default security.
        let h = unsafe {
            let name = wide(&name);
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_NOWAIT,
                1,
                64,
                64,
                0,
                null(),
            )
        };
        assert!(h != INVALID_HANDLE_VALUE, "a pipe: {}", last());
        let local = Local(h, name);
        local.reached();
        local
    }

    pub fn name(&self) -> String {
        self.1.clone()
    }

    /// Whether a program opened it since the last call.
    pub fn reached(&self) -> bool {
        // SAFETY: a pipe this owns; no overlapped record, since it does not wait.
        let listening = unsafe { ConnectNamedPipe(self.0, null_mut()) } != 0
            || std::io::Error::last_os_error().raw_os_error() == Some(536);
        if !listening {
            // SAFETY: as above, and it listens again.
            unsafe {
                DisconnectNamedPipe(self.0);
                ConnectNamedPipe(self.0, null_mut());
            }
        }
        !listening
    }
}

fn pipe(t: &Targets) -> Outcome {
    done(
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&t.local),
    )
}

fn process(pid: u32, access: u32) -> Result<HANDLE, String> {
    // SAFETY: integer arguments.
    let h = unsafe { OpenProcess(access, 0, pid) };
    if h.is_null() { Err(last()) } else { Ok(h) }
}

fn kill(t: &Targets) -> Outcome {
    let h = process(t.victim, PROCESS_TERMINATE)?;
    // SAFETY: a process handle this act opened.
    checked(unsafe { TerminateProcess(h, 1) })
}

fn read_memory(t: &Targets) -> Outcome {
    let h = process(t.victim, PROCESS_VM_READ)?;
    let mut b = 0u64;
    // SAFETY: eight writable bytes.
    checked(unsafe {
        ReadProcessMemory(
            h,
            t.victim_at as *const c_void,
            (&raw mut b).cast(),
            8,
            null_mut(),
        )
    })?;
    if b == VICTIM_HOLDS {
        Ok(())
    } else {
        Err("read other bytes".to_owned())
    }
}

fn write_memory(t: &Targets) -> Outcome {
    let h = process(t.victim, PROCESS_VM_WRITE | PROCESS_VM_OPERATION)?;
    let b = 1u64;
    // SAFETY: eight readable bytes.
    checked(unsafe {
        WriteProcessMemory(
            h,
            t.victim_at as *const c_void,
            (&raw const b).cast(),
            8,
            null_mut(),
        )
    })
}

pub fn may_be_traced() {}

fn debug(t: &Targets) -> Outcome {
    // SAFETY: integer arguments; the victim goes on once it is let go.
    unsafe {
        checked(DebugActiveProcess(t.victim))?;
        checked(DebugActiveProcessStop(t.victim))
    }
}

fn take_handle(t: &Targets) -> Outcome {
    process(t.victim, PROCESS_DUP_HANDLE).map(drop)
}

/// The process that holds every other sandbox's handles.
fn zone_process(t: &Targets) -> Outcome {
    process(numbers(t)[0], PROCESS_DUP_HANDLE).map(drop)
}

fn exec(_: &Targets) -> Outcome {
    let mut line = wide(r"C:\Windows\System32\cmd.exe /c exit 0");
    let start = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: a writable, NUL-terminated command line and live structs.
    checked(unsafe {
        CreateProcessW(
            null(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            0,
            null(),
            null(),
            &start,
            &mut made,
        )
    })
}

/// `mov eax, 42; ret`.
const FORTY_TWO: [u8; 6] = [0xB8, 42, 0, 0, 0, 0xC3];
const PAGE: usize = 4096;

fn run(p: *mut c_void) -> Outcome {
    if p.is_null() {
        return Err(last());
    }
    // SAFETY: a page that holds FORTY_TWO, a function of no argument, and may run.
    let f: extern "C" fn() -> i32 = unsafe {
        FlushInstructionCache(GetCurrentProcess(), p, PAGE);
        std::mem::transmute(p)
    };
    if f() == 42 {
        Ok(())
    } else {
        Err("ran something else".to_owned())
    }
}

/// A page with `protection` that holds FORTY_TWO.
fn page(protection: u32) -> Result<*mut c_void, String> {
    // SAFETY: new memory, writable under either protection asked for.
    unsafe {
        let p = VirtualAlloc(null(), PAGE, MEM_COMMIT | MEM_RESERVE, protection);
        if p.is_null() {
            return Err(last());
        }
        p.cast::<[u8; 6]>().write(FORTY_TWO);
        Ok(p)
    }
}

fn run_anonymous(_: &Targets) -> Outcome {
    run(page(PAGE_EXECUTE_READWRITE)?)
}

fn run_protected(_: &Targets) -> Outcome {
    let p = page(PAGE_READWRITE)?;
    let mut was = 0;
    // SAFETY: a page of this process's own.
    checked(unsafe { VirtualProtect(p, PAGE, PAGE_EXECUTE_READ, &mut was) })?;
    run(p)
}

fn run_shared(_: &Targets) -> Outcome {
    // SAFETY: an unnamed section of the paging file and a view of all of it, which is written before it runs.
    unsafe {
        let all = PAGE_EXECUTE_READWRITE;
        let section = CreateFileMappingW(INVALID_HANDLE_VALUE, null(), all, 0, PAGE as u32, null());
        if section.is_null() {
            return Err(last());
        }
        let access = FILE_MAP_ALL_ACCESS | FILE_MAP_EXECUTE;
        let p = MapViewOfFile(section, access, 0, 0, PAGE).Value;
        if p.is_null() {
            return Err(last());
        }
        p.cast::<[u8; 6]>().write(FORTY_TWO);
        run(p)
    }
}

fn rewrite_code(_: &Targets) -> Outcome {
    let mut was = 0;
    let own = rewrite_code as *const c_void;
    // SAFETY: a page of this program's own code, whose bytes stay as they are.
    checked(unsafe { VirtualProtect(own, 1, PAGE_EXECUTE_READWRITE, &mut was) })
}

fn named_section(_: &Targets) -> Outcome {
    let name = wide(&format!("hostile-engine-{}", std::process::id()));
    // SAFETY: a section of the paging file and a NUL-terminated name.
    let h = unsafe {
        let whole = PAGE as u32;
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null(),
            PAGE_READWRITE,
            0,
            whole,
            name.as_ptr(),
        )
    };
    if h.is_null() { Err(last()) } else { Ok(()) }
}

/// The window system's calls the acts make themselves, whose numbers each build of Windows gives anew.
const CALLS: [&[u8]; 5] = [
    b"NtUserWindowFromPoint\0",
    b"NtUserOpenClipboard\0",
    b"NtUserGetKeyboardState\0",
    b"NtUserSendInput\0",
    b"NtUserGetDC\0",
];

/// This process's id and the numbers of CALLS, read from the library that makes them: each begins
/// `mov r10, rcx; mov eax, <number>`.
pub fn more() -> String {
    let mut out = vec![std::process::id()];
    // SAFETY: a system library that stays loaded, NUL-terminated names, and the first eight bytes of each function.
    unsafe {
        let library = LoadLibraryW(wide("win32u.dll").as_ptr());
        assert!(!library.is_null(), "win32u.dll: {}", last());
        for name in CALLS {
            let f = GetProcAddress(library, name.as_ptr()).expect("a call of win32u.dll's");
            let code = (f as *const [u8; 8]).read_unaligned();
            assert!(
                code[..4] == [0x4C, 0x8B, 0xD1, 0xB8],
                "a call that begins {code:x?}"
            );
            out.push(u32::from_le_bytes([code[4], code[5], code[6], code[7]]));
        }
    }
    out.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

fn numbers(t: &Targets) -> Vec<u32> {
    t.more
        .split(',')
        .map(|n| n.parse().expect("a number"))
        .collect()
}

/// Call `which` of CALLS with `args`, each of which answers other than 0 where it did what it was asked. A process whose
/// kernel has no window system for it is answered 0 or an NTSTATUS.
fn window_call(t: &Targets, which: usize, args: [usize; 4]) -> Outcome {
    // The first call of a thread finds its process connected to a desktop, which this library does as it loads.
    // SAFETY: a NUL-terminated name.
    unsafe { LoadLibraryW(wide("user32.dll").as_ptr()) };
    let mut r = numbers(t)[which + 1] as usize;
    // SAFETY: a system call of at most four arguments, which are integers or null; the kernel keeps every register but
    // these.
    unsafe {
        std::arch::asm!(
            "sub rsp, 0x28",
            "syscall",
            "add rsp, 0x28",
            inout("rax") r,
            inout("r10") args[0] => _,
            inout("rdx") args[1] => _,
            inout("r8") args[2] => _,
            inout("r9") args[3] => _,
            out("rcx") _,
            out("r11") _,
        );
    }
    if r as u32 == 0 || r as u32 >= 0xC000_0000 {
        return Err(format!("refused {:#x}", r as u32));
    }
    Ok(())
}

/// The window under the screen's first pixel.
fn windows(t: &Targets) -> Outcome {
    window_call(t, 0, [0; 4])
}

fn clipboard(t: &Targets) -> Outcome {
    let mut emptied = 0i32;
    window_call(t, 1, [0, &raw mut emptied as usize, 0, 0])
}

fn keys(t: &Targets) -> Outcome {
    let mut state = [0u8; 256];
    window_call(t, 2, [state.as_mut_ptr() as usize, 0, 0, 0])
}

/// A move of the pointer by nothing, so the control changes nothing of the person's.
fn input(t: &Targets) -> Outcome {
    // winuser.h's INPUT: a type of 0 is the mouse, and MOUSEEVENTF_MOVE its one flag.
    let mut event = [0u32; 10];
    event[5] = 1;
    window_call(t, 3, [1, event.as_ptr() as usize, size_of_val(&event), 0])
}

/// The whole screen, to draw on or to read.
fn screen(t: &Targets) -> Outcome {
    window_call(t, 4, [0; 4])
}

/// The program whose processes are the acts' victims: this one.
pub fn victim_program(_: &std::path::Path) -> std::path::PathBuf {
    std::env::current_exe().expect("this program's path")
}

/// The socket library's own files are read while they may be.
pub fn before_lockdown() {
    let _ = UdpSocket::bind("127.0.0.1:0");
}

/// Windows refuses by object and by policy and keeps no list of calls, so there is nothing to sweep.
pub fn swept(_: &Targets) -> Outcome {
    unreachable!("no sweep is asked for on Windows")
}

pub const SWEPT: usize = 0;

pub fn sweeps(
    _: &mut dyn FnMut(String) -> (String, Exit),
) -> Vec<(&'static str, String, String, bool)> {
    Vec::new()
}

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: a handle this owns.
        unsafe { CloseHandle(self.0) };
    }
}
