//! How large the person has each site, as Chrome's HostZoomMap has it: one zoom for all documents of a host, whatever its scheme and port. The
//! profile keeps them in one file (apiclient_seal::profile_files), a line for each.

use std::collections::BTreeMap;
use std::path::PathBuf;

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use url::Url;

const MAGIC: &str = "apiclient-zoom-levels/1";

/// Hundredths of the size that a page has by itself, and what that is one of the steps by: kPresetZoomFactors of
/// components/zoom/page_zoom_constants.cc.
const WHOLE: u32 = 100;
const STEPS: [u32; 17] = [
    25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
];

/// What the person does to the zoom of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zooms {
    In,
    Out,
    Reset,
}

pub struct ZoomLevels {
    file: StoreFile,
    /// Those of the hosts that have another than `WHOLE`.
    all: BTreeMap<String, u32>,
}

impl ZoomLevels {
    /// Those kept at `path`, which need not exist yet.
    pub fn at(path: PathBuf, with: With<'_>) -> ZoomLevels {
        let one = |line: &str| {
            let (host, hundredths) = line.rsplit_once('\t')?;
            let hundredths = hundredths.parse().ok()?;
            let is_step = STEPS.contains(&hundredths) && hundredths != WHOLE;
            is_step.then(|| (host.to_owned(), hundredths))
        };
        let reads = |text: &str| {
            let mut lines = text.lines();
            lines.next().filter(|first| *first == MAGIC)?;
            lines.map(one).collect::<Option<_>>()
        };
        let (file, all) = StoreFile::open(path, with, reads);
        ZoomLevels {
            file,
            all: all.unwrap_or_default(),
        }
    }

    /// Each host that has one, with it in hundredths.
    pub fn all(&self) -> impl Iterator<Item = (&str, u32)> {
        self.all.iter().map(|(host, of)| (&host[..], *of))
    }

    /// The host has none any more.
    pub fn forgets(&mut self, host: &str) {
        if self.all.remove(host).is_some() {
            self.keep();
        }
    }

    /// No site has another than a page has by itself.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.all.clear();
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    /// That of the site of an address, in hundredths.
    pub fn of(&self, address: &str) -> u32 {
        self.all.get(&site(address)).copied().unwrap_or(WHOLE)
    }

    /// How many times as large as by itself what stands there is.
    pub fn factor(&self, address: &str) -> f64 {
        match self.of(address) {
            33 => 1.0 / 3.0,
            67 => 2.0 / 3.0,
            hundredths => f64::from(hundredths) / f64::from(WHOLE),
        }
    }

    /// Whether the site has another zoom by this.
    pub fn does(&mut self, zooms: Zooms, address: &str) -> bool {
        let was = self.of(address);
        let mut steps = STEPS.into_iter();
        let new = match zooms {
            Zooms::In => steps.find(|step| *step > was),
            Zooms::Out => steps.rfind(|step| *step < was),
            Zooms::Reset => Some(WHOLE),
        };
        let Some(new) = new.filter(|new| *new != was) else {
            return false;
        };
        match new {
            WHOLE => self.all.remove(&site(address)),
            new => self.all.insert(site(address), new),
        };
        self.keep();
        true
    }

    fn keep(&self) {
        let mut text = format!("{MAGIC}\n");
        for (host, hundredths) in &self.all {
            text.push_str(&format!("{host}\t{hundredths}\n"));
        }
        self.file.is(text);
    }
}

/// net::GetHostOrSpecFromURL: the host of an address, or all of it but for the fragment where it has none. No tab or line end is in either.
fn site(address: &str) -> String {
    let url = Url::parse(address, None);
    let host = url.as_ref().and_then(|url| url.host_str());
    let host = host.map(str::to_owned).filter(|host| !host.is_empty());
    let whole = address.split('#').next().unwrap_or_default();
    host.unwrap_or_else(|| whole.replace(['\t', '\r', '\n'], ""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    #[test]
    fn a_site_has_its_zoom_again() {
        let mut sessions = Sessions::new("zoom-levels");
        let mut zooms = sessions.next(ZoomLevels::at);
        assert!(zooms.does(Zooms::In, "https://a.test/x"));
        assert!(zooms.does(Zooms::In, "http://a.test:8000/"));
        assert!(zooms.does(Zooms::Out, "https://b.test/"));
        assert!(zooms.does(Zooms::Out, "file:///tmp/a#b"));
        assert!(!zooms.does(Zooms::Reset, "https://c.test/"));
        let mut again = sessions.next(ZoomLevels::at);
        let all = |zooms: &ZoomLevels| {
            [
                "https://a.test/y",
                "https://b.test/",
                "file:///tmp/a",
                "https://c.test/",
            ]
            .map(|of| zooms.of(of))
        };
        assert_eq!(all(&again), [125, 90, 90, 100]);
        assert!(again.does(Zooms::Reset, "https://a.test/"));
        for _ in 0..STEPS.len() {
            again.does(Zooms::Out, "https://b.test/");
        }
        assert_eq!(again.factor("https://b.test/"), 0.25);
        assert_eq!(all(&sessions.next(ZoomLevels::at)), [100, 25, 90, 100]);
    }
}
