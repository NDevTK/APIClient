//! net/dns/dns_session.{h,cc} at 159.0.8154.112: what the transactions of one DnsConfig share. A new configuration
//! makes a new session, and a running transaction keeps the one it started with. A session's address is its
//! identity for ResolveContext's per-session data, so it lives in an Rc. The NetLog is not ported.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use super::dns_config::DnsConfig;
use super::dns_udp_tracker::DnsUdpTracker;
use crate::base::time::TickClock;

/// RandIntCallback (net/base/rand_callback.h): a random integer in [min, max].
pub type RandIntCallback = Rc<dyn Fn(i32, i32) -> i32>;

/// DnsSession.
pub struct DnsSession {
    config: DnsConfig,
    udp_tracker: RefCell<DnsUdpTracker>,
    rand_int_callback: RandIntCallback,
}

impl DnsSession {
    /// The session of `config`, whose query IDs `rand_int_callback` draws.
    pub fn new(
        config: DnsConfig,
        rand_int_callback: RandIntCallback,
        tick_clock: Rc<dyn TickClock>,
    ) -> Rc<Self> {
        Rc::new(Self {
            config,
            udp_tracker: RefCell::new(DnsUdpTracker::new(tick_clock)),
            rand_int_callback,
        })
    }

    pub fn config(&self) -> &DnsConfig {
        &self.config
    }

    pub fn udp_tracker(&self) -> Ref<'_, DnsUdpTracker> {
        self.udp_tracker.borrow()
    }

    pub fn udp_tracker_mut(&self) -> RefMut<'_, DnsUdpTracker> {
        self.udp_tracker.borrow_mut()
    }

    /// NextQueryId: the next random query ID.
    pub fn next_query_id(&self) -> u16 {
        let id = (self.rand_int_callback)(0, i32::from(u16::MAX));
        u16::try_from(id).expect("RandIntCallback answers within its bounds")
    }
}
