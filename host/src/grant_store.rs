//! The person's egress grants as the profile keeps them across sessions (apiclient_seal::profile_files): the per-origin table egress_policy's
//! Zone holds, one row per line, `origin TAB name TAB value SPACE value...`, after a first line naming the
//! format. It is read once at start and stated through Zone::state_row before any question reads the table, and
//! written whole after each change the person confirms. Values a later build no longer knows are dropped by state_row, never asserted.

use std::path::PathBuf;

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use apiclient_zone::egress_policy::Zone;
use apiclient_zone::egress_url::widenable;

/// The text's first line: the format's name and version.
const MAGIC: &str = "apiclient-egress-grants/1";

/// An origin, a name of the table, and its values.
type Row = (String, String, Vec<String>);

pub struct GrantStore {
    file: StoreFile,
    /// What was read, until it is stated.
    rows: Vec<Row>,
}

fn read(text: &str) -> Option<Vec<Row>> {
    let mut lines = text.lines();
    lines.next().filter(|first| *first == MAGIC)?;
    let row = |line: &str| {
        let [origin, name, values] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
        widenable(origin).is_none().then_some(())?;
        let values = values.split(' ').map(str::to_owned).collect();
        Some((origin.to_owned(), name.to_owned(), values))
    };
    lines.map(row).collect()
}

impl GrantStore {
    /// The store at `path`, which need not exist yet. Where it does not open nothing is granted.
    pub fn at(path: PathBuf, with: With<'_>) -> GrantStore {
        let (file, rows) = StoreFile::open(path, with, read);
        GrantStore {
            file,
            rows: rows.unwrap_or_default(),
        }
    }

    /// One that has nothing and keeps nothing.
    #[cfg(test)]
    pub fn none() -> GrantStore {
        GrantStore {
            file: StoreFile::nowhere(),
            rows: Vec::new(),
        }
    }

    /// The stored table stated to `zone`, and the table marked stated.
    pub fn state(&mut self, zone: &mut Zone) {
        for (origin, name, values) in std::mem::take(&mut self.rows) {
            let values: Vec<&str> = values.iter().map(String::as_str).collect();
            zone.state_row(&origin, &name, &values);
        }
        zone.stated();
    }

    /// `zone`'s table written over the stored one.
    pub fn save(&self, zone: &Zone) {
        let mut text = format!("{MAGIC}\n");
        for (origin, name, values) in zone.table() {
            text.push_str(&format!("{origin}\t{name}\t{}\n", values.join(" ")));
        }
        self.file.is(text);
    }

    /// Nothing is granted any more.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    /// A saved table states the same table back, and an absent file states the empty one.
    #[test]
    fn a_table_round_trips() {
        let mut sessions = Sessions::new("grants");
        let mut s = sessions.next(GrantStore::at);
        let mut z = Zone::new();
        s.state(&mut z);
        assert!(z.table().is_empty());
        z.permit("https://a.test", "provenance", "forced", true);
        z.permit("https://a.test", "provenance", "derived", true);
        z.permit("https://b.test:8443", "method", "GET", true);
        s.save(&z);
        let mut again = Zone::new();
        sessions.next(GrantStore::at).state(&mut again);
        assert_eq!(again.table(), z.table());
        assert_eq!(z.table().len(), 2);
    }
}
