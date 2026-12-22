//! net/dns/dns_server_iterator.{h,cc} at 159.0.8154.112: which nameserver a transaction's next attempt goes to. The
//! DoH and platform iterators are not ported (resolve_context.rs's residual).

use std::rc::{Rc, Weak};

use super::dns_session::DnsSession;
use super::resolve_context::ResolveContext;
use crate::base::time::TimeTicks;

/// ClassicDnsServerIterator: one query's servers, round robin from `starting_index`. A server under the failure
/// limit goes first, then the one whose last failure is oldest, each at most `max_times_returned` times. It ends
/// once its session is no longer the context's.
pub struct ClassicDnsServerIterator {
    times_returned: Vec<i32>,
    max_times_returned: i32,
    max_failures: i32,
    resolve_context: Weak<ResolveContext>,
    next_index: usize,
    session: Weak<DnsSession>,
}

impl ClassicDnsServerIterator {
    pub fn new(
        nameservers_size: usize,
        starting_index: usize,
        max_times_returned: i32,
        max_failures: i32,
        resolve_context: Weak<ResolveContext>,
        session: &Rc<DnsSession>,
    ) -> Self {
        assert!(
            starting_index < nameservers_size || nameservers_size == 0,
            "the iterator starts at server {starting_index} of {nameservers_size}"
        );
        Self {
            times_returned: vec![0; nameservers_size],
            max_times_returned,
            max_failures,
            resolve_context,
            next_index: starting_index,
            session: Rc::downgrade(session),
        }
    }

    /// The context, while it lives and its current session is this iterator's.
    fn current_context(&self) -> Option<Rc<ResolveContext>> {
        let resolve_context = self.resolve_context.upgrade()?;
        let session = self.session.upgrade()?;
        resolve_context
            .is_current_session(&session)
            .then_some(resolve_context)
    }

    /// GetNextAttemptIndex: the server of the next attempt, of which one is available.
    pub fn get_next_attempt_index(&mut self) -> usize {
        debug_assert!(self.attempt_available());
        let resolve_context = self
            .current_context()
            .expect("an available attempt has its context and session");
        let mut least_recently_failed: Option<(usize, TimeTicks)> = None;
        let previous_index = self.next_index;
        loop {
            let curr_index = self.next_index;
            self.next_index = (self.next_index + 1) % self.times_returned.len();
            if self.times_returned[curr_index] < self.max_times_returned {
                let (last_failure_count, last_failure) =
                    resolve_context.classic_server_failures(curr_index);
                if last_failure_count < self.max_failures {
                    self.times_returned[curr_index] += 1;
                    return curr_index;
                }
                if least_recently_failed.is_none_or(|(_, time)| last_failure < time) {
                    least_recently_failed = Some((curr_index, last_failure));
                }
            }
            if self.next_index == previous_index {
                break;
            }
        }
        // Every server left is at its failure limit.
        let (index, _) = least_recently_failed.expect("an available attempt has a server left");
        self.times_returned[index] += 1;
        index
    }

    /// AttemptAvailable: a server has attempts left, and the session is current.
    pub fn attempt_available(&self) -> bool {
        self.current_context().is_some()
            && self
                .times_returned
                .iter()
                .any(|&times| times < self.max_times_returned)
    }
}
