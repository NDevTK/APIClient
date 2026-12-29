//! What Windows and its programs read of the host's program that host/build.rs put there: the strings of its version, by .NET's FileVersionInfo,
//! and the picture of its icon.
#![cfg(windows)]

use std::process::Command;

/// PROGRAM of its environment is the program that it reads.
const READS: &str = "
    Add-Type -AssemblyName System.Drawing
    $of = Get-Item $env:PROGRAM
    foreach ($name in 'CompanyName', 'FileDescription', 'InternalName', 'OriginalFilename', 'ProductName') { \"$name $($of.VersionInfo.$name)\" }
    foreach ($name in 'FileVersion', 'ProductVersion') { \"$name $($of.VersionInfo.$name.Length -gt 0)\" }
    $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($of.FullName).ToBitmap().GetPixel(16, 6)
    \"Icon $($icon.R) $($icon.G) $($icon.B)\"
";

#[test]
fn it_says_its_name_and_has_its_icon() {
    let said = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", READS])
        .env("PROGRAM", env!("CARGO_BIN_EXE_apiclient-host"))
        .output()
        .expect("Windows has PowerShell");
    let (said, erred) = (
        String::from_utf8_lossy(&said.stdout),
        String::from_utf8_lossy(&said.stderr),
    );
    let lines: Vec<&str> = said.lines().map(str::trim_end).collect();
    let want = [
        "CompanyName APIClient",
        "FileDescription APIClient",
        "InternalName apiclient-host",
        "OriginalFilename apiclient-host.exe",
        "ProductName APIClient",
        "FileVersion True",
        "ProductVersion True",
        "Icon 26 115 232",
    ];
    assert_eq!(lines, want, "{erred}");
}
