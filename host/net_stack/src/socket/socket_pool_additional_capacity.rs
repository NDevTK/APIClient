//! Chromium net/socket/socket_pool_additional_capacity.cc at 159.0.8154.112: how many sockets a pool has beyond its soft cap, drawn anew
//! at each allocation and release, so that no page counts another's sockets by the moment at which its own wait. Its feature
//! kTcpSocketPoolLimitRandomization is on by default, with the parameters here.

/// features::kTcpSocketPoolLimitRandomization's Base, Minimum and Noise.
const K_BASE: f64 = 0.000_001;
const K_MINIMUM: f64 = 0.01;
const K_NOISE: f64 = 0.2;

/// SocketPoolExpandability: whether a pool may make another socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketPoolExpandability {
    Uncapped,
    Capped,
}

use SocketPoolExpandability::{Capped, Uncapped};

/// The pool's soft cap, which is its additional capacity as well (ClientSocketPool's constructor).
#[derive(Clone, Copy, Debug)]
pub struct SocketPoolAdditionalCapacity {
    soft_cap: usize,
}

impl SocketPoolAdditionalCapacity {
    pub fn new(soft_cap: usize) -> Self {
        assert!(
            (1..=256).contains(&soft_cap),
            "a pool has a cap of 1 to 256 sockets"
        );
        Self { soft_cap }
    }

    /// NextExpandabilityBeforeAllocation. `random`: a number of [0, 1) at each call.
    pub fn before_allocation(
        self,
        now: SocketPoolExpandability,
        in_use: usize,
        random: &mut dyn FnMut() -> f64,
    ) -> SocketPoolExpandability {
        if let Some(common) = self.common(in_use) {
            return common;
        }
        // Capacity that is in use does not come free by an allocation.
        if now == Capped || self.transitions(2 * self.soft_cap - in_use, random) {
            Capped
        } else {
            Uncapped
        }
    }

    /// NextExpandabilityAfterRelease.
    pub fn after_release(
        self,
        now: SocketPoolExpandability,
        in_use: usize,
        random: &mut dyn FnMut() -> f64,
    ) -> SocketPoolExpandability {
        if let Some(common) = self.common(in_use) {
            return common;
        }
        if now == Uncapped || self.transitions(in_use - self.soft_cap, random) {
            Uncapped
        } else {
            Capped
        }
    }

    /// NextExpandabilityCommonImpl.
    fn common(self, in_use: usize) -> Option<SocketPoolExpandability> {
        if in_use < self.soft_cap {
            Some(Uncapped)
        } else {
            (in_use >= 2 * self.soft_cap).then_some(Capped)
        }
    }

    /// ShouldTransitionExpandability.
    fn transitions(self, actions_taken: usize, random: &mut dyn FnMut() -> f64) -> bool {
        assert!(
            actions_taken <= self.soft_cap,
            "{actions_taken} of {} sockets",
            self.soft_cap
        );
        let used = actions_taken as f64 / self.soft_cap as f64;
        let noise = K_NOISE * random();
        let noise = if random() < 0.5 { noise } else { -noise };
        let probability = (1.0 + noise) * K_BASE.powf(used);
        random() < probability.clamp(K_MINIMUM, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SocketPoolAdditionalCapacityTest's bounds: below the soft cap never, at twice of it always, and between them by the draw.
    #[test]
    fn a_pool_is_capped_between_its_cap_and_twice_that() {
        let of = SocketPoolAdditionalCapacity::new(4);
        let (mut low, mut high) = (|| 0.0, || 0.999);
        for now in [Uncapped, Capped] {
            assert_eq!(of.before_allocation(now, 3, &mut low), Uncapped);
            assert_eq!(of.before_allocation(now, 8, &mut high), Capped);
            assert_eq!(of.after_release(now, 3, &mut high), Uncapped);
            assert_eq!(of.after_release(now, 8, &mut low), Capped);
            assert_eq!(of.before_allocation(now, 5, &mut low), Capped);
            assert_eq!(of.after_release(now, 5, &mut low), Uncapped);
            assert_eq!(of.before_allocation(now, 5, &mut high), now);
            assert_eq!(of.after_release(now, 5, &mut high), now);
        }
    }
}
