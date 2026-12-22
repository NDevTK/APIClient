//! Chromium url/url_idna_icu.cc at 159.0.8154.112: IDNToASCII, UTS 46 ToASCII as URL Standard §3.3 IDNA's
//! domain to ASCII runs it with beStrict false, on the idna crate's UTS 46 over ICU4X data.
//!
//! url_idna_icu.cc opens ICU's UTS 46 with CheckBidi, CheckJoiners (kUseIDNAContextJRules is enabled by
//! default) and nontransitional processing, without UseSTD3ASCIIRules, and masks the CheckHyphens and
//! VerifyDnsLength errors. The idna crate always checks Bidi and joiners and never maps deviations, so
//! `AsciiDenyList::EMPTY`, `Hyphens::Allow` and `DnsLength::Ignore` are that configuration. Its data is pinned
//! to Unicode 17.0, Chrome 155's ICU 78.2 version (Cargo.toml).
//!
//! The two differ in the Punycode length limits both take from ICU-13727, which `icu_punycode_limits` applies.

use icu_normalizer::uts46::Uts46MapperBorrowed;
use idna::AsciiDenyList;
use idna::uts46::{DnsLength, Hyphens, Uts46};

/// ICU punycode.cpp's ENCODE_MAX_CODE_UNITS: u_strToPunycode refuses a longer label, counted in UTF-16 units.
const ENCODE_MAX_CODE_UNITS: usize = 1000;

/// The idna crate's PUNYCODE_ENCODE_MAX_INPUT_LENGTH, which it applies to every non-ASCII label in scalar
/// values, a decoded ACE label included.
const IDNA_MAX_NON_ASCII_LABEL_CHARS: usize = 1000;

/// ICU's verdict where its Punycode limits and the idna crate's differ, over the labels of `src` as UTS 46
/// mapping and normalization leave them. ICU encodes a label that is not ACE with u_strToPunycode, which fails
/// beyond ENCODE_MAX_CODE_UNITS UTF-16 units; idna counts scalar values. Some(false) is ICU's failure.
fn icu_punycode_limits(src: &str) -> Option<bool> {
    let mapped: String = Uts46MapperBorrowed::new()
        .map_normalize(src.chars())
        .collect();
    for label in mapped.split('.') {
        if let Some(ace) = label.strip_prefix("xn--")
            && ace.is_ascii()
        {
            // ICU decodes an ACE label of up to DECODE_MAX_CHARS units, as idna does, and keeps it however long
            // its decoded form is; idna refuses one longer than its non-ASCII label limit.
            if idna::punycode::decode(ace).is_some_and(|d| d.len() > IDNA_MAX_NON_ASCII_LABEL_CHARS)
            {
                apiclient_check::dfail!(
                    "IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the \
                     idna crate refuses it; build UTS 46 label validation without idna's length limit"
                );
            }
        } else if !label.is_ascii() && label.encode_utf16().count() > ENCODE_MAX_CODE_UNITS {
            return Some(false);
        }
    }
    None
}

/// IDNToASCII: `src`, a host name with no escapes left, converted to ASCII by UTS 46 ToASCII into `output`,
/// which must be empty. False on any UTS 46 error the configuration keeps, and when the result is empty (the
/// URL Standard's failure for an empty domain, which keeps `http://abc..def/` while refusing `http:///`).
pub fn idn_to_ascii(src: &[u16], output: &mut Vec<u16>) -> bool {
    debug_assert!(output.is_empty(), "IDNToASCII writes into an empty output");
    // ICU maps an unpaired surrogate to U+FFFD with UIDNA_ERROR_DISALLOWED, which no mask clears.
    let Ok(src) = String::from_utf16(src) else {
        return false;
    };
    if let Some(verdict) = icu_punycode_limits(&src) {
        return verdict;
    }
    let Ok(ascii) = Uts46::new().to_ascii(
        src.as_bytes(),
        AsciiDenyList::EMPTY,
        Hyphens::Allow,
        DnsLength::Ignore,
    ) else {
        return false;
    };
    if ascii.is_empty() {
        return false;
    }
    output.extend(ascii.encode_utf16());
    true
}
