//! The search engine that the person chose, as the profile keeps it: one file, a first line naming the format and below it the engine's name and
//! its address. There is none before they chose, so that nobody's words go to an engine that they did not name.

use std::path::{Path, PathBuf};

use apiclient_zone::omnibox::Engine;

const MAGIC: &str = "apiclient-search-engine/1";

pub struct SearchEngine {
    path: PathBuf,
    own: Option<Engine>,
}

impl SearchEngine {
    /// The one kept at `path`, a file the profile names; it need not exist yet. One that this host did not write in this format is a corrupt
    /// profile, which the host refuses to start on.
    pub fn at(path: &Path) -> SearchEngine {
        let own = match std::fs::read_to_string(path) {
            Ok(text) => Some(read(&text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => panic!("{} cannot be read: {e}", path.display()),
        };
        let own = own
            .map(|own| own.unwrap_or_else(|| panic!("{} holds no search engine", path.display())));
        SearchEngine {
            path: path.to_owned(),
            own,
        }
    }

    pub fn own(&self) -> Option<&Engine> {
        self.own.as_ref()
    }

    pub fn chooses(&mut self, engine: Engine) {
        let text = format!("{MAGIC}\n{}\t{}\n", engine.name, engine.address());
        let new = self.path.with_extension("new");
        std::fs::write(&new, text)
            .and_then(|()| std::fs::rename(&new, &self.path))
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.own = Some(engine);
    }
}

fn read(text: &str) -> Option<Engine> {
    let (name, address) = text.strip_prefix(MAGIC)?.trim().split_once('\t')?;
    let mut named = Engine::all();
    let named = named.find(|of| of.name == name && of.address() == address);
    named.or_else(|| Engine::at(address))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_kept() {
        let path = std::env::temp_dir().join(format!("search-engine-{}", std::process::id()));
        let mut kept = SearchEngine::at(&path);
        assert_eq!(kept.own(), None);
        for engine in Engine::all().chain(Engine::at("https://find.test/?q=%s")) {
            kept.chooses(engine.clone());
            assert_eq!(SearchEngine::at(&path).own(), Some(&engine));
        }
        std::fs::remove_file(&path).expect("it was written");
    }
}
