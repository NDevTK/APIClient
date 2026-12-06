//! The person's egress grants as the profile keeps them across sessions: the per-origin table egress_policy's
//! Zone holds, one row per line, `origin TAB name TAB value SPACE value...`, after a first line naming the
//! format. It is read once at start and stated through Zone::state_row before any question reads the table, and
//! rewritten whole by rename after each change the person confirms, so a crash leaves the old table or the new
//! one. Values a later build no longer knows are dropped by state_row, never asserted.

use std::path::{Path, PathBuf};

use apiclient_zone::egress_policy::Zone;

/// The file's first line: the format's name and version.
const MAGIC: &str = "apiclient-egress-grants/1";

pub struct GrantStore {
    path: PathBuf,
}

impl GrantStore {
    /// The store at `path`, a file the profile names; it need not exist yet.
    pub fn open(path: &Path) -> GrantStore {
        GrantStore {
            path: path.to_owned(),
        }
    }

    /// The stored table stated to `zone`, and the table marked stated. A file this host did not write in this
    /// format is a corrupt profile, which the host refuses to start on rather than run with grants it cannot
    /// read.
    pub fn state(&self, zone: &mut Zone) {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("{} cannot be read: {e}", self.path.display()),
        };
        let mut lines = text.lines();
        if let Some(first) = lines.next() {
            assert!(
                first == MAGIC,
                "{} is not a grant table this host wrote: its first line is {first:?}",
                self.path.display()
            );
        }
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            let [origin, name, values] = fields[..] else {
                panic!(
                    "{} holds a row that is not `origin, name, values`: {line:?}",
                    self.path.display()
                );
            };
            let values: Vec<&str> = values.split(' ').collect();
            zone.state_row(origin, name, &values);
        }
        zone.stated();
    }

    /// `zone`'s table written over the stored one.
    pub fn save(&self, zone: &Zone) {
        let mut text = format!("{MAGIC}\n");
        for (origin, name, values) in zone.table() {
            text.push_str(&format!("{origin}\t{name}\t{}\n", values.join(" ")));
        }
        let tmp = self
            .path
            .with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&tmp, &text)
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", tmp.display()));
        std::fs::rename(&tmp, &self.path).unwrap_or_else(|e| {
            panic!(
                "{} cannot replace {}: {e}",
                tmp.display(),
                self.path.display()
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> GrantStore {
        let dir = std::env::temp_dir().join(format!(
            "apiclient-grant-store-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        GrantStore::open(&dir.join("Egress Grants"))
    }

    /// A saved table states the same table back, and an absent file states the empty one.
    #[test]
    fn a_table_round_trips() {
        let s = store("round-trip");
        let mut z = Zone::new();
        s.state(&mut z);
        assert!(z.table().is_empty());
        z.permit("https://a.test", "provenance", "forced", true);
        z.permit("https://a.test", "provenance", "derived", true);
        z.permit("https://b.test:8443", "method", "GET", true);
        s.save(&z);
        let mut again = Zone::new();
        s.state(&mut again);
        assert_eq!(again.table(), z.table());
        assert_eq!(
            std::fs::read_to_string(&s.path).unwrap(),
            "apiclient-egress-grants/1\nhttps://a.test\tprovenance\tderived forced\n\
             https://b.test:8443\tmethod\tGET\n"
        );
    }

    #[test]
    #[should_panic(expected = "not a grant table")]
    fn another_file_is_refused() {
        let s = store("another");
        std::fs::write(&s.path, "something else\n").unwrap();
        s.state(&mut Zone::new());
    }
}
