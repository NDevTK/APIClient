//! Service Workers Appendix A "Create Job", "Schedule Job", "Register", "Update", "Install" and "Unregister": what `register()`, `update()` and
//! `unregister()` ask for, and a navigation behind which a script is asked for again. One of a scope is done after the other. The words of an exception
//! are Chrome's (service_worker_consts.h and service_worker_status_code.cc, 159.0.8154.112).

use std::sync::Arc;
use std::time::{Duration, Instant};

use apiclient_messages::Str;
use apiclient_messages::caches::Head;
use apiclient_messages::service_workers::{Change, Does, Done, Error, Event, State, ViaCache};
use fetch_metadata::Origin;
use url::Url;

use super::{Act, At, By, Registration, ServiceWorkers, Version, What, no_preload, now};
use crate::fetch::{DocumentRecord, origin_of_url};

/// `kSelfUpdateDelay` and `kMaxSelfUpdateDelay` of service_worker_registration.cc (159.0.8154.112).
const DELAY: Duration = Duration::from_secs(30);
const MOST_DELAY: Duration = Duration::from_mins(3);

/// A script as its server gave it.
#[derive(Clone, PartialEq, Debug)]
pub struct Script {
    pub address: String,
    pub head: Head,
    pub body: Vec<u8>,
}

/// Why there is none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The status is not one of the 200s.
    Status(u16),
    Redirect,
    Network,
}

/// Which script a job wants.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wants {
    /// That of the worker.
    Itself {
        is_module: bool,
    },
    /// One that `importScripts()` named, and one that a module did.
    Imported,
    Module,
}

/// A script that a job asks for.
#[derive(Clone, PartialEq, Debug)]
pub struct Asks {
    pub key: String,
    pub job: u64,
    pub address: String,
    pub wants: Wants,
    /// Whether no cache answers that was not asked whether it is right: "no-cache".
    pub is_fresh: bool,
    /// The address of the worker, which names what it imports.
    pub worker: String,
    /// The document that asks, or none behind a navigation.
    pub by: Option<DocumentRecord>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Registers,
    Updates,
    Unregisters,
}

pub struct Job {
    number: u64,
    kind: Kind,
    address: String,
    is_module: bool,
    via_cache: ViaCache,
    by: Option<DocumentRecord>,
    /// The requests that wait for what comes of it, until that is known.
    asked: Vec<u64>,
    is_answered: bool,
    /// What it asked for and has: how many scripts are still to come, whether one of them is another now, and those that came.
    comes: usize,
    is_changed: bool,
    scripts: Vec<Arc<Script>>,
}

impl Job {
    /// "A job is equivalent to another".
    fn is_like(&self, other: &Job) -> bool {
        let is_same = self.address == other.address
            && self.is_module == other.is_module
            && self.via_cache == other.via_cache;
        self.kind == other.kind && (self.kind != Kind::Registers || is_same)
    }
}

/// "Validate and Normalize a Service Worker URL", for one of the origin of who asks.
fn checked(address: &str, own: &Origin) -> Option<String> {
    let mut url = Url::parse(address, None)?;
    url.set_fragment(None);
    let path = url.path().to_ascii_lowercase();
    let is_one = matches!(url.scheme(), "http" | "https")
        && !path.contains("%2f")
        && !path.contains("%5c")
        && origin_of_url(&url) == *own;
    is_one.then(|| url.to_string())
}

fn path(address: &str) -> String {
    let url = Url::parse(address, None);
    url.map(|url| url.path().to_owned()).unwrap_or_default()
}

/// §"Update", the steps of the "perform the fetch hook" behind the reply: why the scope may not have the worker of this script.
fn beyond(scope: &str, script: &Script) -> Option<String> {
    let base = Url::parse(&script.address, None)?;
    let named = |name: &'static str| {
        let mut all = script.head.headers.iter();
        let found = all.find(|of| of.name.eq_ignore_ascii_case(name))?;
        Some(crate::fetch::isomorphic(&found.value))
    };
    let most = match named("Service-Worker-Allowed") {
        None => Url::parse("./", Some(&base)),
        Some(allowed) => {
            let most = Url::parse(&allowed, Some(&base));
            let Some(most) = most.filter(|of| origin_of_url(of) == origin_of_url(&base)) else {
                return Some(format!(
                    "An invalid Service-Worker-Allowed header value ('{allowed}') was received when fetching the script."
                ));
            };
            Some(most)
        }
    };
    let (most, scope) = (most?.path().to_owned(), path(scope));
    (!scope.starts_with(&most)).then(|| {
        format!(
            "The path of the provided scope ('{scope}') is not under the max scope allowed ('{most}'). Adjust the scope, move the Service Worker \
             script, or use the Service-Worker-Allowed HTTP header to allow the scope."
        )
    })
}

fn unfit(script: &Script) -> Option<String> {
    let mut all = script.head.headers.iter();
    let kind = all.find(|of| of.name.eq_ignore_ascii_case("content-type"));
    let kind = kind.map(|of| crate::fetch::isomorphic(&of.value));
    let essence = kind.map(|kind| {
        let essence = kind.split(';').next().expect("a first part").trim();
        essence.to_ascii_lowercase()
    });
    match essence.filter(|of| !of.is_empty()) {
        None => Some("The script does not have a MIME type.".to_owned()),
        Some(kind) if mime_sniff::javascript_essence(&kind) => None,
        Some(kind) => Some(format!(
            "The script has an unsupported MIME type ('{kind}')."
        )),
    }
}

impl ServiceWorkers {
    /// update() of a worker of the registration itself, which Chrome has wait longer each time where it serves nobody, so that no worker keeps itself up
    /// without an end (service_worker_registration.cc, `DelayUpdate`). Whether that is answered here, or later by `sweeps`.
    fn is_put_off(&mut self, number: u64, by: &By<'_>, registration: u32) -> bool {
        let Some(at) = by.worker else {
            return false;
        };
        let has_clients = self.has_clients(by.key, registration);
        let Some(of) = self.registration(by.key, registration) else {
            return false;
        };
        let version = of.versions().find(|of| of.number == at.worker);
        let Some(version) = version.map(Version::told) else {
            return false;
        };
        let refuses = |error, why| fails(&of.scope, &version.address, Kind::Updates, error, why);
        let refused = match of.delay {
            _ if version.state == State::Installing => {
                let why = "The object is in an invalid state.";
                Some(refuses(Error::InvalidState, why))
            }
            _ if has_clients => return false,
            Some(delay) if delay > MOST_DELAY => {
                let why = "Service worker self-update limit exceeded.";
                Some(refuses(Error::Abort, why))
            }
            _ => None,
        };
        let Some(done) = refused else {
            let delay = of.delay.unwrap_or_default();
            of.delay = Some((delay * 2).max(DELAY));
            let due = Instant::now() + delay;
            of.delayed.push((due, number, by.document.clone()));
            return true;
        };
        self.does(Act::Answers(number, done));
        true
    }

    /// The time of such an update has come.
    pub(super) fn updates_late(&mut self, key: &str, registration: u32, now: Instant) {
        let Some(of) = self.registration(key, registration) else {
            return;
        };
        let due = of.delayed.extract_if(.., |(due, ..)| *due <= now);
        for (_, number, document) in Vec::from_iter(due) {
            let by = By {
                key,
                document: &document,
                worker: None,
            };
            self.asks_job(number, &by, Does::Updates { registration });
        }
    }

    pub(super) fn asks_job(&mut self, number: u64, by: &By<'_>, does: Does) {
        if let Does::Updates { registration } = does
            && self.is_put_off(number, by, registration)
        {
            return;
        }
        let own = by.document.origin();
        let (scope, job) = match does {
            Does::Registers {
                address,
                scope,
                is_module,
                via_cache,
            } => {
                let (Some(address), Some(scope)) = (checked(&address, own), checked(&scope, own))
                else {
                    return self.does(Act::Answers(number, Done::Apart));
                };
                let job = self.job(Kind::Registers, address, is_module, via_cache);
                (scope, job)
            }
            Does::Updates { registration } | Does::Unregisters { registration } => {
                let kind = match does {
                    Does::Updates { .. } => Kind::Updates,
                    _ => Kind::Unregisters,
                };
                let found = self.registration(by.key, registration);
                let found = found.filter(|of| !of.is_going);
                let found = found.map(|of| (of.scope.clone(), of.newest().map(Version::told)));
                let Some((scope, newest)) = found else {
                    let done = match kind {
                        Kind::Unregisters => Done::Did { is: false },
                        _ => is_gone(""),
                    };
                    return self.does(Act::Answers(number, done));
                };
                let address = newest.map(|of| of.address.to_string());
                let address = address.unwrap_or_default();
                (scope, self.job(kind, address, false, ViaCache::Imports))
            }
            does => unreachable!("{does:?} is no job"),
        };
        let job = Job {
            by: Some(by.document.clone()),
            asked: vec![number],
            ..job
        };
        self.schedules(by.key, scope, job);
    }

    fn job(&mut self, kind: Kind, address: String, is_module: bool, via_cache: ViaCache) -> Job {
        self.jobs += 1;
        Job {
            number: self.jobs,
            kind,
            address,
            is_module,
            via_cache,
            by: None,
            asked: Vec::new(),
            is_answered: false,
            comes: 0,
            is_changed: false,
            scripts: Vec::new(),
        }
    }

    /// "Soft Update".
    pub(super) fn updates(&mut self, key: &str, number: u32) {
        let of = self.registration(key, number);
        let of = of.filter(|of| !of.is_going && of.newest().is_some());
        if let Some(scope) = of.map(|of| of.scope.clone()) {
            let job = self.job(Kind::Updates, String::new(), false, ViaCache::Imports);
            self.schedules(key, scope, job);
        }
    }

    /// "Schedule Job".
    fn schedules(&mut self, key: &str, scope: String, job: Job) {
        let keyed = self.keys.get_mut(key).expect("known before it is asked");
        let queue = keyed.jobs.entry(scope.clone()).or_default();
        match queue.back_mut() {
            Some(last) if last.is_like(&job) && !last.is_answered => last.asked.extend(job.asked),
            Some(_) => queue.push_back(job),
            None => {
                queue.push_back(job);
                self.runs(key, &scope);
            }
        }
    }

    /// The job that is being done for the scope.
    fn current(&mut self, key: &str, scope: &str) -> Option<&mut Job> {
        self.keys.get_mut(key)?.jobs.get_mut(scope)?.front_mut()
    }

    /// "Resolve Job Promise" and "Reject Job Promise".
    fn answers_job(&mut self, key: &str, scope: &str, done: &Done) {
        let Some(job) = self.current(key, scope) else {
            return;
        };
        job.is_answered = true;
        for number in std::mem::take(&mut job.asked) {
            self.does(Act::Answers(number, done.clone()));
        }
    }

    fn fails_job(&mut self, key: &str, scope: &str, error: Error, why: &str) {
        let Some(job) = self.current(key, scope) else {
            return;
        };
        let done = fails(scope, &job.address, job.kind, error, why);
        self.answers_job(key, scope, &done);
        self.finishes(key, scope);
    }

    /// "Finish Job". A registration that never had a worker is none.
    fn finishes(&mut self, key: &str, scope: &str) {
        let Some(keyed) = self.keys.get_mut(key) else {
            return;
        };
        keyed
            .all
            .retain(|of| of.scope != scope || of.newest().is_some());
        let queue = keyed.jobs.get_mut(scope).expect("a job was done");
        queue.pop_front();
        if queue.is_empty() {
            keyed.jobs.remove(scope);
            let left = self.of_scope(key, scope).map(|of| of.number);
            if let Some(number) = left {
                self.goes(key, number);
            }
        } else {
            self.runs(key, scope);
        }
    }

    fn of_scope(&mut self, key: &str, scope: &str) -> Option<&mut Registration> {
        let all = &mut self.keys.get_mut(key)?.all;
        all.iter_mut().find(|of| of.scope == scope)
    }

    /// "Run Job".
    fn runs(&mut self, key: &str, scope: &str) {
        let job = self.current(key, scope).expect("a queue is not empty");
        let (kind, is_module) = (job.kind, job.is_module);
        let (address, via_cache) = (job.address.clone(), job.via_cache);
        match kind {
            Kind::Unregisters => {
                let of = self.of_scope(key, scope).filter(|of| !of.is_going);
                let number = of.map(|of| {
                    of.is_going = true;
                    of.number
                });
                let is = number.is_some();
                if let Some(registration) = number {
                    self.tells(key, Change::Goes { registration });
                    self.does(Act::Keeps(key.to_owned()));
                }
                self.answers_job(key, scope, &Done::Did { is });
                if let Some(number) = number {
                    self.goes(key, number);
                }
                self.finishes(key, scope);
            }
            Kind::Registers => {
                let Some(of) = self.of_scope(key, scope) else {
                    let keyed = self.keys.get_mut(key).expect("just seen");
                    keyed.last += 1;
                    keyed.all.push(Registration {
                        number: keyed.last,
                        scope: scope.to_owned(),
                        via_cache,
                        preload: no_preload(),
                        begins: None,
                        installing: None,
                        waiting: None,
                        active: None,
                        checked: 0,
                        is_going: false,
                        updates: None,
                        delay: None,
                        delayed: Vec::new(),
                    });
                    return self.asks_script(key, scope);
                };
                let is_like =
                    |newest: &Version| newest.address == address && newest.is_module == is_module;
                let is_same = of.newest().is_some_and(is_like)
                    && of.via_cache == via_cache
                    && of.active.is_some();
                let registration = of.number;
                if is_same {
                    if std::mem::replace(&mut of.is_going, false) {
                        self.is_told(key, registration);
                        self.does(Act::Keeps(key.to_owned()));
                    }
                    self.answers_job(
                        key,
                        scope,
                        &Done::Has {
                            registration,
                            answer: 0,
                        },
                    );
                    return self.finishes(key, scope);
                }
                self.asks_script(key, scope);
            }
            Kind::Updates => {
                let of = self.of_scope(key, scope).filter(|of| !of.is_going);
                let newest = of.and_then(|of| {
                    let newest = of.newest()?;
                    Some((newest.address.clone(), newest.is_module, of.via_cache))
                });
                let Some(newest) = newest else {
                    return self.fails_job(key, scope, Error::Type, "Not found");
                };
                let job = self.current(key, scope).expect("just seen");
                (job.address, job.is_module, job.via_cache) = newest;
                self.asks_script(key, scope);
            }
        }
    }

    /// "Update", to the fetch of the worker's script.
    fn asks_script(&mut self, key: &str, scope: &str) {
        let of = self.of_scope(key, scope).expect("the job has one");
        let is_stale = of.newest().is_some() && of.is_stale();
        let job = self.current(key, scope).expect("a job asks");
        job.comes = 1;
        let asks = Asks {
            key: key.to_owned(),
            job: job.number,
            address: job.address.clone(),
            wants: Wants::Itself {
                is_module: job.is_module,
            },
            is_fresh: job.via_cache != ViaCache::All || is_stale,
            worker: job.address.clone(),
            by: job.by.clone(),
        };
        self.does(Act::Asks(asks));
    }

    /// This came of what a job asked for. `is_cached`: no server was asked.
    pub fn came(&mut self, asks: &Asks, came: Result<Script, Fault>, is_cached: bool) {
        let key = &asks.key;
        let queues = self.keys.get(key).into_iter().flat_map(|of| &of.jobs);
        let mut queues =
            queues.filter(|(_, queue)| queue.front().is_some_and(|job| job.number == asks.job));
        let Some(scope) = queues.next().map(|(scope, _)| scope.clone()) else {
            return;
        };
        let (key, scope) = (&key[..], &scope[..]);
        match asks.wants {
            Wants::Itself { .. } => self.came_itself(key, scope, came, is_cached),
            Wants::Imported | Wants::Module => {
                // One that did not come changes nothing.
                if let Ok(script) = came {
                    let is_other = self.is_other(key, scope, &script);
                    let job = self.current(key, scope).expect("just seen");
                    job.is_changed |= is_other;
                    job.scripts.push(Arc::new(script));
                }
            }
        }
        let Some(job) = self
            .current(key, scope)
            .filter(|job| job.number == asks.job)
        else {
            return;
        };
        job.comes -= 1;
        if job.comes > 0 {
            return;
        }
        if job.is_changed {
            return self.begins(key, scope);
        }
        let (via_cache, kind) = (job.via_cache, job.kind);
        let of = self.of_scope(key, scope).expect("the job has one");
        (of.via_cache, of.is_going) = (via_cache, of.is_going && kind != Kind::Registers);
        let registration = of.number;
        self.is_told(key, registration);
        self.answers_job(
            key,
            scope,
            &Done::Has {
                registration,
                answer: 0,
            },
        );
        self.does(Act::Keeps(key.to_owned()));
        self.finishes(key, scope);
    }

    /// Whether the newest worker has other bytes at this address, or none.
    fn is_other(&mut self, key: &str, scope: &str, script: &Script) -> bool {
        let of = self.of_scope(key, scope).expect("the job has one");
        let newest = of.newest().into_iter();
        let mut all = newest.flat_map(|of| &of.scripts);
        !all.any(|(of, _)| of.address == script.address && of.body == script.body)
    }

    /// "Update", from the reply for the worker's script on.
    fn came_itself(
        &mut self,
        key: &str,
        scope: &str,
        came: Result<Script, Fault>,
        is_cached: bool,
    ) {
        let script = match came {
            Ok(script) => script,
            Err(fault) => {
                let job = self.current(key, scope).expect("a job asked");
                let is_update = job.kind == Kind::Updates;
                let (error, why) = match fault {
                    Fault::Status(status) => (
                        Error::Type,
                        &format!(
                            "A bad HTTP response code ({status}) was received when fetching the script."
                        )[..],
                    ),
                    // As Chrome 159 tells the two.
                    Fault::Redirect => (
                        if is_update {
                            Error::Type
                        } else {
                            Error::Security
                        },
                        "The script resource is behind a redirect, which is disallowed.",
                    ),
                    Fault::Network => (
                        Error::Type,
                        "An unknown error occurred when fetching the script.",
                    ),
                };
                return self.fails_job(key, scope, error, why);
            }
        };
        if let Some(why) = unfit(&script).or_else(|| beyond(scope, &script)) {
            return self.fails_job(key, scope, Error::Security, &why);
        }
        let of = self.of_scope(key, scope).expect("the job has one");
        if !is_cached || of.checked == 0 {
            of.checked = now();
        }
        let job = self.current(key, scope).expect("just seen");
        let (address, is_module) = (job.address.clone(), job.is_module);
        let is_other = self.is_other(key, scope, &script);
        let of = self.of_scope(key, scope).expect("just seen");
        let newest = of.newest();
        let newest = newest.filter(|of| of.address == address && of.is_module == is_module);
        let is_changed = is_other || newest.is_none();
        let imports = newest.filter(|_| !is_changed).into_iter();
        let imports = imports.flat_map(|of| &of.scripts);
        let imports: Vec<String> = imports
            .map(|(of, _)| of.address.clone())
            .filter(|of| *of != address)
            .collect();
        let is_stale = of.is_stale();
        let job = self.current(key, scope).expect("just seen");
        let is_fresh = is_stale || job.via_cache == ViaCache::None;
        job.is_changed = is_changed;
        job.scripts.push(Arc::new(script));
        job.comes += imports.len();
        let (number, by) = (job.number, job.by.clone());
        for import in imports {
            let asks = Asks {
                key: key.to_owned(),
                job: number,
                address: import,
                wants: match is_module {
                    true => Wants::Module,
                    false => Wants::Imported,
                },
                is_fresh,
                worker: address.clone(),
                by: by.clone(),
            };
            self.does(Act::Asks(asks));
        }
    }

    /// "Update", from "let worker be a new service worker" on: its script runs.
    fn begins(&mut self, key: &str, scope: &str) {
        let job = self.current(key, scope).expect("a job has the scripts");
        let (address, is_module) = (job.address.clone(), job.is_module);
        let scripts = std::mem::take(&mut job.scripts).into_iter();
        let scripts = scripts.map(|of| {
            let is_used = of.address == address;
            (of, is_used)
        });
        let scripts = scripts.collect();
        let keyed = self.keys.get_mut(key).expect("just seen");
        keyed.last += 1;
        let worker = keyed.last;
        let of = self.of_scope(key, scope).expect("the job has one");
        of.begins = Some(Version {
            number: worker,
            address,
            is_module,
            state: State::Parsed,
            scripts,
            handles: None,
            skips_waiting: false,
            routes: Default::default(),
            run: Some(super::Run {
                begins: Some(Instant::now() + super::EVENT),
                ..Default::default()
            }),
            held: Vec::new(),
        });
        let key = key.to_owned();
        self.does(Act::Begins(At { key, worker }));
    }

    /// The script of a new worker ran to its end, or not: "Install".
    pub(super) fn is_run(&mut self, at: &At, is_good: bool) {
        let key = &at.key[..];
        let Some(of) = self.of(at) else {
            return;
        };
        let scope = &of.scope.clone()[..];
        if !is_good {
            self.ends(at);
            self.of(at).expect("just seen").begins = None;
            let why = "ServiceWorker script evaluation failed";
            return self.fails_job(key, scope, Error::Type, why);
        }
        let registration = of.number;
        let mut new = of.begins.take().expect("its script ran first now");
        new.state = State::Installing;
        let handles = new.handles.expect("its script ran");
        of.installing = Some(new);
        let Some(job) = self.current(key, scope) else {
            return;
        };
        let (via_cache, kind) = (job.via_cache, job.kind);
        let of = self.of(at).expect("just seen");
        (of.via_cache, of.is_going) = (via_cache, of.is_going && kind != Kind::Registers);
        self.is_told(key, registration);
        self.is_in(at, State::Installing);
        self.answers_job(
            key,
            scope,
            &Done::Has {
                registration,
                answer: 0,
            },
        );
        self.tells(key, Change::Finds { registration });
        match handles.install {
            true => self.sends(at, What::Installs, |number| Event::Installs { number }),
            false => {
                self.is_installed(at, true);
                self.rests(at);
                self.tries(at);
            }
        }
    }

    /// The same behind its event.
    pub(super) fn is_installed(&mut self, at: &At, is_good: bool) {
        let key = &at.key[..];
        let Some(of) = self.of(at) else {
            return;
        };
        let (number, scope) = (of.number, of.scope.clone());
        if !is_good {
            self.ends(at);
            let of = self.of(at).expect("just seen");
            of.installing = None;
            let is_none = of.newest().is_none();
            self.is_told(key, number);
            self.is_in(at, State::Redundant);
            if is_none {
                self.clears(key, number);
            }
            return self.finishes(key, &scope);
        }
        if let Some(waiting) = of.waiting.as_ref().map(|of| of.number) {
            let waiting = At {
                key: key.to_owned(),
                worker: waiting,
            };
            self.ends(&waiting);
            self.is_in(&waiting, State::Redundant);
        }
        let of = self.of(at).expect("just seen");
        let mut new = of.installing.take().expect("it was installed");
        new.scripts.retain(|(_, is_used)| *is_used);
        of.waiting = Some(new);
        self.is_told(key, number);
        self.is_in(at, State::Installed);
        self.does(Act::Keeps(key.to_owned()));
        self.finishes(key, &scope);
    }

    /// The script at this address that the worker has, which its renderer asks for.
    pub fn script(&mut self, at: &At, address: &str) -> Option<Arc<Script>> {
        let version = self.version(at)?;
        let mut all = version.scripts.iter_mut();
        let (script, is_used) = all.find(|(of, _)| of.address == address)?;
        *is_used = true;
        Some(script.clone())
    }

    /// §"importScripts": whether the worker may ask a server for one that it has not. It has no other once it is installed.
    pub fn may_import(&mut self, at: &At) -> Option<bool> {
        let of = self.of(at)?;
        let is_new = [&of.begins, &of.installing].into_iter().flatten();
        let mut is_new = is_new.map(|of| of.number);
        let is_new = is_new.any(|of| of == at.worker);
        // One that never had a worker was not looked at before, so it is stale.
        let is_first = of.waiting.is_none() && of.active.is_none();
        let is_fresh = is_first || of.via_cache == ViaCache::None || of.is_stale();
        is_new.then_some(is_fresh)
    }

    /// A server gave this one for it.
    pub fn imports(&mut self, at: &At, script: Script) {
        let may = self.may_import(at).is_some();
        if let Some(version) = self.version(at).filter(|_| may) {
            version.scripts.push((Arc::new(script), true));
        }
    }

    /// No job of these keys goes on: whoever waits for one hears that.
    pub(super) fn drops_jobs(&mut self, is_its: impl Fn(&str) -> bool) {
        let mut all = Vec::new();
        for (_, keyed) in self.keys.iter_mut().filter(|(key, _)| is_its(key)) {
            for (scope, queue) in std::mem::take(&mut keyed.jobs) {
                all.extend(queue.into_iter().flat_map(|job| {
                    let why = "Operation has been aborted";
                    let done = fails(&scope, &job.address, job.kind, Error::Abort, why);
                    let asked = job.asked.into_iter();
                    asked.map(move |number| (number, done.clone()))
                }));
            }
        }
        for (number, done) in all {
            self.does(Act::Answers(number, done));
        }
    }
}

/// What comes of an update() whose registration is gone.
pub(super) fn is_gone(scope: &str) -> Done {
    fails(scope, "Unknown", Kind::Updates, Error::Type, "Not found")
}

fn fails(scope: &str, address: &str, kind: Kind, error: Error, why: &str) -> Done {
    let does = match kind {
        Kind::Updates => "update",
        Kind::Registers | Kind::Unregisters => "register",
    };
    let why = format!(
        "Failed to {does} a ServiceWorker for scope ('{scope}') with script ('{address}'): {why}"
    );
    Done::Fails {
        error,
        why: Str::cut(&why),
    }
}
