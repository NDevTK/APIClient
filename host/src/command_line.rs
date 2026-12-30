//! What this program was started with, in Chromium's form: switches, of which some take what stands behind them, and at most one address, which is
//! what the system or a person has it open. A start without any opens a window of the person's own browser. The tests name what they need:
//! `--seed` without `--window` is a page that no window has.

use std::path::PathBuf;

pub const USAGE: &str = "usage: apiclient-host [<address>] [--user-data-dir <dir>] [--window-size=<width>,<height>] [--restore-last-session] [--download-dir <dir>] [--net-process <program>] [--additional-trust-anchors <pem>] [--host-resolver-rules <rules>] [--disable-solver] [--solver-work <millions>] [--disable-popup-blocking] [--enable-logging] [--seed <url> [--window] | --scripted-window <script | -> [--seed <url>]] | --sandbox-selftest | --version\nThe address is one of the web: a file is not opened yet.";

/// The switches that take the argument behind them.
const VALUED: [&str; 8] = [
    "--user-data-dir",
    "--seed",
    "--scripted-window",
    "--net-process",
    "--additional-trust-anchors",
    "--host-resolver-rules",
    "--download-dir",
    "--solver-work",
];

/// The arguments behind the program's name up to a `--`, behind which none is a switch.
fn switches() -> impl Iterator<Item = String> {
    std::env::args().skip(1).take_while(|arg| arg != "--")
}

/// What stands behind this switch.
pub fn option(name: &str) -> Option<String> {
    debug_assert!(VALUED.contains(&name), "{name} takes nothing");
    let mut args = switches().skip_while(|arg| arg != name);
    args.nth(1)
}

pub fn has(name: &str) -> bool {
    switches().any(|arg| arg == name)
}

/// The arguments that are no switch and belong to none.
fn plain(args: impl Iterator<Item = String>) -> Vec<String> {
    let (mut all, mut is_valued, mut is_behind) = (Vec::new(), false, false);
    for arg in args {
        match () {
            () if is_behind => all.push(arg),
            () if std::mem::take(&mut is_valued) => {}
            () if arg == "--" => is_behind = true,
            () if arg.starts_with('-') => is_valued = VALUED.contains(&&arg[..]),
            () => all.push(arg),
        }
    }
    all
}

/// What is to be opened first, as it was given.
pub fn address() -> Option<String> {
    let mut all = plain(std::env::args().skip(1));
    assert!(all.len() < 2, "{USAGE}");
    option("--seed").or_else(|| all.pop())
}

/// Whether the person has a window.
pub fn has_window() -> bool {
    has("--window") || option("--scripted-window").is_some() || option("--seed").is_none()
}

/// An environment variable that says something.
fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|of| !of.is_empty())
        .map(PathBuf::from)
}

/// Where the browser keeps what is the person's: what `--user-data-dir` names, or `profile` in the directory that APICLIENT_DATA does, or in its
/// place among those of the person's other programs.
pub fn user_data_dir() -> PathBuf {
    let own = || {
        let home = || variable("HOME").expect("the system says where the person's files are");
        let own = match std::env::consts::OS {
            "windows" => variable("LOCALAPPDATA").map(|of| of.join("APIClient")),
            "macos" => Some(home().join("Library/Application Support/APIClient")),
            _ => {
                let data = variable("XDG_DATA_HOME");
                Some(
                    data.unwrap_or_else(|| home().join(".local/share"))
                        .join("apiclient"),
                )
            }
        };
        own.expect("Windows says where a program keeps what is the person's")
    };
    let kept = || {
        variable("APICLIENT_DATA")
            .unwrap_or_else(own)
            .join("profile")
    };
    option("--user-data-dir").map_or_else(kept, PathBuf::from)
}

/// A PEM file of roots that count beside the Chrome Root Store, as Chrome's enterprise policy adds them: a proxy's that reads TLS, or a test server's.
pub fn trust_anchors() -> Option<PathBuf> {
    let named = option("--additional-trust-anchors").map(PathBuf::from);
    named.or_else(|| variable("APICLIENT_CA_BUNDLE"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_what_belongs_to_no_switch() {
        let of = |args: &[&str]| plain(args.iter().map(|of| (*of).to_owned()));
        assert_eq!(of(&["https://a.test/"]), ["https://a.test/"]);
        assert!(of(&["--user-data-dir", "a", "--window", "--seed", "b"]).is_empty());
        assert_eq!(
            of(&["--window", "a.test", "--download-dir", "b"]),
            ["a.test"]
        );
        assert_eq!(
            of(&["--", "--window"]),
            ["--window"],
            "nothing is a switch behind it"
        );
        assert_eq!(of(&["--window-size=1,2", "a", "b"]), ["a", "b"]);
    }
}
