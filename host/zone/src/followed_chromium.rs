//! The followed Chromium's identity on the OS this host was built for, as Chrome on that OS presents it: the
//! User-Agent and the low-entropy client hints (Sec-CH-UA, Sec-CH-UA-Mobile, Sec-CH-UA-Platform) from
//! tools/followed_chromium.json's brands and this OS's platform row, which testing/ci/measure_chrome.sh measured
//! in Chrome for Testing on that OS. A person's Chrome presents the OS it runs on, so the host does too; an OS
//! with no measured row has no identity, and the host refuses to start there rather than present another OS's.

use std::sync::OnceLock;

use apiclient_net_stack::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_PARSE_RFC, read_dict};
use apiclient_net_stack::base::values::{DictValue, Value};

const FOLLOWED: &str = include_str!("../../../tools/followed_chromium.json");

/// This build's key in the file's `platforms`: `<os>-<arch>`, as testing/followed_platform_row.mjs names a row.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PLATFORM: &str = "linux-x86_64";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const PLATFORM: &str = "linux-arm64";
#[cfg(all(windows, target_arch = "x86_64"))]
pub const PLATFORM: &str = "windows-x86_64";
#[cfg(all(windows, target_arch = "aarch64"))]
pub const PLATFORM: &str = "windows-arm64";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PLATFORM: &str = "macos-x86_64";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PLATFORM: &str = "macos-arm64";

/// The request fields Chrome on this OS writes for itself, each value as it goes on the wire.
#[derive(Debug, PartialEq, Eq)]
pub struct Identity {
    pub user_agent: String,
    /// `navigator.platform`.
    pub platform: String,
    /// The brand list as a structured-field list: `"<brand>";v="<major>"`, joined by `, `.
    pub sec_ch_ua: String,
    pub sec_ch_ua_mobile: &'static str,
    /// The platform as a structured-field string: quoted.
    pub sec_ch_ua_platform: String,
    pub hints: Hints,
}

/// What a page is told of the browser and the machine beside that: User-Agent Client Hints §3.
#[derive(Debug, PartialEq, Eq)]
pub struct Hints {
    /// Each brand with its version and its full version.
    pub brands: Vec<[String; 3]>,
    pub full_version: String,
    pub platform: String,
    pub platform_version: String,
    pub architecture: String,
    pub bitness: String,
    pub model: String,
    pub form_factors: Vec<String>,
    pub mobile: bool,
    pub wow64: bool,
}

/// The identity of `platform` in the followed Chromium's file `text`, or why it has none. The file is this
/// repository's own, so a field of the wrong shape is a defect in it and is asserted on.
fn identity_of(text: &str, platform: &str) -> Result<Identity, String> {
    let f = read_dict(text.as_bytes(), JSON_PARSE_RFC, ABSOLUTE_MAX_DEPTH)
        .expect("tools/followed_chromium.json is JSON");
    let str_of = |v: &DictValue, name: &str| -> String {
        v.find_string(name)
            .unwrap_or_else(|| panic!("followed_chromium.json's {name} is not a string"))
            .to_owned()
    };
    let rows = f
        .find_dict("platforms")
        .expect("followed_chromium.json states its platform rows");
    let Some(row) = rows.find_dict(platform) else {
        return Err(format!(
            "the followed Chrome is not measured on {platform}: tools/followed_chromium.json's platform rows \
             are {:?}, and the host presents only the OS it runs on. Run chrome-roll.yml with its version, whose measure job has a \
             {platform} runner (testing/ci/measure_chrome.sh), and add the row its chrome-<platform>.md states",
            rows.iter().map(|(name, _)| name).collect::<Vec<_>>()
        ));
    };
    let brands: Vec<&DictValue> = f
        .find_list("brands")
        .expect("followed_chromium.json states its brands")
        .iter()
        .map(Value::get_dict)
        .collect();
    let sec_ch_ua = brands
        .iter()
        .map(|b| format!("\"{}\";v=\"{}\"", str_of(b, "brand"), str_of(b, "version")))
        .collect::<Vec<_>>()
        .join(", ");
    let mobile = row
        .find_bool("mobile")
        .expect("a platform row states `mobile`");
    Ok(Identity {
        user_agent: str_of(row, "userAgent"),
        platform: str_of(row, "platform"),
        sec_ch_ua,
        sec_ch_ua_mobile: if mobile { "?1" } else { "?0" },
        sec_ch_ua_platform: format!("\"{}\"", str_of(row, "uaPlatform")),
        hints: Hints {
            brands: brands
                .iter()
                .map(|of| ["brand", "version", "fullVersion"].map(|name| str_of(of, name)))
                .collect(),
            full_version: str_of(&f, "fullVersion"),
            platform: str_of(row, "uaPlatform"),
            platform_version: str_of(row, "platformVersion"),
            architecture: str_of(row, "architecture"),
            bitness: str_of(row, "bitness"),
            model: str_of(row, "model"),
            form_factors: row
                .find_list("formFactors")
                .expect("a platform row states `formFactors`")
                .iter()
                .map(|of| of.get_string().to_owned())
                .collect(),
            mobile,
            wow64: row
                .find_bool("wow64")
                .expect("a platform row states `wow64`"),
        },
    })
}

/// This OS's identity, or why the host cannot present one.
pub fn identity() -> Result<&'static Identity, &'static str> {
    static ID: OnceLock<Result<Identity, String>> = OnceLock::new();
    ID.get_or_init(|| identity_of(FOLLOWED, PLATFORM))
        .as_ref()
        .map_err(String::as_str)
}

/// This OS's identity, for a caller that runs only once the host has started, which it does only with one.
#[track_caller]
pub fn this_os() -> &'static Identity {
    identity().unwrap_or_else(|why| panic!("{why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every measured row yields the fields Chrome on that OS sent, as the capture recorded them
    /// (testing/followed_platform_row.mjs checks each against its navigation's request fields).
    #[test]
    fn measured_rows() {
        let ua = "\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"";
        let want = [
            (
                "linux-x86_64",
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
                "\"Linux\"",
                "Linux x86_64",
            ),
            (
                "windows-x86_64",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
                "\"Windows\"",
                "Win32",
            ),
            (
                "macos-arm64",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
                "\"macOS\"",
                "MacIntel",
            ),
        ];
        for (platform, user_agent, sec_ch_ua_platform, of_navigator) in want {
            let found = identity_of(FOLLOWED, platform).expect(platform);
            assert_eq!(found.user_agent, user_agent, "{platform}");
            assert_eq!(found.platform, of_navigator, "{platform}");
            assert_eq!(found.sec_ch_ua, ua, "{platform}");
            assert_eq!(found.sec_ch_ua_mobile, "?0", "{platform}");
            assert_eq!(found.sec_ch_ua_platform, sec_ch_ua_platform, "{platform}");
            // What a page is told is what the requests say.
            assert_eq!(format!("\"{}\"", found.hints.platform), sec_ch_ua_platform);
            assert_eq!(found.hints.full_version, found.hints.brands[0][2]);
        }
    }

    /// An OS the file has no row for is refused, naming the measurement it lacks.
    #[test]
    fn unmeasured_os_is_refused() {
        let why =
            identity_of(FOLLOWED, "windows-arm64").expect_err("no windows-arm64 row is measured");
        assert!(why.contains("not measured on windows-arm64"), "{why}");
        assert!(why.contains("measure_chrome.sh"), "{why}");
    }
}
