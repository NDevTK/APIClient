//! Chromium's CHECK and DCHECK (base/check.h) in Rust. `debug_assert!` is DCHECK: armed in the dev profile, compiled
//! out in release. `assert!`, `panic!` and `expect` are CHECK: always fatal, and with `panic = "abort"` the
//! process ends at the violated invariant. `dfail!` is DFAIL: fatal in dev, and in release it records its site
//! as reached and continues on the code beneath it. Every record is one JSON line written with one write(2), whichever process
//! writes it.

use std::io::Write;
use std::panic::PanicHookInfo;
use std::sync::OnceLock;

/// Where this process's records go instead of stderr, once `route_records` names it.
static SINK: OnceLock<fn(&[u8])> = OnceLock::new();

/// Sends every later record to `sink`: a sandboxed process has no stderr, and hands its records to the zone.
pub fn route_records(sink: fn(&[u8])) {
    assert!(SINK.set(sink).is_ok(), "a process routes its records once");
}

/// How a person hears why this process ends, once `route_person` names it.
static PERSON: OnceLock<fn(&str)> = OnceLock::new();

/// Tells the person by `how` what ends this process, beside its record: one who started it from no console has nothing else of that.
pub fn route_person(how: fn(&str)) {
    assert!(PERSON.set(how).is_ok(), "a process tells its person once");
}

/// Tells the person that this process ends for that.
pub fn tells_person(why: &str) {
    if let Some(how) = PERSON.get() {
        how(why);
    }
}

/// RFC 8259 §7 Strings: `"`, `\` and every code point below U+0020 escaped, every other character as is.
fn json_string(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
}

/// `<tag> {"phase":<phase>,"cond":<cond>,"at":"<file>:<line>","reason":<reason>}` and a newline.
pub fn record(tag: &str, phase: &str, cond: &str, file: &str, line: u32, reason: &str) -> String {
    let mut r = String::with_capacity(reason.len() + 96);
    r.push_str(tag);
    r.push_str(" {\"phase\":\"");
    json_string(&mut r, phase);
    r.push_str("\",\"cond\":\"");
    json_string(&mut r, cond);
    r.push_str("\",\"at\":\"");
    json_string(&mut r, &format!("{file}:{line}"));
    r.push_str("\",\"reason\":\"");
    json_string(&mut r, reason);
    r.push_str("\"}\n");
    r
}

/// Writes `rec` to stderr in one call after flushing stdout, so the record follows every line the run printed
/// before it, or to the routed sink. A failed write leaves nothing to report it through, so the process aborts.
pub fn emit(rec: &str) {
    if let Some(sink) = SINK.get() {
        sink(rec.as_bytes());
        return;
    }
    if std::io::stdout().flush().is_err() || std::io::stderr().write_all(rec.as_bytes()).is_err() {
        std::process::abort();
    }
}

fn panic_record(info: &PanicHookInfo<'_>) {
    let reason = match (
        info.payload().downcast_ref::<&str>(),
        info.payload().downcast_ref::<String>(),
    ) {
        (Some(s), _) => (*s).to_owned(),
        (None, Some(s)) => s.clone(),
        (None, None) => String::from("a panic with a payload that is not text"),
    };
    let (file, line) = info
        .location()
        .map_or(("unknown", 0), |l| (l.file(), l.line()));
    emit(&record("@E", "assert", "panic", file, line, &reason));
    tells_person(&reason);
}

/// Installs the hook that writes a panic as an `@E` record. Called first thing in every binary of the host.
pub fn install() {
    std::panic::set_hook(Box::new(panic_record));
}

/// `install`, then abort(3) once the record is written, so a panic ends the process even where the build
/// unwinds (a test target): for a sandboxed process, whose panic is a crash its spawner reports.
pub fn install_fatal() {
    std::panic::set_hook(Box::new(|info| {
        panic_record(info);
        std::process::abort();
    }));
}

/// Release DFAIL: one `@GAP` record per crossing, naming the construct's site and message.
pub fn gap_reached(file: &str, line: u32, msg: &str) {
    emit(&record("@GAP", "gap", "unreachable", file, line, msg));
}

/// DFAIL(msg): a point control should never reach, or a capability not built. Panics in the dev profile;
/// in release records the site and continues on the code beneath it.
#[macro_export]
macro_rules! dfail {
    ($msg:expr) => {
        if cfg!(debug_assertions) {
            panic!("{}", $msg);
        } else {
            $crate::gap_reached(file!(), line!(), $msg);
        }
    };
}
