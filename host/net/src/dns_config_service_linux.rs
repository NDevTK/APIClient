//! The zone's reads for net/dns/dns_config_service_linux.cc at 155.0.8059.84: resolv.conf, nsswitch.conf and the
//! hosts file with Chrome's own size limits, and what glibc's res_ninit reads besides the file (the environment,
//! the host name and the interface table), taken from the kernel rather than through glibc; and
//! DnsConfigServiceLinux, the zone's DnsConfigService over them, which watches the three files.

use std::cell::RefCell;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use apiclient_net_stack::base::files::file_path_watcher::{Callback, FilePathWatcher, Type};
use apiclient_net_stack::base::thread_pool::ThreadPool;
use apiclient_net_stack::dns::dns_config::DnsConfig;
use apiclient_net_stack::dns::dns_config_service::{
    DnsConfigService, DnsConfigServicePlatform, WatcherHooks,
};
use apiclient_net_stack::dns::dns_config_service_linux::{ConfigRead, read_dns_config};
use apiclient_net_stack::dns::dns_hosts::{DnsHosts, DnsHostsParser, parse_hosts};
use apiclient_net_stack::dns::nsswitch_reader::{self, ServiceSpecification};
use apiclient_net_stack::dns::public::res_state::{ResInitInput, ResNinit, ResolvConf, res_ninit};
use apiclient_net_stack::dns::public::resolv_reader::ResolvReader;
use apiclient_net_stack::dns::serial_worker::{SerialWorker, SerialWorkerClient, WorkItem};

/// _PATH_RESCONF.
pub const FILE_PATH_RESOLV: &str = "/etc/resolv.conf";
/// _PATH_NSSWITCH_CONF.
pub const FILE_PATH_NSSWITCH: &str = "/etc/nsswitch.conf";
/// kFilePathHosts.
pub const FILE_PATH_HOSTS: &str = "/etc/hosts";
/// DnsHostsFileParser's kMaxHostsSize: a larger hosts file fails the read.
const MAX_HOSTS_SIZE: u64 = 1 << 25;

/// base::ReadFileToStringWithMaxSize: the file's bytes, or None where it cannot be opened or read or holds more
/// than `max_size` bytes.
fn read_file_to_string_with_max_size(path: &Path, max_size: usize) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut contents = Vec::new();
    file.take(max_size as u64 + 1)
        .read_to_end(&mut contents)
        .ok()?;
    (contents.len() <= max_size).then_some(contents)
}

/// ReadNsswitch: nsswitch.conf's bytes, empty where it cannot be read or exceeds kMaxFileSize.
pub fn read_nsswitch(path: &Path) -> Vec<u8> {
    read_file_to_string_with_max_size(path, nsswitch_reader::MAX_FILE_SIZE).unwrap_or_default()
}

/// NsswitchReader::ReadAndParseHosts over the machine's nsswitch.conf.
pub fn read_and_parse_hosts() -> Vec<ServiceSpecification> {
    nsswitch_reader::parse_hosts(&read_nsswitch(Path::new(FILE_PATH_NSSWITCH)))
}

/// DnsHostsFileParser::ParseHosts: a missing file is empty hosts; one whose size cannot be read, that exceeds
/// kMaxHostsSize, or that cannot be read is None.
pub fn parse_hosts_file(path: &Path) -> Option<DnsHosts> {
    let mut dns_hosts = DnsHosts::new();
    let Ok(metadata) = std::fs::metadata(path) else {
        return Some(dns_hosts);
    };
    if metadata.len() > MAX_HOSTS_SIZE {
        return None;
    }
    let contents = std::fs::read(path).ok()?;
    parse_hosts(&contents, &mut dns_hosts);
    Some(dns_hosts)
}

/// The value of `name` in this process's environ, its first entry as getenv finds it.
fn environ_value(name: &str) -> Option<Vec<u8>> {
    std::env::vars_os()
        .find(|(key, _)| key == OsStr::new(name))
        .map(|(_, value)| value.as_bytes().to_vec())
}

/// The host name gethostname answers: uname(2)'s nodename, up to its NUL.
fn hostname() -> Vec<u8> {
    // SAFETY: utsname is plain arrays of c_char, for which all zeroes is a valid value.
    let mut name: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `name` is a writable utsname, which uname fills.
    if unsafe { libc::uname(&mut name) } != 0 {
        return Vec::new();
    }
    name.nodename
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect()
}

/// The interface index if_nametoindex answers, from the SIOCGIFINDEX ioctl: 0 where no interface has the name,
/// including a name too long for ifr_name with its NUL.
fn if_nametoindex(name: &[u8]) -> u32 {
    if name.len() >= libc::IFNAMSIZ || name.contains(&0) {
        return 0;
    }
    // SAFETY: socket takes no pointer; a non-negative result is a descriptor this function then owns.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return 0;
    }
    // SAFETY: `fd` was just opened and nothing else owns it.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: ifreq is a name array and a union of plain integers, for which all zeroes is a valid value.
    let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
    for (dst, &src) in request.ifr_name.iter_mut().zip(name) {
        *dst = src as libc::c_char;
    }
    // SAFETY: SIOCGIFINDEX reads the NUL-terminated ifr_name and writes ifr_ifindex of the ifreq it is handed.
    if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
        return 0;
    }
    // SAFETY: a successful SIOCGIFINDEX set the union's ifindex member.
    let index = unsafe { request.ifr_ifru.ifru_ifindex };
    u32::try_from(index).unwrap_or(0)
}

/// ResolvReader over the machine: /etc/resolv.conf through this stack's res_ninit, with this process's
/// LOCALDOMAIN and RES_OPTIONS, the kernel's host name and its interface table.
pub struct SystemResolvReader;

impl ResolvReader for SystemResolvReader {
    fn get_res_state(&mut self) -> ResNinit {
        let contents;
        let resolv_conf = match File::open(FILE_PATH_RESOLV) {
            Err(_) => ResolvConf::OpenFailed,
            Ok(mut file) => {
                let mut bytes = Vec::new();
                match file.read_to_end(&mut bytes) {
                    Err(_) => ResolvConf::ReadFailed,
                    Ok(_) => {
                        contents = bytes;
                        ResolvConf::Contents(&contents)
                    }
                }
            }
        };
        let localdomain = environ_value("LOCALDOMAIN");
        let res_options = environ_value("RES_OPTIONS");
        let hostname = hostname();
        res_ninit(&ResInitInput {
            resolv_conf,
            localdomain: localdomain.as_deref(),
            res_options: res_options.as_deref(),
            hostname: &hostname,
            if_nametoindex: &if_nametoindex,
        })
    }
}

/// NsswitchReader::ReadAndParseHosts, as the ConfigReader's work item holds it.
pub type NsswitchReader = Box<dyn FnMut() -> Vec<ServiceSpecification> + Send>;

/// DnsHostsFileParser: the hosts file at its path; a missing file is empty hosts.
pub struct DnsHostsFileParser {
    path: PathBuf,
}

impl DnsHostsParser for DnsHostsFileParser {
    fn parse_hosts(&self, dns_hosts: &mut DnsHosts) -> bool {
        match parse_hosts_file(&self.path) {
            Some(hosts) => {
                *dns_hosts = hosts;
                true
            }
            None => false,
        }
    }
}

/// ConfigReader::WorkItem: the readers, reused by every run, and the run's configuration.
pub struct ConfigReaderWorkItem {
    resolv_reader: Box<dyn ResolvReader + Send>,
    nsswitch_reader: NsswitchReader,
    dns_config: Option<DnsConfig>,
}

impl WorkItem for ConfigReaderWorkItem {
    /// DoWork. A resolv.conf glibc's res_ninit spins on forever (ConfigRead::NeverCompletes) holds this thread
    /// forever, as it holds Chrome's; the thread parks rather than spins.
    fn do_work(&mut self) {
        match read_dns_config(self.resolv_reader.as_mut(), &mut self.nsswitch_reader) {
            ConfigRead::Read(dns_config) => self.dns_config = dns_config,
            ConfigRead::NeverCompletes => loop {
                std::thread::park();
            },
        }
    }
}

/// ConfigReader: one work item, handed to the pool for each run and back.
pub struct ConfigReader {
    service: Weak<DnsConfigService>,
    /// None while the item is on the pool.
    work_item: RefCell<Option<Box<ConfigReaderWorkItem>>>,
}

impl SerialWorkerClient for ConfigReader {
    type Item = ConfigReaderWorkItem;

    fn create_work_item(&self) -> Box<ConfigReaderWorkItem> {
        self.work_item
            .borrow_mut()
            .take()
            .expect("one run at a time holds the reader's work item")
    }

    fn on_work_finished(&self, mut work_item: Box<ConfigReaderWorkItem>) -> bool {
        let dns_config = work_item.dns_config.take();
        let previous = self.work_item.borrow_mut().replace(work_item);
        assert!(
            previous.is_none(),
            "the work item came back to a reader without one"
        );
        let Some(dns_config) = dns_config else {
            return false;
        };
        self.service
            .upgrade()
            .expect("a reader's work finishes only while its service owns it")
            .on_config_read(dns_config);
        true
    }
}

/// DnsConfigServiceLinux's Watcher: resolv.conf and nsswitch.conf signal a configuration change, the hosts file
/// a hosts change, and a watch that fails reports it.
struct Watcher {
    resolv_watcher: FilePathWatcher,
    nsswitch_watcher: FilePathWatcher,
    hosts_watcher: FilePathWatcher,
}

impl Watcher {
    /// Watch: true when all three watches started.
    fn watch(service: &DnsConfigService) -> (Watcher, bool) {
        let watcher = Watcher {
            resolv_watcher: FilePathWatcher::new(service.pool()),
            nsswitch_watcher: FilePathWatcher::new(service.pool()),
            hosts_watcher: FilePathWatcher::new(service.pool()),
        };
        let config_changed = |hooks: WatcherHooks| -> Callback {
            Rc::new(move |_: &Path, error: bool| hooks.on_config_changed(!error))
        };
        let hosts_changed = |hooks: WatcherHooks| -> Callback {
            Rc::new(move |_: &Path, error: bool| hooks.on_hosts_changed(!error))
        };
        let mut success = true;
        success &= watcher.resolv_watcher.watch(
            Path::new(FILE_PATH_RESOLV),
            Type::NonRecursive,
            config_changed(service.watcher_hooks()),
        );
        success &= watcher.nsswitch_watcher.watch(
            Path::new(FILE_PATH_NSSWITCH),
            Type::NonRecursive,
            config_changed(service.watcher_hooks()),
        );
        success &= watcher.hosts_watcher.watch(
            Path::new(FILE_PATH_HOSTS),
            Type::NonRecursive,
            hosts_changed(service.watcher_hooks()),
        );
        (watcher, success)
    }
}

/// DnsConfigServiceLinux's platform: the readers until the ConfigReader takes them, the ConfigReader and the
/// watcher.
struct LinuxPlatform {
    readers: RefCell<Option<(Box<dyn ResolvReader + Send>, NsswitchReader)>>,
    config_reader: RefCell<Option<Rc<SerialWorker<ConfigReader>>>>,
    watcher: RefCell<Option<Watcher>>,
}

impl LinuxPlatform {
    /// CreateReader.
    fn create_reader(&self, service: &DnsConfigService) {
        let mut config_reader = self.config_reader.borrow_mut();
        assert!(config_reader.is_none(), "the ConfigReader is made once");
        let (resolv_reader, nsswitch_reader) = self
            .readers
            .borrow_mut()
            .take()
            .expect("the readers are handed to one ConfigReader");
        *config_reader = Some(SerialWorker::new(
            ConfigReader {
                service: service.weak(),
                work_item: RefCell::new(Some(Box::new(ConfigReaderWorkItem {
                    resolv_reader,
                    nsswitch_reader,
                    dns_config: None,
                }))),
            },
            service.pool().clone(),
            0,
            None,
        ));
    }
}

impl DnsConfigServicePlatform for LinuxPlatform {
    fn read_config_now(&self, service: &DnsConfigService) {
        if self.config_reader.borrow().is_none() {
            self.create_reader(service);
        }
        let config_reader = self.config_reader.borrow().clone().expect("made above");
        config_reader.work_now();
    }

    fn start_watching(&self, service: &DnsConfigService) -> bool {
        self.create_reader(service);
        let (watcher, success) = Watcher::watch(service);
        *self.watcher.borrow_mut() = Some(watcher);
        success
    }
}

impl Drop for LinuxPlatform {
    fn drop(&mut self) {
        if let Some(config_reader) = self.config_reader.borrow().as_ref() {
            config_reader.cancel();
        }
    }
}

/// DnsConfigServiceLinux over the given readers, on `pool`'s runner: the hosts file at kFilePathHosts and no
/// delay after a change signal.
pub fn dns_config_service_linux(
    pool: Rc<ThreadPool>,
    resolv_reader: Box<dyn ResolvReader + Send>,
    nsswitch_reader: NsswitchReader,
) -> Rc<DnsConfigService> {
    DnsConfigService::new(
        pool,
        Box::new(LinuxPlatform {
            readers: RefCell::new(Some((resolv_reader, nsswitch_reader))),
            config_reader: RefCell::new(None),
            watcher: RefCell::new(None),
        }),
        Some(Rc::new(|| {
            Box::new(DnsHostsFileParser {
                path: PathBuf::from(FILE_PATH_HOSTS),
            }) as Box<dyn DnsHostsParser>
        })),
        None,
    )
}

/// DnsConfigService::CreateSystemService: the machine's readers.
pub fn create_system_service(pool: Rc<ThreadPool>) -> Rc<DnsConfigService> {
    dns_config_service_linux(
        pool,
        Box::new(SystemResolvReader),
        Box::new(read_and_parse_hosts),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::{Arc, Condvar, Mutex};

    use apiclient_net_stack::base::ip_address::IpAddress;
    use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
    use apiclient_net_stack::base::single_thread_task_runner::SingleThreadTaskRunner;
    use apiclient_net_stack::base::time::{Time, TimeTicks};
    use apiclient_net_stack::dns::nsswitch_reader::Service;
    use apiclient_net_stack::dns::public::res_state::{
        Nameserver, RES_DEFNAMES, RES_DNSRCH, RES_INIT, RES_RECURSE, ResState,
    };

    /// The test's loop: a runner and its pool, run until nothing is due and no pool task runs.
    struct Loop {
        task_runner: Rc<SingleThreadTaskRunner>,
        pool: Rc<ThreadPool>,
    }

    impl Loop {
        fn new() -> Self {
            let task_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
            Self {
                pool: ThreadPool::new(task_runner.clone()),
                task_runner,
            }
        }

        /// RunLoop::Run until `predicate` holds after what was posted ran, failing after
        /// TestTimeouts::action_timeout as the test launcher's timeout would.
        fn run_until(&self, predicate: impl Fn() -> bool) {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                self.pool.deliver();
                self.task_runner.run_until_idle();
                if predicate() {
                    return;
                }
                let now = std::time::Instant::now();
                assert!(now < end, "the awaited state never came");
                self.pool.wait_for_posted(Some(end - now));
            }
        }

        /// RunUntilIdle, the pool's tasks waited for: FastForwardUntilNoTasksRemain for a service that starts no
        /// timer.
        fn run_until_idle(&self) {
            loop {
                self.pool.deliver();
                self.task_runner.run_until_idle();
                if !self.pool.has_task_in_flight()
                    && !self.pool.wait_for_posted(Some(std::time::Duration::ZERO))
                {
                    return;
                }
                if self.pool.has_task_in_flight() {
                    self.pool.wait_for_posted(None);
                }
            }
        }
    }

    /// BlockingHelper: the pool's read waits at its block point until the test unblocks it.
    #[derive(Default)]
    struct BlockingHelper {
        /// (blocked, unblocked) as the two events Chrome's helper signals.
        state: Mutex<(bool, bool)>,
        cv: Condvar,
    }

    impl BlockingHelper {
        /// WaitUntilBlocked, while the test's loop runs.
        fn wait_until_blocked(&self, l: &Loop) {
            l.run_until(|| self.state.lock().unwrap().0);
        }

        /// WaitUntilUnblocked, on the pool at the block point: wakes the test's loop and waits for Unblock.
        fn wait_until_unblocked(
            &self,
            origin: &apiclient_net_stack::base::thread_pool::OriginTaskRunner,
        ) {
            let mut state = self.state.lock().unwrap();
            state.0 = true;
            origin.post_task(apiclient_net_stack::from_here!(), Box::new(|| {}));
            let mut state = self.cv.wait_while(state, |s| !s.1).unwrap();
            *state = (false, false);
        }

        /// Unblock.
        fn unblock(&self) {
            let mut state = self.state.lock().unwrap();
            assert!(state.0, "the read is blocked");
            state.1 = true;
            self.cv.notify_all();
            drop(state);
            // The read takes the unblock before the test goes on, as Chrome's blocker event waits for it.
            while self.state.lock().unwrap().1 {
                std::thread::yield_now();
            }
        }
    }

    /// TestResolvReader: answers the state the test set, once, after the blocking helper's block point.
    struct TestResolvReader {
        value: Arc<Mutex<Option<ResState>>>,
        blocking_helper: Arc<BlockingHelper>,
        origin: apiclient_net_stack::base::thread_pool::OriginTaskRunner,
    }

    impl ResolvReader for TestResolvReader {
        fn get_res_state(&mut self) -> ResNinit {
            self.blocking_helper.wait_until_unblocked(&self.origin);
            ResNinit::Initialized(self.value.lock().unwrap().take().expect("a state was set"))
        }

        fn is_likely_systemd_resolved(&mut self) -> Option<bool> {
            Some(false)
        }
    }

    fn res_state(address: [u8; 4], port: u16) -> ResState {
        ResState {
            options: RES_INIT | RES_RECURSE | RES_DEFNAMES | RES_DNSRCH,
            nameservers: vec![Nameserver::V4 { address, port }],
            dnsrch: Vec::new(),
            ndots: 0,
            retrans: 0,
            retry: 0,
        }
    }

    /// dns_config_service_linux_unittest.cc's CreateAndDestroy: a service never watched is dropped.
    #[test]
    fn create_and_destroy() {
        let l = Loop::new();
        let service = create_system_service(l.pool.clone());
        drop(service);
        l.run_until_idle();
    }

    /// DestroyWhileJobsWorking: dropped with its reads on the pool, whose replies then do nothing.
    #[test]
    fn destroy_while_jobs_working() {
        let l = Loop::new();
        let service = create_system_service(l.pool.clone());
        service.watch_config(Rc::new(|_: &DnsConfig| {}));
        drop(service);
        l.run_until_idle();
    }

    /// DestroyOnDifferentThread. The service is bound to its runner's thread from construction (it is shared by
    /// Rc), so the case makes, watches and drops it on a thread of its own rather than handing it across.
    #[test]
    fn destroy_on_different_thread() {
        std::thread::spawn(|| {
            let l = Loop::new();
            let service = create_system_service(l.pool.clone());
            service.watch_config(Rc::new(|_: &DnsConfig| {}));
            drop(service);
            l.run_until_idle();
        })
        .join()
        .expect("the service's thread ends cleanly");
    }

    /// FreshReadsAfterAdditionalTriggers: change signals while a read is blocked make one fresh read, whose
    /// configuration is the one sent.
    #[test]
    fn fresh_reads_after_additional_triggers() {
        let l = Loop::new();
        let blocking_helper = Arc::new(BlockingHelper::default());
        let value = Arc::new(Mutex::new(None));
        let nsswitch = Arc::new(Mutex::new(Vec::new()));
        let service = dns_config_service_linux(
            l.pool.clone(),
            Box::new(TestResolvReader {
                value: value.clone(),
                blocking_helper: blocking_helper.clone(),
                origin: l.pool.origin_task_runner(),
            }),
            {
                let nsswitch = nsswitch.clone();
                Box::new(move || nsswitch.lock().unwrap().clone())
            },
        );
        let result: Rc<RefCell<Option<DnsConfig>>> = Rc::default();
        service.read_config({
            let result = result.clone();
            Rc::new(move |config: &DnsConfig| *result.borrow_mut() = Some(config.clone()))
        });

        blocking_helper.wait_until_blocked(&l);
        assert!(result.borrow().is_none());

        // Several signals make one fresh read.
        service.trigger_on_config_changed_for_testing(true);
        service.trigger_on_config_changed_for_testing(true);
        service.trigger_on_config_changed_for_testing(true);

        // The first read's results, which the second replaces.
        *value.lock().unwrap() = Some(res_state([8, 8, 8, 8], 53));
        *nsswitch.lock().unwrap() = vec![
            nsswitch_reader::ServiceSpecification::new(Service::Files, Vec::new()),
            nsswitch_reader::ServiceSpecification::new(Service::Dns, Vec::new()),
        ];

        // The first read completes into the second, which starts at once.
        blocking_helper.unblock();
        blocking_helper.wait_until_blocked(&l);
        assert!(result.borrow().is_none());
        assert!(
            value.lock().unwrap().is_none(),
            "the first read took its state"
        );

        // A new state shows the read is fresh.
        *value.lock().unwrap() = Some(res_state([1, 2, 3, 4], 1000));

        blocking_helper.unblock();
        l.run_until(|| result.borrow().is_some());
        let config = result.borrow().clone().expect("a configuration was sent");
        assert_eq!(
            config.nameservers,
            vec![IpEndPoint::new(IpAddress::from_bytes(&[1, 2, 3, 4]), 1000)]
        );
        assert!(value.lock().unwrap().is_none());
    }

    /// nsswitch_reader_unittest.cc's ActualReadAndParseHosts: the machine's file reads, with at most 1000
    /// services of at most 10 actions each.
    #[test]
    fn actual_read_and_parse_hosts() {
        let services = read_and_parse_hosts();
        assert!(services.len() <= 1000);
        for service in &services {
            assert!(service.actions.len() <= 10);
        }
    }

    /// This port's own: the loopback interface has an index; a name no interface has, or one too long for
    /// ifr_name, has none.
    #[test]
    fn interface_index_comes_from_the_kernel() {
        assert_ne!(if_nametoindex(b"lo"), 0);
        assert_eq!(if_nametoindex(b"apiclient-none"), 0);
        assert_eq!(if_nametoindex(&[b'l'; libc::IFNAMSIZ]), 0);
    }

    /// This port's own: the host name is the kernel's, as /proc reports it for this namespace.
    #[test]
    fn hostname_is_the_kernel_nodename() {
        let proc = std::fs::read("/proc/sys/kernel/hostname").expect("procfs");
        assert_eq!(hostname(), proc.strip_suffix(b"\n").unwrap_or(&proc));
    }

    /// This port's own: Chrome's limits. A file of exactly the limit reads; one byte more does not, nor does a
    /// file that is not there.
    #[test]
    fn reads_stop_at_chrome_limits() {
        let dir = std::env::temp_dir().join(format!("apiclient-dns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let path = dir.join("nsswitch.conf");
        std::fs::write(&path, vec![b'#'; nsswitch_reader::MAX_FILE_SIZE]).expect("written");
        assert_eq!(read_nsswitch(&path).len(), nsswitch_reader::MAX_FILE_SIZE);
        std::fs::write(&path, vec![b'#'; nsswitch_reader::MAX_FILE_SIZE + 1]).expect("written");
        assert!(read_nsswitch(&path).is_empty());
        assert!(read_nsswitch(&dir.join("absent")).is_empty());

        let hosts = dir.join("hosts");
        assert_eq!(parse_hosts_file(&hosts), Some(DnsHosts::new()));
        std::fs::write(&hosts, b"127.0.0.1 localhost\n").expect("written");
        assert_eq!(parse_hosts_file(&hosts).map(|hosts| hosts.len()), Some(1));
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    /// This port's own: the machine's resolv.conf reads.
    #[test]
    fn actual_res_state() {
        assert!(matches!(
            SystemResolvReader.get_res_state(),
            ResNinit::Initialized(_)
        ));
    }
}
