//! What a server has the browser take away: Clear Site Data §3.1 "The Clear-Site-Data HTTP Response Header Field", as
//! content::ClearSiteDataHandler::ParseHeader reads it (159.0.8154.112).
//!
//! Residual. Not covered: `"clientHints"`, `"prefetchCache"` and `"prerenderCache"`, of which this browser has none, and `"storage:<name>"`. The next
//! diff builds: each with what it takes away. Absence shows as: a storage bucket that is there behind an answer that named it.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    /// Those of the whole site.
    pub cookies: bool,
    /// All that the storage key keeps.
    pub storage: bool,
    /// What the HTTP cache has of the origin.
    pub cache: bool,
}

/// `values`: of each header of the name.
pub fn cleared<'a>(values: impl Iterator<Item = &'a [u8]>) -> Cleared {
    let all: Vec<&[u8]> = values.collect();
    let mut cleared = Cleared::default();
    if !all.iter().all(|of| of.is_ascii()) {
        return cleared;
    }
    for of in all.iter().flat_map(|of| of.split(|byte| *byte == b',')) {
        let of = of.trim_ascii();
        let is_all = of == b"\"*\"";
        cleared.cookies |= is_all || of == b"\"cookies\"";
        cleared.storage |= is_all || of == b"\"storage\"";
        cleared.cache |= is_all || of == b"\"cache\"";
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cases of clear_site_data_handler_unittest.cc.
    #[test]
    fn the_header_is_read_as_chrome_reads_it() {
        for (header, [cookies, storage, cache]) in [
            ("\"cookies\"", [true, false, false]),
            ("\"storage\"", [false, true, false]),
            ("\"cache\"", [false, false, true]),
            ("\"*\"", [true; 3]),
            ("\"cookies\", \"storage\"", [true, true, false]),
            ("\"cache\"   ,\"cookies\"", [true, false, true]),
            ("\"cookies\", \"wrong\"", [true, false, false]),
            ("\"wrong\", \"*\"", [true; 3]),
            ("", [false; 3]),
            ("\"unclosed quote", [false; 3]),
            ("\"passwords\"", [false; 3]),
            ("cookies", [false; 3]),
            ("[ \"list\" ]", [false; 3]),
            ("\"cookies\", \"\u{e9}\"", [false; 3]),
        ] {
            let wanted = Cleared {
                cookies,
                storage,
                cache,
            };
            assert_eq!(cleared([header.as_bytes()].into_iter()), wanted, "{header}");
        }
    }
}
