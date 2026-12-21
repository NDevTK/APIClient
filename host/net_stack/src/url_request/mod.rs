//! Chromium //net/url_request: the HTTP job the network process's loader runs each request as.

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod url_request_http_job;
