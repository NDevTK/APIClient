//! The network process: the zone's only route to the network. It answers the zone's messages (apiclient_net::protocol)
//! on its sandbox channel until the channel ends. A send runs once its body has arrived and is answered as it ends:
//! a cleartext send on the process's own stack (url_request_http_job.rs over transport_client_socket_pool.rs), a TLS
//! send on curl's multi handle (stack.rs), which parses its server's bytes in C. Each new connection is a socket the
//! zone connected and handed over (broker.rs). One thread reads the channel and hands each message to the stack's
//! thread, waking its wait; the stack's thread runs a MessagePumpEpoll (message_pump_epoll.rs), whose waits take
//! the pool's connections' watches, curl's descriptors and timer, and the stack's task runner's next due time.
//!
//!   apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec | --sandbox-control lookup:<name>]
//!
//! The zone starts it through host/sandbox (apiclient_net::NetProcess::spawn). `--sandbox-control exec` is the
//! sandbox's armed control: once sealed, the process attempts execve(2), which the allowlist kills with SIGSYS.
//! `--sandbox-control lookup:<name>` is the broker's: once sealed, the process opens a socket of its own and looks
//! up `<name>`, writes what each answered on its channel (`network_acts`), and ends.

mod boringssl;
mod broker;
mod chrome_wire;
mod curl;
#[cfg(target_os = "linux")]
mod message_pump_epoll;
#[cfg(not(target_os = "linux"))]
compile_error!(
    "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
     (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
);
mod request_check;
mod spdy_session_pool;
mod stack;
mod tcp_client_socket;
mod transport_client_socket_pool;
mod url_request_http_job;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::CString;
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_net::SendError;
use apiclient_net::protocol::{self, FromProcess, ToProcess};
use apiclient_net_stack::base::single_thread_task_runner::SingleThreadTaskRunner;
use apiclient_net_stack::base::time::{Time, TimeDelta, TimeTicks};
use apiclient_net_stack::cert::cert_verify_proc::InstanceParams;
use apiclient_net_stack::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use apiclient_net_stack::cert::crl_set::CrlSet;
use apiclient_net_stack::cert::ev_root_ca_metadata::EvRootCaMetadata;
use apiclient_net_stack::cert::internal::platform_trust_store::PlatformTrustStore;
use apiclient_net_stack::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
use apiclient_net_stack::cert::internal::trust_store_chrome::TrustStoreChrome;
use apiclient_net_stack::cert::multi_log_ct_verifier::MultiLogCtVerifier;
use apiclient_net_stack::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;
use apiclient_net_stack::services::cert_verifier::cert_verifier_service_factory::{
    get_static_ct_log_list, update_ct_log_list,
};
use apiclient_net_stack::socket::ssl_client_socket_impl::{ConnectionInputs, SslClientContext};
use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::Platform;
use apiclient_net_stack::ssl::ssl_config::SslContextConfig;
use apiclient_sandbox::Channel;
use apiclient_sandbox::socket::Inbox;

fn main() {
    // The source revision this binary was compiled from (build_revision.rs), as apiclient-host states its own.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("apiclient-net-process {}", env!("APICLIENT_REVISION"));
        return;
    }
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    let usage = || -> ! {
        panic!(
            "usage: apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec], and this was \
             started with {args:?}"
        )
    };
    if args.len() < 3 || args[1] != "--ca-bundle" {
        usage();
    }
    let (control, lookup) = match &args[3..] {
        [] => (false, None),
        [k, v] if k == "--sandbox-control" && v == "exec" => (true, None),
        [k, v] if k == "--sandbox-control" && v.starts_with("lookup:") => (false, Some(&v[7..])),
        _ => usage(),
    };
    let ca = CString::new(args[2].as_bytes()).expect("a path argument holds no NUL");
    let curl = stack::global_init();
    // The network role's sandbox (host/sandbox): its channel, its stderr and the CA bundle; no socket of its own.
    let mut locked = apiclient_sandbox::lockdown(
        apiclient_sandbox::Role::Network,
        &[std::path::Path::new(&args[2])],
    );
    let chan = Arc::new(locked.channel());
    if let Some(name) = lookup {
        network_acts(locked, &chan, name);
        return;
    }
    let (to_broker, connected) = mpsc::channel::<broker::Connected>();
    let mut stack = stack::Stack::new(&curl, ca, broker::Broker::new(chan.clone(), connected));
    // The pump's epoll set and wake event are made before the seal, so the sealed process only waits on them.
    let pump = message_pump_epoll::MessagePumpEpoll::new();
    let scheduler = pump.work_scheduler();
    let (to_stack, messages) = mpsc::channel::<Option<ToProcess>>();
    std::thread::scope(|s| {
        // The reader is made, and has started, before the seal, which puts the role's policy on every thread.
        let (started, running) = mpsc::channel::<()>();
        s.spawn(|| read_channel(&chan, &to_stack, to_broker, &scheduler, started));
        running.recv().expect("the channel's reader started");
        let sealed = locked.seal();
        if control {
            sealed.attempt_exec_for_test();
        }
        serve(&chan, &mut stack, &messages, &pump);
    });
}

/// The broker's sandbox control: a socket of the process's own and a lookup of `name`, both after the seal and
/// both refused (no socket, resolver file or network is left to it), each written as `ok` or the error's OS
/// code, on one line of the channel: `socket=1 lookup=...`. The zone making both is the control.
fn network_acts(locked: apiclient_sandbox::Locked, chan: &Channel, name: &str) {
    let outcome = |r: std::io::Result<()>| match r {
        Ok(()) => "ok".to_owned(),
        Err(e) => e
            .raw_os_error()
            .map_or_else(|| format!("{:?}", e.kind()), |c| c.to_string()),
    };
    let _sealed = locked.seal();
    let socket = outcome(std::net::UdpSocket::bind("0.0.0.0:0").map(drop));
    let lookup = outcome(std::net::ToSocketAddrs::to_socket_addrs(&(name, 443)).map(drop));
    let mut w = chan;
    writeln!(w, "socket={socket} lookup={lookup}").expect("the zone's channel is writable");
}

/// The channel as a byte stream whose reads keep the sockets that arrive beside the bytes.
struct Receiving<'a> {
    chan: &'a Channel,
    inbox: Rc<RefCell<Inbox>>,
}

impl Read for Receiving<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.chan.read_receiving(buf, &mut self.inbox.borrow_mut())
    }
}

/// The channel's reader: each Connected answer handed to the broker with its socket, every other frame decoded
/// and handed to the stack's thread, and None once the zone closed its end. The zone is the trusted side, so a
/// frame that does not decode is a broken contract and fatal here.
fn read_channel(
    chan: &Channel,
    to_stack: &mpsc::Sender<Option<ToProcess>>,
    to_broker: mpsc::Sender<broker::Connected>,
    waker: &message_pump_epoll::WorkScheduler,
    started: mpsc::Sender<()>,
) {
    started
        .send(())
        .expect("the main thread waits for the reader");
    let inbox = Rc::new(RefCell::new(Inbox::default()));
    let mut messages = protocol::MessageReader::new(Receiving {
        chan,
        inbox: inbox.clone(),
    });
    while let Some(payload) = messages
        .read_message()
        .expect("the zone's channel is readable")
    {
        let payload =
            payload.unwrap_or_else(|e| panic!("the zone sent a malformed frame: {}", e.0));
        let message = ToProcess::decode(&payload)
            .unwrap_or_else(|e| panic!("the zone sent a malformed message: {}", e.0));
        if let ToProcess::Connected { id, socket } = message {
            let socket = socket.map(|(bytes, tls)| (inbox.borrow_mut().take(&bytes), tls));
            to_broker
                .send((id, socket))
                .expect("the stack's thread takes connections until the channel ends");
            // The pool waits for its connections in the loop's wait.
            waker.schedule_work();
            continue;
        }
        to_stack
            .send(Some(message))
            .expect("the stack's thread takes messages until the channel ends");
        waker.schedule_work();
    }
    to_stack
        .send(None)
        .expect("the stack's thread takes the channel's end");
    waker.schedule_work();
}

/// The stack's loop: the pump runs `Serve` until the zone closed the channel.
fn serve(
    chan: &Arc<Channel>,
    stack: &mut stack::Stack,
    messages: &mpsc::Receiver<Option<ToProcess>>,
    pump: &Rc<message_pump_epoll::MessagePumpEpoll>,
) {
    let clock = LoopClock::new();
    let pool = transport_client_socket_pool::Pool::new(
        pump.clone(),
        clock.task_runner.clone(),
        Rc::new(ssl_client_context(&InstanceParams::default())),
        Box::new(connection_inputs),
    );
    pump.run(&Serve {
        chan,
        stack: RefCell::new(stack),
        messages,
        pump,
        clock,
        pool,
        jobs: RefCell::default(),
        bodies: RefCell::default(),
        curl_watches: RefCell::default(),
        curl_watcher: Rc::new(CurlWatcher),
    });
}

/// The pump's delegate: each DoWork starts every message the reader handed over, runs every send as far as its
/// sockets allow, and answers every ended one.
struct Serve<'a> {
    chan: &'a Arc<Channel>,
    stack: RefCell<&'a mut stack::Stack>,
    messages: &'a mpsc::Receiver<Option<ToProcess>>,
    pump: &'a Rc<message_pump_epoll::MessagePumpEpoll>,
    clock: LoopClock,
    pool: Rc<transport_client_socket_pool::Pool>,
    /// The cleartext sends in flight, each with whether its Written was stated.
    jobs: RefCell<BTreeMap<u64, (url_request_http_job::UrlRequestHttpJob, bool)>>,
    /// The sends whose body is still arriving, each with its body's bytes so far.
    bodies: RefCell<protocol::UploadBodies<stack::Send>>,
    /// One-shot watches of curl's descriptors for the next wait, made anew each DoWork.
    curl_watches: RefCell<Vec<message_pump_epoll::FdWatchController>>,
    curl_watcher: Rc<CurlWatcher>,
}

/// The stack's task runner on the process's monotonic clock, as ThreadControllerWithMessagePumpImpl runs a
/// thread's tasks under its pump: each DoWork moves the runner's clocks to now and runs every task then due, and
/// the next due time bounds the pump's wait. A connection's timers are live-network behaviour no flow replays,
/// so the runner reads the real clock.
struct LoopClock {
    task_runner: Rc<SingleThreadTaskRunner>,
    start: std::time::Instant,
}

impl LoopClock {
    fn new() -> Self {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        Self {
            task_runner: SingleThreadTaskRunner::new(
                Time::from_milliseconds_since_unix_epoch(
                    i64::try_from(since_epoch.as_millis())
                        .expect("milliseconds since 1970 fit an i64"),
                ),
                TimeTicks::default(),
            ),
            start: std::time::Instant::now(),
        }
    }

    /// Runs the tasks due at `now`, the clocks moved there first.
    fn run_due_tasks(&self, now: std::time::Instant) {
        let ticks = TimeTicks::from_microseconds(
            i64::try_from((now - self.start).as_micros()).expect("a process's uptime fits"),
        );
        self.task_runner
            .advance_tick_clock(ticks - self.task_runner.now_ticks());
        self.task_runner.run_until_idle();
    }

    /// The instant the next task is due, if any is pending.
    fn next_due(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        let delay = self.task_runner.next_pending_task_delay();
        (delay != TimeDelta::MAX).then(|| {
            now + std::time::Duration::from_micros(
                u64::try_from(delay.in_microseconds().max(0)).expect("a clamped delay is positive"),
            )
        })
    }
}

/// A curl descriptor's readiness ends the wait; the DoWork after it runs curl_multi_perform.
struct CurlWatcher;

impl message_pump_epoll::FdWatcher for CurlWatcher {
    fn on_file_can_read_without_blocking(&self, _fd: std::os::fd::RawFd) {}
    fn on_file_can_write_without_blocking(&self, _fd: std::os::fd::RawFd) {}
}

impl Serve<'_> {
    fn answer(&self, a: FromProcess) {
        let mut w = &**self.chan;
        w.write_all(&a.encode())
            .and_then(|()| w.flush())
            .expect("the zone's channel is writable");
    }

    /// Starts every message the reader handed over; false once the zone closed the channel.
    fn start_messages(&self) -> bool {
        let mut stack = self.stack.borrow_mut();
        loop {
            let (id, send) = match self.messages.try_recv() {
                Ok(Some(ToProcess::Send {
                    id,
                    partition,
                    privacy_mode,
                    request,
                    body_length,
                    proxy,
                    peer,
                })) => {
                    let send = stack::Send {
                        partition,
                        privacy_mode,
                        request: request.with_body(None),
                        proxy,
                        peer,
                    };
                    match body_length {
                        None => (id, send),
                        Some(length) => {
                            self.bodies.borrow_mut().expect(id, length, send);
                            continue;
                        }
                    }
                }
                Ok(Some(ToProcess::UploadChunk { id, bytes, last })) => {
                    let Some((mut send, body)) = self.bodies.borrow_mut().chunk(id, bytes, last)
                    else {
                        continue;
                    };
                    send.request.body = Some(body);
                    (id, send)
                }
                Ok(Some(ToProcess::Connected { .. })) => {
                    unreachable!("the reader hands Connected answers to the broker")
                }
                Ok(None) => return false,
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("the channel's reader ended without handing over the channel's end")
                }
            };
            if !send.request.url.starts_with("http:") {
                if let Err(error) = stack.start(id, &send) {
                    self.answer(FromProcess::Error { id, error });
                }
                continue;
            }
            if let Some(why) = request_check::refusal(&send.request) {
                self.answer(FromProcess::Error {
                    id,
                    error: SendError::Refused(why),
                });
                continue;
            }
            let job = url_request_http_job::UrlRequestHttpJob::start(
                &self.pool,
                id,
                &send.partition,
                send.privacy_mode,
                &send.request,
                send.proxy.as_deref(),
            );
            self.jobs.borrow_mut().insert(id, (job, false));
        }
    }
}

impl message_pump_epoll::Delegate for Serve<'_> {
    fn do_work(&self) -> message_pump_epoll::NextWorkInfo {
        use message_pump_epoll::{
            DelayedRunTime, NextWorkInfo, WATCH_READ, WATCH_READ_WRITE, WATCH_WRITE,
        };
        if !self.start_messages() {
            self.pump.quit();
            return NextWorkInfo {
                delayed_run_time: DelayedRunTime::Max,
                recent_now: std::time::Instant::now(),
            };
        }
        // The stack's due tasks, then the pool's connections: the zone's answer, then what the pool can serve,
        // then the next Connect.
        self.clock.run_due_tasks(std::time::Instant::now());
        {
            let stack = self.stack.borrow();
            let broker = stack.broker();
            while let Some((id, socket)) = broker.take() {
                self.pool.on_connected(id, socket);
            }
            while self.pool.run() {}
            if !broker.is_asked()
                && let Some(send) = self.pool.next_connect()
            {
                broker.ask(send);
            }
        }
        answer_jobs(&self.pool, &mut self.jobs.borrow_mut(), &|a| self.answer(a));
        // The TLS connections' sessions and ends, which the zone keeps or drops.
        for m in self.pool.take_zone_messages() {
            self.answer(m);
        }
        let events = self.stack.borrow_mut().perform();
        for e in events {
            self.answer(match e {
                stack::Event::Written(id) => FromProcess::Written { id },
                stack::Event::Answered(id, Ok(reply)) => FromProcess::Reply { id, reply },
                stack::Event::Answered(id, Err(error)) => FromProcess::Error { id, error },
            });
        }
        // curl's descriptors and timer for the next wait.
        let stack = self.stack.borrow();
        let mut watches = self.curl_watches.borrow_mut();
        watches.clear();
        for (fd, read, write) in stack.wait_fds() {
            let mode = match (read, write) {
                (true, true) => WATCH_READ_WRITE,
                (true, false) => WATCH_READ,
                (false, true) => WATCH_WRITE,
                (false, false) => continue,
            };
            let controller = message_pump_epoll::FdWatchController::new();
            let watcher: std::rc::Weak<dyn message_pump_epoll::FdWatcher> =
                Rc::downgrade(&self.curl_watcher) as _;
            self.pump
                .watch_file_descriptor(fd, false, mode, &controller, watcher);
            watches.push(controller);
        }
        let recent_now = std::time::Instant::now();
        let curl_due = stack.timeout().map(|t| recent_now + t);
        let due = match (curl_due, self.clock.next_due(recent_now)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        NextWorkInfo {
            delayed_run_time: match due {
                None => DelayedRunTime::Max,
                Some(t) if t <= recent_now => DelayedRunTime::Immediate,
                Some(t) => DelayedRunTime::At(t),
            },
            recent_now,
        }
    }

    fn do_idle_work(&self) {}
}

/// The profile's SSLClientContext: Chrome's TLS settings, and CertVerifyProcBuiltin over the Chrome Root Store with
/// the built-in CRLSet, the static Certificate Transparency log list and `instance_params` (a test's root is its
/// additional trust anchor).
///
/// Named residual. Not covered: the roots a person added to the platform's store, which Chrome's
/// TrustStoreNSS reads beside the Chrome Root Store, and the zone's test root
/// (InstanceParams.additional_trust_anchors). Next diff: the switch of TLS sends from curl to this stack, whose
/// Connect carries the zone's anchors in place of the --ca-bundle file. Absence shows as a TLS send to a
/// server whose chain ends at such a root failing with ERR_CERT_AUTHORITY_INVALID.
fn ssl_client_context(instance_params: &InstanceParams) -> SslClientContext {
    let (ct_logs, ct_policy_enforcer) =
        update_ct_log_list(&get_static_ct_log_list(), get_log_list_timestamp());
    SslClientContext {
        config: SslContextConfig::chrome(),
        platform: Platform {
            aes_hardware: has_aes_hardware(),
        },
        cert_verifier: Rc::new(CertVerifyProcBuiltin::new(
            CrlSet::builtin_crl_set(),
            Box::new(MultiLogCtVerifier::new(&ct_logs)),
            Rc::new(ct_policy_enforcer),
            create_ssl_system_trust_store_chrome_root(
                TrustStoreChrome::new(),
                PlatformTrustStore::empty(),
            ),
            instance_params,
            EvRootCaMetadata::compiled(),
        )),
    }
}

/// What a TLS connection reads from its environment: the OS's random source and the system clock.
///
/// Named residual. Not covered: the verification time the zone stamps on the Send and records for it
/// (docs/net-stack-design.md §4 step 9, TLS). Next diff: the Send's verify time, read here. Absence shows as a
/// replayed send whose certificate expired since its recording verifying against the time of the replay.
fn connection_inputs() -> ConnectionInputs {
    fn since_epoch() -> std::time::Duration {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970")
    }
    ConnectionInputs {
        rng: Box::new(rand_core::UnwrapErr(getrandom::SysRng)),
        current_time: Box::new(|| since_epoch().as_secs()),
        verify_time: Time::from_milliseconds_since_unix_epoch(
            i64::try_from(since_epoch().as_millis()).expect("milliseconds since 1970 fit an i64"),
        ),
        network_time: None,
    }
}

/// Each cleartext send's Written once its request is all sent, and its answer once it ended.
fn answer_jobs(
    pool: &transport_client_socket_pool::Pool,
    jobs: &mut BTreeMap<u64, (url_request_http_job::UrlRequestHttpJob, bool)>,
    answer: &dyn Fn(FromProcess),
) {
    let mut ended = Vec::new();
    for (&id, (job, stated)) in jobs.iter_mut() {
        if !*stated && job.request_sent() {
            *stated = true;
            answer(FromProcess::Written { id });
        }
        if let Some(a) = job.take_answer(|| pool.take_refusal(id)) {
            ended.push((id, a));
        }
    }
    for (id, a) in ended {
        jobs.remove(&id);
        pool.take_refusal(id);
        answer(match a {
            Ok(reply) => FromProcess::Reply { id, reply },
            Err(error) => FromProcess::Error { id, error },
        });
    }
}
