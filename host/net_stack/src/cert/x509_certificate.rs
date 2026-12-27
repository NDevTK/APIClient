//! Chromium net/cert/x509_certificate.cc at 159.0.8154.112: X509Certificate, a leaf with the intermediates sent
//! beside it, as //net passes a chain between its layers.

use std::net::IpAddr;

use std::sync::Arc;

use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter, get_canonical_host_registry};

use super::asn1_util::extract_spki_from_der_cert;
use super::x509_cert_types::CertPrincipal;
use super::x509_util::default_parse_certificate_options;
use crate::base::time::Time;
use crate::base::url_util::{
    canonicalize_host_supports_bare_ipv6, is_canonicalized_host_compliant,
};
use crate::pki::cert_errors::CertErrors;
use crate::pki::encode_values::generalized_time_to_posix_time;
use crate::pki::general_names::GeneralNames;
use crate::pki::parse_certificate::{
    SUBJECT_ALT_NAME_OID, consume_extension, parse_certificate, parse_extensions,
    parse_tbs_certificate,
};
use crate::pki::parse_name::PrintableStringHandling;
use crate::pki::parsed_certificate::ParsedCertificate;
use crate::pki::verify_certificate_chain::verify_certificate_is_self_signed;
use crate::ssl::ssl_privkey::{PeerKey, ssl_parse_peer_subject_public_key_info};

/// SplitOnChar: `src` split before the first `c`, the right part keeping it; the whole of `src` and an empty
/// right part when there is none.
fn split_on_char(src: &[u8], c: u8) -> (&[u8], &[u8]) {
    match src.iter().position(|&b| b == c) {
        Some(pos) => src.split_at(pos),
        None => (src, &[]),
    }
}

/// PublicKeyType.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicKeyType {
    Unknown,
    Rsa,
    Ecdsa,
}

/// X509Certificate's ParsedFields.
#[derive(Clone, Debug)]
struct ParsedFields {
    subject: CertPrincipal,
    issuer: CertPrincipal,
    valid_start: Time,
    valid_expiry: Time,
    /// The serialNumber INTEGER's contents, a leading 00 included.
    serial_number: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct X509Certificate {
    /// The leaf first, then the intermediates; never empty.
    cert_buffers: Vec<Arc<[u8]>>,
    parsed: ParsedFields,
}

impl X509Certificate {
    /// CreateFromBuffer: None unless `cert_buffer` is a Certificate whose TBSCertificate, subject and issuer
    /// Names and validity times parse (ParsedFields::Initialize). The intermediates are not parsed.
    pub fn create_from_buffer(
        cert_buffer: Arc<[u8]>,
        intermediates: Vec<Arc<[u8]>>,
    ) -> Option<Arc<Self>> {
        let parsed = Self::initialize(&cert_buffer)?;
        let mut cert_buffers = vec![cert_buffer];
        cert_buffers.extend(intermediates);
        Some(Arc::new(Self {
            cert_buffers,
            parsed,
        }))
    }

    /// ParsedFields::Initialize, with UnsafeCreateOptions' defaults.
    fn initialize(cert_buffer: &[u8]) -> Option<ParsedFields> {
        let mut errors = CertErrors::new();
        let fields = parse_certificate(cert_buffer, &mut errors)?;
        let tbs = parse_tbs_certificate(
            fields.tbs_certificate_tlv,
            &default_parse_certificate_options(),
            &mut errors,
        )?;
        let (mut subject, mut issuer) = (CertPrincipal::default(), CertPrincipal::default());
        if !subject.parse_distinguished_name(tbs.subject_tlv, PrintableStringHandling::Default)
            || !issuer.parse_distinguished_name(tbs.issuer_tlv, PrintableStringHandling::Default)
        {
            return None;
        }
        let to_time = |t| generalized_time_to_posix_time(t).map(Time::from_time_t);
        Some(ParsedFields {
            subject,
            issuer,
            valid_start: to_time(&tbs.validity_not_before)?,
            valid_expiry: to_time(&tbs.validity_not_after)?,
            serial_number: tbs.serial_number.to_vec(),
        })
    }

    /// CloneWithDifferentIntermediates: the same leaf and parsed fields with `intermediates` in place of these.
    pub fn clone_with_different_intermediates(&self, intermediates: Vec<Arc<[u8]>>) -> Arc<Self> {
        let mut cert_buffers = vec![self.cert_buffers[0].clone()];
        cert_buffers.extend(intermediates);
        Arc::new(Self {
            cert_buffers,
            parsed: self.parsed.clone(),
        })
    }

    /// cert_buffers: the leaf, then the intermediates.
    pub fn cert_buffers(&self) -> &[Arc<[u8]>] {
        &self.cert_buffers
    }

    pub fn cert_buffer(&self) -> &Arc<[u8]> {
        &self.cert_buffers[0]
    }

    pub fn intermediate_buffers(&self) -> &[Arc<[u8]>] {
        &self.cert_buffers[1..]
    }

    pub fn subject(&self) -> &CertPrincipal {
        &self.parsed.subject
    }

    pub fn issuer(&self) -> &CertPrincipal {
        &self.parsed.issuer
    }

    pub fn valid_start(&self) -> Time {
        self.parsed.valid_start
    }

    pub fn valid_expiry(&self) -> Time {
        self.parsed.valid_expiry
    }

    /// serial_number: the serialNumber INTEGER's contents, possibly with a leading 00 byte.
    pub fn serial_number(&self) -> &[u8] {
        &self.parsed.serial_number
    }

    /// EqualsExcludingChain: the same leaf certificate.
    pub fn equals_excluding_chain(&self, other: &X509Certificate) -> bool {
        self.cert_buffer() == other.cert_buffer()
    }

    /// EqualsIncludingChain: the same certificates in the same order.
    pub fn equals_including_chain(&self, other: &X509Certificate) -> bool {
        self.cert_buffers == other.cert_buffers
    }

    /// GetSubjectAltName: the leaf's subjectAltName dNSNames and iPAddresses, and whether it has either. False
    /// with both empty when the certificate or the extension does not parse or is absent.
    pub fn get_subject_alt_name(
        &self,
        dns_names: &mut Vec<String>,
        ip_addrs: &mut Vec<Vec<u8>>,
    ) -> bool {
        dns_names.clear();
        ip_addrs.clear();
        let mut errors = CertErrors::new();
        let Some(fields) = parse_certificate(self.cert_buffer(), &mut errors) else {
            return false;
        };
        let Some(tbs) = parse_tbs_certificate(
            fields.tbs_certificate_tlv,
            &default_parse_certificate_options(),
            &mut errors,
        ) else {
            return false;
        };
        let Some(extensions_tlv) = tbs.extensions_tlv else {
            return false;
        };
        let Some(mut extensions) = parse_extensions(extensions_tlv) else {
            return false;
        };
        let Some(subject_alt_names_extension) =
            consume_extension(SUBJECT_ALT_NAME_OID, &mut extensions)
        else {
            return false;
        };
        let Some(subject_alt_names) =
            GeneralNames::create(subject_alt_names_extension.value, &mut errors)
        else {
            return false;
        };
        dns_names.extend(
            subject_alt_names
                .dns_names
                .iter()
                .map(|name| name.to_string()),
        );
        ip_addrs.extend(
            subject_alt_names
                .ip_addresses
                .iter()
                .map(|addr| addr.to_vec()),
        );
        !subject_alt_names.dns_names.is_empty() || !subject_alt_names.ip_addresses.is_empty()
    }

    /// VerifyHostname: whether `hostname`, the reference identifier (RFC 6125), matches a presented identifier.
    /// An IP address matches an iPAddress name byte for byte; a DNS name matches a dNSName exactly or by a
    /// whole-label `*` in its first label, which is refused under a public (ICANN or unknown) registry and for
    /// a numeric host. Precondition: `hostname` is not empty.
    pub fn verify_hostname(
        hostname: &[u8],
        cert_san_dns_names: &[impl AsRef<[u8]>],
        cert_san_ip_addrs: &[impl AsRef<[u8]>],
    ) -> bool {
        debug_assert!(!hostname.is_empty(), "VerifyHostname of an empty host");
        if cert_san_dns_names.is_empty() && cert_san_ip_addrs.is_empty() {
            return false;
        }
        let Some(host) = canonicalize_host_supports_bare_ipv6(hostname) else {
            return false;
        };
        if let Some(address) = host.ip() {
            return cert_san_ip_addrs.iter().any(|presented| match address {
                IpAddr::V4(address) => presented.as_ref() == address.octets(),
                IpAddr::V6(address) => presented.as_ref() == address.octets(),
            });
        }
        let mut reference_name = host.to_string().into_bytes();
        // Only DNS names remain, in the preferred name syntax, absolute or relative, and not the root.
        if reference_name == b"." || !is_canonicalized_host_compliant(&reference_name) {
            return false;
        }
        if reference_name.last() == Some(&b'.') {
            reference_name.pop();
        }
        // "www.f.com" splits as "www" and ".f.com"; a name with no dot has an empty domain.
        let (reference_host, reference_domain) = split_on_char(&reference_name, b'.');
        let mut allow_wildcards = false;
        if !reference_domain.is_empty() {
            debug_assert!(
                reference_domain.starts_with(b"."),
                "SplitOnChar keeps the dot on the right"
            );
            // A wildcard is refused for an ICANN or unknown registry (*.com, *.co.uk, *.intranet) but not for a
            // private one (*.appspot.com), so the domain it stands under has a label that is not a registry.
            let reference_str =
                std::str::from_utf8(&reference_name).expect("a compliant host is ASCII");
            let registry_length = get_canonical_host_registry(
                reference_str,
                UnknownRegistryFilter::IncludeUnknownRegistries,
                PrivateRegistryFilter::ExcludePrivateRegistries,
            )
            .expect("a canonical host is not empty")
            .len();
            let is_registry_controlled =
                registry_length != 0 && registry_length == reference_domain.len() - 1;
            allow_wildcards = !is_registry_controlled
                && reference_name
                    .iter()
                    .any(|&c| !c.is_ascii_digit() && c != b'.');
        }
        for cert_san_dns_name in cert_san_dns_names {
            let cert_san_dns_name = cert_san_dns_name.as_ref();
            if cert_san_dns_name.is_empty() || cert_san_dns_name.contains(&0) {
                continue;
            }
            let mut presented_name = cert_san_dns_name.to_ascii_lowercase();
            if presented_name.last() == Some(&b'.') {
                presented_name.pop();
            }
            // A wildcard matches at least one character, so the reference is at least as long.
            if presented_name.len() > reference_name.len() {
                continue;
            }
            let (presented_host, presented_domain) = split_on_char(&presented_name, b'.');
            if presented_domain != reference_domain {
                continue;
            }
            if presented_host != b"*" {
                if presented_host == reference_host {
                    return true;
                }
                continue;
            }
            if !allow_wildcards {
                continue;
            }
            return true;
        }
        false
    }

    /// VerifyNameMatch: VerifyHostname against the leaf's subjectAltName.
    pub fn verify_name_match(&self, hostname: &[u8]) -> bool {
        let (mut dns_names, mut ip_addrs) = (Vec::new(), Vec::new());
        self.get_subject_alt_name(&mut dns_names, &mut ip_addrs);
        Self::verify_hostname(hostname, &dns_names, &ip_addrs)
    }

    /// GetPublicKeyInfo: the type and size of the key in `cert_buffer`'s subjectPublicKeyInfo, as
    /// EVP_parse_public_key decodes it (crypto::evp::PublicKeyFromBytes): an RSA key's modulus bits, an EC key's
    /// group order bits; Unknown with 0 bits when the SPKI is not found or does not decode.
    ///
    /// Named residual. Not covered: the sizes of the keys EVP_parse_public_key decodes that the TLS stack's
    /// parser does not (P-224, X25519, ML-KEM), and Ed25519's and ML-DSA's EVP_PKEY_bits; these answer
    /// Unknown with 0 bits, where only P-224 is ECDSA in Chrome. Next diff: the key-size histograms, the only
    /// reader of these sizes, would build them. Absence shows nowhere a verdict is read: IsWeakKey reads RSA only.
    pub fn get_public_key_info(cert_buffer: &[u8]) -> (usize, PublicKeyType) {
        let Some(spki) = extract_spki_from_der_cert(cert_buffer) else {
            return (0, PublicKeyType::Unknown);
        };
        match ssl_parse_peer_subject_public_key_info(spki) {
            Ok(PeerKey::Rsa(key)) => (key.bits(), PublicKeyType::Rsa),
            Ok(PeerKey::EcP256(..)) => (256, PublicKeyType::Ecdsa),
            Ok(PeerKey::EcP384(..)) => (384, PublicKeyType::Ecdsa),
            Ok(PeerKey::EcP521(..)) => (521, PublicKeyType::Ecdsa),
            Ok(
                PeerKey::Ed25519(_)
                | PeerKey::MlDsa44(_)
                | PeerKey::MlDsa65(_)
                | PeerKey::MlDsa87(_),
            )
            | Err(_) => (0, PublicKeyType::Unknown),
        }
    }

    /// IsSelfSigned: `cert_buffer` parses, names itself its issuer, and its own key verifies its signature.
    pub fn is_self_signed(cert_buffer: &Arc<[u8]>) -> bool {
        let Some(parsed_cert) = ParsedCertificate::create(
            cert_buffer.clone(),
            &default_parse_certificate_options(),
            &mut CertErrors::new(),
        ) else {
            return false;
        };
        verify_certificate_is_self_signed(&parsed_cert, None, None)
    }
}
