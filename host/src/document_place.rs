//! Where a document stands: its URL and its origin, which are one fact. The cookies that a document writes go by its URL and what it may read by
//! its origin, so a URL of one server under the origin of another would give a page the other's name.

use crate::fetch::origin_of_url;
use fetch_metadata::Origin;
use std::sync::Arc;
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentPlace {
    url: String,
    origin: Origin,
    /// HTML §8.1.3.1 "creation URL", where it is another.
    created: Option<Arc<str>>,
}

impl DocumentPlace {
    /// HTML §7.3.2.1 "determine the origin": a document that a server sent is of its URL's origin, or in a sandbox of one that is no one else's.
    /// One with another scheme has its origin from who made it.
    pub fn new(url: String, origin: Origin) -> DocumentPlace {
        let is = Url::parse(&url, None);
        let is = is.unwrap_or_else(|| panic!("a document stands at {url:?}, which is no URL"));
        if matches!(is.scheme(), "http" | "https") && !matches!(origin, Origin::Opaque(_)) {
            assert_eq!(
                origin_of_url(&is),
                origin,
                "a document of this origin stands at {url:?}"
            );
        }
        DocumentPlace {
            url,
            origin,
            created: None,
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    pub fn created(&self) -> &str {
        self.created.as_deref().unwrap_or(&self.url)
    }

    /// The same document at another URL.
    pub fn at(&self, url: String) -> DocumentPlace {
        let created = Some(self.created().into());
        DocumentPlace {
            created: created.filter(|of: &Arc<str>| **of != url),
            ..DocumentPlace::new(url, self.origin.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(of: &str) -> Origin {
        origin_of_url(&Url::parse(of, None).expect("an address"))
    }

    #[test]
    fn a_document_stands_in_its_origin() {
        let own = origin("https://a.test/");
        let place = DocumentPlace::new("https://a.test/b".into(), own.clone());
        assert_eq!(
            place.at("https://a.test/c".into()).url(),
            "https://a.test/c"
        );
        let other = place.at("https://a.test/c".into());
        assert_eq!(other.at("https://a.test/d".into()).created(), place.url());
        DocumentPlace::new("about:blank".into(), own);
        DocumentPlace::new("https://a.test/".into(), Origin::Opaque(1));
    }

    #[test]
    #[should_panic(expected = "a document of this origin stands at")]
    fn it_stands_at_no_address_of_another() {
        DocumentPlace::new("https://bank.example/".into(), origin("https://a.test/"));
    }

    #[test]
    #[should_panic(expected = "which is no URL")]
    fn it_stands_at_an_address() {
        DocumentPlace::new("x".into(), Origin::Opaque(1));
    }
}
