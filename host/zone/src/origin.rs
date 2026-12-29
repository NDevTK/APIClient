//! The origin of a request's address, as the headers and the records name it.

use url::{Origin, Url};

/// URL §4.7 Origin, serialized per HTML §7.1.1 Origins. The "blob" arm has no blob URL entry here, since this zone holds no blob URL
/// store, so it is the origin of the URL its path serializes to when that is http(s), and opaque otherwise. A file's origin, which
/// the standard leaves open, is opaque here too.
pub fn origin_serialization(u: &Url) -> String {
    let origin = u.origin();
    match &origin {
        Origin::Tuple { scheme, .. }
            if u.scheme() != "blob" || matches!(&scheme[..], "http" | "https") =>
        {
            origin.to_string()
        }
        _ => "null".to_owned(),
    }
}
