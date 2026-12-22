//! The host binary's build script: the source revision (build_revision.rs), and on Windows its delay-loaded
//! system DLLs. Every sandboxed role runs this same binary, and a role under win32k lockdown cannot initialize
//! user32.dll, which the window's crates import, so the process would end before main (STATUS_DLL_INIT_FAILED).
//! The DLLs that load user32 are delay-loaded instead, as Chromium's build/config/win/BUILD.gn requires of
//! chrome.exe, and load at their first call, which only the zone's window makes.

#[path = "build_revision.rs"]
mod build_revision;

/// build/config/win/BUILD.gn's delayloads_except_dbghelp at Chromium 159.0.8154.112: "to avoid unconditionally
/// loading user32.dll - we require that the following dlls are all delayloaded".
const LOADS_USER32: &[&str] = &[
    "user32.dll",
    "gdi32.dll",
    "comctl32.dll",
    "comdlg32.dll",
    "cryptui.dll",
    "d3d9.dll",
    "dwmapi.dll",
    "imm32.dll",
    "msi.dll",
    "ole32.dll",
    "oleacc.dll",
    "rstrtmgr.dll",
    "shell32.dll",
    "shlwapi.dll",
    "uxtheme.dll",
];

fn main() {
    build_revision::main();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for dll in LOADS_USER32 {
            println!("cargo::rustc-link-arg=/DELAYLOAD:{dll}");
        }
        // A DLL of the list this binary does not import is ignored, as build/config/compiler/BUILD.gn's
        // common_linker_setup has the linker do (LNK4199).
        println!("cargo::rustc-link-arg=/IGNORE:4199");
        println!("cargo::rustc-link-lib=delayimp");
    }
}
