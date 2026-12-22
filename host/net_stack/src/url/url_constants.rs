//! Chromium url/url_constants.h at 159.0.8154.112: the scheme names and constants //url compares against.

pub const ABOUT_BLANK_URL: &str = "about:blank";
pub const ABOUT_SRCDOC_URL: &str = "about:srcdoc";
pub const ABOUT_BLANK_PATH: &str = "blank";
pub const ABOUT_SRCDOC_PATH: &str = "srcdoc";
pub const ABOUT_SCHEME: &str = "about";
pub const ANDROID_SCHEME: &str = "android";
pub const BLOB_SCHEME: &str = "blob";
pub const CHROMEOS_STEAM_SCHEME: &str = "chromeos-steam";
pub const CONTENT_SCHEME: &str = "content";
pub const CONTENT_ID_SCHEME: &str = "cid";
pub const DATA_SCHEME: &str = "data";
pub const DRIVEFS_SCHEME: &str = "drivefs";
pub const FILE_SCHEME: &str = "file";
pub const FILE_SYSTEM_SCHEME: &str = "filesystem";
pub const FTP_SCHEME: &str = "ftp";
pub const HTTP_SCHEME: &str = "http";
pub const HTTPS_SCHEME: &str = "https";
pub const JAVASCRIPT_SCHEME: &str = "javascript";
pub const MAILTO_SCHEME: &str = "mailto";
pub const MATERIALIZED_VIEW_SCHEME: &str = "materialized-view";
pub const STEAM_SCHEME: &str = "steam";
pub const TEL_SCHEME: &str = "tel";
pub const URN_SCHEME: &str = "urn";
pub const UUID_IN_PACKAGE_SCHEME: &str = "uuid-in-package";
pub const VIEW_SOURCE_SCHEME: &str = "view-source";
pub const WEBCAL_SCHEME: &str = "webcal";
pub const WS_SCHEME: &str = "ws";
pub const WSS_SCHEME: &str = "wss";

/// kStandardSchemeSeparator: what separates a standard scheme from its host.
pub const STANDARD_SCHEME_SEPARATOR: &str = "://";

/// kMaxURLChars: the longest URL Chromium passes between processes (url::mojom::kMaxURLChars).
pub const MAX_URL_CHARS: usize = 2 * 1024 * 1024;
