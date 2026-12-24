//! Where Windows and macOS have their fonts, which is all their settings are.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The directories fonts are in, the system's before the person's.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    pub dirs: Vec<PathBuf>,
}

impl Surroundings {
    /// The machine's directory of fonts, and the one that a person installs a font of their own into.
    #[cfg(windows)]
    pub fn of_the_process() -> Surroundings {
        let under =
            |variable: &str, dir: &str| Some(Path::new(&std::env::var_os(variable)?).join(dir));
        let dirs = [
            under("SystemRoot", "Fonts"),
            under("LOCALAPPDATA", "Microsoft\\Windows\\Fonts"),
        ];
        Surroundings {
            dirs: dirs.into_iter().flatten().collect(),
        }
    }

    /// The system's, those that it downloads, the machine's and the person's.
    #[cfg(target_os = "macos")]
    pub fn of_the_process() -> Surroundings {
        const DOWNLOADED: &str = "/System/Library/AssetsV2";
        let mut dirs = vec![PathBuf::from("/System/Library/Fonts")];
        let downloaded = std::fs::read_dir(DOWNLOADED)
            .into_iter()
            .flatten()
            .flatten();
        let mut downloaded: Vec<_> = downloaded.map(|entry| entry.file_name()).collect();
        downloaded.retain(|name| {
            name.as_encoded_bytes()
                .starts_with(b"com_apple_MobileAsset_Font")
        });
        downloaded.sort();
        dirs.extend(
            downloaded
                .iter()
                .map(|name| Path::new(DOWNLOADED).join(name)),
        );
        dirs.push("/Library/Fonts".into());
        let home = std::env::var_os("HOME").map(PathBuf::from);
        dirs.extend(home.map(|home| home.join("Library/Fonts")));
        Surroundings { dirs }
    }
}

/// What the table of fonts is made by.
#[derive(Debug, Default)]
pub struct Settings {
    pub dirs: Vec<PathBuf>,
    /// These have nothing that could be passed over or refused.
    pub unread: BTreeMap<String, u32>,
    pub refused: Vec<String>,
}

impl Settings {
    pub fn read(around: &Surroundings) -> Settings {
        Settings {
            dirs: around.dirs.clone(),
            ..Settings::default()
        }
    }

    pub fn accepts_file(&self, _path: &Path) -> bool {
        true
    }
}
