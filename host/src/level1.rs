//! Level 1: which solving instance the zone steps next, or which route it loads, ordered over a tree of sites, then
//! documents (by address), then a document's instances, in one currency: a pull is one ENGINE_PULL_WORK quantum of
//! engine work (solver/engine.h). Each node's index is an upper confidence bound on its novel value per pull
//! (qjs_level1_account's `paid`, discounted as Node says, over its `pulls`), taken over its pulls against its
//! parent's. A node never served ranks first, so every new site gets its first quantum before any site deepens, and a
//! site's stream of new documents spends only that site's share. No flow weight crosses: an instance states only its
//! two lifetime totals. The evidence for the index's form and constants is stated at `index`.
//!
//! A route a page declared is a row until it is picked: no request, no process. Its document is its address, so a
//! repeat of an address stands under what the first load of it found and is no unserved document.
//!
//! Named residual. Not covered: the documents an instance joins share its account. Next diff builds a node per
//! document from the instance's per-document account. Its absence shows as a site's new document joined to a served
//! instance never ranking as unserved.

use std::collections::BTreeMap;

use fetch_metadata::Origin;

use crate::registry::InstanceId;

/// HTML §7.1.1.1 Sites' obtain a site, spelled as the tree's key: an opaque origin is its own site, and a tuple
/// origin's is its scheme and its host's registrable domain, or its host where that is null.
pub fn site(origin: &Origin) -> String {
    match origin {
        Origin::Opaque(n) => format!("opaque {n}"),
        Origin::Tuple { scheme, host, .. } => format!(
            "{scheme}://{}",
            public_suffix::registrable_domain(host).unwrap_or(host)
        ),
    }
}

/// One instance's latest account: lifetime totals, so a later one replaces an earlier one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Account {
    pub paid: f64,
    pub pulls: f64,
}

impl Account {
    /// qjs_level1_account's record, `{"runnable":0|1,"paid":<novel value>,"pulls":<quanta served>}`, or why it is
    /// refused. The record is the engine's statement, so its shape is checked, never assumed.
    pub fn parse(text: &[u8]) -> Result<Account, String> {
        let v: serde_json::Value =
            serde_json::from_slice(text).map_err(|e| format!("not JSON: {e}"))?;
        let field = |k: &str| {
            v.get(k)
                .and_then(serde_json::Value::as_f64)
                .filter(|x| x.is_finite() && *x >= 0.0)
                .ok_or_else(|| format!("no non-negative `{k}`"))
        };
        if !matches!(
            v.get("runnable").and_then(serde_json::Value::as_u64),
            Some(0 | 1)
        ) {
            return Err("`runnable` is not 0 or 1".to_owned());
        }
        Ok(Account {
            paid: field("paid")?,
            pulls: field("pulls")?,
        })
    }
}

/// Poisson KL divergence d(p, q) = q - p + p ln(p / q), with d(0, q) = q.
fn poisson_kl(p: f64, q: f64) -> f64 {
    if p == 0.0 {
        q
    } else {
        q - p + p * (p / q).ln()
    }
}

/// The KL-UCB index of `value` over `pulls` within a parent of `parent_pulls`: the largest rate q at or above the
/// observed one with `pulls` d(observed, q) at most ln(parent_pulls). Infinite for a node never served.
/// Evidence: the form (an upper confidence bound on novel value per pull, a Poisson KL bound) is the user's,
/// stated as CLAUDE.md's Level 1 policy. Its constants are placeholders: the exploration budget's coefficient
/// of 1 on ln(parent pulls), and the pull of ENGINE_PULL_WORK, have no real-site evidence behind them yet.
pub fn index(value: f64, pulls: f64, parent_pulls: f64) -> f64 {
    debug_assert!(
        pulls <= parent_pulls,
        "a node holds {pulls} pulls of its parent's {parent_pulls}"
    );
    if pulls == 0.0 {
        return f64::INFINITY;
    }
    let p = value / pulls;
    let budget = parent_pulls.ln().max(0.0) / pulls;
    let mut hi = p.max(1.0);
    while poisson_kl(p, hi) <= budget {
        hi *= 2.0;
    }
    let mut lo = p;
    // Bisection to the f64's resolution: it ends when the midpoint is one of the ends.
    loop {
        let mid = lo + (hi - lo) / 2.0;
        if mid == lo || mid == hi {
            return lo;
        }
        if poisson_kl(p, mid) <= budget {
            lo = mid;
        } else {
            hi = mid;
        }
    }
}

/// One instance's node: its latest lifetime totals, and the sum of its value's increments each weighted by 1
/// plus the profile's size when it was paid, which divided by 1 plus the size now is the discounted value. So
/// value the product has since absorbed stops predicting: value paid at size S counts (1 + S) / (1 + S now) of
/// itself. Pulls are work spent and are not discounted. The form is a heuristic with no real-site evidence yet,
/// a placeholder for CLAUDE.md's "discounted"; its clock, the whole-profile size, only absorbs move.
#[derive(Clone, Copy, Debug, Default)]
struct Node {
    last: Account,
    weighted_paid: f64,
}

impl Node {
    fn discounted(&self, size: u64) -> Account {
        Account {
            paid: self.weighted_paid / (1.0 + size as f64),
            pulls: self.last.pulls,
        }
    }
}

/// A document's instances.
type Seated = BTreeMap<InstanceId, Node>;

/// The tree: each solving instance's node under its document's address, under its site.
#[derive(Default)]
pub struct Level1 {
    sites: BTreeMap<String, BTreeMap<String, Seated>>,
}

/// What a pick names: a step of a seated instance, or the load of the declared route of this number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Step(InstanceId),
    Load(u64),
}

/// One thing Level 1 may pick, with the site and the address of its document.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub site: String,
    pub address: String,
    pub pick: Pick,
}

/// The discounted total of `nodes` while the profile holds `size` value identities.
fn total<'a>(nodes: impl Iterator<Item = &'a Node>, size: u64) -> Account {
    nodes.fold(Account::default(), |t, n| {
        let a = n.discounted(size);
        Account {
            paid: t.paid + a.paid,
            pulls: t.pulls + a.pulls,
        }
    })
}

impl Level1 {
    /// Instance `id`, seated for the document at `address` of site `site`, entered, never served.
    pub fn seat(&mut self, site: &str, address: &str, id: InstanceId) {
        let prior = self
            .sites
            .entry(site.to_owned())
            .or_default()
            .entry(address.to_owned())
            .or_default()
            .insert(id, Node::default());
        debug_assert!(prior.is_none(), "an instance was seated in Level 1 twice");
    }

    /// Instance `id`'s account after a step, which replaces its last, paid while the profile holds `size` value
    /// identities. Lifetime totals only climb, so a fall is the engine breaking its own contract.
    pub fn account(
        &mut self,
        site: &str,
        id: InstanceId,
        a: Account,
        size: u64,
    ) -> Result<(), String> {
        let node = self
            .sites
            .get_mut(site)
            .and_then(|s| s.values_mut().find_map(|d| d.get_mut(&id)))
            .expect("an account is stated by an instance Level 1 seated");
        let last = node.last;
        if a.paid < last.paid || a.pulls < last.pulls {
            return Err(format!("a Level 1 account fell from {last:?} to {a:?}"));
        }
        node.weighted_paid += (a.paid - last.paid) * (1.0 + size as f64);
        node.last = a;
        Ok(())
    }

    /// Of `candidates`, the one to pick next while the profile holds `size` value identities: the site of the highest
    /// index among those holding one, its document of the highest index, then that document's instance of the highest
    /// index, or where none of its instances is a candidate its first route. Each index is over the node's discounted
    /// value. A tie goes to the earlier site, and below it to the earlier candidate: an order rather than a weight.
    pub fn pick(&self, candidates: &[Candidate], size: u64) -> Option<Pick> {
        let site_total =
            |s: &BTreeMap<String, Seated>| total(s.values().flat_map(Seated::values), size);
        let root = self
            .sites
            .values()
            .map(|s| site_total(s).pulls)
            .sum::<f64>();
        let unserved = BTreeMap::new();
        let documents = |name: &str| self.sites.get(name).unwrap_or(&unserved);
        // The first of the largest key.
        let first_best = |keys: &[f64]| {
            keys.iter()
                .enumerate()
                .fold(None, |b: Option<(usize, f64)>, (i, &x)| match b {
                    Some((_, bx)) if bx >= x => b,
                    _ => Some((i, x)),
                })
        };
        let mut names: Vec<&str> = candidates.iter().map(|c| c.site.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        let keys: Vec<f64> = names
            .iter()
            .map(|n| {
                let t = site_total(documents(n));
                index(t.paid, t.pulls, root)
            })
            .collect();
        let site = names[first_best(&keys)?.0];
        let site_pulls = site_total(documents(site)).pulls;
        let of_site: Vec<&Candidate> = candidates.iter().filter(|c| c.site == site).collect();
        let document = |a: &str| {
            documents(site)
                .get(a)
                .map(|d| total(d.values(), size))
                .unwrap_or_default()
        };
        let keys: Vec<f64> = of_site
            .iter()
            .map(|c| {
                let t = document(&c.address);
                index(t.paid, t.pulls, site_pulls)
            })
            .collect();
        let address = &of_site[first_best(&keys)?.0].address;
        let of_document: Vec<&Candidate> = of_site
            .into_iter()
            .filter(|c| c.address == *address)
            .collect();
        let pulls = document(address).pulls;
        let steps: Vec<InstanceId> = of_document
            .iter()
            .filter_map(|c| match c.pick {
                Pick::Step(id) => Some(id),
                Pick::Load(_) => None,
            })
            .collect();
        let keys: Vec<f64> = steps
            .iter()
            .map(|id| {
                let a = documents(site)[address]
                    .get(id)
                    .expect("a candidate is an instance Level 1 seated for its document")
                    .discounted(size);
                index(a.paid, a.pulls, pulls)
            })
            .collect();
        match first_best(&keys) {
            Some((i, _)) => Some(Pick::Step(steps[i])),
            None => of_document.first().map(|c| c.pick),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(site: &str, address: &str, pick: Pick) -> Candidate {
        Candidate {
            site: site.to_owned(),
            address: address.to_owned(),
            pick,
        }
    }

    fn step(site: &str, address: &str, id: InstanceId) -> Candidate {
        candidate(site, address, Pick::Step(id))
    }

    /// A route at an address no instance was seated for ranks as an unserved document; a repeat of a served address
    /// ranks by what that document found, and yields to its instance while one can be stepped.
    #[test]
    fn a_route_ranks_by_its_address() {
        let mut l = Level1::default();
        let (s, home, other) = ("https://a.test", "https://a.test/", "https://a.test/b");
        let (a, b) = (InstanceId(1), InstanceId(2));
        let at = |paid, pulls| Account { paid, pulls };
        l.seat(s, home, a);
        l.account(s, a, at(5.0, 10.0), 0).expect("rising");
        let route = |address, n| candidate(s, address, Pick::Load(n));
        assert_eq!(
            l.pick(&[step(s, home, a), route(other, 1), route(other, 2)], 0),
            Some(Pick::Load(1)),
            "a new document comes first, its earliest route first"
        );
        l.seat(s, other, b);
        l.account(s, b, at(0.0, 10.0), 0).expect("rising");
        assert_eq!(
            l.pick(&[step(s, home, a), route(other, 2)], 0),
            Some(Pick::Step(a)),
            "a repeat stands under what its address found"
        );
        assert_eq!(
            l.pick(&[route(home, 3), step(s, home, a)], 0),
            Some(Pick::Step(a)),
            "a document's instance is stepped before a repeat of it is loaded"
        );
    }

    #[test]
    fn the_index_bounds_the_rate() {
        assert_eq!(index(3.0, 0.0, 10.0), f64::INFINITY);
        let x = index(2.0, 4.0, 100.0);
        assert!(x > 0.5, "the bound is at or above the observed rate");
        assert!(
            (4.0 * poisson_kl(0.5, x) - 100f64.ln()).abs() < 1e-9,
            "the bound spends the whole budget"
        );
        assert!(
            index(2.0, 40.0, 100.0) < index(2.0, 4.0, 100.0),
            "more pulls, a tighter bound"
        );
        assert!(
            index(0.0, 4.0, 100.0) > 0.0,
            "a node that found nothing still has optimism"
        );
    }

    /// A new site is served before a served one deepens, and a site's new documents spend that site's share.
    #[test]
    fn a_new_site_comes_first() {
        let mut l = Level1::default();
        let (a1, a2, b1) = (InstanceId(1), InstanceId(2), InstanceId(3));
        l.seat("https://a.test", "https://a.test/1", a1);
        l.account(
            "https://a.test",
            a1,
            Account {
                paid: 5.0,
                pulls: 10.0,
            },
            0,
        )
        .expect("a rising account");
        l.seat("https://a.test", "https://a.test/2", a2);
        l.seat("https://b.test", "https://b.test/", b1);
        let all = [
            step("https://a.test", "https://a.test/1", a1),
            step("https://a.test", "https://a.test/2", a2),
            step("https://b.test", "https://b.test/", b1),
        ];
        assert_eq!(
            l.pick(&all, 0),
            Some(Pick::Step(b1)),
            "the never-served site ranks first"
        );
        l.account(
            "https://b.test",
            b1,
            Account {
                paid: 0.0,
                pulls: 10.0,
            },
            0,
        )
        .expect("a rising account");
        assert_eq!(
            l.pick(&all, 0),
            Some(Pick::Step(a2)),
            "the richer site, then its never-served document"
        );
        assert_eq!(l.pick(&all[..1], 0), Some(Pick::Step(a1)));
        assert_eq!(l.pick(&[], 0), None);
        assert!(
            l.account(
                "https://a.test",
                a1,
                Account {
                    paid: 4.0,
                    pulls: 11.0
                },
                0
            )
            .is_err()
        );
    }

    /// Value the product has since absorbed stops predicting: a site rich before the profile grew ranks behind
    /// one finding at the same rate since.
    #[test]
    fn absorbed_value_is_discounted() {
        let mut l = Level1::default();
        let (a, b) = (InstanceId(1), InstanceId(2));
        let both = [
            step("https://a.test", "https://a.test/", a),
            step("https://b.test", "https://b.test/", b),
        ];
        let at = |paid, pulls| Account { paid, pulls };
        l.seat("https://a.test", "https://a.test/", a);
        l.seat("https://b.test", "https://b.test/", b);
        l.account("https://a.test", a, at(9.0, 10.0), 0)
            .expect("rising");
        l.account("https://b.test", b, at(4.0, 10.0), 0)
            .expect("rising");
        assert_eq!(l.pick(&both, 0), Some(Pick::Step(a)), "the richer site");
        l.account("https://b.test", b, at(8.0, 20.0), 1000)
            .expect("rising");
        l.account("https://a.test", a, at(9.0, 20.0), 1000)
            .expect("rising");
        assert_eq!(
            l.pick(&both, 1000),
            Some(Pick::Step(b)),
            "a found more in all (9 to 8), but its finds are absorbed and b's are recent"
        );
        let n = l.sites["https://a.test"]["https://a.test/"][&a].discounted(1000);
        assert!((n.paid - 9.0 / 1001.0).abs() < 1e-12 && n.pulls == 20.0);
    }

    #[test]
    fn accounts_parse() {
        let a = Account::parse(br#"{"runnable":1,"paid":2,"pulls":0.5}"#).expect("an account");
        assert_eq!(
            a,
            Account {
                paid: 2.0,
                pulls: 0.5
            }
        );
        for bad in [
            &br#"{"runnable":2,"paid":2,"pulls":0.5}"#[..],
            br#"{"runnable":1,"paid":-1,"pulls":0.5}"#,
            br#"{"runnable":1,"paid":2}"#,
            b"nope",
        ] {
            assert!(Account::parse(bad).is_err());
        }
    }
}
