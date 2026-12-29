//! The host binary's build script, for Windows: its resources, and its delay-loaded system DLLs. The resources are what Explorer and the task
//! manager show of the program, its icon and its name, in the format that the linker takes (.res, "Resource File Formats" of Microsoft Learn).
//!
//! Every sandboxed role runs this same binary, and a role under win32k lockdown cannot initialize
//! user32.dll, which the window's crates import, so the process would end before main (STATUS_DLL_INIT_FAILED).
//! The DLLs that load user32 are delay-loaded instead, as Chromium's build/config/win/BUILD.gn requires of
//! chrome.exe, and load at their first call, which only the zone's window makes.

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

const ICON: &str = "icon/apiclient.ico";

/// RT_ICON, RT_GROUP_ICON and RT_VERSION.
const TYPES: [u16; 3] = [3, 14, 16];

fn words(of: &str) -> Vec<u8> {
    of.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn padded(mut of: Vec<u8>) -> Vec<u8> {
    of.resize(of.len().next_multiple_of(4), 0);
    of
}

/// RESOURCEHEADER with the data behind it, of a resource by the numbers of its type and its name, in no language.
fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let mut all = Vec::new();
    all.extend((data.len() as u32).to_le_bytes());
    all.extend(32u32.to_le_bytes());
    for number in [0xffff, kind, 0xffff, name] {
        all.extend(number.to_le_bytes());
    }
    // Neither a version nor flags, and characteristics of nobody's.
    all.extend([0; 16]);
    all.extend(data);
    padded(all)
}

/// Each picture of an .ico file, and the list of them, which has their numbers where the file has their places.
fn icons(file: &[u8]) -> Vec<u8> {
    let count = usize::from(u16::from_le_bytes([file[4], file[5]]));
    let (mut all, mut list) = (Vec::new(), file[..6].to_vec());
    for (entry, number) in file[6..].chunks(16).take(count).zip(1u16..) {
        let at =
            |from: usize| u32::from_le_bytes(entry[from..from + 4].try_into().unwrap()) as usize;
        let (size, from) = (at(8), at(12));
        all.extend(resource(TYPES[0], number, &file[from..from + size]));
        list.extend(&entry[..12]);
        list.extend(number.to_le_bytes());
    }
    all.extend(resource(TYPES[1], 1, &list));
    all
}

/// A block of VS_VERSIONINFO: its key, a value of so many units, which is text or not, and the blocks in it.
fn block(key: &str, (value, count, is_text): (&[u8], usize, bool), inner: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![0, 0];
    all.extend((count as u16).to_le_bytes());
    all.extend(u16::from(is_text).to_le_bytes());
    all.extend(words(key));
    all = padded(all);
    all.extend(value);
    for of in inner {
        all = padded(all);
        all.extend(of);
    }
    let length = all.len() as u16;
    all[..2].copy_from_slice(&length.to_le_bytes());
    all
}

/// VS_VERSIONINFO with the program's name, in US English and Unicode, with each string that "VERSIONINFO resource" of Microsoft Learn requires:
/// .NET's FileVersionInfo has none of them where there is no FileVersion.
fn version(revision: &str) -> Vec<u8> {
    const NOTHING: (&[u8], usize, bool) = (&[], 0, true);
    let texts = [
        ("CompanyName", "APIClient"),
        ("FileDescription", "APIClient"),
        ("FileVersion", revision),
        ("InternalName", "apiclient-host"),
        ("OriginalFilename", "apiclient-host.exe"),
        ("ProductName", "APIClient"),
        ("ProductVersion", revision),
    ];
    let text = |(key, value): &(&str, &str)| {
        let value = words(value);
        block(key, (&value, value.len() / 2, true), &[])
    };
    let texts: Vec<_> = texts.iter().map(text).collect();
    let table = block("040904b0", NOTHING, &texts);
    let names = block("StringFileInfo", NOTHING, &[table]);
    let language: Vec<u8> = [0x409u16, 0x4b0]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let language = block("Translation", (&language, language.len(), false), &[]);
    let languages = block("VarFileInfo", NOTHING, &[language]);
    // VS_FIXEDFILEINFO: its signature and its version, no numbers of ours, VOS_NT_WINDOWS32 and VFT_APP.
    let fixed = [
        0xfeef_04bdu32,
        0x10000,
        0,
        0,
        0,
        0,
        0x3f,
        0,
        0x40004,
        1,
        0,
        0,
        0,
    ];
    let fixed: Vec<u8> = fixed.into_iter().flat_map(u32::to_le_bytes).collect();
    block(
        "VS_VERSION_INFO",
        (&fixed, fixed.len(), false),
        &[names, languages],
    )
}

/// The .res file, which begins with an empty resource.
fn resources() -> std::path::PathBuf {
    println!("cargo::rerun-if-changed={ICON}");
    println!("cargo::rerun-if-env-changed=APICLIENT_REVISION");
    let revision = std::env::var("APICLIENT_REVISION");
    let revision = revision.unwrap_or_else(|_| "unknown".to_owned());
    let mut all = resource(0, 0, &[]);
    all.extend(icons(&std::fs::read(ICON).expect("the icon")));
    all.extend(resource(TYPES[2], 1, &version(&revision)));
    let to = std::env::var_os("OUT_DIR").expect("cargo says where");
    let to = std::path::Path::new(&to).join("apiclient.res");
    std::fs::write(&to, all).expect("the resources are written");
    to
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg-bins={}", resources().display());
        for dll in LOADS_USER32 {
            println!("cargo::rustc-link-arg=/DELAYLOAD:{dll}");
        }
        // A DLL of the list this binary does not import is ignored, as build/config/compiler/BUILD.gn's
        // common_linker_setup has the linker do (LNK4199).
        println!("cargo::rustc-link-arg=/IGNORE:4199");
        println!("cargo::rustc-link-lib=delayimp");
    }
}
