//! The network process: the zone's only route to the network. It answers the zone's messages
//! (apiclient_net::protocol) on its sandbox channel until the channel ends. A send runs once its body has arrived
//! and is answered as it ends, on the process's own stack: url_loader.rs runs net_stack's URLRequestHttpJob over
//! its transport pool, HTTP/1.1 or, where TLS negotiates h2, HTTP/2. Each new connection is a socket the zone
//! connected and handed over (broker.rs). One thread reads the channel and hands each message to the stack's
//! thread, waking its wait; the stack's thread runs this OS's MessagePumpForIo (net_stack's base/message_loop),
//! whose waits take the pool's connections' watches and the stack's task runner's next due time.
//!
//!   apiclient-net-process [--sandbox-control exec | --sandbox-control lookup:<name> | --type=dns-sockets]
//!
//! `--type=dns-sockets` runs the DNS socket process in its place (dns_sockets.rs), under the same sandbox.
//! The zone starts it through host/sandbox (apiclient_net::NetProcess::spawn). `--sandbox-control exec` is the
//! sandbox's armed control: once sealed, the process attempts execve(2), which the allowlist kills with SIGSYS.
//! `--sandbox-control lookup:<name>` is the broker's: once sealed, the process opens a socket of its own and looks
//! up `<name>`, writes what each answered on its channel (`network_acts`), and ends.

mod broker;
mod connected;
#[cfg(target_os = "linux")]
mod dns_sockets;
mod request_check;
mod url_loader;
mod websocket;

use apiclient_net_stack::base::rand_util::OsRng;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_net::SendError;
use apiclient_net::protocol::{self, FromProcess, ToProcess};
use apiclient_net::web_socket::{FromSocket, ToSocket};
use apiclient_net_stack::base::message_loop::loop_clock::LoopClock;
use apiclient_net_stack::base::message_loop::message_pump::{
    DelayedRunTime, Delegate, NextWorkInfo,
};
use apiclient_net_stack::base::message_loop::{MessagePumpForIo, WorkScheduler};
use apiclient_net_stack::base::net_errors::{ERR_ABORTED, error_to_string};
use apiclient_net_stack::base::time::Time;
use apiclient_net_stack::cert::cert_verify_proc::InstanceParams;
use apiclient_net_stack::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use apiclient_net_stack::cert::crl_set::CrlSet;
use apiclient_net_stack::cert::ev_root_ca_metadata::EvRootCaMetadata;
use apiclient_net_stack::cert::internal::platform_trust_store::PlatformTrustStore;
use apiclient_net_stack::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
use apiclient_net_stack::cert::internal::trust_store_chrome::TrustStoreChrome;
use apiclient_net_stack::cert::multi_log_ct_verifier::MultiLogCtVerifier;
use apiclient_net_stack::cert::x509_util::parse_all_valid_certs;
use apiclient_net_stack::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;
use apiclient_net_stack::services::cert_verifier::cert_verifier_service_factory::{
    get_static_ct_log_list, update_ct_log_list,
};
use apiclient_net_stack::socket::ssl_client_socket_impl::{ConnectionInputs, SslClientContext};
use apiclient_net_stack::socket::transport_client_socket_pool::{Pool, PoolNotice};
use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::Platform;
use apiclient_net_stack::ssl::ssl_config::SslContextConfig;
use apiclient_sandbox::Channel;
use apiclient_sandbox::socket::Inbox;
use url_loader::{Send, UrlLoader};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let revision = option_env!("APICLIENT_REVISION").unwrap_or("unknown");
        println!("apiclient-net-process {revision}");
        return;
    }
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if args[1..] == ["--type=dns-sockets"] {
        dns_sockets::run(apiclient_sandbox::lockdown(
            apiclient_sandbox::Role::Network,
            &[],
        ));
        return;
    }
    let (control, lookup) = match &args[1..] {
        [] => (false, None),
        [k, v] if k == "--sandbox-control" && v == "exec" => (true, None),
        [k, v] if k == "--sandbox-control" && v.starts_with("lookup:") => (false, Some(&v[7..])),
        _ => panic!(
            "usage: apiclient-net-process [--sandbox-control exec | --sandbox-control lookup:<name>], and this \
             was started with {args:?}"
        ),
    };
    // The network role's sandbox (host/sandbox): its channel and its stderr; no file and no socket of its own.
    let mut locked = apiclient_sandbox::lockdown(apiclient_sandbox::Role::Network, &[]);
    let chan = Arc::new(locked.channel());
    if let Some(name) = lookup {
        network_acts(locked, &chan, name);
        return;
    }
    let (to_broker, connected) = mpsc::channel();
    let broker = broker::Broker::new(chan.clone(), connected);
    // The pump's wait set and wake are made before the seal (Linux's epoll set and eventfd, Windows' completion
    // port), so the sealed process only waits on them.
    let pump = MessagePumpForIo::new();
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
        serve(&chan, &broker, &messages, &pump);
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

/// The channel's reader: what the zone says of a connection handed to the broker, an answer with its socket, every other frame decoded
/// and handed to the stack's thread, and None once the zone closed its end. The zone is the trusted side, so a
/// frame that does not decode is a broken contract and fatal here.
fn read_channel(
    chan: &Channel,
    to_stack: &mpsc::Sender<Option<ToProcess>>,
    to_broker: mpsc::Sender<(u64, broker::Step)>,
    waker: &WorkScheduler,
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
        let step = match message {
            ToProcess::Resolved { job } => (job, broker::Step::Resolved),
            ToProcess::Connected { job, socket } => {
                let take = |bytes: Vec<u8>| inbox.borrow_mut().take(&bytes);
                let socket = socket.map(|handed| handed.map(take));
                (job, broker::Step::Connected(socket))
            }
            message => {
                to_stack
                    .send(Some(message))
                    .expect("the stack's thread takes messages until the channel ends");
                waker.schedule_work();
                continue;
            }
        };
        to_broker
            .send(step)
            .expect("the stack's thread takes connections until the channel ends");
        // The pool waits for its connections in the loop's wait.
        waker.schedule_work();
    }
    to_stack
        .send(None)
        .expect("the stack's thread takes the channel's end");
    waker.schedule_work();
}

/// The stack's loop: the zone's Configure sets the verifier's additional trust anchors, then the pump runs `Serve`
/// until the zone closed the channel.
fn serve(
    chan: &Arc<Channel>,
    broker: &broker::Broker,
    messages: &mpsc::Receiver<Option<ToProcess>>,
    pump: &Rc<MessagePumpForIo>,
) {
    let anchors = match messages.recv() {
        Ok(Some(ToProcess::Configure {
            additional_trust_anchors,
        })) => additional_trust_anchors,
        Ok(None) => return,
        Ok(Some(m)) => panic!("the zone's first message is Configure, and it sent {m:?}"),
        Err(_) => panic!("the channel's reader ended without handing over the channel's end"),
    };
    let instance_params = InstanceParams {
        additional_trust_anchors: parse_all_valid_certs(
            &anchors.into_iter().map(Arc::from).collect::<Vec<_>>(),
        ),
        ..Default::default()
    };
    let clock = LoopClock::new();
    let pool = Pool::new(
        pump.clone(),
        clock.task_runner.clone(),
        Rc::new(ssl_client_context(&instance_params)),
        Box::new(connection_inputs),
    );
    pump.run(&Serve {
        chan,
        broker,
        messages,
        pump,
        clock,
        pool,
        jobs: RefCell::default(),
        cancelled: RefCell::default(),
        sockets: RefCell::default(),
        bodies: RefCell::default(),
        zone_ended: Cell::new(false),
    });
}

/// The pump's delegate: each DoWork starts every message the reader handed over, runs every send as far as its
/// sockets allow, and answers every ended one.
struct Serve<'a> {
    chan: &'a Arc<Channel>,
    broker: &'a broker::Broker,
    messages: &'a mpsc::Receiver<Option<ToProcess>>,
    pump: &'a Rc<MessagePumpForIo>,
    clock: LoopClock,
    pool: Rc<Pool>,
    /// The sends in flight.
    jobs: RefCell<BTreeMap<u64, UrlLoader>>,
    /// The sends the zone gave up whose answer waits for the pool to be done with them.
    cancelled: RefCell<BTreeSet<u64>>,
    /// The WebSockets, from their Open to their end.
    sockets: RefCell<BTreeMap<u64, websocket::WebSocket>>,
    /// The sends whose body is still arriving, each with its body's bytes so far.
    bodies: RefCell<protocol::UploadBodies<Send>>,
    /// A write found the zone's end of the channel closed.
    zone_ended: Cell<bool>,
}

impl Serve<'_> {
    /// Writes `a` to the zone until a write finds the zone ended, after which the loop ends.
    fn answer(&self, a: FromProcess) {
        if !self.zone_ended.get() && !write_to_zone(self.chan, &a) {
            self.zone_ended.set(true);
        }
    }

    /// Starts every message the reader handed over; false once the zone closed the channel.
    fn start_messages(&self) -> bool {
        loop {
            let (id, send) = match self.messages.try_recv() {
                Ok(Some(ToProcess::Send {
                    id,
                    partition,
                    privacy_mode,
                    request,
                    body_length,
                    proxy,
                    supports_spdy,
                    streams,
                    spaces,
                })) => {
                    let send = Send {
                        partition,
                        privacy_mode,
                        request: request.with_body(None),
                        proxy,
                        supports_spdy,
                        streams,
                        spaces,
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
                Ok(Some(ToProcess::Connected { .. } | ToProcess::Resolved { .. })) => {
                    unreachable!("the reader hands what is of a connection to the broker")
                }
                Ok(Some(ToProcess::RestartWithAuth {
                    job,
                    proxy_authorization,
                })) => {
                    self.pool
                        .restart_with_auth(job, proxy_authorization.as_deref());
                    continue;
                }
                Ok(Some(ToProcess::ProxyAuthFailed { job, error })) => {
                    self.pool.proxy_auth_failed(job, error);
                    continue;
                }
                Ok(Some(ToProcess::CancelAuth { job })) => {
                    self.pool.cancel_auth(job);
                    continue;
                }
                Ok(Some(ToProcess::Cancel { id })) => {
                    // What came before it is done first: a send that has its connection by now is written, as one of Chrome's is.
                    self.run_connections();
                    // A send with no job was answered before the message came.
                    let job = self.jobs.borrow_mut().remove(&id);
                    if job.is_some_and(|job| !job.end()) {
                        self.cancelled.borrow_mut().insert(id);
                    }
                    continue;
                }
                Ok(Some(ToProcess::ClosesIdle)) => {
                    self.pool.close_idle_connections();
                    continue;
                }
                Ok(Some(ToProcess::GoesOn { id })) => {
                    // One that is not here ended before the message came.
                    if let Some(job) = self.jobs.borrow().get(&id) {
                        job.goes_on();
                    } else if let Some(socket) = self.sockets.borrow().get(&id) {
                        socket.reach().goes_on();
                    }
                    continue;
                }
                Ok(Some(ToProcess::Taken { id, bytes })) => {
                    if let Some(job) = self.jobs.borrow().get(&id) {
                        job.taken(usize::try_from(bytes).expect("no more was told"));
                    }
                    continue;
                }
                Ok(Some(ToProcess::Socket { id, message })) => {
                    self.socket_message(id, message);
                    continue;
                }
                Ok(Some(ToProcess::Configure { .. })) => {
                    panic!("the zone sends Configure once, first")
                }
                Ok(None) => return false,
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("the channel's reader ended without handing over the channel's end")
                }
            };
            if let Some(why) = request_check::refusal(&send.request) {
                self.answer(FromProcess::Error {
                    id,
                    error: SendError::Refused(why),
                });
                continue;
            }
            let job = UrlLoader::start(&self.pool, id, &send);
            self.jobs.borrow_mut().insert(id, job);
        }
    }

    /// The pool's connections: what the zone said of them by now, and then what the pool can serve.
    fn run_connections(&self) {
        while let Some((job, step)) = self.broker.take() {
            match step {
                broker::Step::Resolved => self.pool.on_resolved(job),
                broker::Step::Connected(socket) => self.pool.on_connected(job, socket),
            }
        }
        while self.pool.run() {}
    }

    fn socket_message(&self, id: u64, message: ToSocket) {
        let mut sockets = self.sockets.borrow_mut();
        match message {
            ToSocket::Open(open) => {
                if let Some(message) = request_check::header_refusal(&open.headers) {
                    self.answer(FromProcess::Socket {
                        id,
                        message: FromSocket::Failed { message },
                    });
                    return;
                }
                let socket =
                    websocket::WebSocket::start(&self.pool, &self.clock.task_runner, id, &open);
                sockets.insert(id, socket);
            }
            ToSocket::Drop => {
                if let Some(socket) = sockets.remove(&id) {
                    socket.cancel();
                }
            }
            // One that is not here ended before the message came.
            message => {
                if let Some(socket) = sockets.get_mut(&id) {
                    socket.on_message(message);
                }
            }
        }
    }

    /// Runs every WebSocket as far as it goes.
    fn run_sockets(&self) {
        self.sockets.borrow_mut().retain(|&id, socket| {
            if let Some(space) = socket.reach().take_asked() {
                self.answer(FromProcess::Reaches { id, space });
            }
            let ended = socket.run(&self.clock.task_runner, &mut |message| {
                self.answer(FromProcess::Socket { id, message });
            });
            if ended {
                self.pool.take_refusal(id);
            }
            !ended
        });
    }
}

impl Delegate for Serve<'_> {
    fn do_work(&self) -> NextWorkInfo {
        // The stack's due tasks, and its clock before all else: a timer that a message starts counts from now.
        self.clock.run_due_tasks(std::time::Instant::now());
        if !self.start_messages() {
            self.pump.quit();
            return NextWorkInfo {
                delayed_run_time: DelayedRunTime::Max,
                recent_now: std::time::Instant::now(),
            };
        }
        self.run_connections();
        // A send that ends gives its connection back, and a handshake that ends lets the next one to its host begin.
        loop {
            self.run_sockets();
            while let Some((job, send, cause)) = self.pool.next_connect() {
                self.broker.ask(job, send, cause);
            }
            answer_jobs(&self.pool, &mut self.jobs.borrow_mut(), &|a| self.answer(a));
            if !self.pool.run() {
                break;
            }
            while self.pool.run() {}
        }
        // The TLS connections' sessions and ends, which the zone keeps or drops.
        for notice in self.pool.take_notices() {
            self.answer(match notice {
                PoolNotice::Sessions {
                    connection,
                    sessions,
                } => FromProcess::Sessions {
                    connection,
                    sessions,
                },
                PoolNotice::Released { connection } => FromProcess::Released { connection },
                PoolNotice::ProxyAuthChallenge { job, send, head } => {
                    FromProcess::ProxyAuthChallenge { job, send, head }
                }
                PoolNotice::JobEnded { job } => FromProcess::JobEnded { job },
            });
        }
        self.cancelled.borrow_mut().retain(|&id| {
            if self.pool.holds(id) {
                return true;
            }
            self.pool.take_refusal(id);
            self.answer(FromProcess::Error {
                id,
                error: SendError::Network(error_to_string(ERR_ABORTED)),
            });
            false
        });
        if self.zone_ended.get() {
            self.pump.quit();
        }
        self.clock.next_work_info()
    }

    fn do_idle_work(&self) {}
}

/// Writes `a` on the channel and answers true, or false where the zone has ended: a zone that ended closed its
/// end of the channel, which is this process's end as the channel's end of input is, so the write's EPIPE is
/// that end and not a broken contract.
fn write_to_zone(chan: &Channel, a: &FromProcess) -> bool {
    let mut w = chan;
    match w.write_all(&a.encode()).and_then(|()| w.flush()) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => false,
        Err(e) => panic!("the zone's channel is writable: {e:?}"),
    }
}

/// The profile's SSLClientContext: Chrome's TLS settings, and CertVerifyProcBuiltin over the Chrome Root Store with
/// the built-in CRLSet, the static Certificate Transparency log list and `instance_params` (a test's root is its
/// additional trust anchor).
///
/// Named residual. Not covered: the roots a person added to the platform's store, which Chrome's
/// TrustStoreNSS reads beside the Chrome Root Store. Next diff: the platform trust anchors
/// (docs/net-stack-platform-trust-design.md). Absence shows as a TLS send to a server whose chain ends at a root
/// the person added to their system failing with ERR_CERT_AUTHORITY_INVALID.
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
        rng: Box::new(OsRng),
        current_time: Box::new(|| since_epoch().as_secs()),
        verify_time: Time::from_milliseconds_since_unix_epoch(
            i64::try_from(since_epoch().as_millis()).expect("milliseconds since 1970 fit an i64"),
        ),
        network_time: None,
    }
}

/// Tells the zone what came of each send, and lets go of those that nothing more comes of.
fn answer_jobs(pool: &Pool, jobs: &mut BTreeMap<u64, UrlLoader>, answer: &dyn Fn(FromProcess)) {
    let ended = jobs.extract_if(.., |&id, job| job.tell(pool, id, answer));
    ended.for_each(|(_, job)| {
        job.end();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A write after the zone closed its end answers false; one while it is open answers true.
    #[test]
    fn a_write_after_the_zone_ended_is_the_end() {
        let (process, zone) = apiclient_sandbox::channel();
        let released = FromProcess::Released { connection: 1 };
        assert!(write_to_zone(&process, &released));
        drop(zone);
        assert!(!write_to_zone(&process, &released));
    }
}
