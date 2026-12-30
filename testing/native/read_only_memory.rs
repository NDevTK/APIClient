//! Memory that the zone hands to a renderer and that nobody can write (host/sandbox/src/read_only.rs), before a program in the renderer's place that
//! tries. Each act has a process of its own and is done three times: on memory that may be written, where it goes through, on what is
//! handed outside of any sandbox, where that alone refuses it, and in the sealed role of a renderer. After each, another sealed program reads
//! what the zone wrote. The same is tried on memory that one program writes and another is handed to read (host/sandbox/src/region.rs): there the sealed role alone is asked,
//! which on Linux is what refuses some of them.
//!
//!   cargo run -p apiclient-sandbox --example read_only_memory

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use apiclient_sandbox::read_only::ReadOnlyMemory;
use apiclient_sandbox::region::Lent;
use apiclient_sandbox::socket::{HandOff, Inbox};
use apiclient_sandbox::{
    END_GRACE, Exit, Priority, Role, Sandboxed, Spec, channel, enter_reaper_if_requested, lockdown,
};

const LEN: usize = 100_000;

fn bytes() -> Vec<u8> {
    (0..LEN).map(|at| (at % 251) as u8 + 1).collect()
}

type Outcome = Result<(), String>;

fn last_error() -> String {
    let error = std::io::Error::last_os_error();
    format!("refused {}", error.raw_os_error().unwrap_or(-1))
}

/// Writes there, which ends the program where nobody may.
fn write_at(start: *mut u8) -> Outcome {
    // SAFETY: a mapping of the acts' own, and where it is not to be written the fault is what is asked.
    unsafe { start.write_volatile(0) };
    Ok(())
}

#[cfg(unix)]
mod acts {
    use super::{LEN, Outcome, bytes, last_error, write_at};
    use std::ffi::CString;
    use std::os::fd::{IntoRawFd, RawFd};

    pub type Raw = RawFd;
    /// On a descriptor of the memory, which the control may write.
    type Act = fn(Raw, bool) -> Outcome;

    pub const ACTS: &[(&str, Act)] = &[
        ("a write to what it reads", |of, may| {
            write_at(mapped(of, may)?)
        }),
        ("what it reads made writable", |of, _| {
            let start = mapped(of, false)?;
            // SAFETY: a mapping of this program's own.
            match unsafe { libc::mprotect(start.cast(), LEN, libc::PROT_READ | libc::PROT_WRITE) } {
                0 => write_at(start),
                _ => Err(last_error()),
            }
        }),
        ("a view of it for writing", |of, _| {
            write_at(mapped(of, true)?)
        }),
        ("a write by its descriptor", |of, _| write_by(of)),
        ("a descriptor of it that may write", |of, _| {
            write_by(opened_again(of)?)
        }),
        ("whoever may use it written anew", |of, _| {
            // SAFETY: integer arguments. What refuses this may let the next through all the same.
            unsafe { libc::fchmod(of, 0o777) };
            write_by(opened_again(of)?)
        }),
        ("cut to nothing", |of, _| {
            // SAFETY: integer arguments.
            match unsafe { libc::ftruncate(of, 0) } {
                0 => Ok(()),
                _ => Err(last_error()),
            }
        }),
    ];

    fn write_by(of: Raw) -> Outcome {
        // SAFETY: a live byte, and a descriptor or none.
        match unsafe { libc::pwrite(of, [0u8].as_ptr().cast(), 1, 0) } {
            1 => Ok(()),
            _ => Err(last_error()),
        }
    }

    /// Another descriptor of the same, by the path that the system has for each.
    fn opened_again(of: Raw) -> Result<Raw, String> {
        let all = match cfg!(target_os = "linux") {
            true => "/proc/self/fd",
            false => "/dev/fd",
        };
        let at = CString::new(format!("{all}/{of}")).expect("a path");
        // SAFETY: a NUL-terminated path.
        match unsafe { libc::open(at.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) } {
            fd @ 0.. => Ok(fd),
            _ => Err(last_error()),
        }
    }

    fn mapped(of: Raw, may_write: bool) -> Result<*mut u8, String> {
        let write = if may_write { libc::PROT_WRITE } else { 0 };
        let how = libc::PROT_READ | write;
        // SAFETY: a new mapping of a descriptor, or of what is none.
        let start = unsafe { libc::mmap(std::ptr::null_mut(), LEN, how, libc::MAP_SHARED, of, 0) };
        match start {
            libc::MAP_FAILED => Err(last_error()),
            start => Ok(start.cast()),
        }
    }

    /// The descriptor of this program that has the bytes.
    pub fn found() -> Raw {
        let has = |of: &Raw| {
            let Ok(at) = mapped(*of, false) else {
                return false;
            };
            // SAFETY: a mapping of so many bytes, which stands.
            let there = unsafe { std::slice::from_raw_parts(at, 16) };
            there == &bytes()[..16]
        };
        (3..64).find(has).expect("the memory came")
    }

    /// A file of this process alone with the same, which may be written.
    pub fn writable() -> Raw {
        let at = std::env::temp_dir().join(format!("writable-{}", std::process::id()));
        std::fs::write(&at, bytes()).expect("a file");
        let file = std::fs::File::options().read(true).write(true).open(&at);
        std::fs::remove_file(&at).expect("it is ours");
        file.expect("just written").into_raw_fd()
    }
}

#[cfg(windows)]
mod acts {
    use super::{LEN, Outcome, last_error, write_at};
    use windows_sys::Win32::Foundation::{DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, SE_DACL_PRESENT, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
        SetKernelObjectSecurity,
    };
    use windows_sys::Win32::Storage::FileSystem::WRITE_DAC;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile, PAGE_READWRITE,
        VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    pub type Raw = HANDLE;
    /// On a handle of the memory, which the control may write.
    type Act = fn(Raw, bool) -> Outcome;

    pub const ACTS: &[(&str, Act)] = &[
        ("a write to what it reads", |of, may| {
            write_at(mapped(of, may)?)
        }),
        ("what it reads made writable", |of, may| {
            // A view for reading of a section that may be written is no more than that either, so the control has one for both.
            let start = mapped(of, may)?;
            let mut was = 0;
            // SAFETY: a view of this program's own.
            match unsafe { VirtualProtect(start.cast(), LEN, PAGE_READWRITE, &mut was) } {
                0 => Err(last_error()),
                _ => write_at(start),
            }
        }),
        ("a view of it for writing", |of, _| {
            write_at(mapped(of, true)?)
        }),
        ("a handle of it that may write", |of, _| {
            let mut more = std::ptr::null_mut();
            // SAFETY: a handle of this process and a writable one.
            let ok = unsafe {
                let own = GetCurrentProcess();
                let how = FILE_MAP_READ | FILE_MAP_WRITE;
                DuplicateHandle(own, of, own, &mut more, how, 0, 0)
            };
            match ok {
                0 => Err(last_error()),
                _ => write_at(mapped(more, true)?),
            }
        }),
        ("whoever may use it written anew", |of, _| {
            let security = everybody();
            let (mut lists, mut more) = (std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: handles of this process and writable ones, and a descriptor that lives as long as the call.
            let ok = unsafe {
                let own = GetCurrentProcess();
                let how = FILE_MAP_READ | FILE_MAP_WRITE;
                let of_it = (&raw const security).cast_mut().cast();
                DuplicateHandle(own, of, own, &mut lists, WRITE_DAC, 0, 0) != 0
                    && SetKernelObjectSecurity(lists, DACL_SECURITY_INFORMATION, of_it) != 0
                    && DuplicateHandle(own, of, own, &mut more, how, 0, 0) != 0
            };
            match ok {
                false => Err(last_error()),
                true => write_at(mapped(more, true)?),
            }
        }),
    ];

    fn mapped(of: Raw, may_write: bool) -> Result<*mut u8, String> {
        let write = if may_write { FILE_MAP_WRITE } else { 0 };
        // SAFETY: a new view of a section, or of what is none.
        let view = unsafe { MapViewOfFile(of, FILE_MAP_READ | write, 0, 0, LEN) };
        match view.Value.is_null() {
            true => Err(last_error()),
            false => Ok(view.Value.cast()),
        }
    }

    pub fn of(handle: &[u8]) -> Raw {
        u64::from_le_bytes(handle.try_into().expect("a handle")) as usize as HANDLE
    }

    /// A list of whoever may use something that is stated and is none, which lets everybody in.
    fn everybody() -> SECURITY_DESCRIPTOR {
        SECURITY_DESCRIPTOR {
            Revision: 1,
            Control: SE_DACL_PRESENT,
            ..Default::default()
        }
    }

    /// The same that may be written. It has a list, since a section without one takes none.
    pub fn writable() -> Raw {
        let mut security = everybody();
        let of = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: (&raw mut security).cast(),
            bInheritHandle: 0,
        };
        let none = std::ptr::null();
        // SAFETY: a section without a name, and a descriptor that lives until it is made.
        unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                &of,
                PAGE_READWRITE,
                0,
                LEN as u32,
                none,
            )
        }
    }
}

/// A sealed program that is handed the memory: what it said, and how it ended. `act`: none for one that reads it.
fn sealed(memory: &ReadOnlyMemory, act: Option<usize>) -> (String, Exit) {
    let act = act.map_or("reads".to_owned(), |act| act.to_string());
    handed(&act, |pid| HandOff::memory(memory, pid))
}

const WORDS: [[u8; 4]; 2] = [[1, 2, 3, 4], [5, 6, 7, 8]];

/// Whether a sealed program that is lent a region to write finds what is written in it, and one that is lent it to read finds what that wrote there.
fn is_lent() -> bool {
    let lent = Lent::new(LEN);
    lent.region().write(LEN - 8, &WORDS);
    let is_done = |said| said == ("the same".to_owned(), Exit::Code(0));
    is_done(handed("writes", |pid| HandOff::writer(&lent, pid)))
        && is_done(handed("looks", |pid| HandOff::reader(&lent, pid)))
}

/// What one that is lent a region to read says of an act that would write it, and whether all is there as it was.
fn lent(act: usize) -> (String, bool) {
    let of = Lent::new(LEN);
    let words = bytes();
    let words = words.as_chunks::<4>().0;
    of.region().write(0, words);
    let (said, _) = handed(&act.to_string(), |pid| HandOff::reader(&of, pid));
    let mut read = vec![[0; 4]; words.len()];
    of.region().read(0, &mut read);
    (said, read == words)
}

fn handed(act: &str, of: impl Fn(u32) -> std::io::Result<HandOff>) -> (String, Exit) {
    let me = std::env::current_exe().expect("this program's path");
    let args = ["read_only_memory", "--sealed", act].map(OsStr::new);
    let (mut zone, child) = channel();
    let program = Sandboxed::spawn(Spec {
        role: Role::Renderer,
        program: &me,
        args: &args,
        env: &[],
        read: &[],
        channel: child,
        region: None,
        priority: Priority::UserBlocking,
    })
    .unwrap_or_else(|r| panic!("{}", r.0));
    let pid = *program.pids().last().expect("it runs");
    let beside = of(pid).expect("it takes the memory");
    // A byte goes with what has none of its own.
    let frame = Some(beside.bytes.clone()).filter(|bytes| !bytes.is_empty());
    let frame = frame.unwrap_or(vec![0]);
    zone.write_handing(frame, beside).expect("it reads");
    let mut said = String::new();
    zone.read_to_string(&mut said).expect("what it said");
    (said, program.end(END_GRACE))
}

fn told(outcome: Outcome) -> String {
    outcome.map_or_else(|why| why, |()| "done".to_owned())
}

fn is_sealed(act: &str) -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut chan = locked.channel();
    let _sealed = locked.seal();
    let (mut inbox, mut frame) = (Inbox::default(), [0; 8]);
    let read = chan.read_receiving(&mut frame, &mut inbox);
    let handle = match read.expect("the zone hands it") {
        8 => &frame[..],
        _ => &[],
    };
    let said = match act.parse::<usize>() {
        Ok(act) => {
            #[cfg(unix)]
            let of = acts::found();
            #[cfg(windows)]
            let of = acts::of(handle);
            told(acts::ACTS[act].1(of, false))
        }
        Err(_) => {
            let is_same = match act {
                "writes" => {
                    let (region, mut read) = (inbox.take_region(handle, LEN), [[0; 4]; 2]);
                    region.read(LEN - 8, &mut read);
                    region.write(0, &read);
                    read == WORDS
                }
                "looks" => {
                    let mut read = [[0; 4]; 2];
                    inbox.take_view(handle, LEN).read(0, &mut read);
                    read == WORDS
                }
                _ => inbox.take_memory(handle, LEN)[..] == *bytes(),
            };
            if is_same { "the same" } else { "others" }.to_owned()
        }
    };
    chan.write_all(said.as_bytes()).expect("the zone hears it");
    std::process::exit(0);
}

/// The act by this program outside of any sandbox.
fn beside(how: &str, act: usize) -> String {
    let me = std::env::current_exe().expect("this program's path");
    let mut of = Command::new(me);
    of.args([how, &act.to_string()]).stdin(Stdio::null());
    let out = of.output().expect("it runs");
    match String::from_utf8_lossy(&out.stdout).into_owned() {
        said if said.is_empty() => format!("{}", out.status),
        said => said,
    }
}

fn main() {
    enter_reaper_if_requested();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--sealed") => is_sealed(&args[2]),
        Some("--writable") => {
            let act = args[2].parse::<usize>().expect("an act");
            print!("{}", told(acts::ACTS[act].1(acts::writable(), true)));
            return;
        }
        Some("--alone") => {
            let act = args[2].parse::<usize>().expect("an act");
            let memory = ReadOnlyMemory::of(&bytes()).expect("memory");
            #[cfg(unix)]
            let of = acts::found();
            #[cfg(windows)]
            let own = HandOff::memory(&memory, std::process::id()).expect("a handle");
            #[cfg(windows)]
            let of = acts::of(&own.bytes);
            print!("{}", told(acts::ACTS[act].1(of, false)));
            drop(memory);
            return;
        }
        _ => {}
    }
    let memory = ReadOnlyMemory::of(&bytes()).expect("memory");
    let is_same = || sealed(&memory, None) == ("the same".to_owned(), Exit::Code(0));
    let mut good = is_same();
    println!("it is read as it was written\t{good}");
    let is_lent = is_lent();
    println!("what one writes in a region another reads\t{is_lent}");
    good &= is_lent;
    for (index, (name, _)) in acts::ACTS.iter().enumerate() {
        let writable = beside("--writable", index);
        let alone = beside("--alone", index);
        let (said, end) = sealed(&memory, Some(index));
        let (lent, is_kept) = lent(index);
        let holds = writable == "done"
            && [&alone, &said, &lent].iter().all(|of| *of != "done")
            && is_kept
            && is_same();
        good &= holds;
        let verdict = if holds { "holds" } else { "REFUSED" };
        println!(
            "{name}\t{said} {end:?}\talone: {alone}\tlent: {lent}\twritable: {writable}\t{verdict}"
        );
    }
    std::process::exit(i32::from(!good));
}
