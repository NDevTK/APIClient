//! Chromium net/http/broken_alternative_services.cc at 159.0.8154.112: the alternative services marked broken,
//! each until a delay that doubles with every mark, and those marked broken since they last worked. Intended
//! solely for use by HttpServerProperties, which is its delegate.
//!
//! The state is a value a world forks: `fork` copies it onto another world's task runner, whose clock then runs
//! the copy's expirations, so a forced world's marks stay in its copy and the observed world's in the zone's.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::{Rc, Weak};

use crate::base::features;
use crate::base::lru_cache::LruCache;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{TimeDelta, TimeTicks};
use crate::base::timer::OneShotTimer;
use crate::http::alternative_service::AlternativeService;

/// kDefaultBrokenAlternativeProtocolDelay: the delay used when exponential_backoff_on_initial_delay is false,
/// and the most the initial delay may be.
const DEFAULT_BROKEN_ALTERNATIVE_PROTOCOL_DELAY: TimeDelta = TimeDelta::from_seconds(300);
/// kBrokenDelayMaxShift: the shift that limits the shortest delay, 1s, to about 2 days.
const BROKEN_DELAY_MAX_SHIFT: i32 = 18;
/// kMinBrokenAlternativeProtocolDelay.
const MIN_BROKEN_ALTERNATIVE_PROTOCOL_DELAY: TimeDelta = TimeDelta::from_seconds(1);

/// ComputeBrokenAlternativeServiceExpirationDelay: base 2 backoff on the number of earlier marks.
fn compute_broken_alternative_service_expiration_delay(
    broken_count: i32,
    initial_delay: TimeDelta,
    max_delay: TimeDelta,
    exponential_backoff_on_initial_delay: bool,
) -> TimeDelta {
    debug_assert!(broken_count >= 0, "a broken count of {broken_count}");
    let initial_delay = initial_delay.clamp(
        MIN_BROKEN_ALTERNATIVE_PROTOCOL_DELAY,
        DEFAULT_BROKEN_ALTERNATIVE_PROTOCOL_DELAY,
    );
    if broken_count == 0 {
        return initial_delay;
    }
    let broken_count = broken_count.min(BROKEN_DELAY_MAX_SHIFT);
    let delay = if exponential_backoff_on_initial_delay
        || features::initial_delay_for_broken_alternative_service_enabled()
    {
        initial_delay * (1 << broken_count)
    } else {
        DEFAULT_BROKEN_ALTERNATIVE_PROTOCOL_DELAY * (1 << (broken_count - 1))
    };
    delay.min(max_delay)
}

/// BrokenAlternativeService: an alternative service and the context it is known to be broken in, which keeps
/// one NetworkAnonymizationKey's failures from being read under another. Its order is the tuple's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrokenAlternativeService {
    pub alternative_service: AlternativeService,
    pub network_anonymization_key: NetworkAnonymizationKey,
}

impl BrokenAlternativeService {
    /// The key is the empty one unless `use_network_anonymization_key`.
    pub fn new(
        alternative_service: AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
        use_network_anonymization_key: bool,
    ) -> Self {
        Self {
            alternative_service,
            network_anonymization_key: if use_network_anonymization_key {
                network_anonymization_key.clone()
            } else {
                NetworkAnonymizationKey::default()
            },
        }
    }
}

/// BrokenAlternativeServiceList: broken alternative services and when their brokenness expires.
pub type BrokenAlternativeServiceList = Vec<(BrokenAlternativeService, TimeTicks)>;

/// RecentlyBrokenAlternativeServices: how many times each was marked broken.
pub type RecentlyBrokenAlternativeServices = LruCache<BrokenAlternativeService, i32>;

/// BrokenAlternativeServices::Delegate: told when a broken alternative service's expiration time is reached.
pub trait Delegate {
    fn on_expire_broken_alternative_service(
        &self,
        expired_alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    );
}

/// Where an entry stands in broken_alternative_service_list_: its expiration, then its place among entries
/// expiring together, which is the list's insertion order (a splice at the front takes places below every
/// existing one).
type ListPosition = (TimeTicks, i64);

#[derive(Clone)]
struct Lists {
    /// broken_alternative_service_list_, sorted by expiration.
    list: BTreeMap<ListPosition, BrokenAlternativeService>,
    /// broken_alternative_service_map_: each listed service's position.
    map: BTreeMap<BrokenAlternativeService, ListPosition>,
    /// The next place at the list's back, and the lowest place a splice at its front has taken.
    next_back_place: i64,
    front_place: i64,
    /// broken_alternative_services_on_default_network_.
    on_default_network: BTreeSet<BrokenAlternativeService>,
    recently_broken_alternative_services: RecentlyBrokenAlternativeServices,
    initial_delay: TimeDelta,
    max_delay: TimeDelta,
    exponential_backoff_on_initial_delay: bool,
}

struct State {
    lists: Lists,
    delegate: Weak<dyn Delegate>,
    task_runner: Rc<SingleThreadTaskRunner>,
    expiration_timer: OneShotTimer,
    /// The expiration task's way back to this state (weak_ptr_factory_).
    weak_self: Weak<RefCell<State>>,
}

pub struct BrokenAlternativeServices {
    state: Rc<RefCell<State>>,
}

impl BrokenAlternativeServices {
    /// `delegate` is told of each expiry; `task_runner`'s clock stamps expirations and runs them.
    pub fn new(
        max_recently_broken_alternative_service_entries: usize,
        delegate: Weak<dyn Delegate>,
        task_runner: &Rc<SingleThreadTaskRunner>,
    ) -> Self {
        let lists = Lists {
            list: BTreeMap::new(),
            map: BTreeMap::new(),
            next_back_place: 0,
            front_place: 0,
            on_default_network: BTreeSet::new(),
            recently_broken_alternative_services: LruCache::new(
                max_recently_broken_alternative_service_entries,
            ),
            initial_delay: features::initial_delay_for_broken_alternative_service_param(),
            max_delay: features::max_delay_for_broken_alternative_service_param(),
            exponential_backoff_on_initial_delay: true,
        };
        Self::with_lists(lists, delegate, task_runner)
    }

    fn with_lists(
        lists: Lists,
        delegate: Weak<dyn Delegate>,
        task_runner: &Rc<SingleThreadTaskRunner>,
    ) -> Self {
        debug_assert!(
            delegate.upgrade().is_some(),
            "the delegate outlives its BrokenAlternativeServices"
        );
        let state = Rc::new_cyclic(|weak_self| {
            RefCell::new(State {
                lists,
                delegate,
                task_runner: task_runner.clone(),
                expiration_timer: OneShotTimer::new(task_runner),
                weak_self: weak_self.clone(),
            })
        });
        Self { state }
    }

    /// A copy of this state for another world: its marks, counts, delay parameters and pending expirations,
    /// the expirations then run on `task_runner` and are told to `delegate`. Neither copy's later writes reach
    /// the other.
    pub fn fork(
        &self,
        delegate: Weak<dyn Delegate>,
        task_runner: &Rc<SingleThreadTaskRunner>,
    ) -> Self {
        let lists = self.state.borrow().lists.clone();
        let fork = Self::with_lists(lists, delegate, task_runner);
        {
            let mut state = fork.state.borrow_mut();
            if !state.lists.list.is_empty() {
                state.schedule_broken_alternate_protocol_mappings_expiration();
            }
        }
        fork
    }

    /// Clear: no service is broken or recently broken.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.expiration_timer.stop();
        let lists = &mut state.lists;
        lists.list.clear();
        lists.map.clear();
        lists.recently_broken_alternative_services.clear();
    }

    /// MarkBrokenUntilDefaultNetworkChanges: broken until the backoff delay, then recently broken, and working
    /// at once when the default network changes.
    pub fn mark_broken_until_default_network_changes(
        &self,
        broken_alternative_service: &BrokenAlternativeService,
    ) {
        debug_assert_valid(broken_alternative_service);
        let mut state = self.state.borrow_mut();
        state
            .lists
            .on_default_network
            .insert(broken_alternative_service.clone());
        state.mark_broken_impl(broken_alternative_service);
    }

    /// MarkBroken: broken until the backoff delay, then recently broken; a default network change leaves it.
    pub fn mark_broken(&self, broken_alternative_service: &BrokenAlternativeService) {
        let mut state = self.state.borrow_mut();
        state
            .lists
            .on_default_network
            .remove(broken_alternative_service);
        state.mark_broken_impl(broken_alternative_service);
    }

    /// MarkRecentlyBroken: recently broken until confirmed.
    pub fn mark_recently_broken(&self, broken_alternative_service: &BrokenAlternativeService) {
        debug_assert!(
            broken_alternative_service
                .alternative_service
                .protocol
                .is_some(),
            "a broken alternative service has a known protocol"
        );
        let mut state = self.state.borrow_mut();
        let recently = &mut state.lists.recently_broken_alternative_services;
        if recently.get(broken_alternative_service).is_none() {
            recently.put(broken_alternative_service.clone(), 1);
        }
    }

    /// IsBroken.
    pub fn is_broken(&self, broken_alternative_service: &BrokenAlternativeService) -> bool {
        self.brokenness_expiration(broken_alternative_service)
            .is_some()
    }

    /// IsBroken with its out-parameter: when the brokenness expires, for a broken service.
    pub fn brokenness_expiration(
        &self,
        broken_alternative_service: &BrokenAlternativeService,
    ) -> Option<TimeTicks> {
        debug_assert_has_host(broken_alternative_service);
        let state = self.state.borrow();
        let &(expiration, _) = state.lists.map.get(broken_alternative_service)?;
        Some(expiration)
    }

    /// WasRecentlyBroken: marked broken or recently broken and not confirmed since, even once the brokenness
    /// expired.
    pub fn was_recently_broken(
        &self,
        broken_alternative_service: &BrokenAlternativeService,
    ) -> bool {
        debug_assert_has_host(broken_alternative_service);
        let mut state = self.state.borrow_mut();
        let lists = &mut state.lists;
        lists
            .recently_broken_alternative_services
            .get(broken_alternative_service)
            .is_some()
            || lists.map.contains_key(broken_alternative_service)
    }

    /// Confirm: the service works.
    pub fn confirm(&self, broken_alternative_service: &BrokenAlternativeService) {
        self.state
            .borrow_mut()
            .lists
            .confirm(broken_alternative_service);
    }

    /// OnDefaultNetworkChanged: every service marked broken until the default network changes works; true when
    /// there was one.
    pub fn on_default_network_changed(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let lists = &mut state.lists;
        let changed = !lists.on_default_network.is_empty();
        while let Some(first) = lists.on_default_network.first().cloned() {
            lists.confirm(&first);
        }
        changed
    }

    /// SetBrokenAndRecentlyBrokenAlternativeServices: adds the given broken and recently broken services, a
    /// given expiration or broken count overwriting the stored one.
    pub fn set_broken_and_recently_broken_alternative_services(
        &self,
        broken_alternative_service_list: BrokenAlternativeServiceList,
        mut recently_broken_alternative_services: RecentlyBrokenAlternativeServices,
    ) {
        let mut state = self.state.borrow_mut();
        let lists = &mut state.lists;
        let next_expiration = lists.list.first_key_value().map(|(&(e, _), _)| e);

        // The given counts replace the stored ones; each stored service they lack is added back, from the least
        // recent, so it is ahead of them in the recency order.
        lists
            .recently_broken_alternative_services
            .swap(&mut recently_broken_alternative_services);
        for (service, broken_count) in recently_broken_alternative_services.iter().rev() {
            let recently = &mut lists.recently_broken_alternative_services;
            if recently.get(service).is_none() {
                recently.put(service.clone(), *broken_count);
            }
        }

        // The given list goes in front of the stored one, so among services expiring together it comes first; a
        // service listed twice keeps its last entry.
        let added =
            i64::try_from(broken_alternative_service_list.len()).expect("a list fits in memory");
        let first_place = lists.front_place - added;
        lists.front_place = first_place;
        for (place, (service, expiration)) in (first_place..).zip(broken_alternative_service_list) {
            if let Some(existing) = lists.map.insert(service.clone(), (expiration, place)) {
                lists
                    .list
                    .remove(&existing)
                    .expect("a mapped service is listed");
            }
            lists.list.insert((expiration, place), service.clone());
            let recently = &mut lists.recently_broken_alternative_services;
            if recently.peek(&service).is_none() {
                recently.put(service, 1);
            }
        }

        let new_next_expiration = lists.list.first_key_value().map(|(&(e, _), _)| e);
        if new_next_expiration != next_expiration {
            state.schedule_broken_alternate_protocol_mappings_expiration();
        }
    }

    /// SetDelayParams: the initial delay and the backoff's base, each where given, unless
    /// kInitialDelayForBrokenAlternativeService is enabled.
    pub fn set_delay_params(
        &self,
        initial_delay: Option<TimeDelta>,
        exponential_backoff_on_initial_delay: Option<bool>,
    ) {
        if features::initial_delay_for_broken_alternative_service_enabled() {
            return;
        }
        let mut state = self.state.borrow_mut();
        let lists = &mut state.lists;
        if let Some(initial_delay) = initial_delay {
            lists.initial_delay = initial_delay;
        }
        if let Some(exponential) = exponential_backoff_on_initial_delay {
            lists.exponential_backoff_on_initial_delay = exponential;
        }
    }

    /// broken_alternative_service_list: the broken services, sorted by expiration.
    pub fn broken_alternative_service_list(&self) -> BrokenAlternativeServiceList {
        let state = self.state.borrow();
        state
            .lists
            .list
            .iter()
            .map(|(&(expiration, _), service)| (service.clone(), expiration))
            .collect()
    }

    /// recently_broken_alternative_services: each service and its broken count, the most recent first.
    pub fn recently_broken_alternative_services(&self) -> Vec<(BrokenAlternativeService, i32)> {
        let state = self.state.borrow();
        state
            .lists
            .recently_broken_alternative_services
            .iter()
            .map(|(service, count)| (service.clone(), *count))
            .collect()
    }
}

#[cfg(test)]
impl BrokenAlternativeServices {
    /// HttpServerPropertiesPeer::AddBrokenAlternativeServiceWithExpirationTime: lists the service as broken
    /// until `when` and counts one more mark, scheduling nothing.
    pub(crate) fn add_broken_alternative_service_with_expiration_time(
        &self,
        broken_alternative_service: &BrokenAlternativeService,
        when: TimeTicks,
    ) {
        let mut state = self.state.borrow_mut();
        let lists = &mut state.lists;
        lists.add_to_broken_list_and_map(broken_alternative_service, when);
        let recently = &mut lists.recently_broken_alternative_services;
        match recently.get(broken_alternative_service) {
            Some(count) => *count += 1,
            None => {
                recently.put(broken_alternative_service.clone(), 1);
            }
        }
    }

    /// HttpServerPropertiesPeer::ExpireBrokenAlternateProtocolMappings.
    pub(crate) fn expire_broken_alternate_protocol_mappings(&self) {
        self.state
            .borrow_mut()
            .expire_broken_alternate_protocol_mappings();
    }
}

/// The empty host means the origin's host, which callers substitute before asking.
fn debug_assert_has_host(broken_alternative_service: &BrokenAlternativeService) {
    debug_assert!(
        !broken_alternative_service
            .alternative_service
            .host
            .is_empty(),
        "{:?} has the origin's host substituted",
        broken_alternative_service.alternative_service
    );
}

fn debug_assert_valid(broken_alternative_service: &BrokenAlternativeService) {
    debug_assert_has_host(broken_alternative_service);
    debug_assert!(
        broken_alternative_service
            .alternative_service
            .protocol
            .is_some(),
        "a broken alternative service has a known protocol"
    );
}

impl Lists {
    /// Confirm: off the broken list, the recently broken services and the default network's set.
    fn confirm(&mut self, broken_alternative_service: &BrokenAlternativeService) {
        debug_assert!(
            broken_alternative_service
                .alternative_service
                .protocol
                .is_some(),
            "a broken alternative service has a known protocol"
        );
        if let Some(position) = self.map.remove(broken_alternative_service) {
            self.list
                .remove(&position)
                .expect("a mapped service is listed");
        }
        self.recently_broken_alternative_services
            .erase(broken_alternative_service);
        self.on_default_network.remove(broken_alternative_service);
    }

    /// AddToBrokenListAndMap: lists the service after every entry expiring no later than `expiration`; None,
    /// listing nothing, when it is already listed, else its position.
    fn add_to_broken_list_and_map(
        &mut self,
        broken_alternative_service: &BrokenAlternativeService,
        expiration: TimeTicks,
    ) -> Option<ListPosition> {
        if self.map.contains_key(broken_alternative_service) {
            return None;
        }
        let position = (expiration, self.next_back_place);
        self.next_back_place += 1;
        self.list
            .insert(position, broken_alternative_service.clone());
        self.map
            .insert(broken_alternative_service.clone(), position);
        Some(position)
    }
}

impl State {
    /// MarkBrokenImpl: counts the mark and lists the service until now plus the backoff delay of its earlier
    /// marks, scheduling the expiration when it is the next to expire. A listed service keeps its expiration.
    fn mark_broken_impl(&mut self, broken_alternative_service: &BrokenAlternativeService) {
        debug_assert_valid(broken_alternative_service);
        let lists = &mut self.lists;
        let broken_count = match lists
            .recently_broken_alternative_services
            .get(broken_alternative_service)
        {
            None => {
                lists
                    .recently_broken_alternative_services
                    .put(broken_alternative_service.clone(), 1);
                0
            }
            Some(count) => {
                let earlier = *count;
                *count += 1;
                earlier
            }
        };
        let expiration = self.task_runner.now_ticks()
            + compute_broken_alternative_service_expiration_delay(
                broken_count,
                lists.initial_delay,
                lists.max_delay,
                lists.exponential_backoff_on_initial_delay,
            );
        let Some(position) =
            lists.add_to_broken_list_and_map(broken_alternative_service, expiration)
        else {
            return;
        };
        if lists.list.first_key_value().map(|(p, _)| *p) == Some(position) {
            self.schedule_broken_alternate_protocol_mappings_expiration();
        }
    }

    /// ExpireBrokenAlternateProtocolMappings: tells the delegate of, and unlists, every service whose brokenness
    /// has expired, then schedules the next expiration.
    fn expire_broken_alternate_protocol_mappings(&mut self) {
        let now = self.task_runner.now_ticks();
        let delegate = self
            .delegate
            .upgrade()
            .expect("the delegate outlives its BrokenAlternativeServices");
        while let Some(entry) = self.lists.list.first_entry() {
            if now < entry.key().0 {
                break;
            }
            let service = entry.remove();
            delegate.on_expire_broken_alternative_service(
                &service.alternative_service,
                &service.network_anonymization_key,
            );
            self.lists
                .map
                .remove(&service)
                .expect("a listed service is mapped");
        }
        if !self.lists.list.is_empty() {
            self.schedule_broken_alternate_protocol_mappings_expiration();
        }
    }

    /// ScheduleBrokenAlternateProtocolMappingsExpiration: the expiration task for the list's first entry, due
    /// at once if that time has passed.
    fn schedule_broken_alternate_protocol_mappings_expiration(&mut self) {
        let (&(next_expiration, _), _) = self
            .lists
            .list
            .first_key_value()
            .expect("an expiration is scheduled for a listed service");
        let now = self.task_runner.now_ticks();
        let delay = if next_expiration > now {
            next_expiration - now
        } else {
            TimeDelta::default()
        };
        self.expiration_timer.stop();
        let weak_self = self.weak_self.clone();
        self.expiration_timer.start(
            crate::from_here!(),
            delay,
            Box::new(move || {
                if let Some(state) = weak_self.upgrade() {
                    state
                        .borrow_mut()
                        .expire_broken_alternate_protocol_mappings();
                }
            }),
        );
    }
}
