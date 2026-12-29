//! RFC 6265bis-22 §5.7 Storage Model "remove excess cookies", as Chrome 159 has it (`CookieMonster::GarbageCollect`), whose limits a page sees.
//!
//! As there, all the cookies together are more than `MOST` while each of them was used in the last days.

use crate::{Cookie, Jar};
use cookies::{Priority, domain_match};
use std::collections::BTreeSet;

/// How many cookies a registrable domain has at most, and how many fewer than that are left once there were more.
const DOMAIN_MOST: usize = 180;
const DOMAIN_PURGE: usize = 30;
/// The same of all together.
const MOST: usize = 3300;
const PURGE: usize = 300;
/// How many bytes of names and values a registrable domain has in one partition. As many cookies as elsewhere, and none of those counts in what is
/// said of the others.
const PARTITION_BYTES: usize = 10240;
/// One that was used in so many seconds before does not go for these.
const SAFE: i64 = 30 * 24 * 60 * 60;

/// In what order those of a domain go, and whether those that are `Secure` stay in that round.
const ROUNDS: [(Priority, bool); 6] = [
    (Priority::Low, true),
    (Priority::Low, false),
    (Priority::Medium, true),
    (Priority::High, true),
    (Priority::Medium, false),
    (Priority::High, false),
];

/// How many of a priority stay in each round.
fn quota(of: Priority) -> usize {
    match of {
        Priority::Low => 30,
        Priority::Medium => 50,
        Priority::High => DOMAIN_MOST - DOMAIN_PURGE - 30 - 50,
    }
}

impl Jar {
    /// Lets go of what is too much behind a cookie that came, which is the last. None of those that are there is expired.
    pub(crate) fn evict_excess(&mut self, now: i64) {
        let last = self.cookies.last().expect("one came");
        let domain = std::str::from_utf8(&last.domain).expect("CHAR is ASCII");
        let own = public_suffix::registrable_domain(domain).filter(|_| !last.domain_is_ip);
        // Those of a registrable domain count together, and those of an address or of a public suffix by themselves.
        let is_its = |(_, of): &(usize, &Cookie)| {
            of.partition == last.partition
                && match own {
                    Some(own) => domain_match(&of.domain, !of.domain_is_ip, own.as_bytes()),
                    None => of.domain == last.domain,
                }
        };
        let its = self.cookies.iter().enumerate().filter(is_its);
        let its = self.by_use(its.map(|(at, _)| at).collect());
        let mut goes = match last.partition {
            Some(_) => self.goes_of_partition(its),
            None => self.goes_of_domain(its),
        };
        let is_common = |at: &usize| self.cookies[*at].partition.is_none();
        let left = (0..self.cookies.len()).filter(is_common);
        let left: Vec<usize> = left.filter(|at| !goes.contains(at)).collect();
        if left.len() > MOST {
            goes.extend(self.goes_of_all(self.by_use(left), now));
        }
        let mut at = 0..;
        (self.cookies).retain(|_| !goes.contains(&at.next().expect("it has no end")));
    }

    /// These places in the order of their use, the one that is not used for longest first.
    fn by_use(&self, mut of: Vec<usize>) -> Vec<usize> {
        of.sort_by_key(|at| (self.cookies[*at].used, self.cookies[*at].creation));
        of
    }

    fn goes_of_partition(&self, its: Vec<usize>) -> BTreeSet<usize> {
        let size = |at: &usize| self.cookies[*at].name.len() + self.cookies[*at].value.len();
        let (mut count, mut bytes) = (its.len(), its.iter().map(size).sum::<usize>());
        let goes = its.into_iter().take_while(|at| {
            let is_too_much = count > DOMAIN_MOST || bytes > PARTITION_BYTES;
            (count, bytes) = (count - 1, bytes - size(at));
            is_too_much
        });
        goes.collect()
    }

    fn goes_of_domain(&self, mut its: Vec<usize>) -> BTreeSet<usize> {
        let mut goes = BTreeSet::new();
        if its.len() <= DOMAIN_MOST {
            return goes;
        }
        let mut goal = its.len() - (DOMAIN_MOST - DOMAIN_PURGE);
        for (priority, keeps_secure) in ROUNDS {
            let of_it = its.iter();
            let of_it = of_it.filter(|at| self.cookies[**at].priority == priority);
            let of_it: Vec<usize> = of_it.copied().collect();
            let secure = of_it.iter().filter(|at| self.cookies[**at].secure_only);
            let stays = match keeps_secure {
                true => quota(priority).max(secure.count()),
                false => quota(priority),
            };
            let may = |at: &&usize| !(keeps_secure && self.cookies[**at].secure_only);
            let most = of_it.len().saturating_sub(stays).min(goal);
            let round: BTreeSet<usize> = of_it.iter().filter(may).take(most).copied().collect();
            its.retain(|at| !round.contains(at));
            goal -= round.len();
            goes.extend(round);
        }
        debug_assert_eq!(goal, 0, "what all quotas keep is what is to be left");
        goes
    }

    /// Of all, those that are not `Secure` first.
    fn goes_of_all(&self, left: Vec<usize>, now: i64) -> Vec<usize> {
        let goal = left.len() - (MOST - PURGE);
        let is_old = |at: &usize| self.cookies[*at].used < now - SAFE;
        let old = left.into_iter().filter(is_old);
        let (secure, others): (Vec<_>, Vec<_>) = old.partition(|at| self.cookies[*at].secure_only);
        others.into_iter().chain(secure).take(goal).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Host, Partition, Retrieval, Source, Uri};

    fn uri(host: &str) -> Uri<'_> {
        Uri {
            host: Host::Domain(host),
            path: "/",
            secure: true,
        }
    }

    fn sets(jar: &mut Jar, host: &str, cookie: &str, now: i64) {
        let source = Source::NonHttp { same_site: true };
        let partition = Partition::default();
        jar.receive((uri(host), &partition), cookie.as_bytes(), source, now)
            .expect("it may");
    }

    /// The names of those that a host has, which are used by that.
    fn names(jar: &mut Jar, host: &str, now: i64) -> Vec<String> {
        let of = Retrieval::NonHttp { same_site: true };
        let partition = Partition::default();
        let _ = jar.cookie_string((uri(host), &partition), of, now);
        let names = jar
            .cookie_names((uri(host), &partition), of, now)
            .into_iter();
        names
            .map(|name| String::from_utf8(name).expect("they are ours"))
            .collect()
    }

    #[test]
    fn the_oldest_of_a_domain_go() {
        let mut jar = Jar::new();
        sets(&mut jar, "b.test", "other=1", 0);
        for at in 0..180 {
            sets(&mut jar, "a.test", &format!("a{at}=1"), at);
        }
        assert_eq!(jar.cookies.len(), 181);
        // One of another host of the same domain is one more.
        sets(&mut jar, "w.a.test", "last=1", 181);
        let left = names(&mut jar, "a.test", 181);
        assert_eq!((left.len(), &left[0][..]), (149, "a31"));
        assert_eq!(names(&mut jar, "w.a.test", 181), ["last"]);
        assert_eq!(names(&mut jar, "b.test", 181), ["other"]);
    }

    #[test]
    fn those_that_were_used_last_stay() {
        let mut jar = Jar::new();
        sets(&mut jar, "a.test", "first=1; path=/x", 0);
        for at in 0..179 {
            sets(&mut jar, "a.test", &format!("a{at}=1"), 100);
        }
        let of = Retrieval::NonHttp { same_site: true };
        let partition = Partition::default();
        let path = "/x";
        let there = Uri {
            path,
            ..uri("a.test")
        };
        let _ = jar.cookie_string((there, &partition), of, 130);
        assert_eq!(jar.cookie_names((there, &partition), of, 130).len(), 180);
        sets(&mut jar, "a.test", "last=1", 131);
        let names = jar.cookie_names((there, &partition), of, 131);
        assert_eq!((names.len(), &names[0][..]), (150, &b"first"[..]));
    }

    #[test]
    fn what_matters_stays() {
        let mut jar = Jar::new();
        let all = [("Low", 40), ("Medium", 100), ("High", 40)];
        for (priority, count) in all {
            for at in 0..count {
                let cookie = format!("{priority}{at}=1; Priority={priority}");
                sets(&mut jar, "a.test", &cookie, 0);
            }
        }
        sets(&mut jar, "a.test", "x=1; path=/x", 0);
        let left = names(&mut jar, "a.test", 0);
        let count = |of: &str| left.iter().filter(|name| name.starts_with(of)).count();
        assert_eq!(["Low", "Medium", "High"].map(count), [30, 79, 40]);
        assert!(!left.contains(&"Low9".into()) && left.contains(&"Low10".into()));
    }

    #[test]
    fn those_for_secure_connections_go_behind_others() {
        let mut jar = Jar::new();
        for at in 0..100 {
            sets(&mut jar, "a.test", &format!("s{at}=1; Secure"), 0);
        }
        for at in 0..81 {
            sets(&mut jar, "a.test", &format!("n{at}=1"), 1);
        }
        let left = names(&mut jar, "a.test", 1);
        assert_eq!(left.iter().filter(|of| of.starts_with('s')).count(), 100);
        assert_eq!(left.len(), 150);
    }

    #[test]
    fn of_all_those_go_that_nobody_used_for_long() {
        let mut jar = Jar::new();
        for domain in 0..33 {
            for at in 0..100 {
                sets(&mut jar, &format!("d{domain}.test"), &format!("c{at}=1"), 0);
            }
        }
        sets(&mut jar, "new.test", "n=1", 1);
        assert_eq!(jar.cookies.len(), 3301, "all were just used");
        assert_eq!(names(&mut jar, "d0.test", SAFE).len(), 100);
        sets(&mut jar, "new.test", "m=1", SAFE + 2);
        assert_eq!(jar.cookies.len(), 3000);
        assert_eq!(names(&mut jar, "d0.test", SAFE + 2).len(), 100);
        assert_eq!(names(&mut jar, "new.test", SAFE + 2), ["n", "m"]);
    }

    #[test]
    fn a_partition_has_its_own_limits() {
        let mut jar = Jar::new();
        sets(&mut jar, "a.test", "common=1", 0);
        for at in 0..181 {
            sets(
                &mut jar,
                "a.test",
                &format!("p{at}=1; Secure; Partitioned"),
                at,
            );
        }
        let left = names(&mut jar, "a.test", 181);
        assert_eq!(
            (left.len(), &left[0][..], &left[1][..]),
            (181, "common", "p1")
        );
        for at in 0..3 {
            let long = "x".repeat(4000);
            let cookie = format!("long{at}={long}; Secure; Partitioned");
            sets(&mut jar, "a.test", &cookie, 200 + at);
        }
        assert_eq!(names(&mut jar, "a.test", 203), ["common", "long1", "long2"]);
        // Another page has none of them.
        let of = Retrieval::NonHttp { same_site: true };
        let other = Partition {
            site: "https://b.test".into(),
            is_within_another: true,
        };
        assert_eq!(jar.cookie_names((uri("a.test"), &other), of, 203).len(), 1);
    }
}
