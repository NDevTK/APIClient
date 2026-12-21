//! Chromium //base/files: watching a path for changes.

#[cfg(target_os = "linux")]
pub mod file_path_watcher;
#[cfg(target_os = "linux")]
pub mod file_path_watcher_inotify;

#[cfg(all(test, target_os = "linux"))]
mod file_path_watcher_unittest;
