//! Level 1: which solving instance the zone steps next, ordered over a tree of sites, then documents, in one
//! currency: a pull is one ENGINE_PULL_WORK quantum of engine work (solver/engine.h). Each node's index is an upper
//! confidence bound on its novel value per pull (qjs_level1_account's `paid` over its `pulls`), a Poisson KL bound
//! since the value is a count, taken over its pulls against its parent's. A node never served ranks first, so every
//! new site gets its first quantum before any site deepens, and a site's stream of new documents spends only that
//! site's share, since a site is chosen before its document. No flow weight crosses: an instance states only its
//! two lifetime totals. The index's form and terms are heuristics under CLAUDE.md's disposition rule, adopted as
//! CLAUDE.md's Level 1 policy states them; no real-site sweep has compared them yet.
//!
//! A node's value is discounted by the product's growth since it was paid (Node).
//!
//! Named residual. Not covered: a document finer than its instance (the documents an instance joins share its
//! account). Next diff builds a node per document from the instance's per-document account. Its absence shows as
//! a site's new document joined to a served instance never ranking as unserved.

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

/// The tree: each solving instance's node under its site.
#[derive(Default)]
pub struct Level1 {
    sites: BTreeMap<String, BTreeMap<InstanceId, Node>>,
}

impl Level1 {
    /// Instance `id` of site `site` entered, never served.
    pub fn seat(&mut self, site: &str, id: InstanceId) {
        let prior = self
            .sites
            .entry(site.to_owned())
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
            .and_then(|s| s.get_mut(&id))
            .expect("an account is stated by an instance Level 1 seated");
        let last = node.last;
        if a.paid < last.paid || a.pulls < last.pulls {
            return Err(format!("a Level 1 account fell from {last:?} to {a:?}"));
        }
        node.weighted_paid += (a.paid - last.paid) * (1.0 + size as f64);
        node.last = a;
        Ok(())
    }

    /// Of `candidates` (each an instance and its site), the one to step next while the profile holds `size` value
    /// identities: the site of the highest index among those holding a candidate, then its candidate of the
    /// highest index, each over its discounted value; a tie goes to the earlier site and instance, an order
    /// rather than a weight.
    pub fn pick(&self, candidates: &[(String, InstanceId)], size: u64) -> Option<InstanceId> {
        let sum = |s: &BTreeMap<InstanceId, Node>| {
            s.values().fold(Account::default(), |t, n| {
                let a = n.discounted(size);
                Account {
                    paid: t.paid + a.paid,
                    pulls: t.pulls + a.pulls,
                }
            })
        };
        let root = self.sites.values().map(|s| sum(s).pulls).sum::<f64>();
        let best = |it: &mut dyn Iterator<Item = (f64, InstanceId)>| {
            it.fold(None, |b: Option<(f64, InstanceId)>, (x, id)| match b {
                Some((bx, _)) if bx >= x => b,
                _ => Some((x, id)),
            })
        };
        let mut site_best: Option<(f64, &str)> = None;
        for (name, s) in &self.sites {
            if !candidates.iter().any(|(c, _)| c == name) {
                continue;
            }
            let t = sum(s);
            let x = index(t.paid, t.pulls, root);
            if site_best.is_none_or(|(bx, _)| x > bx) {
                site_best = Some((x, name));
            }
        }
        let (_, site) = site_best?;
        let s = &self.sites[site];
        let parent = sum(s).pulls;
        best(
            &mut candidates.iter().filter(|(c, _)| c == site).map(|(_, id)| {
                let a = s
                    .get(id)
                    .expect("a candidate is an instance Level 1 seated")
                    .discounted(size);
                (index(a.paid, a.pulls, parent), *id)
            }),
        )
        .map(|(_, id)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        l.seat("https://a.test", a1);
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
        l.seat("https://a.test", a2);
        l.seat("https://b.test", b1);
        let all = [
            ("https://a.test".to_owned(), a1),
            ("https://a.test".to_owned(), a2),
            ("https://b.test".to_owned(), b1),
        ];
        assert_eq!(
            l.pick(&all, 0),
            Some(b1),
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
            Some(a2),
            "the richer site, then its never-served document"
        );
        assert_eq!(l.pick(&all[..1], 0), Some(a1));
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
            ("https://a.test".to_owned(), a),
            ("https://b.test".to_owned(), b),
        ];
        let at = |paid, pulls| Account { paid, pulls };
        l.seat("https://a.test", a);
        l.seat("https://b.test", b);
        l.account("https://a.test", a, at(9.0, 10.0), 0)
            .expect("rising");
        l.account("https://b.test", b, at(4.0, 10.0), 0)
            .expect("rising");
        assert_eq!(l.pick(&both, 0), Some(a), "the richer site");
        l.account("https://b.test", b, at(8.0, 20.0), 1000)
            .expect("rising");
        l.account("https://a.test", a, at(9.0, 20.0), 1000)
            .expect("rising");
        assert_eq!(
            l.pick(&both, 1000),
            Some(b),
            "a found more in all (9 to 8), but its finds are absorbed and b's are recent"
        );
        let n = l.sites["https://a.test"][&a].discounted(1000);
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
