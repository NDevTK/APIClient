//! CertErrorId (BoringSSL pki/cert_error_id.h): an error's identity and its text. BoringSSL's id is the address
//! of a string literal; here it is the address of a `static`, so every id is declared as a `static` and two ids
//! with the same text are still two ids. A `const` would be a new value at each use and match nothing.

#[derive(Debug)]
pub struct CertErrorId(&'static str);

impl CertErrorId {
    /// DEFINE_CERT_ERROR_ID's value.
    pub const fn new(text: &'static str) -> Self {
        Self(text)
    }

    /// CertErrorIdToDebugString.
    pub fn to_debug_string(&self) -> &'static str {
        self.0
    }
}

impl PartialEq for CertErrorId {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for CertErrorId {}

#[cfg(test)]
mod tests {
    use super::*;

    static FIRST: CertErrorId = CertErrorId::new("same text");
    static SECOND: CertErrorId = CertErrorId::new("same text");

    #[test]
    fn identity_is_the_static_not_the_text() {
        assert_eq!(&FIRST, &FIRST);
        assert_ne!(&FIRST, &SECOND);
        assert_eq!(FIRST.to_debug_string(), SECOND.to_debug_string());
    }
}
