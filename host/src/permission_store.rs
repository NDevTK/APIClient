//! What the person allows each site beyond what every page may do, in the one place that all such permissions are kept: by the origin of the
//! page that they have before them, whatever frame of it asks, as Chrome's HostContentSettingsMap has them. Who dismisses a question a few times is
//! not asked again for a while: PermissionDecisionAutoBlocker of components/permissions, 159.0.8154.112. The profile keeps them in one file
//! (apiclient_seal::profile_files), a line for each.

use std::collections::BTreeMap;
use std::path::PathBuf;

use apiclient_messages::visit::{Permission, Permitted};
use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use fetch_metadata::Origin;
use std::fmt;
use url::Url;

use crate::fetch::{origin_of_url, serialized_origin};

const MAGIC: &str = "apiclient-permissions/1";

/// kDefaultDismissalsBeforeBlock, kDefaultIgnoresBeforeBlock and kDefaultEmbargoDays.
const DISMISSALS: u32 = 3;
const IGNORES: u32 = 4;
const EMBARGO: u64 = 7 * 24 * 60 * 60;

pub const NAMES: [(Permission, &str); 3] = [
    (Permission::ClipboardRead, "clipboard-read"),
    (Permission::LocalNetwork, "local-network"),
    (Permission::LoopbackNetwork, "loopback-network"),
];

/// A page's origin that the person can say something about: a tuple origin of the zone's record. An opaque one has none, since no other document
/// is of it and no name says whose it is.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct PermittedOrigin(String);

impl PermittedOrigin {
    pub fn of(origin: &Origin) -> Option<PermittedOrigin> {
        match origin {
            Origin::Tuple { .. } => Some(PermittedOrigin(serialized_origin(origin))),
            Origin::Opaque(_) => None,
        }
    }

    /// As `Display` wrote it.
    pub fn read(text: &str) -> Option<PermittedOrigin> {
        let of = PermittedOrigin::of(&origin_of_url(&Url::parse(text, None)?));
        of.filter(|of| of.0 == text)
    }
}

/// HTML §7.1.1 "Origins", its serialization.
impl fmt::Display for PermittedOrigin {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}

/// What the person said for one permission of one site.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Said {
    Allowed,
    Blocked,
    /// Neither, so many times by closing the question and so many by leaving the page, and until when nothing asks again.
    Nothing {
        dismissed: u32,
        ignored: u32,
        until: u64,
    },
}

/// How a question ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ended {
    Allowed,
    Blocked,
    Dismissed,
    /// The page went, or something else took its place.
    Ignored,
}

pub struct PermissionStore {
    file: StoreFile,
    all: BTreeMap<(PermittedOrigin, &'static str), Said>,
}

pub fn name(of: Permission) -> &'static str {
    let found = NAMES.iter().find(|(own, _)| *own == of);
    found.expect("each has a name").1
}

impl Said {
    fn read(text: &str) -> Option<Said> {
        let words: Vec<&str> = text.split(' ').collect();
        match words[..] {
            ["allow"] => Some(Said::Allowed),
            ["block"] => Some(Said::Blocked),
            ["ask", dismissed, ignored, until] => Some(Said::Nothing {
                dismissed: dismissed.parse().ok()?,
                ignored: ignored.parse().ok()?,
                until: until.parse().ok()?,
            }),
            _ => None,
        }
    }

    fn written(self) -> String {
        match self {
            Said::Allowed => "allow".to_owned(),
            Said::Blocked => "block".to_owned(),
            Said::Nothing {
                dismissed,
                ignored,
                until,
            } => format!("ask {dismissed} {ignored} {until}"),
        }
    }
}

impl PermissionStore {
    /// Those kept at `path`, which need not exist yet.
    pub fn at(path: PathBuf, with: With<'_>) -> PermissionStore {
        let one = |line: &str| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [origin, what, said] = fields[..] else {
                return None;
            };
            let (_, what) = NAMES.iter().find(|(_, name)| *name == what)?;
            Some(((PermittedOrigin::read(origin)?, *what), Said::read(said)?))
        };
        let reads = |text: &str| {
            let mut lines = text.lines();
            lines.next().filter(|first| *first == MAGIC)?;
            lines.map(one).collect::<Option<_>>()
        };
        let (file, all) = StoreFile::open(path, with, reads);
        PermissionStore {
            file,
            all: all.unwrap_or_default(),
        }
    }

    /// What each origin may do by the person's word, or may not: the name of the permission, and which of the two.
    pub fn all(&self) -> impl Iterator<Item = (&PermittedOrigin, &'static str, bool)> {
        self.all
            .iter()
            .filter_map(|((origin, what), said)| match said {
                Said::Allowed => Some((origin, *what, true)),
                Said::Blocked => Some((origin, *what, false)),
                Said::Nothing { .. } => None,
            })
    }

    /// Nobody answered for any site.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.all.clear();
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    /// What holds for a site of this origin at a time in seconds since 1970.
    pub fn of(&self, origin: &PermittedOrigin, what: Permission, now: u64) -> Permitted {
        match self.all.get(&(origin.clone(), name(what))) {
            Some(Said::Allowed) => Permitted::Allowed,
            Some(Said::Blocked) => Permitted::Blocked,
            Some(Said::Nothing { until, .. }) if now < *until => Permitted::Blocked,
            Some(Said::Nothing { .. }) | None => Permitted::Asks,
        }
    }

    /// The question of a site ended so.
    pub fn ended(&mut self, origin: &PermittedOrigin, what: Permission, how: Ended, now: u64) {
        let key = (origin.clone(), name(what));
        let said = match how {
            Ended::Allowed => Said::Allowed,
            Ended::Blocked => Said::Blocked,
            Ended::Dismissed | Ended::Ignored => {
                let (mut dismissed, mut ignored) = match self.all.get(&key) {
                    Some(Said::Nothing {
                        dismissed, ignored, ..
                    }) => (*dismissed, *ignored),
                    _ => (0, 0),
                };
                let is_over = match how {
                    Ended::Dismissed => {
                        dismissed = dismissed.saturating_add(1);
                        dismissed >= DISMISSALS
                    }
                    _ => {
                        ignored = ignored.saturating_add(1);
                        ignored >= IGNORES
                    }
                };
                Said::Nothing {
                    dismissed,
                    ignored,
                    until: if is_over { now + EMBARGO } else { 0 },
                }
            }
        };
        self.all.insert(key, said);
        self.keep();
    }

    /// The site is one that nobody answered yet.
    pub fn forgets(&mut self, origin: &PermittedOrigin, what: Permission) {
        self.all.remove(&(origin.clone(), name(what)));
        self.keep();
    }

    /// What holds for a site by its origin, the name of a permission and a word of `PermissionState`, as a script of the window says. The
    /// site, or none for what is no such thing.
    pub fn is_told(&mut self, origin: &str, name: &str, state: &str) -> Option<PermittedOrigin> {
        let site = PermittedOrigin::read(origin)?;
        let (_, name) = NAMES.iter().find(|of| of.1 == name)?;
        let key = (site.clone(), *name);
        match state {
            "granted" => _ = self.all.insert(key, Said::Allowed),
            "denied" => _ = self.all.insert(key, Said::Blocked),
            "prompt" => _ = self.all.remove(&key),
            _ => return None,
        }
        self.keep();
        Some(site)
    }

    fn keep(&self) {
        let mut text = format!("{MAGIC}\n");
        for ((origin, what), said) in &self.all {
            text.push_str(&format!("{origin}\t{what}\t{}\n", said.written()));
        }
        self.file.is(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    const WHAT: Permission = Permission::ClipboardRead;

    fn site(of: &str) -> PermittedOrigin {
        PermittedOrigin::read(of).expect("an origin")
    }

    #[test]
    fn an_origin_of_no_one_else_is_none_to_the_person() {
        assert_eq!(PermittedOrigin::of(&Origin::Opaque(7)), None);
        let is_read = |text| PermittedOrigin::read(text).is_some();
        assert!(is_read("https://a.test:8443"));
        for text in [
            "null",
            "opaque:7",
            "https://a.test/",
            "https://a.test:443",
            "file:///",
        ] {
            assert!(!is_read(text), "{text}");
        }
    }

    #[test]
    fn a_site_keeps_what_the_person_said_until_they_take_it_back() {
        let mut sessions = Sessions::new("permissions");
        let mut all = sessions.next(PermissionStore::at);
        all.ended(&site("https://a.test"), WHAT, Ended::Allowed, 10);
        all.ended(&site("https://b.test"), WHAT, Ended::Blocked, 10);
        for (state, holds) in [
            ("granted", Permitted::Allowed),
            ("denied", Permitted::Blocked),
            ("prompt", Permitted::Asks),
        ] {
            let own = all.is_told("https://d.test", "clipboard-read", state);
            assert_eq!(all.of(&own.expect("a site"), WHAT, 10), holds);
        }
        assert_eq!(all.is_told("https://d.test", "clipboard", "granted"), None);
        assert_eq!(all.is_told("d.test", "clipboard-read", "granted"), None);
        for at in 0..3 {
            assert_eq!(
                all.of(&site("https://c.test"), WHAT, 10 + at),
                Permitted::Asks
            );
            all.ended(&site("https://c.test"), WHAT, Ended::Dismissed, 10 + at);
        }
        for _ in 0..3 {
            all.ended(&site("https://d.test"), WHAT, Ended::Ignored, 10);
        }
        let mut again = sessions.next(PermissionStore::at);
        let of = |all: &PermissionStore, now| {
            ["a", "b", "c", "d", "e"]
                .map(|name| all.of(&site(&format!("https://{name}.test")), WHAT, now))
        };
        use Permitted::{Allowed, Asks, Blocked};
        assert_eq!(of(&again, 20), [Allowed, Blocked, Blocked, Asks, Asks]);
        assert_eq!(
            again.of(&site("http://a.test"), WHAT, 20),
            Asks,
            "another origin"
        );
        assert_eq!(
            of(&again, 12 + EMBARGO),
            [Allowed, Blocked, Asks, Asks, Asks]
        );
        again.ended(&site("https://d.test"), WHAT, Ended::Ignored, 20);
        for name in ["a", "b", "c"] {
            again.forgets(&site(&format!("https://{name}.test")), WHAT);
        }
        assert_eq!(
            of(&sessions.next(PermissionStore::at), 20),
            [Asks, Asks, Asks, Blocked, Asks]
        );
    }
}
