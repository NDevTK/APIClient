//! Subresource Integrity (https://w3c.github.io/webappsec-subresource-integrity/): whether a response's bytes are the ones a
//! request's integrity metadata names. The zone asks it at the end of Fetch §4.1 Main fetch, for every asker, so a file changed
//! at its server reaches no page that said what it is.
//!
//! The metadata is read as Chrome 159.0.8154.112 reads it (Blink's SubresourceIntegrity::ParseIntegrityAttribute), which is not
//! §3.3.2 Parse metadata's reading: an item with no digest or with a character no digest has is passed over, `sha-256` is
//! `sha256`, and a digest may be written in base64url and with any padding.
//!
//! Named residual. Not covered: an `ed25519` item (Signature-based Integrity), which no response here satisfies. Next diff builds:
//! the `Signature` and `Signature-Input` fields verified over the reply's `Unencoded-Digest`. Absence shows as: a signed script
//! named by its key fails to load where Chrome runs it.

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use sha2::{Digest as _, Sha256, Sha384, Sha512};

/// §3.2 "Cryptographic hash functions", the weakest first, so a later one is a stronger one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Algorithm {
    Sha256,
    Sha384,
    Sha512,
}

impl Algorithm {
    fn digest(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Algorithm::Sha256 => Sha256::digest(bytes).to_vec(),
            Algorithm::Sha384 => Sha384::digest(bytes).to_vec(),
            Algorithm::Sha512 => Sha512::digest(bytes).to_vec(),
        }
    }
}

/// A request's integrity metadata, parsed: what it asks of a response.
#[derive(Default, PartialEq, Eq, Debug)]
pub struct Integrity {
    /// §3.3.3 "Get the strongest metadata from set": the digests of the strongest algorithm named.
    strongest: Option<(Algorithm, Vec<Vec<u8>>)>,
    /// Whether an `ed25519` item asks for a signature.
    signature: bool,
}

/// Base64 with any trailing bits, its padding already taken off.
const LOOSE: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::RequireNone)
        .with_decode_allow_trailing_bits(true),
);

impl Integrity {
    /// §3.3.2 "Parse metadata", as Chrome does it.
    pub fn parse(metadata: &str) -> Integrity {
        const NAMES: [(&str, Option<Algorithm>); 7] = [
            ("sha256-", Some(Algorithm::Sha256)),
            ("sha-256-", Some(Algorithm::Sha256)),
            ("sha384-", Some(Algorithm::Sha384)),
            ("sha-384-", Some(Algorithm::Sha384)),
            ("sha512-", Some(Algorithm::Sha512)),
            ("sha-512-", Some(Algorithm::Sha512)),
            ("ed25519-", None),
        ];
        let mut out = Integrity::default();
        // WTF's IsASCIISpace, which holds the vertical tab too.
        for item in metadata.split(|c: char| c.is_ascii_whitespace() || c == '\x0b') {
            let expression = item.split('?').next().unwrap_or_default();
            let Some((algorithm, value)) = NAMES
                .iter()
                .find_map(|(n, a)| expression.strip_prefix(n).map(|v| (*a, v)))
            else {
                continue;
            };
            let character = |c: char| c.is_ascii_alphanumeric() || "+/=-_".contains(c);
            if value.is_empty() || !value.chars().all(character) {
                continue;
            }
            let Some(algorithm) = algorithm else {
                out.signature = true;
                continue;
            };
            let standard = value
                .trim_end_matches('=')
                .replace('-', "+")
                .replace('_', "/");
            // One that decodes to nothing is still an item, which no bytes match.
            let digest = LOOSE.decode(standard).unwrap_or_default();
            match &mut out.strongest {
                Some((s, _)) if algorithm < *s => {}
                Some((s, digests)) if algorithm == *s => digests.push(digest),
                s => *s = Some((algorithm, vec![digest])),
            }
        }
        out
    }

    /// Whether it asks anything of a response: where it does not, a response nobody may read passes too.
    pub fn asks(&self) -> bool {
        self.signature || self.strongest.is_some()
    }

    /// §3.3.4 "Do bytes match metadataList?".
    pub fn matches(&self, bytes: &[u8]) -> bool {
        !self.signature
            && self
                .strongest
                .as_ref()
                .is_none_or(|(a, digests)| digests.contains(&a.digest(bytes)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &[u8] = b"window.ran=(window.ran||0)+1;\n";
    const RIGHT: &str = "6M3I6q4cCQuUS13xSyGggnL7c2rYEK22Km/q5o2N7mE=";
    const WRONG: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

    /// Each value and whether Chrome 159.0.8154.112 loads a script and a fetch() of BODY that states it.
    #[test]
    fn as_chrome_reads_it() {
        let sha384 = base64::engine::general_purpose::STANDARD.encode(Sha384::digest(BODY));
        let sha512 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha512::digest(BODY));
        let (r, w) = (RIGHT, WRONG);
        for (value, loads) in [
            (format!("sha256-{r}"), true),
            (format!("sha256-{w}"), false),
            (format!("sha256-{w} sha384-{sha384}"), true),
            (format!("sha256-{r} sha384-{w}"), false),
            (format!("sha256-{w} sha256-{r}"), true),
            (format!("md5-{w}"), true),
            (String::new(), true),
            ("  ".to_owned(), true),
            ("sha256".to_owned(), true),
            ("sha256-".to_owned(), true),
            (format!("SHA256-{w}"), true),
            (format!("sha-256-{w}"), false),
            (format!("sha-256-{r}"), true),
            (format!("sha512-{sha512}"), true),
            (format!("sha256-{}", r.trim_end_matches('=')), true),
            (format!("sha256-{r}="), true),
            (format!("sha256-{r}-x"), false),
            (format!("sha256-{r}?x?y"), true),
            (format!("sha256-{w}?x"), false),
            (format!("md5-a\tsha256-{w}\n"), false),
            (format!("md5-a\x0bsha256-{w}"), false),
            (format!("md5-a\x0csha256-{w}"), false),
            ("sha256-!!!!".to_owned(), true),
            (format!("sha512-!!!! sha256-{r}"), true),
            (format!("sha512-!!!! sha256-{w}"), false),
            ("sha256-abcd".to_owned(), false),
            (format!("sha256-{r}\x01x"), true),
            (format!("ed25519-{w}"), false),
            (format!("ed25519-{w} sha256-{r}"), false),
            (format!("?sha256-{w}"), true),
            (format!("-{w}"), true),
            (format!("sha384 sha256-{r}"), true),
        ] {
            assert_eq!(Integrity::parse(&value).matches(BODY), loads, "{value:?}");
        }
        assert!(!Integrity::parse("md5-x").asks());
        assert!(Integrity::parse(&format!("sha256-{w}")).asks());
    }
}
