//! base/files/file_path_watcher.{h,cc} at 159.0.8154.112: watches a path for changes and runs a callback on the
//! watcher's runner for each. Linux's implementation is file_path_watcher_inotify.rs.

use std::path::Path;
use std::rc::Rc;

use super::file_path_watcher_inotify::FilePathWatcherImpl;
use crate::base::thread_pool::ThreadPool;

/// ChangeType: what happened at the path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChangeType {
    /// One or more changes at the path or its descendants.
    #[default]
    Unknown,
    Created,
    Deleted,
    Modified,
    Moved,
}

/// FilePathType.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilePathType {
    #[default]
    Unknown,
    Directory,
    File,
}

/// ChangeInfo: what is known of one change. The cookie ties the two halves of a move together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeInfo {
    pub file_path_type: FilePathType,
    pub change_type: ChangeType,
    pub cookie: Option<u32>,
}

/// Type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Type {
    /// The path and its ancestors; a path that does not exist is awaited through its ancestors.
    #[default]
    NonRecursive,
    /// The path, its ancestors and its descendants.
    Recursive,
}

/// WatchOptions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WatchOptions {
    pub type_: Type,
    /// Report the path that changed rather than the watched one.
    pub report_modified_path: bool,
}

/// Callback: the path and whether watching failed.
pub type Callback = Rc<dyn Fn(&Path, bool)>;
/// CallbackWithChangeInfo.
pub type CallbackWithChangeInfo = Rc<dyn Fn(&ChangeInfo, &Path, bool)>;

/// FilePathWatcher: dropping it cancels the watch.
pub struct FilePathWatcher {
    impl_: Rc<FilePathWatcherImpl>,
}

impl FilePathWatcher {
    /// A watcher whose callbacks run on `pool`'s runner.
    pub fn new(pool: &ThreadPool) -> Self {
        Self {
            impl_: FilePathWatcherImpl::new(pool.origin_task_runner()),
        }
    }

    /// Watch: starts watching the absolute `path`; true when the watch started and `callback` may one day run.
    pub fn watch(&self, path: &Path, type_: Type, callback: Callback) -> bool {
        assert!(path.is_absolute(), "a watched path is absolute: {path:?}");
        self.watch_with_options(
            path,
            WatchOptions {
                type_,
                report_modified_path: false,
            },
            callback,
        )
    }

    /// WatchWithOptions.
    pub fn watch_with_options(
        &self,
        path: &Path,
        options: WatchOptions,
        callback: Callback,
    ) -> bool {
        assert!(path.is_absolute(), "a watched path is absolute: {path:?}");
        self.impl_.watch_with_change_info(
            path,
            options,
            Rc::new(move |_: &ChangeInfo, path: &Path, error: bool| callback(path, error)),
        )
    }

    /// WatchWithChangeInfo.
    pub fn watch_with_change_info(
        &self,
        path: &Path,
        options: WatchOptions,
        callback: CallbackWithChangeInfo,
    ) -> bool {
        assert!(path.is_absolute(), "a watched path is absolute: {path:?}");
        self.impl_.watch_with_change_info(path, options, callback)
    }

    /// HasWatchesForTest: whether the inotify reader watches a path for the watcher of `watcher_id`.
    pub fn has_watches_for_test(watcher_id: u64) -> bool {
        super::file_path_watcher_inotify::has_watches(watcher_id)
    }

    pub fn id_for_test(&self) -> u64 {
        self.impl_.id()
    }
}

impl Drop for FilePathWatcher {
    fn drop(&mut self) {
        self.impl_.cancel();
    }
}
