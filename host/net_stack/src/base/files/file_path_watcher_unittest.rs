//! base/files/file_path_watcher_unittest.cc at 159.0.8154.112: FilePathWatcherTest's cases for Linux, case for
//! case, from NewFile to MoveParent, the three inotify limit cases and
//! the recursive watch's moves. The loop runs on the real clock, as the
//! test's IO TaskEnvironment does: RunUntil waits for posted events up to TestTimeouts::action_timeout, and
//! SpinEventLoopForABit for tiny_timeout. The cases run one at a time, as gtest runs them: the reader and its
//! watches are process-wide, so a case's own directory creation, queued before its watch was registered, would
//! otherwise reach it through a watch another case shares; the watch limit is process-wide too.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::file_path_watcher::{
    Callback, CallbackWithChangeInfo, ChangeInfo, FilePathWatcher, Type, WatchOptions,
};
use super::file_path_watcher_inotify::ScopedMaxNumberOfInotifyWatchesOverrideForTest;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::thread_pool::ThreadPool;
use crate::base::time::{Time, TimeTicks};

/// inotify fires two events for a new file's write: its creation and its modification.
const EXPECTED_EVENTS_FOR_NEW_FILE_WRITE: usize = 2;
/// TestTimeouts::action_timeout.
const ACTION_TIMEOUT: Duration = Duration::from_secs(10);
/// TestTimeouts::tiny_timeout.
const TINY_TIMEOUT: Duration = Duration::from_millis(100);

static SERIAL: Mutex<()> = Mutex::new(());
static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug)]
struct Event {
    error: bool,
    path: PathBuf,
    change_info: ChangeInfo,
}

/// Event's operator==: the cookie's presence, not its value.
impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.error == other.error
            && self.path == other.path
            && self.change_info.file_path_type == other.change_info.file_path_type
            && self.change_info.change_type == other.change_info.change_type
            && self.change_info.cookie.is_some() == other.change_info.cookie.is_some()
    }
}

fn to_event(change_info: ChangeInfo, path: &Path, error: bool) -> Event {
    Event {
        error,
        path: path.to_path_buf(),
        change_info,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpectedEventsSinceLastWait {
    None,
    Some,
}

#[derive(Default)]
struct AccumulatingEventExpecter {
    expected_events: Vec<Event>,
    some_since_last_wait: bool,
}

impl AccumulatingEventExpecter {
    fn add_expected_event_for_path(&mut self, path: &Path) {
        self.expected_events
            .push(to_event(ChangeInfo::default(), path, false));
        self.some_since_last_wait = true;
    }

    fn get_and_reset_expected_events_since_last_wait(&mut self) -> ExpectedEventsSinceLastWait {
        if std::mem::take(&mut self.some_since_last_wait) {
            ExpectedEventsSinceLastWait::Some
        } else {
            ExpectedEventsSinceLastWait::None
        }
    }
}

/// The fixture's loop: a runner, the pool other threads post to it through, and a unique temporary directory.
struct FilePathWatcherTest {
    _serial: Option<std::sync::MutexGuard<'static, ()>>,
    task_runner: Rc<SingleThreadTaskRunner>,
    pool: Rc<ThreadPool>,
    temp_dir: PathBuf,
}

impl FilePathWatcherTest {
    fn new() -> Self {
        let mut t = Self::new_unserialized();
        t._serial = Some(SERIAL.lock().unwrap_or_else(|e| e.into_inner()));
        t
    }

    fn new_unserialized() -> Self {
        let task_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        let temp_dir = std::env::temp_dir().join(format!(
            "apiclient-file-path-watcher-{}-{}",
            std::process::id(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&temp_dir).expect("a unique temporary directory");
        // The watched paths are compared as the watcher reports them, so the directory is canonical.
        let temp_dir = std::fs::canonicalize(&temp_dir).expect("canonical");
        Self {
            _serial: None,
            pool: ThreadPool::new(task_runner.clone()),
            task_runner,
            temp_dir,
        }
    }

    fn test_file(&self) -> PathBuf {
        self.temp_dir.join("FilePathWatcherTest")
    }

    fn watcher(&self) -> FilePathWatcher {
        FilePathWatcher::new(&self.pool)
    }

    /// Runs what other threads posted, until `predicate` holds or the action timeout passes.
    fn run_until(&self, predicate: impl Fn() -> bool) -> bool {
        let end = Instant::now() + ACTION_TIMEOUT;
        loop {
            self.pool.deliver();
            self.task_runner.run_until_idle();
            if predicate() {
                return true;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            self.pool.wait_for_posted(Some(end - now));
        }
    }

    /// SpinEventLoopForABit.
    fn spin_event_loop_for_a_bit(&self) {
        let end = Instant::now() + TINY_TIMEOUT;
        loop {
            self.pool.deliver();
            self.task_runner.run_until_idle();
            let now = Instant::now();
            if now >= end {
                return;
            }
            self.pool.wait_for_posted(Some(end - now));
        }
    }

    /// RunLoop().RunUntilIdle().
    fn run_until_idle(&self) {
        self.pool.deliver();
        self.task_runner.run_until_idle();
    }

    fn setup_watch(
        &self,
        target: &Path,
        watcher: &FilePathWatcher,
        delegate: &TestDelegate,
        type_: Type,
    ) -> bool {
        watcher.watch(target, type_, delegate.callback())
    }

    /// SetupWatchWithChangeInfo, for the options the recursive cases give: the modified path is reported.
    fn setup_recursive_watch_with_change_info(
        &self,
        target: &Path,
        watcher: &FilePathWatcher,
        delegate: &TestDelegate,
    ) {
        let options = WatchOptions {
            type_: Type::Recursive,
            report_modified_path: true,
        };
        assert!(watcher.watch_with_change_info(
            target,
            options,
            delegate.callback_with_change_info()
        ));
    }
}

impl Drop for FilePathWatcherTest {
    /// TearDown, then the temporary directory goes.
    fn drop(&mut self) {
        self.run_until_idle();
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}

/// TestDelegate: the events one watcher reported.
#[derive(Default)]
struct TestDelegate {
    received_events: Rc<RefCell<Vec<Event>>>,
}

impl TestDelegate {
    fn callback(&self) -> Callback {
        let events: Weak<RefCell<Vec<Event>>> = Rc::downgrade(&self.received_events);
        Rc::new(move |path: &Path, error: bool| {
            if let Some(events) = events.upgrade() {
                events
                    .borrow_mut()
                    .push(to_event(ChangeInfo::default(), path, error));
            }
        })
    }

    fn callback_with_change_info(&self) -> CallbackWithChangeInfo {
        let events: Weak<RefCell<Vec<Event>>> = Rc::downgrade(&self.received_events);
        Rc::new(move |change_info: &ChangeInfo, path: &Path, error: bool| {
            if let Some(events) = events.upgrade() {
                events
                    .borrow_mut()
                    .push(to_event(*change_info, path, error));
            }
        })
    }

    /// RunUntilEventsMatch(Contains(HasPath(path))).
    fn run_until_path(&self, t: &FilePathWatcherTest, path: &Path) {
        self.run_until_events_match(
            t,
            |events| has_path(events, path),
            ExpectedEventsSinceLastWait::Some,
        );
    }

    fn spin_and_discard_all_received_events(&self, t: &FilePathWatcherTest) {
        t.spin_event_loop_for_a_bit();
        self.received_events.borrow_mut().clear();
    }

    fn run_until_events_match(
        &self,
        t: &FilePathWatcherTest,
        matcher: impl Fn(&[Event]) -> bool,
        expected_events_since_last_wait: ExpectedEventsSinceLastWait,
    ) {
        if expected_events_since_last_wait == ExpectedEventsSinceLastWait::None {
            // Unexpected events get their chance to arrive.
            t.spin_event_loop_for_a_bit();
        }
        assert!(
            t.run_until(|| matcher(&self.received_events.borrow())),
            "timed out attempting to match events: {:?}",
            self.received_events.borrow()
        );
    }

    fn run_until_expected(
        &self,
        t: &FilePathWatcherTest,
        expecter: &mut AccumulatingEventExpecter,
    ) {
        let since = expecter.get_and_reset_expected_events_since_last_wait();
        let expected = expecter.expected_events.clone();
        self.run_until_events_match(t, |events| events == expected.as_slice(), since);
    }

    fn spin_and_expect_no_events(&self, t: &FilePathWatcherTest) {
        self.run_until_events_match(
            t,
            |events| events.is_empty(),
            ExpectedEventsSinceLastWait::None,
        );
    }

    fn run_until_some_events(&self, t: &FilePathWatcherTest) {
        self.run_until_events_match(
            t,
            |events| !events.is_empty(),
            ExpectedEventsSinceLastWait::Some,
        );
    }
}

fn has_path(events: &[Event], path: &Path) -> bool {
    events.iter().any(|event| event.path == path)
}

fn write_file(path: &Path, content: &str) {
    std::fs::write(path, content).expect("written");
}

#[test]
fn new_file() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    write_file(&t.test_file(), "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        event_expecter.add_expected_event_for_path(&t.test_file());
    }
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn new_directory() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    std::fs::create_dir(t.test_file()).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn new_directory_recursive_watch() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::Recursive));

    std::fs::create_dir(t.test_file()).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn modified_file() {
    let t = FilePathWatcherTest::new();
    write_file(&t.test_file(), "content");
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    write_file(&t.test_file(), "new content");
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn create_parent_directory() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let parent = t.temp_dir.join("parent");
    let child = parent.join("child");
    assert!(t.setup_watch(&child, &watcher, &delegate, Type::NonRecursive));

    std::fs::create_dir(&parent).unwrap();
    delegate.spin_and_expect_no_events(&t);
}

#[test]
fn create_sibling_file() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    let swap = t.temp_dir.join("FilePathWatcherTest.swap");
    write_file(&swap, "content");
    write_file(&swap, "new content");
    delegate.spin_and_expect_no_events(&t);
}

#[test]
fn create_parent_sibling_file() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let parent = t.temp_dir.join("parent");
    let parent_sibling = t.temp_dir.join("parent_sibling");
    let child = parent.join("child");
    assert!(t.setup_watch(&child, &watcher, &delegate, Type::NonRecursive));

    std::fs::create_dir(&parent_sibling).unwrap();
    std::fs::remove_dir_all(&parent_sibling).unwrap();
    write_file(&parent_sibling, "do not notice this");
    std::fs::remove_file(&parent_sibling).unwrap();

    std::fs::create_dir(&parent).unwrap();

    std::fs::create_dir(&parent_sibling).unwrap();
    std::fs::remove_dir_all(&parent_sibling).unwrap();
    write_file(&parent_sibling, "do not notice this");
    std::fs::remove_file(&parent_sibling).unwrap();

    delegate.spin_and_expect_no_events(&t);
}

#[test]
fn moved_to_file() {
    let t = FilePathWatcherTest::new();
    let source_file = t.temp_dir.join("source");
    write_file(&source_file, "content");
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    std::fs::rename(&source_file, t.test_file()).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn moved_from_file() {
    let t = FilePathWatcherTest::new();
    write_file(&t.test_file(), "content");
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    std::fs::rename(t.test_file(), t.temp_dir.join("dest")).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn deleted_file() {
    let t = FilePathWatcherTest::new();
    write_file(&t.test_file(), "content");
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    std::fs::remove_file(t.test_file()).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);
}

/// Deleter: drops its watcher from the watcher's own callback.
#[test]
fn delete_during_notify() {
    let t = FilePathWatcherTest::new();
    let watcher: Rc<RefCell<Option<FilePathWatcher>>> = Rc::new(RefCell::new(Some(t.watcher())));
    let done = Rc::new(Cell::new(false));
    let callback: Callback = {
        let watcher = Rc::downgrade(&watcher);
        let done = done.clone();
        Rc::new(move |_: &Path, _: bool| {
            if let Some(watcher) = watcher.upgrade() {
                *watcher.borrow_mut() = None;
            }
            done.set(true);
        })
    };
    assert!(
        watcher
            .borrow()
            .as_ref()
            .unwrap()
            .watch(&t.test_file(), Type::NonRecursive, callback)
    );
    write_file(&t.test_file(), "content");
    assert!(t.run_until(|| done.get()));
    assert!(watcher.borrow().is_none());
}

#[test]
fn destroy_with_pending_notification() {
    let t = FilePathWatcherTest::new();
    let delegate = TestDelegate::default();
    let watcher = t.watcher();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));
    write_file(&t.test_file(), "content");
}

#[test]
fn multiple_watchers_single_file() {
    let t = FilePathWatcherTest::new();
    let (watcher1, watcher2) = (t.watcher(), t.watcher());
    let (delegate1, delegate2) = (TestDelegate::default(), TestDelegate::default());
    let mut event_expecter1 = AccumulatingEventExpecter::default();
    let mut event_expecter2 = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher1, &delegate1, Type::NonRecursive));
    assert!(t.setup_watch(&t.test_file(), &watcher2, &delegate2, Type::NonRecursive));

    write_file(&t.test_file(), "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        event_expecter1.add_expected_event_for_path(&t.test_file());
        event_expecter2.add_expected_event_for_path(&t.test_file());
    }
    delegate1.run_until_expected(&t, &mut event_expecter1);
    delegate2.run_until_expected(&t, &mut event_expecter2);
}

#[test]
fn non_existent_directory() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let dir = t.temp_dir.join("dir");
    let file = dir.join("file");
    let delegate = TestDelegate::default();
    assert!(t.setup_watch(&file, &watcher, &delegate, Type::NonRecursive));

    std::fs::create_dir(&dir).unwrap();
    delegate.spin_and_expect_no_events(&t);

    write_file(&file, "content");
    delegate.run_until_some_events(&t);
    delegate.spin_and_discard_all_received_events(&t);

    let mut event_expecter = AccumulatingEventExpecter::default();
    write_file(&file, "content v2");
    event_expecter.add_expected_event_for_path(&file);
    delegate.run_until_expected(&t, &mut event_expecter);

    std::fs::remove_file(&file).unwrap();
    event_expecter.add_expected_event_for_path(&file);
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn directory_chain() {
    let t = FilePathWatcherTest::new();
    let mut path = t.temp_dir.clone();
    let dir_names: Vec<String> = (0..20).map(|i| format!("d{i}")).collect();
    for dir in &dir_names {
        path.push(dir);
    }
    let watcher = t.watcher();
    let file = path.join("file");
    let delegate = TestDelegate::default();
    assert!(t.setup_watch(&file, &watcher, &delegate, Type::NonRecursive));

    let mut sub_path = t.temp_dir.clone();
    for dir_name in &dir_names {
        sub_path.push(dir_name);
        std::fs::create_dir(&sub_path).unwrap();
    }
    delegate.spin_and_expect_no_events(&t);

    write_file(&file, "content");
    delegate.run_until_some_events(&t);
    delegate.spin_and_discard_all_received_events(&t);

    let mut event_expecter = AccumulatingEventExpecter::default();
    write_file(&file, "content v2");
    event_expecter.add_expected_event_for_path(&file);
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn disappearing_directory() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let dir = t.temp_dir.join("dir");
    let file = dir.join("file");
    std::fs::create_dir(&dir).unwrap();
    write_file(&file, "content");
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&file, &watcher, &delegate, Type::NonRecursive));

    std::fs::remove_dir_all(&dir).unwrap();
    event_expecter.add_expected_event_for_path(&file);
    // inotify reports the file's deletion and then its directory's.
    event_expecter.add_expected_event_for_path(&file);
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn delete_and_recreate() {
    let t = FilePathWatcherTest::new();
    write_file(&t.test_file(), "content");
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&t.test_file(), &watcher, &delegate, Type::NonRecursive));

    std::fs::remove_file(t.test_file()).unwrap();
    event_expecter.add_expected_event_for_path(&t.test_file());
    delegate.run_until_expected(&t, &mut event_expecter);

    write_file(&t.test_file(), "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        event_expecter.add_expected_event_for_path(&t.test_file());
    }
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn watch_directory() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    let dir = t.temp_dir.join("dir");
    let file1 = dir.join("file1");
    let file2 = dir.join("file2");
    let delegate = TestDelegate::default();
    let mut event_expecter = AccumulatingEventExpecter::default();
    assert!(t.setup_watch(&dir, &watcher, &delegate, Type::NonRecursive));

    std::fs::create_dir(&dir).unwrap();
    event_expecter.add_expected_event_for_path(&dir);
    delegate.run_until_expected(&t, &mut event_expecter);

    write_file(&file1, "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        event_expecter.add_expected_event_for_path(&dir);
    }
    delegate.run_until_expected(&t, &mut event_expecter);

    write_file(&file1, "content v2");
    event_expecter.add_expected_event_for_path(&dir);
    delegate.run_until_expected(&t, &mut event_expecter);

    std::fs::remove_file(&file1).unwrap();
    event_expecter.add_expected_event_for_path(&dir);
    delegate.run_until_expected(&t, &mut event_expecter);

    write_file(&file2, "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        event_expecter.add_expected_event_for_path(&dir);
    }
    delegate.run_until_expected(&t, &mut event_expecter);
}

#[test]
fn move_parent() {
    let t = FilePathWatcherTest::new();
    let (file_watcher, subdir_watcher) = (t.watcher(), t.watcher());
    let (file_delegate, subdir_delegate) = (TestDelegate::default(), TestDelegate::default());
    let mut file_event_expecter = AccumulatingEventExpecter::default();
    let mut subdir_event_expecter = AccumulatingEventExpecter::default();
    let dir = t.temp_dir.join("dir");
    let dest = t.temp_dir.join("dest");
    let subdir = dir.join("subdir");
    let file = subdir.join("file");
    assert!(t.setup_watch(&file, &file_watcher, &file_delegate, Type::NonRecursive));
    assert!(t.setup_watch(
        &subdir,
        &subdir_watcher,
        &subdir_delegate,
        Type::NonRecursive
    ));

    std::fs::create_dir_all(&subdir).unwrap();
    subdir_event_expecter.add_expected_event_for_path(&subdir);
    file_delegate.spin_and_expect_no_events(&t);
    subdir_delegate.run_until_expected(&t, &mut subdir_event_expecter);

    write_file(&file, "content");
    for _ in 0..EXPECTED_EVENTS_FOR_NEW_FILE_WRITE {
        file_event_expecter.add_expected_event_for_path(&file);
        subdir_event_expecter.add_expected_event_for_path(&subdir);
    }
    file_delegate.run_until_expected(&t, &mut file_event_expecter);
    subdir_delegate.run_until_expected(&t, &mut subdir_event_expecter);

    std::fs::rename(&dir, &dest).unwrap();
    file_event_expecter.add_expected_event_for_path(&file);
    subdir_event_expecter.add_expected_event_for_path(&subdir);
    file_delegate.run_until_expected(&t, &mut file_event_expecter);
    subdir_delegate.run_until_expected(&t, &mut subdir_event_expecter);
}

#[test]
fn inotify_limit_in_watch() {
    let t = FilePathWatcherTest::new();
    let watcher = t.watcher();
    // The test file has at least four components, so a limit of one fails the watch.
    let _max_inotify_watches = ScopedMaxNumberOfInotifyWatchesOverrideForTest::new(1);
    assert!(!watcher.watch(
        &t.test_file(),
        Type::NonRecursive,
        Rc::new(|_: &Path, _: bool| panic!("no callback runs for a watch that failed")),
    ));
    write_file(&t.test_file(), "content");
    t.run_until_idle();
}

/// InotifyLimitInUpdate and InotifyLimitInUpdateRecursive: the error callback runs once, with or without the
/// watcher dropped in it, and nothing runs after it.
fn run_inotify_limit_in_update(recursive: bool) {
    let t = FilePathWatcherTest::new();
    let dir = t.temp_dir.join("dir");
    const MAX_LIMIT: usize = 10;
    for destroy_watcher in [true, false] {
        let watcher: Rc<RefCell<Option<FilePathWatcher>>> =
            Rc::new(RefCell::new(Some(t.watcher())));
        let error_callback_called = Rc::new(Cell::new(false));
        let callback: Callback = {
            let watcher = Rc::downgrade(&watcher);
            let error_callback_called = error_callback_called.clone();
            Rc::new(move |_: &Path, error: bool| {
                assert!(!error_callback_called.get(), "no callback after the error");
                if !error {
                    return;
                }
                error_callback_called.set(true);
                if destroy_watcher && let Some(watcher) = watcher.upgrade() {
                    *watcher.borrow_mut() = None;
                }
            })
        };
        let (target, type_) = if recursive {
            (dir.clone(), Type::Recursive)
        } else {
            (t.test_file(), Type::NonRecursive)
        };
        assert!(
            watcher
                .borrow()
                .as_ref()
                .unwrap()
                .watch(&target, type_, callback)
        );

        let max = if recursive { MAX_LIMIT } else { 1 };
        let _max_inotify_watches = ScopedMaxNumberOfInotifyWatchesOverrideForTest::new(max);
        if recursive {
            for i in 0..MAX_LIMIT {
                std::fs::create_dir_all(dir.join(format!("subdir_{i}"))).unwrap();
            }
        } else {
            write_file(&t.test_file(), "content");
        }
        assert!(t.run_until(|| error_callback_called.get()));

        if recursive {
            for i in 0..MAX_LIMIT {
                std::fs::remove_dir(dir.join(format!("subdir_{i}"))).unwrap();
            }
        } else {
            std::fs::remove_file(t.test_file()).unwrap();
        }
        t.run_until_idle();
    }
}

#[test]
fn inotify_limit_in_update() {
    run_inotify_limit_in_update(false);
}

#[test]
fn inotify_limit_in_update_recursive() {
    run_inotify_limit_in_update(true);
}

/// RecursiveWatchSymlinkTargetDirectoryOverwrite: the watched link's replacement rescans the tree, which finds a
/// moved directory's watch under its new path while it is tracked under the old one.
#[test]
fn recursive_watch_symlink_target_directory_overwrite() {
    let t = FilePathWatcherTest::new();
    let real_root = t.temp_dir.join("real_root");
    let dst_dir = real_root.join("a/dst");
    let src_dir = real_root.join("b/src");
    let watched_link = t.temp_dir.join("watched_link");
    let replacement_link = t.temp_dir.join("replacement_link");
    std::fs::create_dir_all(&dst_dir).unwrap();
    std::fs::create_dir_all(&src_dir).unwrap();
    std::os::unix::fs::symlink(&real_root, &watched_link).unwrap();
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    t.setup_recursive_watch_with_change_info(&watched_link, &watcher, &delegate);

    std::os::unix::fs::symlink(&real_root, &replacement_link).unwrap();
    std::fs::rename(&replacement_link, &watched_link).unwrap();
    std::fs::rename(&src_dir, &dst_dir).unwrap();
    let watched_dst_dir = watched_link.join("a/dst");
    delegate.run_until_path(&t, &watched_dst_dir);
    delegate.spin_and_discard_all_received_events(&t);

    // The destination is still watched.
    write_file(&dst_dir.join("file"), "content");
    delegate.run_until_path(&t, &watched_dst_dir.join("file"));
}

/// Moves `child`, below the watched directory, out of it: writes to it are reported no more, and writes to
/// `kept` still are. A watch left on the child would queue its event first.
fn run_moved_out_child(watched_suffix: &str, child: &str, kept: &str) {
    let t = FilePathWatcherTest::new();
    let watched_dir = t.temp_dir.join("watched_dir");
    let child = watched_dir.join(child);
    let kept = watched_dir.join(kept);
    let moved_out = t.temp_dir.join("moved_out");
    std::fs::create_dir_all(&child).unwrap();
    std::fs::create_dir_all(&kept).unwrap();
    let mut watched_path = watched_dir.into_os_string();
    watched_path.push(watched_suffix);
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    t.setup_recursive_watch_with_change_info(Path::new(&watched_path), &watcher, &delegate);

    std::fs::rename(&child, &moved_out).unwrap();
    delegate.run_until_path(&t, &child);
    delegate.spin_and_discard_all_received_events(&t);

    write_file(&moved_out.join("file"), "content");
    write_file(&kept.join("file"), "content");
    delegate.run_until_path(&t, &kept.join("file"));
    let events = delegate.received_events.borrow();
    assert!(events.iter().all(|event| !event.error), "{events:?}");
    assert!(!has_path(&events, &child.join("file")), "{events:?}");
}

/// A sibling such as "sub-1" sorts between "sub" and "sub/child".
#[test]
fn recursive_watch_clears_child_with_sibling_prefix() {
    run_moved_out_child("", "sub/child", "sub-1");
}

/// A child such as ".child" sorts before the watched path's own trailing separators.
#[test]
fn recursive_watch_clears_child_with_trailing_separators() {
    run_moved_out_child("//", ".child", "keep");
}

/// RecursiveWatchMoveOverwriteWithLexicographicSiblings: each move replaces an empty directory, so the moved one
/// keeps its watch under a new path.
#[test]
fn recursive_watch_move_overwrite_with_lexicographic_siblings() {
    let t = FilePathWatcherTest::new();
    let watched_dir = t.temp_dir.join("watched_dir");
    let p_dir = watched_dir.join("p.d");
    let p_sibling_dir = watched_dir.join("p.d-1");
    let x_dir = p_dir.join("x.d");
    let x_sibling_dir = p_dir.join("x.d-1.e");
    let y_dir = x_dir.join("y.d");
    let z_dir = p_dir.join("z.d");
    let w_dir = p_dir.join("w.e");
    let nested_dir = x_dir.join("n.d");
    for dir in [&p_sibling_dir, &x_sibling_dir, &y_dir, &z_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let watcher = t.watcher();
    let delegate = TestDelegate::default();
    t.setup_recursive_watch_with_change_info(&watched_dir, &watcher, &delegate);

    for (from, to) in [(&y_dir, &z_dir), (&z_dir, &x_dir), (&x_sibling_dir, &w_dir)] {
        std::fs::rename(from, to).unwrap();
        delegate.run_until_path(&t, to);
        delegate.spin_and_discard_all_received_events(&t);
    }
    std::fs::create_dir(&nested_dir).unwrap();
    delegate.run_until_path(&t, &nested_dir);
    delegate.spin_and_discard_all_received_events(&t);

    let files = [&nested_dir, &w_dir, &p_sibling_dir].map(|dir| dir.join("file"));
    for file in &files {
        write_file(file, "content");
    }
    delegate.run_until_events_match(
        &t,
        |events| {
            events.iter().all(|event| !event.error)
                && files.iter().all(|file| has_path(events, file))
        },
        ExpectedEventsSinceLastWait::Some,
    );
    let id = watcher.id_for_test();
    assert!(FilePathWatcher::has_watches_for_test(id));
    drop(watcher);
    assert!(!FilePathWatcher::has_watches_for_test(id));
}
