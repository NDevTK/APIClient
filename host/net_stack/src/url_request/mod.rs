//! Chromium //net/url_request: the HTTP job the network process's loader runs each request as.

#[cfg(target_os = "linux")]
pub mod url_request_http_job;
