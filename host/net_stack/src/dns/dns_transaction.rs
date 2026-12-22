//! net/dns/dns_transaction.{h,cc} at 159.0.8154.112: a stub resolver's lookup of one name and type (RFC 1034 §5.3.1
//! Stub resolvers). It searches the configuration's suffixes, retries over its nameservers with overlapping
//! attempts, and moves to TCP for a truncated reply. The NetLog, the histograms and target networks, which only
//! Android has, are not ported.
//!
//! Named residual. Not covered: attempts over DoH and DoH's probe runner. Next diff: DnsHTTPAttempt, with
//! DnsOverHttpsConfig in the DnsConfig. Absence shows as no lookup going to a DoH server.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::dns_attempt::DnsAttempt;
use super::dns_names_util::dotted_name_to_network;
use super::dns_query::{DnsQuery, PaddingStrategy};
use super::dns_response::DnsResponse;
use super::dns_server_iterator::ClassicDnsServerIterator;
use super::dns_session::DnsSession;
use super::dns_tcp_attempt::DnsTcpAttempt;
use super::dns_udp_attempt::DnsUdpAttempt;
use super::resolve_context::ResolveContext;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::ip_address::IpAddress;
use crate::base::net_errors::*;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{TimeDelta, TimeTicks};
use crate::base::timer::OneShotTimer;
use crate::from_here;
use crate::socket::datagram_client_socket::BindType;

/// DnsTransaction::ResponseCallback: the result, and the response where one matched the query. The response's name
/// differs from the hostname's after a suffix search.
pub type ResponseCallback = Box<dyn FnOnce(NetError, Option<&DnsResponse>)>;

/// DnsTransactionFactory: makes the transactions of one session. Dropping it does not affect them.
pub struct DnsTransactionFactory {
    session: Rc<DnsSession>,
    task_runner: Rc<SingleThreadTaskRunner>,
}

impl DnsTransactionFactory {
    pub fn new(session: Rc<DnsSession>, task_runner: Rc<SingleThreadTaskRunner>) -> Self {
        Self {
            session,
            task_runner,
        }
    }

    /// CreateTransaction: a lookup of `hostname`, in dotted form and no IP literal, for `qtype` in class IN. A
    /// trailing dot exempts the name from the suffix search. With `fast_timeout` it ends when its last attempt's
    /// fallback period does, for a caller with another way to resolve.
    pub fn create_transaction(
        &self,
        hostname: &[u8],
        qtype: u16,
        resolve_context: Rc<ResolveContext>,
        fast_timeout: bool,
    ) -> DnsTransaction {
        DnsTransaction(TransactionState::new(
            self,
            hostname,
            qtype,
            resolve_context,
            fast_timeout,
        ))
    }
}

/// DnsTransaction. Dropping it cancels the lookup, and its callback does not run.
pub struct DnsTransaction(Rc<TransactionState>);

impl DnsTransaction {
    pub fn get_hostname(&self) -> &[u8] {
        &self.0.hostname
    }

    pub fn get_type(&self) -> u16 {
        self.0.qtype
    }

    /// Start: `callback` runs once, always in a later task.
    pub fn start(&self, callback: ResponseCallback) {
        self.0.start(callback);
    }
}

/// AttemptResult: a result, and the attempt it is of, if any.
struct AttemptResult {
    rv: NetError,
    attempt: Option<Rc<dyn DnsAttempt>>,
}

impl AttemptResult {
    fn new(rv: NetError, attempt: Rc<dyn DnsAttempt>) -> Self {
        Self {
            rv,
            attempt: Some(attempt),
        }
    }

    fn of_none(rv: NetError) -> Self {
        Self { rv, attempt: None }
    }

    fn server_index(&self) -> usize {
        self.attempt
            .as_ref()
            .expect("a server's result is an attempt's")
            .server_index()
    }
}

/// DnsTransactionImpl. The handle alone owns it; its sockets and its timer reach it weakly.
struct TransactionState {
    this: Weak<TransactionState>,
    session: Rc<DnsSession>,
    task_runner: Rc<SingleThreadTaskRunner>,
    hostname: Vec<u8>,
    qtype: u16,
    fast_timeout: bool,
    resolve_context: Rc<ResolveContext>,
    /// Taken by do_callback.
    callback: RefCell<Option<ResponseCallback>>,
    /// The fully-qualified names left to query, in wire form.
    qnames: RefCell<VecDeque<Vec<u8>>>,
    /// The attempts at the current name.
    attempts: RefCell<Vec<Rc<dyn DnsAttempt>>>,
    /// The current name was retried over TCP after a truncated reply, which allows no further attempt.
    had_tcp_retry: Cell<bool>,
    timer: OneShotTimer,
    start_time: Cell<TimeTicks>,
    dns_server_iterator: RefCell<Option<ClassicDnsServerIterator>>,
}

/// CountLabels: the labels of a name in wire form.
fn count_labels(name: &[u8]) -> i32 {
    let mut count = 0;
    let mut at = 0;
    while at < name.len() && name[at] != 0 {
        at += usize::from(name[at]) + 1;
        count += 1;
    }
    count
}

impl TransactionState {
    fn new(
        factory: &DnsTransactionFactory,
        hostname: &[u8],
        qtype: u16,
        resolve_context: Rc<ResolveContext>,
        fast_timeout: bool,
    ) -> Rc<Self> {
        debug_assert!(!hostname.is_empty());
        debug_assert!(
            IpAddress::from_ip_literal(hostname).is_none(),
            "a transaction looks up an IP literal"
        );
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            session: factory.session.clone(),
            task_runner: factory.task_runner.clone(),
            hostname: hostname.to_vec(),
            qtype,
            fast_timeout,
            resolve_context,
            callback: RefCell::new(None),
            qnames: RefCell::default(),
            attempts: RefCell::default(),
            had_tcp_retry: Cell::new(false),
            timer: OneShotTimer::new(&factory.task_runner),
            start_time: Cell::default(),
            dns_server_iterator: RefCell::new(None),
        })
    }

    fn start(&self, callback: ResponseCallback) {
        assert!(
            self.callback.replace(Some(callback)).is_none(),
            "a transaction starts once"
        );
        debug_assert!(self.attempts.borrow().is_empty());
        self.start_time.set(self.task_runner.now_ticks());
        let mut result = AttemptResult::of_none(self.prepare_search());
        if result.rv == OK {
            result = self.process_attempt_result(self.start_query());
        }
        if result.rv != ERR_IO_PENDING {
            // The other attempts are no longer needed, and could interfere with the posted result.
            self.clear_attempts(result.attempt.as_ref());
            let this = self.this.clone();
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(this) = this.upgrade() {
                        this.do_callback(result);
                    }
                }),
            );
        }
    }

    /// PrepareSearch: the names to query, from the hostname and the configuration's suffixes.
    fn prepare_search(&self) -> NetError {
        let config = self.session.config();
        let Some(labeled_qname) = dotted_name_to_network(&self.hostname, true) else {
            return ERR_INVALID_ARGUMENT;
        };
        let mut qnames = self.qnames.borrow_mut();
        if self.hostname.ends_with(b".") {
            // It's a fully-qualified name, no suffix search.
            qnames.push_back(labeled_qname);
            return OK;
        }
        let ndots = count_labels(&labeled_qname) - 1;
        if ndots > 0 && !config.append_to_multi_label_name {
            qnames.push_back(labeled_qname);
            return OK;
        }
        // Whether the hostname itself is on the list.
        let mut had_qname = false;
        if ndots >= config.ndots {
            qnames.push_back(labeled_qname.clone());
            had_qname = true;
        }
        for suffix in &config.search {
            let name = [&self.hostname[..], b".", suffix].concat();
            // Ignore invalid (too long) combinations.
            let Some(qname) = dotted_name_to_network(&name, true) else {
                continue;
            };
            if qname.len() == labeled_qname.len() {
                if had_qname {
                    continue;
                }
                had_qname = true;
            }
            qnames.push_back(qname);
        }
        if ndots > 0 && !had_qname {
            qnames.push_back(labeled_qname);
        }
        if qnames.is_empty() {
            ERR_DNS_SEARCH_EMPTY
        } else {
            OK
        }
    }

    fn do_callback(&self, result: AttemptResult) {
        debug_assert_ne!(result.rv, ERR_IO_PENDING);
        let Some(callback) = self.callback.take() else {
            return;
        };
        self.timer.stop();
        let response = result.attempt.as_ref().and_then(|a| a.get_response());
        assert!(
            result.rv != OK || response.is_some(),
            "a transaction succeeded without a response"
        );
        callback(result.rv, response.as_deref());
    }

    /// MakeClassicDnsAttempt: the next attempt at the current name, over TCP while the session's entropy is low.
    fn make_attempt(&self) -> AttemptResult {
        debug_assert!(self.more_attempts_allowed());
        let id = self.session.next_query_id();
        let attempt_number = self.attempts.borrow().len();
        let query = match self.attempts.borrow().first() {
            Some(first) => first.get_query().clone_with_new_id(id),
            None => {
                let qnames = self.qnames.borrow();
                let qname = qnames.front().expect("an attempt has a name to query");
                DnsQuery::new(id, qname, self.qtype, None, PaddingStrategy::None)
            }
        };
        let server_index = self
            .dns_server_iterator
            .borrow_mut()
            .as_mut()
            .expect("StartQuery made the iterator")
            .get_next_attempt_index();
        let low_entropy = self.session.udp_tracker().low_entropy();
        let result = if low_entropy {
            self.make_tcp_attempt(server_index, query)
        } else {
            self.make_udp_attempt(server_index, query)
        };
        if result.rv == ERR_IO_PENDING {
            let fallback_period = self.resolve_context.next_classic_fallback_period(
                server_index,
                attempt_number,
                &self.session,
            );
            self.start_timer(fallback_period, Self::on_fallback_period_expired);
        }
        result
    }

    fn make_udp_attempt(&self, server_index: usize, query: DnsQuery) -> AttemptResult {
        let socket = self
            .resolve_context
            .client_socket_factory()
            .create_datagram_client_socket(BindType::RandomBind);
        let attempt = DnsUdpAttempt::new(
            server_index,
            socket,
            self.session.config().nameservers[server_index].clone(),
            query,
            self.session.clone(),
        );
        self.start_attempt(attempt, true)
    }

    fn make_tcp_attempt(&self, server_index: usize, query: DnsQuery) -> AttemptResult {
        let server = self.session.config().nameservers[server_index].clone();
        let socket = self
            .resolve_context
            .client_socket_factory()
            .create_transport_client_socket(&[server]);
        self.start_attempt(DnsTcpAttempt::new(server_index, socket, query), false)
    }

    /// Keeps `attempt` and starts it; its round trip is the server's only where `record_rtt`.
    fn start_attempt(&self, attempt: Rc<dyn DnsAttempt>, record_rtt: bool) -> AttemptResult {
        self.attempts.borrow_mut().push(attempt.clone());
        let this = self.this.clone();
        let weak_attempt = Rc::downgrade(&attempt);
        let start = self.task_runner.now_ticks();
        let callback: CompletionOnceCallback = Box::new(move |rv| {
            if let (Some(this), Some(attempt)) = (this.upgrade(), weak_attempt.upgrade()) {
                this.on_attempt_complete(attempt, record_rtt, start, rv);
            }
        });
        let rv = attempt.start(callback);
        AttemptResult::new(rv, attempt)
    }

    /// RetryUdpAttemptAsTcp: one TCP retry per query, after a truncated reply. Its ID is new, since RFC 5452 §9.2
    /// Extending the Q-ID Space by Using Ports and Addresses asks an unpredictable one of every query.
    fn retry_udp_attempt_as_tcp(&self, previous_attempt: &Rc<dyn DnsAttempt>) -> AttemptResult {
        debug_assert!(!self.had_tcp_retry.get());
        self.had_tcp_retry.set(true);
        let query = previous_attempt
            .get_query()
            .clone_with_new_id(self.session.next_query_id());
        // Cancel the attempts without a response, which would likely need TCP too.
        self.clear_attempts(None);
        let result = self.make_tcp_attempt(previous_attempt.server_index(), query);
        if result.rv == ERR_IO_PENDING {
            // On TCP upgrade, use 2x the upgraded fallback period.
            let fallback_period = self.timer.get_current_delay() * 2;
            self.start_timer(fallback_period, Self::on_fallback_period_expired);
        }
        result
    }

    /// StartQuery: the first attempt at the current name.
    fn start_query(&self) -> AttemptResult {
        self.attempts.borrow_mut().clear();
        self.had_tcp_retry.set(false);
        let iterator = self
            .resolve_context
            .get_classic_dns_iterator(self.session.config(), &self.session);
        let attempt_available = iterator.attempt_available();
        self.dns_server_iterator.replace(Some(iterator));
        if !attempt_available {
            return AttemptResult::of_none(ERR_BLOCKED_BY_CLIENT);
        }
        self.make_attempt()
    }

    fn on_attempt_complete(
        &self,
        attempt: Rc<dyn DnsAttempt>,
        record_rtt: bool,
        start: TimeTicks,
        rv: NetError,
    ) {
        if record_rtt && attempt.get_response().is_some() {
            self.resolve_context.record_rtt(
                attempt.server_index(),
                self.task_runner.now_ticks() - start,
                &self.session,
            );
        }
        self.process_and_maybe_do_callback(AttemptResult::new(rv, attempt));
    }

    /// Processes `result` unless the callback already ran, and runs it with a terminal one.
    fn process_and_maybe_do_callback(&self, result: AttemptResult) {
        if self.callback.borrow().is_none() {
            return;
        }
        let result = self.process_attempt_result(result);
        if result.rv != ERR_IO_PENDING {
            self.do_callback(result);
        }
    }

    fn more_attempts_allowed(&self) -> bool {
        !self.had_tcp_retry.get()
            && self
                .dns_server_iterator
                .borrow()
                .as_ref()
                .is_some_and(ClassicDnsServerIterator::attempt_available)
    }

    /// Whether `result` is of the attempt made last.
    fn is_last_attempt(&self, result: &AttemptResult) -> bool {
        let attempts = self.attempts.borrow();
        match (&result.attempt, attempts.last()) {
            (Some(attempt), Some(last)) => Rc::ptr_eq(attempt, last),
            _ => false,
        }
    }

    /// ProcessAttemptResult: acts on an attempt's result until a terminal one is reached or an attempt is pending.
    fn process_attempt_result(&self, mut result: AttemptResult) -> AttemptResult {
        while result.rv != ERR_IO_PENDING {
            match result.rv {
                OK => {
                    self.resolve_context
                        .record_server_success(result.server_index(), &self.session);
                    return result;
                }
                ERR_NAME_NOT_RESOLVED => {
                    self.resolve_context
                        .record_server_success(result.server_index(), &self.session);
                    // Try the next suffix. Two attempts running at once can both end here, so the list may already
                    // be empty.
                    self.qnames.borrow_mut().pop_front();
                    if self.qnames.borrow().is_empty() {
                        return result;
                    }
                    result = self.start_query();
                }
                ERR_DNS_TIMED_OUT => {
                    self.timer.stop();
                    if result.attempt.is_some() {
                        debug_assert!(self.is_last_attempt(&result));
                        self.record_server_failure(&result);
                    }
                    if self.more_attempts_allowed() {
                        result = self.make_attempt();
                        continue;
                    }
                    if !self.fast_timeout && self.any_attempt_pending() {
                        self.start_timeout_timer();
                        return AttemptResult::of_none(ERR_IO_PENDING);
                    }
                    return result;
                }
                ERR_DNS_SERVER_REQUIRES_TCP => {
                    let previous = result.attempt.expect("a truncated reply is an attempt's");
                    result = self.retry_udp_attempt_as_tcp(&previous);
                }
                ERR_INVALID_ARGUMENT | ERR_BLOCKED_BY_CLIENT => return result,
                // Server failure.
                _ => {
                    debug_assert!(result.attempt.is_some());
                    // An earlier attempt's failure was recorded when its fallback period ended, and a later one is
                    // waited for.
                    if self.is_last_attempt(&result) {
                        self.timer.stop();
                        self.record_server_failure(&result);
                        if self.more_attempts_allowed() {
                            result = self.make_attempt();
                            continue;
                        }
                        if self.fast_timeout {
                            return result;
                        }
                        // No more attempts can be made, but there may be other attempts still pending.
                        self.start_timeout_timer();
                    }
                    if self.any_attempt_pending() {
                        debug_assert!(self.timer.is_running());
                        return AttemptResult::of_none(ERR_IO_PENDING);
                    }
                    return result;
                }
            }
        }
        result
    }

    fn record_server_failure(&self, result: &AttemptResult) {
        self.resolve_context
            .record_server_failure(result.server_index(), result.rv, &self.session);
    }

    /// ClearAttempts: cancels every pending attempt but `leave_attempt`.
    fn clear_attempts(&self, leave_attempt: Option<&Rc<dyn DnsAttempt>>) {
        self.attempts.borrow_mut().retain(|attempt| {
            !attempt.is_pending() || leave_attempt.is_some_and(|leave| Rc::ptr_eq(leave, attempt))
        });
    }

    fn any_attempt_pending(&self) -> bool {
        self.attempts.borrow().iter().any(|a| a.is_pending())
    }

    fn start_timer(&self, delay: TimeDelta, task: fn(&Self)) {
        let this = self.this.clone();
        self.timer.start(
            from_here!(),
            delay,
            Box::new(move || {
                if let Some(this) = this.upgrade() {
                    task(&this);
                }
            }),
        );
    }

    fn on_fallback_period_expired(&self) {
        let last = self.attempts.borrow().last().cloned();
        let last = last.expect("a fallback period is an attempt's");
        self.process_and_maybe_do_callback(AttemptResult::new(ERR_DNS_TIMED_OUT, last));
    }

    /// StartTimeoutTimer: the transaction's own timeout, counted from its start.
    fn start_timeout_timer(&self) {
        debug_assert!(!self.fast_timeout);
        debug_assert!(!self.timer.is_running());
        let elapsed = self.task_runner.now_ticks() - self.start_time.get();
        let timeout = self
            .resolve_context
            .classic_transaction_timeout(&self.session);
        self.start_timer(timeout - elapsed, Self::on_timeout);
    }

    fn on_timeout(&self) {
        self.do_callback(AttemptResult::of_none(ERR_DNS_TIMED_OUT));
    }
}
