//! The registrations of a storage key as the profile has them: Service Workers §2.3, of which a worker that did not come so far as "installed" is not
//! kept.

use std::sync::Arc;

use apiclient_messages::caches::Head;
use apiclient_messages::routes::{MOST, Route};
use apiclient_messages::service_workers::{Handles, Registration as Told, State};
use apiclient_messages::{Bytes, Field, List, Piece, Str, ToRenderer, Wrong};

use super::{At, Keyed, Registration, Routes, Script, ServiceWorkers, Version};

type Address = Str<{ ToRenderer::ADDRESS }>;

/// The most bytes that a script has, and the most of them.
const SCRIPT: usize = 1 << 28;
const SCRIPTS: usize = 1 << 16;

/// The first of all, by which one of another making is none.
const MAGIC: u32 = 0x5357_0002;

struct Kept {
    of: Told,
    checked: u64,
    waiting: Option<KeptWorker>,
    active: Option<KeptWorker>,
}

struct KeptWorker {
    is_module: bool,
    handles: Handles,
    skips_waiting: bool,
    routes: List<Route, MOST>,
    scripts: List<KeptScript, SCRIPTS>,
}

struct KeptScript {
    address: Address,
    head: Head,
    body: Bytes<SCRIPT>,
}

struct All(List<Kept, SCRIPTS>);

macro_rules! fields {
    ($($name:ident { $($field:ident)* })*) => {
        $(impl Field for $name {
            const MOST: usize = usize::MAX;

            fn write(&self, to: &mut Vec<u8>) {
                $(self.$field.write(to);)*
            }

            fn read(from: &mut Piece<'_>) -> Result<$name, Wrong> {
                Ok($name { $($field: Field::read(from)?,)* })
            }
        })*
    };
}

fields! {
    Kept { of checked waiting active }
    KeptWorker { is_module handles skips_waiting routes scripts }
    KeptScript { address head body }
}

impl Field for All {
    const MOST: usize = usize::MAX;

    fn write(&self, to: &mut Vec<u8>) {
        MAGIC.write(to);
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<All, Wrong> {
        match u32::read(from)? {
            MAGIC => List::read(from).map(All),
            is => Err(Wrong::Long {
                is: is.into(),
                most: 0,
            }),
        }
    }
}

impl Version {
    fn kept(&self) -> Option<KeptWorker> {
        let script = |(of, _): &(Arc<Script>, bool)| {
            Some(KeptScript {
                address: Str::new(&of.address[..])?,
                head: of.head.clone(),
                body: Bytes::new(&of.body[..])?,
            })
        };
        let scripts = self.scripts.iter().map(script);
        Some(KeptWorker {
            is_module: self.is_module,
            handles: self.handles?,
            skips_waiting: self.skips_waiting,
            routes: List::new(self.routes.stated.clone())?,
            scripts: List::new(scripts.collect::<Option<_>>()?)?,
        })
    }

    fn of_kept(number: u32, address: &str, state: State, of: &KeptWorker) -> Version {
        let scripts = of.scripts.iter().map(|of| {
            let script = Script {
                address: of.address.to_string(),
                head: of.head.clone(),
                body: of.body.to_vec(),
            };
            (Arc::new(script), true)
        });
        Version {
            number,
            address: address.to_owned(),
            is_module: of.is_module,
            state,
            scripts: scripts.collect(),
            handles: Some(of.handles),
            skips_waiting: of.skips_waiting,
            routes: Routes::of(of.routes.to_vec()),
            run: None,
            held: Vec::new(),
        }
    }
}

impl ServiceWorkers {
    /// What the profile is to have of the key, or none where that is nothing.
    pub fn kept(&self, key: &str) -> Option<Vec<u8>> {
        let all = self.keys.get(key)?.all.iter();
        let all = all.filter(|of| !of.is_going && (of.waiting.is_some() || of.active.is_some()));
        let all = all.map(|of| {
            Some(Kept {
                of: of.told(),
                checked: of.checked,
                waiting: of.waiting.as_ref().and_then(Version::kept),
                active: of.active.as_ref().and_then(Version::kept),
            })
        });
        let all: Vec<Kept> = all.collect::<Option<_>>()?;
        if all.is_empty() {
            return None;
        }
        let mut bytes = Vec::new();
        All(List::new(all)?).write(&mut bytes);
        Some(bytes)
    }

    /// This is what the profile has of the key. What it says that nothing can read is nothing. A worker that waited for one that a session had is active now.
    pub fn is_known(&mut self, key: &str, kept: Option<&[u8]>) {
        if self.knows(key) {
            return;
        }
        let all = kept.and_then(|kept| Piece::whole::<All>(kept).ok());
        let mut keyed = Keyed::default();
        let all = all.iter().flat_map(|all| all.0.iter());
        for of in all {
            let (told, checked) = (&of.of, of.checked);
            let mut version = |of: &Option<KeptWorker>, state| {
                keyed.last += 1;
                let address = match state {
                    State::Installed => &told.waiting,
                    _ => &told.active,
                };
                let address = &address.as_ref()?.address;
                Some(Version::of_kept(keyed.last, address, state, of.as_ref()?))
            };
            let (waiting, active) = (
                version(&of.waiting, State::Installed),
                version(&of.active, State::Activated),
            );
            keyed.last += 1;
            keyed.all.push(Registration {
                number: keyed.last,
                scope: told.scope.to_string(),
                via_cache: told.via_cache,
                preload: told.preload.clone(),
                begins: None,
                installing: None,
                waiting,
                active,
                checked,
                is_going: false,
                updates: None,
                delay: None,
                delayed: Vec::new(),
            });
        }
        let waiting = keyed.all.iter().filter_map(|of| of.waiting.as_ref());
        let waiting: Vec<u32> = waiting.map(|of| of.number).collect();
        self.keys.insert(key.to_owned(), keyed);
        for worker in waiting {
            self.tries(&At {
                key: key.to_owned(),
                worker,
            });
        }
    }
}
