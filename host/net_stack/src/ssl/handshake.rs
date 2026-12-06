//! What BoringSSL's ssl/handshake.cc shares between handshake messages: the extensions block parser (RFC 8446
//! §4.2 Extensions).

use super::bytestring::Cbs;
use super::tls_record::{
    Reason, SSL_AD_DECODE_ERROR, SSL_AD_ILLEGAL_PARAMETER, SSL_AD_UNSUPPORTED_EXTENSION, SslError,
};

/// An extension a message may carry: its type, and whether this message allows it (SSLExtension). A type
/// listed but not allowed is refused as unsolicited, as one not listed is unless unknown types are ignored.
#[derive(Clone, Copy, Debug)]
pub struct SslExtension {
    pub ext_type: u16,
    pub allowed: bool,
}

impl SslExtension {
    pub const fn new(ext_type: u16) -> Self {
        Self {
            ext_type,
            allowed: true,
        }
    }
}

/// ssl_parse_extensions: each of `wanted`'s bodies in `extensions`, or None where it is absent. A block that
/// does not parse is decode_error, a repeated type illegal_parameter, and an unexpected one
/// unsupported_extension (RFC 8446 §4.2: a client must refuse an extension it did not offer).
pub fn ssl_parse_extensions<'a, const N: usize>(
    extensions: Cbs<'a>,
    wanted: [SslExtension; N],
    ignore_unknown: bool,
) -> Result<[Option<Cbs<'a>>; N], SslError> {
    debug_assert!(
        !ignore_unknown || wanted.iter().all(|e| e.allowed),
        "a disallowed extension is only refused when unknown extensions are"
    );
    let mut found = [None; N];
    let mut c = extensions;
    while !c.is_empty() {
        let (Some(ext_type), Some(data)) = (c.get_u16(), c.get_u16_length_prefixed()) else {
            return Err(SslError::alert(Reason::PARSE_TLSEXT, SSL_AD_DECODE_ERROR));
        };
        let Some(i) = wanted
            .iter()
            .position(|e| e.ext_type == ext_type && e.allowed)
        else {
            if ignore_unknown {
                continue;
            }
            return Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION,
            ));
        };
        if found[i].is_some() {
            return Err(SslError::alert(
                Reason::DUPLICATE_EXTENSION,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        found[i] = Some(data);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: SslExtension = SslExtension::new(1);
    const B: SslExtension = SslExtension::new(2);

    fn parse(block: &[u8], ignore_unknown: bool) -> Result<[Option<&[u8]>; 2], SslError> {
        ssl_parse_extensions(Cbs::new(block), [A, B], ignore_unknown)
            .map(|r| r.map(|e| e.map(|c| c.data())))
    }

    #[test]
    fn blocks() {
        assert_eq!(
            parse(&[0, 2, 0, 1, 7, 0, 9, 0, 0], true),
            Ok([None, Some(&[7][..])])
        );
        assert_eq!(parse(&[], false), Ok([None, None]));
        assert_eq!(
            parse(&[0, 9, 0, 0], false),
            Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION
            ))
        );
        assert_eq!(
            parse(&[0, 1, 0, 0, 0, 1, 0, 0], true),
            Err(SslError::alert(
                Reason::DUPLICATE_EXTENSION,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        assert_eq!(
            parse(&[0, 1, 0, 2, 0], true),
            Err(SslError::alert(Reason::PARSE_TLSEXT, SSL_AD_DECODE_ERROR))
        );
        let unsolicited = SslExtension {
            ext_type: 2,
            allowed: false,
        };
        assert_eq!(
            ssl_parse_extensions(Cbs::new(&[0, 2, 0, 0]), [A, unsolicited], false).map(|_| ()),
            Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION
            ))
        );
    }
}
