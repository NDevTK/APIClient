//! TcpConnectJob (net/socket/tcp_connect_job.cc, 159.0.8154.112): one TCP connection to any of a peer's addresses, those of its two families
//! raced as RFC 8305 "Happy Eyeballs" has it. Each attempt stands on a thread of its own. One that is not the first to connect is let go of, and its
//! socket closes once the system is through with it.

use std::collections::HashSet;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long the first of its connectors has before there are two: TcpConnectJob::kIPv6FallbackTime.
const IPV6_FALLBACK_TIME: Duration = Duration::from_millis(300);

/// The addresses that were not tried, each once and in the resolver's order.
struct Untried(Vec<SocketAddr>);

impl Untried {
    /// GetNextIPEndPoint: the next of the preferred family, or else of the other.
    fn next(&mut self, prefers_ipv6: bool) -> Option<SocketAddr> {
        let is_preferred = |of: &SocketAddr| of.is_ipv6() == prefers_ipv6;
        let place = self.0.iter().position(is_preferred);
        (!self.0.is_empty()).then(|| self.0.remove(place.unwrap_or(0)))
    }
}

/// Why none connected: what each attempt came to, the last one last.
#[derive(Debug)]
pub struct Failed {
    pub attempts: Vec<(SocketAddr, io::Error)>,
    /// The time that all of them had is over.
    pub is_late: bool,
}

/// The first of these addresses to connect, by `attempt`, which has so long for one.
///
/// At first one connector tries them, a family after the other. Where that takes long there are two, and the first of them goes on with IPv6 and the
/// other with IPv4, each with what is left of the other family once its own is through.
pub fn connect<T: Send + 'static>(
    resolved: &[SocketAddr],
    timeout: Duration,
    attempt: impl Fn(&SocketAddr, Duration) -> io::Result<T> + Send + Sync + 'static,
) -> Result<T, Failed> {
    let end = Instant::now() + timeout;
    let mut seen = HashSet::new();
    let all = resolved.iter().copied().filter(|of| seen.insert(*of));
    let mut untried = Untried(all.collect());
    let attempt = Arc::new(attempt);
    let (tx, rx) = mpsc::channel();
    let begin = |to: SocketAddr| {
        let (tx, attempt) = (tx.clone(), attempt.clone());
        let left = end.saturating_duration_since(Instant::now());
        // Who waited for it may have another by then.
        std::thread::spawn(move || drop(tx.send((to, attempt(&to, left)))));
        to
    };
    // That for IPv6, or for both while there is one, and that for IPv4.
    let mut connectors: [Option<SocketAddr>; 2] = [None; 2];
    let mut prefers_ipv6 = true;
    // When there are two, or none once there are.
    let mut slow = Some(Instant::now() + IPV6_FALLBACK_TIME);
    let mut attempts = Vec::new();
    loop {
        let count = if slow.is_some() { 1 } else { 2 };
        for (place, connector) in connectors.iter_mut().take(count).enumerate() {
            let prefers = if count == 1 { prefers_ipv6 } else { place == 0 };
            if connector.is_none() {
                *connector = untried.next(prefers).map(begin);
            }
        }
        let is_late = Instant::now() >= end;
        if is_late || connectors.iter().all(Option::is_none) {
            return Err(Failed { attempts, is_late });
        }
        let until = slow.map_or(end, |slow| slow.min(end));
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok((_, Ok(connected))) => return Ok(connected),
            Ok((to, Err(why))) => {
                prefers_ipv6 = to.is_ipv4();
                let connector = connectors.iter_mut().find(|of| **of == Some(to));
                *connector.expect("one of them tried it") = None;
                attempts.push((to, why));
            }
            Err(RecvTimeoutError::Timeout) if slow.is_some_and(|slow| slow <= Instant::now()) => {
                slow = None;
                if connectors[0].is_some_and(|of| of.is_ipv4()) {
                    connectors.swap(0, 1);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => unreachable!("an end of it stands here"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    fn at(address: &str) -> SocketAddr {
        SocketAddr::new(address.parse().expect("an address"), 1)
    }

    /// The address that connects first, where each of these takes so many milliseconds and then accepts or does not, and those that failed.
    fn race(all: &[(&str, u64, bool)], timeout: Duration) -> (Option<SocketAddr>, Vec<SocketAddr>) {
        let known: Vec<_> = all.iter().map(|(of, ms, is)| (at(of), *ms, *is)).collect();
        let resolved: Vec<_> = known.iter().map(|of| of.0).collect();
        let attempt = move |to: &SocketAddr, _: Duration| {
            let (_, ms, accepts) = known.iter().find(|of| of.0 == *to).expect("one of them");
            std::thread::sleep(Duration::from_millis(*ms));
            let refused = || io::ErrorKind::ConnectionRefused.into();
            accepts.then_some(*to).ok_or_else(refused)
        };
        match connect(&resolved, timeout, attempt) {
            Ok(to) => (Some(to), Vec::new()),
            Err(failed) => {
                assert_eq!(failed.is_late, timeout != LONG);
                (None, failed.attempts.into_iter().map(|of| of.0).collect())
            }
        }
    }

    #[test]
    fn one_family_that_is_slow_does_not_hold_up_the_other() {
        let (six, four) = ("::1", "127.0.0.1");
        let first = |all: &[_]| race(all, LONG).0;
        assert_eq!(first(&[(four, 0, true), (six, 0, true)]), Some(at(six)));
        let begun = Instant::now();
        assert_eq!(first(&[(six, 9000, true), (four, 0, true)]), Some(at(four)));
        assert!(begun.elapsed() >= IPV6_FALLBACK_TIME);
        assert!(begun.elapsed() < Duration::from_secs(8));
        assert_eq!(first(&[(six, 0, false), (four, 600, true)]), Some(at(four)));
        assert_eq!(first(&[(six, 900, true), (four, 0, false)]), Some(at(six)));
    }

    #[test]
    fn each_address_is_tried_once_and_a_family_after_the_other() {
        let all = ["2001:db8::1", "2001:db8::2", "192.0.2.1", "192.0.2.1"];
        let none = all.map(|of| (of, 0, false));
        let order = [all[0], all[2], all[1]].map(at);
        assert_eq!(race(&none, LONG), (None, order.to_vec()));
    }

    #[test]
    fn it_ends_with_its_time() {
        let short = Duration::from_millis(50);
        assert_eq!(race(&[("::1", 5000, true)], short), (None, Vec::new()));
    }
}
