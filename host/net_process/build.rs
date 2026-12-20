//! Links libcurl-impersonate and states its option numbers from its own headers.
//!
//! The stack is the one engine/curl_impersonate.mjs builds from pinned sources: APICLIENT_CURL_INCLUDE is its
//! include directory, APICLIENT_CURL_LIB its static archive, and APICLIENT_CURL_LIBS what the archive links
//! (curl's Libs.private, whitespace-separated `-L<dir>`, `-l<name>`, `-framework <name>` and file paths). A
//! static archive is searched once, so those follow the archive on the link line, in their order.
//!
//! The constants src/curl.rs uses are evaluated from curl.h's and multi.h's own `#define`s, `CURLOPT(...)`
//! entries and enum entries, so an option number is the header's and never a copy: curl-impersonate's options
//! are its fork's numbering, which no upstream table holds.

use std::collections::HashMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "../build_revision.rs"]
mod build_revision;

/// Every constant src/curl.rs reads, by its name in curl.h or multi.h.
const NAMES: &[&str] = &[
    "CURLE_OK",
    "CURL_GLOBAL_DEFAULT",
    "CURL_ERROR_SIZE",
    "CURL_HTTP_VERSION_1_0",
    "CURL_HTTP_VERSION_1_1",
    "CURL_HTTP_VERSION_2_0",
    "CURL_SSLVERSION_TLSv1_2",
    "CURL_SSLVERSION_MAX_DEFAULT",
    "CURLINFO_RESPONSE_CODE",
    "CURLINFO_HTTP_VERSION",
    "CURLINFO_HEADER_OUT",
    "CURLINFO_DATA_OUT",
    "CURLOPT_VERBOSE",
    "CURLOPT_DEBUGFUNCTION",
    "CURLOPT_DEBUGDATA",
    "CURLOPT_URL",
    "CURLOPT_HTTPHEADER",
    "CURLOPT_HTTPHEADER_ORDER",
    "CURLOPT_STREAM_WEIGHT",
    "CURLOPT_WRITEFUNCTION",
    "CURLOPT_WRITEDATA",
    "CURLOPT_HEADERFUNCTION",
    "CURLOPT_HEADERDATA",
    "CURLOPT_ERRORBUFFER",
    "CURLOPT_NOBODY",
    "CURLOPT_HTTPGET",
    "CURLOPT_POSTFIELDS",
    "CURLOPT_POSTFIELDSIZE_LARGE",
    "CURLOPT_CUSTOMREQUEST",
    "CURLOPT_RESOLVE",
    "CURLOPT_CAINFO",
    "CURLOPT_HTTP_CONTENT_DECODING",
    "CURLOPT_ACCEPT_ENCODING",
    "CURLOPT_HTTP_TRANSFER_DECODING",
    "CURLOPT_FOLLOWLOCATION",
    "CURLOPT_HTTP_VERSION",
    "CURLOPT_SSLVERSION",
    "CURLOPT_SSL_CIPHER_LIST",
    "CURLOPT_SSL_EC_CURVES",
    "CURLOPT_TLS_KEY_SHARES_LIMIT",
    "CURLOPT_SSL_SIGNATURE_ALGORITHMS",
    "CURLOPT_SSL_CERT_COMPRESSION",
    "CURLOPT_SSL_ENABLE_ALPN",
    "CURLOPT_SSL_ENABLE_ALPS",
    "CURLOPT_TLS_USE_NEW_ALPS_CODEPOINT",
    "CURLOPT_SSL_ENABLE_TICKET",
    "CURLOPT_TLS_SIGNED_CERT_TIMESTAMPS",
    "CURLOPT_TLS_STATUS_REQUEST",
    "CURLOPT_TLS_GREASE",
    "CURLOPT_SSL_PERMUTE_EXTENSIONS",
    "CURLOPT_ECH",
    "CURLOPT_SSL_CTX_FUNCTION",
    "CURLOPT_HTTP2_SETTINGS",
    "CURLOPT_HTTP2_WINDOW_UPDATE",
    "CURLOPT_HTTP2_PSEUDO_HEADERS_ORDER",
    "CURLOPT_STREAM_EXCLUSIVE",
    "CURLOPT_SHARE",
    "CURLOPT_PIPEWAIT",
    "CURLOPT_PROXY",
    "CURLOPT_NOPROXY",
    "CURLOPT_OPENSOCKETFUNCTION",
    "CURLOPT_OPENSOCKETDATA",
    "CURLOPT_SOCKOPTFUNCTION",
    "CURLSOCKTYPE_IPCXN",
    "CURL_SOCKOPT_ALREADY_CONNECTED",
    "CURLM_OK",
    "CURL_WAIT_POLLIN",
    "CURL_WAIT_POLLOUT",
    "CURLMSG_DONE",
    "CURLMOPT_MAX_HOST_CONNECTIONS",
    "CURLSHE_OK",
    "CURLSHOPT_SHARE",
    "CURL_LOCK_DATA_DNS",
    "CURL_LOCK_DATA_SSL_SESSION",
    "CURL_LOCK_DATA_CONNECT",
];

fn var(name: &str) -> String {
    println!("cargo::rerun-if-env-changed={name}");
    env::var(name).unwrap_or_else(|_| {
        panic!("{name} is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds")
    })
}

/// A header with its comments removed and its continued lines joined.
fn header_text(path: &Path) -> String {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw.as_str();
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        let end = rest[i..]
            .find("*/")
            .unwrap_or_else(|| panic!("{}: an unterminated comment", path.display()));
        out.push(' ');
        rest = &rest[i + end + 2..];
    }
    out.push_str(rest);
    out.replace("\\\n", " ")
}

/// Each name's defining expression: `#define NAME EXPR`, `CURLOPT(NAME, TYPE, NUMBER)` as TYPE + NUMBER, and an
/// enum entry `NAME = EXPR,` or a bare `NAME,` (its predecessor plus one, or 0 as the enum's first).
fn definitions(text: &str) -> HashMap<String, String> {
    let mut defs = HashMap::new();
    let mut previous: Option<String> = None;
    let ident = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    for line in text.lines() {
        let l = line.trim();
        if let Some(d) = l.strip_prefix("#define ") {
            let (name, expr) = d.split_once(char::is_whitespace).unwrap_or((d, ""));
            if ident(name) && !expr.trim().is_empty() {
                defs.entry(name.to_owned())
                    .or_insert_with(|| expr.trim().to_owned());
            }
            previous = None;
        } else if let Some(args) = l.strip_prefix("CURLOPT(").and_then(|a| a.split_once(')')) {
            let parts: Vec<&str> = args.0.split(',').map(str::trim).collect();
            if parts.len() == 3 && ident(parts[0]) {
                defs.insert(parts[0].to_owned(), format!("{} + {}", parts[1], parts[2]));
            }
            previous = None;
        } else if let Some(entry) = l.strip_suffix(',') {
            match entry.split_once('=') {
                Some((name, expr)) if ident(name.trim()) => {
                    defs.insert(name.trim().to_owned(), expr.trim().to_owned());
                    previous = Some(name.trim().to_owned());
                }
                None if ident(entry) && previous.is_some() => {
                    let p = previous.replace(entry.to_owned()).unwrap_or_default();
                    // An enum's first entry with no value is 0 (C11 §6.7.2.2 Enumeration specifiers).
                    let v = if p.is_empty() {
                        "0".to_owned()
                    } else {
                        format!("{p} + 1")
                    };
                    defs.insert(entry.to_owned(), v);
                }
                _ => previous = None,
            }
        } else if !l.is_empty() {
            // An enum's opening line: its first bare entry is 0.
            previous = (l.ends_with('{') && l.contains("enum")).then(String::new);
        }
    }
    defs
}

/// The integer constant expressions curl.h's and multi.h's definitions use: integer literals with an L suffix,
/// names, parentheses, unary `-`, `+`, `<<` and `|`, with C's precedence among them.
struct Eval<'a> {
    defs: &'a HashMap<String, String>,
}

impl Eval<'_> {
    fn name(&self, name: &str, depth: usize) -> i64 {
        assert!(depth < 32, "curl.h: {name} is defined in terms of itself");
        let expr = self
            .defs
            .get(name)
            .unwrap_or_else(|| panic!("curl.h defines no {name}"));
        let toks = tokens(expr);
        let mut at = 0;
        let v = self.or(&toks, &mut at, depth + 1);
        assert!(
            at == toks.len(),
            "curl.h: {name} is `{expr}`, which is not an integer expression"
        );
        v
    }
    fn or(&self, t: &[String], at: &mut usize, d: usize) -> i64 {
        let mut v = self.shift(t, at, d);
        while t.get(*at).is_some_and(|s| s == "|") {
            *at += 1;
            v |= self.shift(t, at, d);
        }
        v
    }
    fn shift(&self, t: &[String], at: &mut usize, d: usize) -> i64 {
        let mut v = self.add(t, at, d);
        while t.get(*at).is_some_and(|s| s == "<<") {
            *at += 1;
            v <<= self.add(t, at, d);
        }
        v
    }
    fn add(&self, t: &[String], at: &mut usize, d: usize) -> i64 {
        let mut v = self.primary(t, at, d);
        while t.get(*at).is_some_and(|s| s == "+") {
            *at += 1;
            v += self.primary(t, at, d);
        }
        v
    }
    fn primary(&self, t: &[String], at: &mut usize, d: usize) -> i64 {
        let tok = t
            .get(*at)
            .expect("curl.h: an expression ends early")
            .clone();
        *at += 1;
        if tok == "-" {
            return -self.primary(t, at, d);
        }
        if tok == "(" {
            let v = self.or(t, at, d);
            assert!(
                t.get(*at).is_some_and(|s| s == ")"),
                "curl.h: an unclosed parenthesis"
            );
            *at += 1;
            return v;
        }
        let digits = tok.trim_end_matches(['L', 'U', 'l', 'u']);
        if let Some(hex) = digits.strip_prefix("0x") {
            return i64::from_str_radix(hex, 16).expect("curl.h: a hexadecimal literal");
        }
        if digits.chars().all(|c| c.is_ascii_digit()) && !digits.is_empty() {
            return digits.parse().expect("curl.h: a decimal literal");
        }
        self.name(&tok, d)
    }
}

fn tokens(expr: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = expr.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '(' | ')' | '+' | '-' | '|' => out.push(c.to_string()),
            '<' => {
                assert!(chars.next() == Some('<'), "curl.h: a `<` that is not `<<`");
                out.push("<<".to_owned());
            }
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut s = c.to_string();
                while let Some(&n) = chars
                    .peek()
                    .filter(|n| n.is_ascii_alphanumeric() || **n == '_')
                {
                    s.push(n);
                    chars.next();
                }
                out.push(s);
            }
            c => panic!("curl.h: `{c}` in `{expr}` is not an integer expression"),
        }
    }
    out
}

/// A library named by its path: its directory searched and its stem linked, a `.a` or MSVC `.lib` archive
/// statically and unbundled so it stays at its place on the final link line, a `.so` dynamically. MSVC's link
/// name is the file's stem as it is (`ssl.lib` is `ssl`, `libzs.lib` is `libzs`); a Unix one drops `lib`.
fn link_file(path: &Path) {
    let file = path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or_default();
    let (stem, kind) = match (file.strip_prefix("lib"), file.strip_suffix(".lib")) {
        (Some(f), _) if f.ends_with(".a") => (&f[..f.len() - 2], "static:-bundle="),
        (Some(f), _) if f.ends_with(".so") => (&f[..f.len() - 3], "dylib="),
        (_, Some(stem)) if !stem.is_empty() => (stem, "static:-bundle="),
        _ => panic!(
            "{} is neither -L<dir>, -l<name>, -framework <name> nor a lib<name>.a, lib<name>.so or \
             <name>.lib path",
            path.display()
        ),
    };
    let dir = path.parent().expect("a library path has a directory");
    println!("cargo::rerun-if-changed={}", path.display());
    println!("cargo::rustc-link-search=native={}", dir.display());
    println!("cargo::rustc-link-lib={kind}{stem}");
}

fn main() {
    build_revision::main();
    let include = PathBuf::from(var("APICLIENT_CURL_INCLUDE"));
    let lib = PathBuf::from(var("APICLIENT_CURL_LIB"));
    let libs = var("APICLIENT_CURL_LIBS");

    let mut text = String::new();
    for name in ["curl.h", "multi.h"] {
        let header = include.join("curl").join(name);
        println!("cargo::rerun-if-changed={}", header.display());
        text.push_str(&header_text(&header));
        text.push('\n');
    }
    let defs = definitions(&text);
    let eval = Eval { defs: &defs };
    let mut consts = String::from("// Evaluated by build.rs from libcurl-impersonate's curl.h.\n");
    for name in NAMES {
        writeln!(consts, "pub const {name}: i64 = {};", eval.name(name, 0))
            .expect("a String write");
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join("curl_consts.rs"), consts).expect("writing curl_consts.rs");

    link_file(&lib);
    let args: Vec<&str> = libs.split_whitespace().collect();
    // An archive Libs.private names twice (BoringSSL's crypto, after ssl and again after ngtcp2's crypto layer)
    // is linked once, at its last place, which follows every archive that needs it: rustc refuses a second
    // `-l` with modifiers for one name.
    let last_at = |i: usize| !args[i + 1..].contains(&args[i]);
    let mut i = 0;
    while i < args.len() {
        let arg = args[i];
        if arg == "-framework" {
            let name = args
                .get(i + 1)
                .expect("Libs.private names a framework after -framework");
            println!("cargo::rustc-link-lib=framework={name}");
            i += 1;
        } else if let Some(d) = arg.strip_prefix("-L") {
            println!("cargo::rustc-link-search=native={d}");
        } else if let Some(l) = arg.strip_prefix("-l") {
            println!("cargo::rustc-link-lib={l}");
        } else if last_at(i) {
            link_file(Path::new(arg));
        }
        i += 1;
    }
}
