//! Service Workers §4.5 InstallEvent, the static routes of a worker: which source its first one that matches a request names, asked before the worker is.

pub use apiclient_messages::routes::MOST;
use apiclient_messages::routes::{Condition, Is, Pattern, Route, Source};
use apiclient_messages::service_workers::Asked;
use url::Url;
use url::pattern::plain::{Budget, Plain};

/// How much of the host's time the routes of one request may take, in places of a pattern that a unit of its address is compared with. Chrome has no such
/// bound: a request that needs more has no route.
const WORK: u64 = 1 << 24;

/// "List of router rules".
#[derive(Default)]
pub struct Routes {
    /// As they were stated, and as they are asked.
    pub stated: Vec<Route>,
    rules: Vec<Rule>,
}

struct Rule {
    condition: Vec<Part>,
    source: Source,
}

/// A part of a condition, behind those that it is made of.
enum Part {
    Is {
        pattern: Option<Box<Plain>>,
        of: Box<Is>,
    },
    Or(usize),
    Not,
}

/// The condition, or none where it is none of a renderer of ours.
fn read(condition: &[Condition]) -> Option<Vec<Part>> {
    let mut open = 0_usize;
    let mut all = Vec::with_capacity(condition.len());
    for part in condition {
        all.push(match part {
            Condition::Is { is } => {
                open += 1;
                let pattern = match &is.pattern {
                    Some(pattern) => Some(Box::new(plain(pattern)?)),
                    None => None,
                };
                Part::Is {
                    pattern,
                    of: Box::new(Is {
                        pattern: None,
                        ..Is::clone(is)
                    }),
                }
            }
            Condition::Or { count } => {
                let count = usize::try_from(*count).ok()?;
                open = open.checked_sub(count)? + 1;
                Part::Or(count)
            }
            Condition::Not => {
                open.checked_sub(1)?;
                Part::Not
            }
        });
    }
    (open == 1).then_some(all)
}

fn plain(of: &Pattern) -> Option<Plain> {
    let parts = [
        &of.protocol,
        &of.username,
        &of.password,
        &of.hostname,
        &of.port,
        &of.pathname,
        &of.search,
        &of.hash,
    ];
    Plain::new(parts.map(|part| &part[..]), of.ignores_case)
}

/// Fetch §2.2.1 "normalize" a method.
fn normalized(method: &str) -> String {
    let upper = method.to_ascii_uppercase();
    match &upper[..] {
        "DELETE" | "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT" => upper,
        _ => method.to_owned(),
    }
}

/// "Match Router Condition", or none where that takes too long.
fn matches(
    condition: &[Part],
    (asked, url): (&Asked, &Url),
    runs: bool,
    budget: &mut Budget,
) -> Option<bool> {
    let mut open: Vec<bool> = Vec::new();
    for part in condition {
        budget.0 = budget.0.checked_sub(1)?;
        let is = match part {
            Part::Is { pattern, of } => {
                let is_method = |own: &str| normalized(own) == asked.method[..];
                of.method.as_ref().is_none_or(|own| is_method(own))
                    && of.mode.as_ref().is_none_or(|own| *own == asked.mode)
                    && (of.destination.as_ref()).is_none_or(|own| *own == asked.destination)
                    && of.runs.is_none_or(|own| own == runs)
                    && match pattern {
                        Some(pattern) => pattern.matches(url, budget)?,
                        None => true,
                    }
            }
            Part::Or(count) => {
                let from = open.len() - count;
                open.drain(from..).any(|of| of)
            }
            Part::Not => !open.pop().expect("`read` counted them"),
        };
        open.push(is);
    }
    open.pop()
}

impl Routes {
    /// Those that a session before had.
    pub fn of(stated: Vec<Route>) -> Routes {
        let mut new = Routes::default();
        // One that cannot be read is of no browser of ours, and then none is.
        let _ = new.adds(stated, true);
        new
    }

    /// "Check Router Registration Limit" and what stands behind it: all of them are there from now on, or none and why. `handles`: whether the worker
    /// listens to requests.
    pub fn adds(&mut self, stated: Vec<Route>, handles: bool) -> Result<(), &'static str> {
        use apiclient_messages::timing::Source as Kind;
        if self.rules.len() + stated.len() > MOST {
            return Err("Too many router rules.");
        }
        let mut rules = Vec::with_capacity(stated.len());
        for route in &stated {
            let needs = match route.source {
                Source::Is {
                    kind: Kind::FetchEvent,
                } => Some("fetch-event source is specified without a fetch handler"),
                Source::Is { kind: Kind::Race } => {
                    Some("race-network-and-fetch-event source is specified without a fetch handler")
                }
                _ => None,
            };
            if let Some(why) = needs.filter(|_| !handles) {
                return Err(why);
            }
            rules.push(Rule {
                condition: read(&route.condition).ok_or("The condition is none.")?,
                source: route.source.clone(),
            });
        }
        self.rules.extend(rules);
        self.stated.extend(stated);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// "Get Router Source". `runs`: whether the worker does.
    pub fn source(&self, asked: &Asked, runs: bool) -> Option<&Source> {
        let url = Url::parse(&asked.address, None)?;
        let mut budget = Budget(WORK);
        for rule in &self.rules {
            if matches(&rule.condition, (asked, &url), runs, &mut budget)? {
                return Some(&rule.source);
            }
        }
        None
    }
}
