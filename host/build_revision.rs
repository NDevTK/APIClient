//! The build script every workspace member runs (net_process's own build.rs calls it): the source revision the
//! member is compiled from, APICLIENT_REVISION, is part of its fingerprint, so a build of another revision in a
//! shared target directory recompiles the member, whatever the sources' modification times say. Cargo judges a
//! member's freshness by those times, and a snapshot checked out before another revision's build would otherwise
//! take that build's artifacts as its own. The value reaches the code as `env!("APICLIENT_REVISION")`, which
//! each binary states in its `--version` line. engine/native_host.mjs's sourceRevision computes it.
//!
//! The build script's own binary is a unit cargo also judges by modification times, and the snapshots of every
//! revision share it, so the script reads the revision at its compile too: rustc records an `option_env!` read
//! in the script's dep-info, cargo recompiles the script when the value changes, and main asserts that the
//! script running is the one compiled for the revision it builds.

/// The revision this build script was compiled for.
const COMPILED_FOR: Option<&str> = option_env!("APICLIENT_REVISION");

pub fn main() {
    println!("cargo::rerun-if-env-changed=APICLIENT_REVISION");
    let revision = std::env::var("APICLIENT_REVISION").unwrap_or_else(|e| {
        panic!(
            "APICLIENT_REVISION is not set ({e}): a member's artifacts are named by the source revision they are \
             compiled from; set it to `node engine/native_host.mjs --revision`'s output"
        )
    });
    assert!(
        !revision.is_empty() && revision.bytes().all(|b| b.is_ascii_hexdigit()),
        "APICLIENT_REVISION is `{revision}`, not a hexadecimal source revision"
    );
    assert!(
        COMPILED_FOR == Some(revision.as_str()),
        "this build script was compiled for revision {COMPILED_FOR:?} and runs for {revision}: cargo did not \
         recompile it when APICLIENT_REVISION changed"
    );
    println!("cargo::rustc-env=APICLIENT_REVISION={revision}");
    // The triple the member is compiled for, which the engine module it runs is compiled for too (instance.rs).
    let target =
        std::env::var("TARGET").expect("cargo states the target of what a build script builds");
    println!("cargo::rustc-env=APICLIENT_TARGET={target}");
}
