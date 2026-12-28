//! The width the person gave the solver panel, as the profile keeps it across sessions: one file, a first line naming the
//! format and the width in CSS pixels under it, written over by rename so a crash leaves the old width or the new one.
//! A second file is there while the panel is shut.

use std::path::{Path, PathBuf};

const MAGIC: &str = "apiclient-panel-width/1";

#[derive(Clone)]
pub struct PanelWidth {
    path: PathBuf,
}

impl PanelWidth {
    /// The width kept at `path`, a file the profile names; it need not exist yet.
    pub fn at(path: &Path) -> PanelWidth {
        PanelWidth {
            path: path.to_owned(),
        }
    }

    /// The kept width, None before the person gave one. A file this host did not write in this format is a corrupt
    /// profile, which the host refuses to start on.
    pub fn read(&self) -> Option<u32> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => panic!("{} cannot be read: {e}", self.path.display()),
        };
        let width = text.strip_prefix(MAGIC).and_then(|t| t.trim().parse().ok());
        assert!(
            width.is_some(),
            "{} is no panel width this host wrote",
            self.path.display()
        );
        width
    }

    fn shut(&self) -> PathBuf {
        self.path.with_extension("shut")
    }

    pub fn is_shut(&self) -> bool {
        self.shut().exists()
    }

    /// The person shut the panel, or opened it.
    pub fn shuts(&self, is_shut: bool) {
        let path = self.shut();
        let done = match is_shut {
            true => std::fs::write(&path, ""),
            false => std::fs::remove_file(&path).or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            }),
        };
        done.unwrap_or_else(|e| panic!("{} cannot be kept: {e}", path.display()));
    }

    pub fn write(&self, width: u32) {
        let new = self.path.with_extension("new");
        std::fs::write(&new, format!("{MAGIC}\n{width}\n"))
            .and_then(|()| std::fs::rename(&new, &self.path))
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_is_kept() {
        let path = std::env::temp_dir().join(format!("panel-width-{}", std::process::id()));
        let kept = PanelWidth::at(&path);
        assert_eq!(kept.read(), None);
        kept.write(612);
        kept.write(480);
        assert_eq!(PanelWidth::at(&path).read(), Some(480));
        std::fs::remove_file(&path).expect("the file just written");
        assert!(!kept.is_shut());
        kept.shuts(true);
        assert!(PanelWidth::at(&path).is_shut());
        kept.shuts(false);
        kept.shuts(false);
        assert!(!PanelWidth::at(&path).is_shut());
    }
}
