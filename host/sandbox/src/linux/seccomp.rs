//! A seccomp-bpf filter (Documentation/userspace-api/seccomp_filter.rst): a default-deny allowlist over the
//! x86-64 syscall table, compiled to classic BPF and installed on every thread of the process. A syscall no rule
//! names kills the process (SECCOMP_RET_KILL_PROCESS), and so does any other architecture or an x32 number, so a
//! process cannot reach the kernel through a table the allowlist was not written against.

use std::ffi::c_long;

use libc::{sock_filter, sock_fprog};

// linux/bpf_common.h's instruction classes and modes, as the u16 `code` of a sock_filter.
const BPF_LD_W_ABS: u16 = (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16;
const BPF_ALU_AND_K: u16 = (libc::BPF_ALU | libc::BPF_AND | libc::BPF_K) as u16;
const BPF_JMP_JEQ_K: u16 = (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16;
const BPF_JMP_JGE_K: u16 = (libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K) as u16;
const BPF_RET_K: u16 = (libc::BPF_RET | libc::BPF_K) as u16;

/// `struct seccomp_data` offsets: the syscall number, the audit architecture, and the six arguments.
const DATA_NR: u32 = 0;
const DATA_ARCH: u32 = 4;
const fn data_arg(i: u8) -> u32 {
    16 + 8 * i as u32
}

/// linux/audit.h's AUDIT_ARCH_X86_64 (EM_X86_64 | __AUDIT_ARCH_64BIT | __AUDIT_ARCH_LE).
const AUDIT_ARCH_X86_64: u32 = 0xC000_003E;
/// asm/unistd.h's __X32_SYSCALL_BIT: an x32 syscall is a 64-bit-arch number with this bit set.
const X32_SYSCALL_BIT: u32 = 0x4000_0000;

const RET_KILL_PROCESS: u32 = libc::SECCOMP_RET_KILL_PROCESS;
const RET_ALLOW: u32 = libc::SECCOMP_RET_ALLOW;
const RET_ERRNO: u32 = libc::SECCOMP_RET_ERRNO;

/// A condition on one argument: `(args[arg] & mask) == value`, over all 64 bits.
#[derive(Clone, Copy, Debug)]
pub struct ArgMask {
    pub arg: u8,
    pub mask: u64,
    pub value: u64,
}

impl ArgMask {
    /// `args[arg] == value`.
    pub const fn eq(arg: u8, value: u64) -> ArgMask {
        ArgMask {
            arg,
            mask: u64::MAX,
            value,
        }
    }

    /// An argument the kernel reads as 32 bits is `value`, but for the bits of `any`.
    pub const fn int(arg: u8, value: i32, any: i32) -> ArgMask {
        ArgMask {
            arg,
            mask: !(any as u32) as u64,
            value: value as u32 as u64,
        }
    }

    /// No bit of `bits` is set in `args[arg]`.
    pub const fn clear(arg: u8, bits: u64) -> ArgMask {
        ArgMask {
            arg,
            mask: bits,
            value: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Allow,
    Errno(u16),
}

struct Rule {
    nr: u32,
    conds: Vec<ArgMask>,
    action: Action,
}

/// An allowlist. Rules for one syscall are tried in the order added and the first whose every condition holds
/// decides; a syscall whose every rule fails, or that no rule names, kills the process.
#[derive(Default)]
pub struct Filter {
    rules: Vec<Rule>,
}

fn nr_of(nr: c_long) -> u32 {
    let n = u32::try_from(nr).expect("a syscall number is a non-negative 32-bit value");
    assert!(
        n & X32_SYSCALL_BIT == 0,
        "syscall {n} is an x32 number, which the filter kills"
    );
    n
}

const fn stmt(code: u16, k: u32) -> sock_filter {
    sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

const fn jump(code: u16, k: u32, jt: u8, jf: u8) -> sock_filter {
    sock_filter { code, jt, jf, k }
}

impl Filter {
    pub fn new() -> Filter {
        Filter::default()
    }

    fn rule(&mut self, nr: c_long, conds: &[ArgMask], action: Action) -> &mut Filter {
        for c in conds {
            assert!(c.arg < 6, "a syscall has six arguments, not {}", c.arg + 1);
            assert!(
                c.value & !c.mask == 0,
                "a condition's value {:#x} sets bits outside its mask {:#x}, so it can never hold",
                c.value,
                c.mask
            );
        }
        self.rules.push(Rule {
            nr: nr_of(nr),
            conds: conds.to_vec(),
            action,
        });
        self
    }

    /// Allows `nr` whatever its arguments.
    pub fn allow(&mut self, nr: c_long) -> &mut Filter {
        self.rule(nr, &[], Action::Allow)
    }

    /// Allows `nr` when every condition holds.
    pub fn allow_if(&mut self, nr: c_long, conds: &[ArgMask]) -> &mut Filter {
        self.rule(nr, conds, Action::Allow)
    }

    /// Answers `nr` with -`errno` without entering the kernel's implementation.
    pub fn errno(&mut self, nr: c_long, errno: i32) -> &mut Filter {
        let e = u16::try_from(errno).expect("an errno is a 16-bit positive value");
        assert!(e > 0, "an errno answer of 0 would report success");
        self.rule(nr, &[], Action::Errno(e))
    }

    /// The classic BPF program. Each rule reloads the syscall number, since a condition clobbers the
    /// accumulator, and a failing test jumps to the next rule.
    pub fn program(&self) -> Vec<sock_filter> {
        let mut p = vec![
            stmt(BPF_LD_W_ABS, DATA_ARCH),
            jump(BPF_JMP_JEQ_K, AUDIT_ARCH_X86_64, 1, 0),
            stmt(BPF_RET_K, RET_KILL_PROCESS),
            stmt(BPF_LD_W_ABS, DATA_NR),
            jump(BPF_JMP_JGE_K, X32_SYSCALL_BIT, 0, 1),
            stmt(BPF_RET_K, RET_KILL_PROCESS),
        ];
        for r in &self.rules {
            let mut body: Vec<sock_filter> = Vec::new();
            for c in &r.conds {
                for (half, mask, value) in [
                    (4, (c.mask >> 32) as u32, (c.value >> 32) as u32),
                    (0, c.mask as u32, c.value as u32),
                ] {
                    if mask == 0 {
                        continue;
                    }
                    body.push(stmt(BPF_LD_W_ABS, data_arg(c.arg) + half));
                    body.push(stmt(BPF_ALU_AND_K, mask));
                    // The jf offset is filled in below, once the body's length is known.
                    body.push(jump(BPF_JMP_JEQ_K, value, 0, 0));
                }
            }
            body.push(stmt(
                BPF_RET_K,
                match r.action {
                    Action::Allow => RET_ALLOW,
                    Action::Errno(e) => RET_ERRNO | u32::from(e),
                },
            ));
            let len = body.len();
            for (i, ins) in body.iter_mut().enumerate() {
                if ins.code == BPF_JMP_JEQ_K {
                    ins.jf = u8::try_from(len - 1 - i)
                        .expect("a rule's body fits a classic BPF jump of 255 instructions");
                }
            }
            p.push(stmt(BPF_LD_W_ABS, DATA_NR));
            p.push(jump(
                BPF_JMP_JEQ_K,
                r.nr,
                0,
                u8::try_from(len)
                    .expect("a rule's body fits a classic BPF jump of 255 instructions"),
            ));
            p.extend(body);
        }
        p.push(stmt(BPF_RET_K, RET_KILL_PROCESS));
        // linux/bpf_common.h's BPF_MAXINSNS.
        assert!(
            p.len() <= 4096,
            "the filter is {} instructions, over the kernel's 4096",
            p.len()
        );
        p
    }

    /// Sets no_new_privs and installs the filter on every thread of the process (SECCOMP_FILTER_FLAG_TSYNC).
    /// A refusal is fatal: a process that asked for this filter does not run without it.
    pub fn install(&self) {
        let prog = self.program();
        let fprog = sock_fprog {
            len: u16::try_from(prog.len()).expect("the filter's length fits sock_fprog's u16"),
            filter: prog.as_ptr().cast_mut(),
        };
        super::no_new_privs();
        // SAFETY: `fprog` points at `prog`, which outlives the call; the kernel copies the program.
        let r = unsafe {
            libc::syscall(
                libc::SYS_seccomp,
                libc::SECCOMP_SET_MODE_FILTER,
                libc::SECCOMP_FILTER_FLAG_TSYNC,
                &fprog as *const sock_fprog,
            )
        };
        assert!(
            r == 0,
            "the kernel refused the seccomp filter (answer {r}, {}); a positive answer names a thread that \
             could not be synchronized",
            std::io::Error::last_os_error()
        );
    }
}
