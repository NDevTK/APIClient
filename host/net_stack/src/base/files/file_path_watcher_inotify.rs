//! base/files/file_path_watcher_inotify.cc at 159.0.8154.112: FilePathWatcher on inotify. One reader for the
//! process holds the inotify descriptor and a thread that reads its events and posts each to the runner of every
//! watcher of the event's watch. A watcher watches every directory component of its target, so the target's
//! appearing, disappearing and moving are all seen, and with Type::Recursive every directory below it.
//!
//! A watcher is reached from the reader's thread by its id and weak generation, which its runner's thread maps to
//! the watcher (WeakPtr is per thread in Chrome too); invalidating the generation drops events in flight.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::ffi::{CString, OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use super::file_path_watcher::{
    CallbackWithChangeInfo, ChangeInfo, ChangeType, FilePathType, Type, WatchOptions,
};
use crate::base::thread_pool::OriginTaskRunner;
use crate::from_here;

/// The /proc path to max_user_watches.
const INOTIFY_MAX_USER_WATCHES_PATH: &str = "/proc/sys/fs/inotify/max_user_watches";
/// kExpectedFilePathWatchers: a watcher may use this share of the user's watches.
const EXPECTED_FILE_PATH_WATCHERS: usize = 16;
/// kDefaultInotifyMaxUserWatches, where the /proc file cannot be read.
const DEFAULT_INOTIFY_MAX_USER_WATCHES: usize = 8192;

/// A test's override of the watch limit; 0 for none.
static OVERRIDE_MAX_INOTIFY_WATCHES: AtomicUsize = AtomicUsize::new(0);

/// An inotify watch descriptor.
type Watch = i32;
/// kInvalidWatch.
const INVALID_WATCH: Watch = -1;
/// kWatchLimitExceeded.
const WATCH_LIMIT_EXCEEDED: Watch = -2;

/// GetMaxNumberOfInotifyWatches: this watcher's share of the user's inotify watches.
pub fn get_max_number_of_inotify_watches() -> usize {
    static MAX: OnceLock<usize> = OnceLock::new();
    let max = *MAX.get_or_init(|| {
        std::fs::read_to_string(INOTIFY_MAX_USER_WATCHES_PATH)
            .ok()
            .and_then(|s| s.split_whitespace().next()?.parse::<usize>().ok())
            .unwrap_or(DEFAULT_INOTIFY_MAX_USER_WATCHES)
            / EXPECTED_FILE_PATH_WATCHERS
    });
    match OVERRIDE_MAX_INOTIFY_WATCHES.load(Ordering::SeqCst) {
        0 => max,
        overridden => overridden,
    }
}

/// ScopedMaxNumberOfInotifyWatchesOverrideForTest.
pub struct ScopedMaxNumberOfInotifyWatchesOverrideForTest;

impl ScopedMaxNumberOfInotifyWatchesOverrideForTest {
    pub fn new(override_max: usize) -> Self {
        let previous = OVERRIDE_MAX_INOTIFY_WATCHES.swap(override_max, Ordering::SeqCst);
        assert_eq!(previous, 0, "one override at a time");
        Self
    }
}

impl Drop for ScopedMaxNumberOfInotifyWatchesOverrideForTest {
    fn drop(&mut self) {
        OVERRIDE_MAX_INOTIFY_WATCHES.store(0, Ordering::SeqCst);
    }
}

/// ToChangeType: the most specific type the mask names; a creation may also be a modification, and the former
/// says more.
fn to_change_type(mask: u32) -> ChangeType {
    if mask & (libc::IN_MOVED_FROM | libc::IN_MOVED_TO) != 0 {
        ChangeType::Moved
    } else if mask & libc::IN_CREATE != 0 {
        ChangeType::Created
    } else if mask & libc::IN_DELETE != 0 {
        ChangeType::Deleted
    } else {
        ChangeType::Modified
    }
}

/// How the reader's thread reaches a watcher on its runner's thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WatcherRef {
    id: u64,
    generation: u64,
}

/// InotifyReader::WatcherEntry.
struct WatcherEntry {
    task_runner: OriginTaskRunner,
    watcher: WatcherRef,
}

/// InotifyReader: the process's one inotify descriptor and the watchers of each watch.
struct InotifyReader {
    inotify_fd: i32,
    /// Startup succeeded.
    valid: bool,
    watchers: Mutex<HashMap<Watch, BTreeMap<u64, WatcherEntry>>>,
}

fn get_inotify_reader() -> &'static InotifyReader {
    static INSTANCE: OnceLock<InotifyReader> = OnceLock::new();
    INSTANCE.get_or_init(InotifyReader::new)
}

impl InotifyReader {
    /// The descriptor is close-on-exec, which Chrome's inotify_init leaves to its process launcher, so no
    /// process the zone starts inherits it.
    fn new() -> Self {
        // SAFETY: inotify_init1 takes no pointer.
        let inotify_fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        let mut reader = Self {
            inotify_fd,
            valid: false,
            watchers: Mutex::default(),
        };
        if inotify_fd < 0 {
            return reader;
        }
        let started = std::thread::Builder::new()
            .name("inotify_reader".to_owned())
            .spawn(move || thread_main(inotify_fd));
        reader.valid = started.is_ok();
        reader
    }

    /// AddWatch: watches the directory `path` for `watcher`.
    fn add_watch(&self, path: &Path, watcher: &WatchingContext, number_of_watches: usize) -> Watch {
        if !self.valid {
            return INVALID_WATCH;
        }
        if number_of_watches >= get_max_number_of_inotify_watches() {
            return WATCH_LIMIT_EXCEEDED;
        }
        let mut watchers = self
            .watchers
            .lock()
            .expect("no thread panics holding the watchers");
        let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
            return INVALID_WATCH;
        };
        // SAFETY: `c_path` is NUL-terminated and outlives the call.
        let watch = unsafe {
            libc::inotify_add_watch(
                self.inotify_fd,
                c_path.as_ptr(),
                libc::IN_ATTRIB
                    | libc::IN_CREATE
                    | libc::IN_DELETE
                    | libc::IN_CLOSE_WRITE
                    | libc::IN_MOVE
                    | libc::IN_ONLYDIR,
            )
        };
        if watch == -1 {
            return INVALID_WATCH;
        }
        watchers.entry(watch).or_default().insert(
            watcher.id,
            WatcherEntry {
                task_runner: watcher.task_runner.clone(),
                watcher: WatcherRef {
                    id: watcher.id,
                    generation: watcher.generation,
                },
            },
        );
        watch
    }

    /// RemoveWatch: forgets `watcher` on `watch`, and the watch once no watcher has it.
    fn remove_watch(&self, watch: Watch, watcher_id: u64) {
        if !self.valid || watch == INVALID_WATCH {
            return;
        }
        let mut watchers = self
            .watchers
            .lock()
            .expect("no thread panics holding the watchers");
        let Some(watcher_map) = watchers.get_mut(&watch) else {
            return;
        };
        watcher_map.remove(&watcher_id);
        if watcher_map.is_empty() {
            watchers.remove(&watch);
            // SAFETY: inotify_rm_watch takes no pointer.
            unsafe { libc::inotify_rm_watch(self.inotify_fd, watch) };
        }
    }

    /// OnInotifyEvent, on the reader's thread: posts the event to each watcher of its watch. A watch removed
    /// meanwhile has none.
    fn on_inotify_event(&self, wd: Watch, mask: u32, cookie: u32, name: &[u8]) {
        if mask & libc::IN_IGNORED != 0 {
            return;
        }
        let watchers = self
            .watchers
            .lock()
            .expect("no thread panics holding the watchers");
        let Some(watcher_map) = watchers.get(&wd) else {
            return;
        };
        for entry in watcher_map.values() {
            let change_info = ChangeInfo {
                file_path_type: if mask & libc::IN_ISDIR != 0 {
                    FilePathType::Directory
                } else {
                    FilePathType::File
                },
                change_type: to_change_type(mask),
                cookie: (cookie != 0).then_some(cookie),
            };
            let created = mask & (libc::IN_CREATE | libc::IN_MOVED_TO) != 0;
            let deleted = mask & (libc::IN_DELETE | libc::IN_MOVED_FROM) != 0;
            let watcher = entry.watcher;
            let child = OsString::from_vec(name.to_vec());
            entry.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(watcher) = lookup_watcher(watcher) {
                        watcher.on_file_path_changed(wd, &child, change_info, created, deleted);
                    }
                }),
            );
        }
    }
}

/// HasWatches, of one watcher: the reader is the process's, and other tests watch through it meanwhile.
pub fn has_watches(watcher_id: u64) -> bool {
    get_inotify_reader()
        .watchers
        .lock()
        .expect("no thread panics holding the watchers")
        .values()
        .any(|watcher_map| watcher_map.contains_key(&watcher_id))
}

/// InotifyReaderThreadDelegate::ThreadMain: waits for events, reads every one queued and hands each to the
/// reader. A failed poll, ioctl or read ends the thread, as Chrome's does.
fn thread_main(inotify_fd: i32) {
    const HEADER: usize = std::mem::size_of::<libc::inotify_event>();
    loop {
        let mut fds = [libc::pollfd {
            fd: inotify_fd,
            events: libc::POLLIN,
            revents: 0,
        }];
        // SAFETY: `fds` is one writable pollfd.
        let poll_result = handle_eintr(|| unsafe { libc::poll(fds.as_mut_ptr(), 1, -1) });
        if poll_result < 0 {
            return;
        }
        let mut buffer_size: libc::c_int = 0;
        // SAFETY: FIONREAD writes one int.
        let ioctl_result =
            handle_eintr(|| unsafe { libc::ioctl(inotify_fd, libc::FIONREAD, &mut buffer_size) });
        if ioctl_result != 0 || buffer_size < 0 {
            return;
        }
        let mut buffer =
            vec![0u8; usize::try_from(buffer_size).expect("a checked non-negative size")];
        // SAFETY: `buffer` is writable for its length.
        let bytes_read = handle_eintr(|| unsafe {
            libc::read(inotify_fd, buffer.as_mut_ptr().cast(), buffer.len()) as libc::c_int
        });
        let Ok(bytes_read) = usize::try_from(bytes_read) else {
            return;
        };
        let mut i = 0;
        while i < bytes_read {
            let header = &buffer[i..i + HEADER];
            let field =
                |at: usize| u32::from_ne_bytes(header[at..at + 4].try_into().expect("four bytes"));
            let wd = field(0) as i32;
            let (mask, cookie, len) = (field(4), field(8), field(12) as usize);
            let event_size = HEADER + len;
            assert!(
                i + event_size <= bytes_read,
                "the kernel reads whole inotify events"
            );
            let name = &buffer[i + HEADER..i + event_size];
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
            get_inotify_reader().on_inotify_event(wd, mask, cookie, name);
            i += event_size;
        }
    }
}

/// HANDLE_EINTR.
fn handle_eintr(mut call: impl FnMut() -> libc::c_int) -> libc::c_int {
    loop {
        let result = call();
        if result != -1 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return result;
        }
    }
}

static NEXT_WATCHER_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The watchers whose runner is this thread, by id.
    static WATCHERS: RefCell<HashMap<u64, Weak<FilePathWatcherImpl>>> = RefCell::default();
}

fn lookup_watcher(watcher: WatcherRef) -> Option<Rc<FilePathWatcherImpl>> {
    let found = WATCHERS.with(|w| w.borrow().get(&watcher.id).and_then(Weak::upgrade))?;
    (found.generation.get() == watcher.generation).then_some(found)
}

/// What the reader records of a watcher: its id, weak generation and runner.
struct WatchingContext {
    id: u64,
    generation: u64,
    task_runner: OriginTaskRunner,
}

/// WatchEntry: one component's watch, the next component's name (empty for the target), and the target of a
/// symlink at this component.
#[derive(Clone, Debug)]
struct WatchEntry {
    watch: Watch,
    subdir: OsString,
    linkname: OsString,
}

impl WatchEntry {
    fn new(dirname: OsString) -> Self {
        Self {
            watch: INVALID_WATCH,
            subdir: dirname,
            linkname: OsString::new(),
        }
    }
}

#[derive(Default)]
struct ImplState {
    callback: Option<CallbackWithChangeInfo>,
    target: PathBuf,
    type_: Type,
    report_modified_path: bool,
    /// The watches of every component from the root; the last is the target's, with an empty subdir.
    watches: Vec<WatchEntry>,
    recursive_paths_by_watch: HashMap<Watch, PathBuf>,
    /// By the path's bytes, which is FilePath's order.
    recursive_watches_by_path: BTreeMap<OsString, Watch>,
    cancelled: bool,
}

/// FilePathWatcherImpl.
pub struct FilePathWatcherImpl {
    id: u64,
    /// The weak generation; bumping it is InvalidateWeakPtrs.
    generation: Cell<u64>,
    task_runner: OriginTaskRunner,
    state: RefCell<ImplState>,
}

impl FilePathWatcherImpl {
    pub fn new(task_runner: OriginTaskRunner) -> Rc<Self> {
        let watcher = Rc::new(Self {
            id: NEXT_WATCHER_ID.fetch_add(1, Ordering::SeqCst),
            generation: Cell::new(0),
            task_runner,
            state: RefCell::default(),
        });
        WATCHERS.with(|w| w.borrow_mut().insert(watcher.id, Rc::downgrade(&watcher)));
        watcher
    }

    fn context(&self) -> WatchingContext {
        WatchingContext {
            id: self.id,
            generation: self.generation.get(),
            task_runner: self.task_runner.clone(),
        }
    }

    /// WatchWithChangeInfo: watches every component of `path`.
    pub fn watch_with_change_info(
        &self,
        path: &Path,
        options: WatchOptions,
        callback: CallbackWithChangeInfo,
    ) -> bool {
        let ok = {
            let mut state = self.state.borrow_mut();
            assert!(
                state.target.as_os_str().is_empty(),
                "a watcher watches one path"
            );
            state.callback = Some(callback);
            state.target = path.to_path_buf();
            state.type_ = options.type_;
            state.report_modified_path = options.report_modified_path;
            let comps = get_components(path);
            assert!(!comps.is_empty(), "a watched path has components");
            for comp in &comps[1..] {
                state.watches.push(WatchEntry::new(comp.clone()));
            }
            state.watches.push(WatchEntry::new(OsString::new()));
            self.update_watches(&mut state)
        };
        if !ok {
            self.cancel();
        }
        ok
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Cancel: unregisters every watch with the reader.
    pub fn cancel(&self) {
        let mut state = self.state.borrow_mut();
        if state.callback.is_none() {
            state.cancelled = true;
            return;
        }
        assert!(!state.cancelled, "a watch is cancelled once");
        state.cancelled = true;
        state.callback = None;
        let reader = get_inotify_reader();
        for watch in &state.watches {
            reader.remove_watch(watch.watch, self.id);
        }
        state.watches.clear();
        state.target = PathBuf::new();
        self.remove_recursive_watches(&mut state);
    }

    fn number_of_watches(state: &ImplState) -> usize {
        state.watches.len() + state.recursive_paths_by_watch.len()
    }

    fn add_watch(&self, state: &ImplState, path: &Path) -> Watch {
        get_inotify_reader().add_watch(path, &self.context(), Self::number_of_watches(state))
    }

    /// OnFilePathChanged, on the runner: whether the change reaches the target, then the watches updated and
    /// the callback run.
    fn on_file_path_changed(
        &self,
        fired_watch: Watch,
        child: &OsStr,
        change_info: ChangeInfo,
        created: bool,
        deleted: bool,
    ) {
        let mut state = self.state.borrow_mut();
        // Cancelled already.
        if state.watches.is_empty() {
            return;
        }
        assert!(has_valid_watch_vector(&state.watches));
        let mut did_update = false;
        let mut exceeded_limit = false;
        let is_dir = change_info.file_path_type == FilePathType::Directory;

        let mut i = 0;
        while i < state.watches.len() {
            let watch_entry = state.watches[i].clone();
            i += 1;
            if fired_watch != watch_entry.watch {
                continue;
            }
            // A component of the target's path changed.
            let change_on_target_path =
                child.is_empty() || child == watch_entry.linkname || child == watch_entry.subdir;
            // The target, or a direct child of it, changed.
            let target_changed = if watch_entry.subdir.is_empty() {
                watch_entry.linkname.is_empty() || child == watch_entry.linkname
            } else {
                let next_watch_may_be_for_target = state.watches[i].subdir.is_empty();
                next_watch_may_be_for_target && watch_entry.subdir == child
            };

            // A directory component (dis)appeared. A symlink's event has no IN_ISDIR, so the mask is not
            // consulted, and the watches are sometimes updated for nothing.
            if change_on_target_path && (created || deleted) && !did_update {
                if !self.update_watches(&mut state) {
                    exceeded_limit = true;
                    break;
                }
                did_update = true;
            }

            // Reported: the target or a direct child changed; a parent moved or was deleted, so the target is
            // gone; or a parent appeared, where the target's own event may have been missed.
            if target_changed
                || (change_on_target_path && deleted)
                || (change_on_target_path && created && path_exists(&state.target))
            {
                if !did_update && !self.update_recursive_watches(&mut state, fired_watch, is_dir) {
                    exceeded_limit = true;
                    break;
                }
                let modified_path = if state.report_modified_path && !change_on_target_path {
                    state.target.join(child)
                } else {
                    state.target.clone()
                };
                let callback = state
                    .callback
                    .clone()
                    .expect("a watch with watches has a callback");
                drop(state);
                callback(&change_info, &modified_path, false);
                return;
            }
        }

        if !exceeded_limit && state.recursive_paths_by_watch.contains_key(&fired_watch) {
            if !did_update && !self.update_recursive_watches(&mut state, fired_watch, is_dir) {
                exceeded_limit = true;
            }
            if !exceeded_limit {
                let modified_path = if state.report_modified_path {
                    state.recursive_paths_by_watch[&fired_watch].join(child)
                } else {
                    state.target.clone()
                };
                let callback = state
                    .callback
                    .clone()
                    .expect("a watch with watches has a callback");
                drop(state);
                callback(&change_info, &modified_path, false);
                return;
            }
        }

        if exceeded_limit {
            // Drops every event in flight from the reader's thread.
            self.generation.set(self.generation.get() + 1);
            let callback = state
                .callback
                .clone()
                .expect("a watch with watches has a callback");
            drop(state);
            self.cancel();
            // The target as Cancel leaves it, empty, as Chrome reports it.
            let target = self.state.borrow().target.clone();
            callback(&ChangeInfo::default(), &target, true);
        }
    }

    /// UpdateWatches: watches the most specific existing ancestor of the target, every component on the way;
    /// false where the watch limit was hit.
    fn update_watches(&self, state: &mut ImplState) -> bool {
        assert!(has_valid_watch_vector(&state.watches));
        let mut path = PathBuf::from("/");
        for i in 0..state.watches.len() {
            let old_watch = state.watches[i].watch;
            state.watches[i].watch = INVALID_WATCH;
            state.watches[i].linkname.clear();
            let watch = self.add_watch(state, &path);
            state.watches[i].watch = watch;
            if watch == WATCH_LIMIT_EXCEEDED {
                return false;
            }
            // Other errors are ignored, beyond a symlink's, so accessible children of an unreadable directory
            // are still watched where they can be.
            if watch == INVALID_WATCH
                && is_link(&path)
                && !self.add_watch_for_broken_symlink(state, &path, i)
            {
                return false;
            }
            if old_watch != state.watches[i].watch {
                get_inotify_reader().remove_watch(old_watch, self.id);
            }
            if !state.watches[i].subdir.is_empty() {
                path.push(&state.watches[i].subdir);
            }
        }
        self.update_recursive_watches(state, INVALID_WATCH, false)
    }

    /// UpdateRecursiveWatches: for a recursive watch, watches every directory under the target: all of them on a
    /// forced update or a change on the target's path, else those under the directory that fired.
    fn update_recursive_watches(
        &self,
        state: &mut ImplState,
        fired_watch: Watch,
        is_dir: bool,
    ) -> bool {
        assert!(has_valid_watch_vector(&state.watches));
        if state.type_ != Type::Recursive {
            return true;
        }
        if !directory_exists(&state.target) {
            self.remove_recursive_watches(state);
            return true;
        }
        let changed_dir = state.recursive_paths_by_watch.get(&fired_watch).cloned();
        let target_watch = state.watches.last().expect("a valid watch vector").watch;
        if changed_dir.is_none() && fired_watch != target_watch {
            let target = state.target.clone();
            return self.update_recursive_watches_for_path(state, &target);
        }
        // Under the target, only a directory's change updates watches.
        if !is_dir {
            return true;
        }
        let changed_dir = changed_dir.unwrap_or_else(|| state.target.clone());

        // Every watch below the changed directory is removed, existing or not, so the reader and this watcher
        // stay consistent when another process changes the tree meanwhile; those that exist are added back.
        // They sort from "changed_dir/" on: a sibling such as "changed_dir-1" sorts before them.
        let mut start = strip_trailing_separators(&changed_dir).to_os_string();
        if start != "/" {
            start.push("/");
        }
        let below: Vec<(OsString, Watch)> = state
            .recursive_watches_by_path
            .range::<OsString, _>((std::ops::Bound::Excluded(start), std::ops::Bound::Unbounded))
            .take_while(|(path, _)| is_parent(&changed_dir, Path::new(path)))
            .map(|(path, watch)| (path.clone(), *watch))
            .collect();
        for (path, watch) in below {
            get_inotify_reader().remove_watch(watch, self.id);
            state.recursive_paths_by_watch.remove(&watch);
            state.recursive_watches_by_path.remove(&path);
        }
        if !directory_exists(&changed_dir) {
            return true;
        }
        self.update_recursive_watches_for_path(state, &changed_dir)
    }

    /// UpdateRecursiveWatchesForPath: watches every directory under `path`, symlinks not followed, so a link
    /// cannot extend the watch over the whole file system.
    fn update_recursive_watches_for_path(&self, state: &mut ImplState, path: &Path) -> bool {
        assert_eq!(state.type_, Type::Recursive);
        for current in enumerate_directories(path) {
            let key = current.clone().into_os_string();
            if let Some(&old_watch) = state.recursive_watches_by_path.get(&key) {
                assert_ne!(INVALID_WATCH, old_watch);
                let watch = self.add_watch(state, &current);
                if watch == WATCH_LIMIT_EXCEEDED {
                    return false;
                }
                if watch != old_watch {
                    get_inotify_reader().remove_watch(old_watch, self.id);
                    state.recursive_paths_by_watch.remove(&old_watch);
                    state.recursive_watches_by_path.remove(&key);
                    track_watch_for_recursion(state, watch, &current);
                }
            } else {
                let watch = self.add_watch(state, &current);
                if watch == WATCH_LIMIT_EXCEEDED {
                    return false;
                }
                track_watch_for_recursion(state, watch, &current);
            }
        }
        true
    }

    fn remove_recursive_watches(&self, state: &mut ImplState) {
        if state.type_ != Type::Recursive {
            return;
        }
        let reader = get_inotify_reader();
        for watch in state.recursive_paths_by_watch.keys() {
            reader.remove_watch(*watch, self.id);
        }
        state.recursive_paths_by_watch.clear();
        state.recursive_watches_by_path.clear();
    }

    /// AddWatchForBrokenSymlink: `path` links to something that does not exist; the link target's parent is
    /// watched instead, and the entry records the target's name.
    fn add_watch_for_broken_symlink(&self, state: &mut ImplState, path: &Path, i: usize) -> bool {
        assert_eq!(INVALID_WATCH, state.watches[i].watch);
        let Some(link) = read_symbolic_link_absolute(path) else {
            return true;
        };
        assert!(link.is_absolute());
        let dir = dir_name(&link);
        let watch = self.add_watch(state, &dir);
        if watch == WATCH_LIMIT_EXCEEDED {
            return false;
        }
        if watch == INVALID_WATCH {
            // A link works only where its target's parent exists; the components above it are not watched.
            return true;
        }
        state.watches[i].watch = watch;
        state.watches[i].linkname = link
            .file_name()
            .map(OsStr::to_os_string)
            .unwrap_or_default();
        true
    }
}

impl Drop for FilePathWatcherImpl {
    fn drop(&mut self) {
        let _ = WATCHERS.try_with(|w| w.borrow_mut().remove(&self.id));
    }
}

/// TrackWatchForRecursion.
fn track_watch_for_recursion(state: &mut ImplState, watch: Watch, path: &Path) {
    assert_eq!(state.type_, Type::Recursive);
    assert!(
        is_parent(&state.target, path),
        "{path:?} lies under {:?}",
        state.target
    );
    if watch == INVALID_WATCH {
        return;
    }
    // inotify answers a moved directory's watch, which may still be tracked under its old path.
    if let Some(old_path) = state.recursive_paths_by_watch.remove(&watch) {
        state.recursive_watches_by_path.remove(old_path.as_os_str());
    }
    let key = path.as_os_str().to_os_string();
    assert!(!state.recursive_watches_by_path.contains_key(&key));
    state
        .recursive_paths_by_watch
        .insert(watch, path.to_path_buf());
    state.recursive_watches_by_path.insert(key, watch);
}

/// FilePath::StripTrailingSeparators: the absolute `path` as its bytes, without `/`s at its end but a root's.
fn strip_trailing_separators(path: &Path) -> &OsStr {
    let bytes = path.as_os_str().as_bytes();
    let end = bytes.iter().rposition(|&b| b != b'/').map_or(1, |i| i + 1);
    OsStr::from_bytes(&bytes[..end])
}

/// HasValidWatchVector: every entry but the last has a subdir; the last has none.
fn has_valid_watch_vector(watches: &[WatchEntry]) -> bool {
    let Some((last, rest)) = watches.split_last() else {
        return false;
    };
    rest.iter().all(|w| !w.subdir.is_empty()) && last.subdir.is_empty()
}

/// FilePath::GetComponents: the root, then each name.
fn get_components(path: &Path) -> Vec<OsString> {
    path.components()
        .map(|c| match c {
            Component::RootDir => OsString::from("/"),
            other => other.as_os_str().to_os_string(),
        })
        .collect()
}

/// FilePath::IsParent: `parent`'s components are a strict prefix of `child`'s.
fn is_parent(parent: &Path, child: &Path) -> bool {
    let parent = get_components(parent);
    let child = get_components(child);
    child.len() > parent.len() && child[..parent.len()] == parent[..]
}

/// FilePath::DirName.
fn dir_name(path: &Path) -> PathBuf {
    path.parent()
        .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
}

/// PathExists: the path, its links followed, exists.
fn path_exists(path: &Path) -> bool {
    std::fs::metadata(path).is_ok()
}

/// DirectoryExists.
fn directory_exists(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_dir())
}

/// IsLink.
fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// ReadSymbolicLinkAbsolute: a relative link is taken from the link's directory, and "." and ".." are collapsed
/// without resolving links (MakeAbsoluteFilePathNoResolveSymbolicLinks).
fn read_symbolic_link_absolute(symlink_path: &Path) -> Option<PathBuf> {
    let mut target = std::fs::read_link(symlink_path).ok()?;
    if !target.is_absolute() {
        target = dir_name(symlink_path).join(target);
    }
    if target.as_os_str().is_empty() {
        return None;
    }
    let mut collapsed = PathBuf::new();
    for component in target.components() {
        match component {
            Component::RootDir => collapsed.push("/"),
            Component::CurDir => {}
            Component::ParentDir => collapsed = dir_name(&collapsed),
            Component::Normal(name) => collapsed.push(name),
            Component::Prefix(_) => unreachable!("POSIX paths have no prefix"),
        }
    }
    Some(collapsed)
}

/// FileEnumerator(path, recursive, DIRECTORIES | SHOW_SYM_LINKS): every directory under `path`, links shown as
/// themselves, so never followed. A directory that vanishes meanwhile is skipped.
fn enumerate_directories(path: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                let child = entry.path();
                found.push(child.clone());
                pending.push(child);
            }
        }
    }
    found
}
