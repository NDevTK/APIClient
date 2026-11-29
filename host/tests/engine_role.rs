//! The shipped binary's own engine role under its sandbox: `apiclient-host --sandbox-selftest` starts this
//! binary as an engine process, which locks down, seals and ends. The process tests' stand-ins are test
//! binaries, so a library the real binary loads at startup (user32.dll under Windows' win32k lockdown, say)
//! meets the role's policy here alone. On macOS the backend's residual refuses, and the refusal is the result.

#[test]
fn the_engine_role_starts_seals_and_ends() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_apiclient-host"))
        .arg("--sandbox-selftest")
        .output()
        .expect("apiclient-host runs");
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    if cfg!(target_os = "macos") {
        assert!(
            stderr.contains("\"Refused\"") && stderr.contains("macOS sandbox backend"),
            "the macOS backend's residual did not refuse: {stdout}{stderr}"
        );
        return;
    }
    assert!(
        out.status.success()
            && stdout
                .contains("sandbox selftest: the engine role started, sealed and ended Code(0)"),
        "the engine role's self-test failed ({:?}): {stdout}{stderr}",
        out.status
    );
}
