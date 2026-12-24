//! Starting a sandboxed process on Windows: the spawner's side. The program is created suspended under its
//! restricted, low-integrity token with the creation mitigation policies, holding exactly the handles its
//! spec names (the channel as standard input, and for the network role the spawner's stderr), placed in a new
//! job object, and resumed.

use std::cell::Cell;
use std::os::windows::io::OwnedHandle;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, STILL_ACTIVE, SetHandleInformation,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::{
    CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
};
use windows_sys::Win32::Security::{
    DuplicateTokenEx, SECURITY_CAPABILITIES, SecurityImpersonation, TOKEN_ALL_ACCESS,
    TokenImpersonation,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_BASIC_UI_RESTRICTIONS,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicUIRestrictions,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::SystemServices::{
    COMPONENT_FILTER, COMPONENT_KTM, JOB_OBJECT_UILIMIT_ALL,
};
use windows_sys::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    CreateProcessAsUserW, DETACHED_PROCESS, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess, INFINITE,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY, PROC_THREAD_ATTRIBUTE_COMPONENT_FILTER,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, SetThreadToken, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

use super::policy::{self, Policy};
use super::token::{check, impersonation_level, owned, raw, restricted_token};
use super::{KILLED, last_error, mitigations, wide};
use crate::{Exit, Priority, Role};

/// The job: killed when the zone's handle closes, one process and no breakaway, an unhandled exception ending
/// it, a commit limit of `process_memory` bytes, and every USER restriction.
fn job(process_memory: u64) -> OwnedHandle {
    // SAFETY: an unnamed job with default security.
    let job = owned(
        unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) },
        "CreateJobObjectW",
    );
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = process_memory as usize;
    // SAFETY: a live struct of the size passed.
    check(
        unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        },
        "the job's limits",
    );
    let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: JOB_OBJECT_UILIMIT_ALL,
    };
    // SAFETY: as above.
    check(
        unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectBasicUIRestrictions,
                (&ui as *const JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
                size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
            )
        },
        "the job's UI restrictions",
    );
    job
}

/// The most `job` (null for the one this process runs in) lets each process commit; u64::MAX where it sets no such
/// limit.
fn process_limit(job: HANDLE) -> u64 {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // SAFETY: a job handle this process owns, or null for its own, and a writable struct of the size passed.
    let r = unsafe {
        QueryInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            std::ptr::null_mut(),
        )
    };
    check(r, "reading a job's limits");
    if limits.BasicLimitInformation.LimitFlags & JOB_OBJECT_LIMIT_PROCESS_MEMORY == 0 {
        return u64::MAX;
    }
    limits.ProcessMemoryLimit as u64
}

/// `args` as one command line by the C runtime's parsing rules (CommandLineToArgvW's inverse): an argument
/// holding a space, a tab or a quote is quoted, and a backslash run is doubled where a quote follows it.
fn command_line(args: &[&std::ffi::OsStr]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut out: Vec<u16> = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b' '));
        }
        let a: Vec<u16> = a.encode_wide().collect();
        let plain = !a.is_empty()
            && !a
                .iter()
                .any(|&c| c == u16::from(b' ') || c == u16::from(b'\t') || c == u16::from(b'"'));
        if plain {
            out.extend(a);
            continue;
        }
        out.push(u16::from(b'"'));
        let mut slashes = 0;
        for c in a {
            if c == u16::from(b'\\') {
                slashes += 1;
                continue;
            }
            let n = if c == u16::from(b'"') {
                2 * slashes + 1
            } else {
                slashes
            };
            out.extend(std::iter::repeat_n(u16::from(b'\\'), n));
            out.push(c);
            slashes = 0;
        }
        out.extend(std::iter::repeat_n(u16::from(b'\\'), 2 * slashes));
        out.push(u16::from(b'"'));
    }
    out.push(0);
    out
}

/// The variables every program takes from the spawner's own environment: broker_services.cc's
/// CreateFilteredEnvironment keeps "Path", "SystemDrive", "SystemRoot", "TEMP", "TMP" ("Needed for normal
/// operation and tests") and "LOCALAPPDATA" ("Needed for App Container processes"). Its crash pipe's variable
/// has no counterpart here.
const INHERITED: [&str; 6] = [
    "Path",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "LOCALAPPDATA",
];

/// Windows' order of environment names: case-insensitive, by code unit, without regard to locale.
fn name_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    // SAFETY: both slices are live for their lengths, which CompareStringOrdinal reads.
    let r =
        unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) };
    match r {
        CSTR_LESS_THAN => std::cmp::Ordering::Less,
        CSTR_EQUAL => std::cmp::Ordering::Equal,
        CSTR_GREATER_THAN => std::cmp::Ordering::Greater,
        _ => panic!("CompareStringOrdinal failed: {}", last_error()),
    }
}

/// The program's environment entries, each `name=value` as UTF-16: the `INHERITED` variables the spawner holds,
/// then the spec's entries, which name none of them and no name twice. Sorted by name, as Changing Environment
/// Variables requires of a block ("All strings in the environment block must be sorted alphabetically by name").
fn environment(env: &[&std::ffi::OsStr]) -> Vec<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut entries: Vec<Vec<u16>> = INHERITED
        .iter()
        .filter_map(|n| {
            std::env::var_os(n).map(|v| {
                let mut e = std::ffi::OsString::from(n);
                e.push("=");
                e.push(v);
                e.encode_wide().collect()
            })
        })
        .collect();
    entries.extend(env.iter().map(|e| e.encode_wide().collect::<Vec<u16>>()));
    entries.sort_by(|a, b| name_order(entry_name(a), entry_name(b)));
    for w in entries.windows(2) {
        assert!(
            name_order(entry_name(&w[0]), entry_name(&w[1])) != std::cmp::Ordering::Equal,
            "the spec's environment names {:?} twice, or names a variable the spawner passes on",
            String::from_utf16_lossy(entry_name(&w[0]))
        );
    }
    entries
}

/// An environment entry's name: the text before its `=`, which follows at least one character.
#[track_caller]
fn entry_name(e: &[u16]) -> &[u16] {
    let at = e.iter().position(|&c| c == u16::from(b'='));
    match at {
        Some(i) if i > 0 => &e[..i],
        _ => panic!(
            "environment entry {:?} is not name=value",
            String::from_utf16_lossy(e)
        ),
    }
}

/// The environment block of `entries`: each NUL-terminated, then a final NUL.
fn environment_block(entries: &[Vec<u16>]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for e in entries {
        out.extend_from_slice(e);
        out.push(0);
    }
    if entries.is_empty() {
        out.push(0);
    }
    out.push(0);
    out
}

pub(crate) struct Process {
    process: OwnedHandle,
    job: OwnedHandle,
    killed: Cell<bool>,
    reaped: bool,
}

pub(crate) fn spawn(spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    let policy = policy::of(spec.role);
    spawn_with(spec, &policy)
}

/// `spawn` with the job's commit limit at `bytes`.
pub(crate) fn spawn_within(spec: crate::Spec<'_>, bytes: u64) -> Result<Process, crate::Refused> {
    let mut policy = policy::of(spec.role);
    assert!(
        bytes <= policy.process_memory,
        "a limit of {bytes} bytes tightens the role's own, {}",
        policy.process_memory
    );
    policy.process_memory = bytes;
    spawn_with(spec, &policy)
}

/// `spawn` with every layer of the role but win32k lockdown: the sandbox probe's control for that layer.
#[cfg(feature = "probe")]
pub(crate) fn spawn_without_win32k_lockdown(
    spec: crate::Spec<'_>,
) -> Result<Process, crate::Refused> {
    let mut policy = policy::of(spec.role);
    policy.creation[0] &= !policy::WIN32K_DISABLE;
    spawn_with(spec, &policy)
}

/// Starts `spec.program` under the spawner's side of `policy`.
fn spawn_with(spec: crate::Spec<'_>, policy: &Policy) -> Result<Process, crate::Refused> {
    let chan = spec.channel.0;
    // broker_services.cc's CreateSandboxProcess: the program's primary token is its final level, and while it
    // starts (the loader, its DLLs' initialization, user32's connection to its desktop) its main thread
    // impersonates the initial token, which lockdown reverts. For a role in an AppContainer the kernel makes the
    // primary token from the creation attributes, and the initial token is made one (MakeTokens).
    let container = super::appcontainer::of(spec.role, spec.program);
    let token = restricted_token(policy.final_token, policy.lockdown_default_dacl);
    let initial = restricted_token(policy.initial_token, policy.lockdown_default_dacl);
    let (token, initial) = match &container {
        Some(c) => {
            // The loader maps the program's image under the AppContainer token, so its package reads and
            // executes it, as sandbox_win.cc's AddAppContainerProfileToConfig checks Chromium's can.
            c.grant(spec.program, FILE_GENERIC_READ | FILE_GENERIC_EXECUTE);
            // The files the program names to its lockdown, which checks each is readable.
            for path in spec.read {
                c.grant(path, FILE_GENERIC_READ);
            }
            (token, c.impersonation_token(&initial))
        }
        None => {
            assert!(
                spec.read.is_empty(),
                "the {:?} role is granted no file on Windows: only the network role's AppContainer package \
                 takes a grant, and the other roles' restricted tokens read no user file",
                spec.role
            );
            let mut imp: HANDLE = std::ptr::null_mut();
            // SAFETY: a token this function owns and a writable handle slot.
            let r = unsafe {
                DuplicateTokenEx(
                    raw(&initial),
                    TOKEN_ALL_ACCESS,
                    std::ptr::null(),
                    SecurityImpersonation,
                    TokenImpersonation,
                    &mut imp,
                )
            };
            check(r, "DuplicateTokenEx");
            (token, owned(imp, "DuplicateTokenEx"))
        }
    };
    let job = job(policy.process_memory);
    // A handle the program inherits beside its channel: a duplicate of `h` with `access`, or with `h`'s own for 0.
    let inherited = |h: HANDLE, access: u32, what: &str| {
        let options = match access {
            0 => windows_sys::Win32::Foundation::DUPLICATE_SAME_ACCESS,
            _ => 0,
        };
        let mut dup: HANDLE = std::ptr::null_mut();
        // SAFETY: duplicating this process's own handle into this process.
        let r = unsafe {
            windows_sys::Win32::Foundation::DuplicateHandle(
                GetCurrentProcess(),
                h,
                GetCurrentProcess(),
                &mut dup,
                access,
                1,
                options,
            )
        };
        check(r, what);
        owned(dup, what)
    };
    // The network role keeps the spawner's stderr, which the zone does not relay.
    let stderr = if spec.role == Role::Network {
        // SAFETY: reading a standard handle slot.
        let h = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then(|| inherited(h, 0, "duplicating stderr"))
    } else {
        None
    };
    let code = spec.code.map(|c| {
        assert!(
            matches!(spec.role, Role::Engine | Role::Chrome),
            "only an engine maps code of its spawner's"
        );
        inherited(
            c.0.handle(),
            super::code_file::GRANTED,
            "duplicating the code file",
        )
    });
    // SAFETY: the channel's child end is this function's to mark inheritable.
    check(
        unsafe { SetHandleInformation(chan.handle(), HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) },
        "marking the channel inheritable",
    );
    let mut handles = vec![chan.handle()];
    if let Some(e) = &stderr {
        handles.push(raw(e));
    }
    if let Some(c) = &code {
        handles.push(raw(c));
    }
    let contained = container.as_ref().map(|c| c.creation_attributes());
    let attributes: &[&str] = if contained.is_some() {
        &[
            "handle list",
            "mitigation policy",
            "component filter",
            "security capabilities",
            "all application packages policy",
        ]
    } else {
        &["handle list", "mitigation policy", "component filter"]
    };
    let mitigations = mitigations::supported(policy.creation);
    // The second word is passed only where a flag of it is asked for, as ConvertProcessMitigationsToPolicy does:
    // UpdateProcThreadAttribute refuses one that is zero.
    let mitigations = &mitigations[..if mitigations[1] == 0 { 1 } else { 2 }];
    // MITIGATION_KTM_COMPONENT: no kernel transaction manager.
    let filter = COMPONENT_FILTER {
        ComponentFlags: COMPONENT_KTM,
    };
    let count = attributes.len() as u32;
    let mut size = 0usize;
    // SAFETY: a size query.
    unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), count, 0, &mut size) };
    let mut attrs = vec![0u64; size.div_ceil(8)];
    let list: LPPROC_THREAD_ATTRIBUTE_LIST = attrs.as_mut_ptr().cast();
    // SAFETY: `attrs` is writable for `size` bytes and outlives the list's use.
    check(
        unsafe { InitializeProcThreadAttributeList(list, count, 0, &mut size) },
        "InitializeProcThreadAttributeList",
    );
    // SAFETY: `handles`, `mitigations`, `filter` and `contained` outlive CreateProcessAsUserW, which reads them.
    unsafe {
        check(
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr().cast(),
                handles.len() * size_of::<HANDLE>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ),
            "the inherited handle list",
        );
        check(
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
                mitigations.as_ptr().cast(),
                size_of_val(mitigations),
                std::ptr::null_mut(),
                std::ptr::null(),
            ),
            "the mitigation policies",
        );
        check(
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_COMPONENT_FILTER as usize,
                (&raw const filter).cast(),
                size_of::<COMPONENT_FILTER>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ),
            "the component filter",
        );
        if let Some(a) = &contained {
            check(
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                    (&a.capabilities as *const SECURITY_CAPABILITIES).cast(),
                    size_of::<SECURITY_CAPABILITIES>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ),
                "the AppContainer's security capabilities",
            );
            check(
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY as usize,
                    (&a.all_application_packages as *const u32).cast(),
                    size_of::<u32>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ),
                "the AppContainer's low-privilege policy",
            );
        }
    }
    let mut si = STARTUPINFOEXW::default();
    si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = chan.handle();
    si.StartupInfo.hStdOutput = code.as_ref().map_or(std::ptr::null_mut(), raw);
    si.StartupInfo.hStdError = stderr.as_ref().map_or(std::ptr::null_mut(), raw);
    si.lpAttributeList = list;
    si.StartupInfo.lpDesktop = super::desktop::alternate_desktop().as_ptr().cast_mut();
    let app = wide(spec.program.as_os_str());
    let mut cmd = command_line(spec.args);
    let env = environment(spec.env);
    let block = environment_block(&env);
    // No console, as Chromium 155's sandbox creates its targets (broker_services.cc): a console's Ctrl+C, break
    // or close reaches the spawner alone, which ends its sandboxes in its own order.
    let flags = CREATE_SUSPENDED
        | EXTENDED_STARTUPINFO_PRESENT
        | CREATE_UNICODE_ENVIRONMENT
        | DETACHED_PROCESS
        | match spec.priority {
            Priority::UserBlocking => 0,
            // Windows runs a lower class only on a core no higher one wants, so this is enough for the person's work to
            // come first. Chromium's IDLE_PRIORITY_CLASS would put solving behind every other program's too.
            Priority::BestEffort => BELOW_NORMAL_PRIORITY_CLASS,
        };
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: every pointer names a live buffer; the process starts suspended, in no job yet.
    let r = unsafe {
        CreateProcessAsUserW(
            raw(&token),
            app.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            flags,
            block.as_ptr().cast(),
            std::ptr::null(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    let failed = (r == 0).then(last_error);
    // SAFETY: the list was initialized above.
    unsafe { DeleteProcThreadAttributeList(list) };
    if let Some(e) = failed {
        // The call's own inputs, names only: a value may carry a proxy's credentials.
        let names: Vec<String> = env
            .iter()
            .map(|entry| String::from_utf16_lossy(entry_name(entry)))
            .collect();
        panic!(
            "CreateProcessAsUserW failed: {e}; the {:?} role, flags {flags:#x}, {count} creation attributes \
             {attributes:?}, an environment block naming {names:?}",
            spec.role
        );
    }
    let process = owned(pi.hProcess, "CreateProcessAsUserW's process");
    let thread = owned(pi.hThread, "CreateProcessAsUserW's thread");
    // SAFETY: a suspended process this function created.
    check(
        unsafe { AssignProcessToJobObject(raw(&job), raw(&process)) },
        "AssignProcessToJobObject",
    );
    let t = raw(&thread);
    // SAFETY: the suspended main thread's handle, which carries THREAD_SET_THREAD_TOKEN, and a token.
    check(
        unsafe { SetThreadToken(&t, raw(&initial)) },
        "SetThreadToken of the initial token",
    );
    let started = Process {
        process,
        job,
        killed: Cell::new(false),
        reaped: false,
    };
    // broker_services.cc's CheckImpersonationToken: the kernel lowers an impersonation it does not allow to
    // identification, under which the loader opens no file, so the program would die in its loader.
    let level = impersonation_level(t);
    if level != SecurityImpersonation {
        // Dropping the suspended process ends its job.
        drop(started);
        return Err(crate::Refused(format!(
            "the sandboxed program's main thread holds its initial token at impersonation level {level}, not \
             SecurityImpersonation: this system lowered the impersonation broker_services.cc's \
             CheckImpersonationToken requires"
        )));
    }
    // SAFETY: the suspended main thread; u32::MAX is the failure answer.
    let resumed = unsafe { ResumeThread(t) };
    assert!(resumed != u32::MAX, "ResumeThread failed: {}", last_error());
    Ok(started)
}

impl Process {
    /// The program's process id: the job holds it alone.
    pub(crate) fn pids(&self) -> Vec<u32> {
        // SAFETY: a process handle this process owns.
        vec![unsafe { windows_sys::Win32::System::Threading::GetProcessId(self.process()) }]
    }

    pub(crate) fn process(&self) -> HANDLE {
        raw(&self.process)
    }

    pub(crate) fn job(&self) -> HANDLE {
        raw(&self.job)
    }

    /// The bytes the program may still commit: the least process limit of the jobs that hold it, its own and the
    /// one the zone itself runs in, which nests it, less what it holds (PrivateUsage).
    /// Named residual. Not covered: a launcher's job-wide JobMemoryLimit, which every process of the zone shares.
    /// Next diff builds: that limit less the job's own usage, in platform::commit_room. Absence shows as: an
    /// instance's `ramLimitSource` reading `growth-refused` on a Windows host started under such a job.
    pub(crate) fn commit_room(&self) -> u64 {
        let mut nested = 0;
        // SAFETY: the pseudo-handle of this process, any job, and a writable BOOL.
        let r = unsafe { IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &mut nested) };
        check(r, "IsProcessInJob");
        let launcher = if nested != 0 {
            process_limit(std::ptr::null_mut())
        } else {
            u64::MAX
        };
        let mut held = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // SAFETY: a process handle this process owns and a writable struct of the size passed, which starts as
        // PROCESS_MEMORY_COUNTERS does.
        let r = unsafe { K32GetProcessMemoryInfo(self.process(), (&raw mut held).cast(), held.cb) };
        check(r, "GetProcessMemoryInfo");
        process_limit(self.job())
            .min(launcher)
            .saturating_sub(held.PrivateUsage as u64)
    }

    /// Ends the job and every process in it.
    pub(crate) fn kill(&self) {
        self.killed.set(true);
        // SAFETY: the job handle this process owns.
        check(
            unsafe { TerminateJobObject(self.job(), KILLED) },
            "TerminateJobObject",
        );
    }

    /// How the program ended, once it has; None while it runs. Never blocks.
    pub(crate) fn try_reap(&mut self) -> Option<Exit> {
        assert!(!self.reaped, "a sandbox is reaped once");
        // SAFETY: a process handle this process owns.
        match unsafe { WaitForSingleObject(self.process(), 0) } {
            WAIT_TIMEOUT => return None,
            WAIT_OBJECT_0 => {}
            w => panic!(
                "waiting on a sandboxed process answered {w}: {}",
                last_error()
            ),
        }
        let mut code = 0u32;
        // SAFETY: a writable exit code.
        check(
            unsafe { GetExitCodeProcess(self.process(), &mut code) },
            "GetExitCodeProcess",
        );
        assert!(
            code != STILL_ACTIVE as u32,
            "a signaled process reports itself active"
        );
        self.reaped = true;
        Some(if self.killed.get() && code == KILLED {
            Exit::Killed
        } else if code >= 0xC000_0000 {
            Exit::Terminated(code as i32)
        } else {
            Exit::Code(code as i32)
        })
    }

    pub(crate) fn end(mut self, grace: Duration) -> Exit {
        let ms = u32::try_from(grace.as_millis()).unwrap_or(INFINITE - 1);
        // SAFETY: a process handle this process owns.
        if unsafe { WaitForSingleObject(self.process(), ms) } != WAIT_OBJECT_0 {
            self.kill();
            // SAFETY: as above; a terminated job's process ends.
            unsafe { WaitForSingleObject(self.process(), INFINITE) };
        }
        self.try_reap()
            .expect("a process whose handle is signaled has ended")
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !self.reaped {
            self.kill();
            // SAFETY: a process handle this process owns.
            unsafe { WaitForSingleObject(self.process(), INFINITE) };
        }
    }
}
