//! Chromium net/cert/x509_certificate.cc at 155.0.8059.84: X509Certificate, a leaf with the intermediates sent
//! beside it, as //net passes a chain between its layers.

use std::sync::Arc;

use super::x509_cert_types::CertPrincipal;
use super::x509_util::default_parse_certificate_options;
use crate::base::time::Time;
use crate::pki::cert_errors::CertErrors;
use crate::pki::encode_values::generalized_time_to_posix_time;
use crate::pki::parse_certificate::{parse_certificate, parse_tbs_certificate};
use crate::pki::parse_name::PrintableStringHandling;
use crate::pki::parsed_certificate::ParsedCertificate;
use crate::pki::verify_certificate_chain::verify_certificate_is_self_signed;

/// X509Certificate's ParsedFields.
#[derive(Clone, Debug)]
struct ParsedFields {
    subject: CertPrincipal,
    issuer: CertPrincipal,
    valid_start: Time,
    valid_expiry: Time,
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

    /// EqualsIncludingChain: the same certificates in the same order.
    pub fn equals_including_chain(&self, other: &X509Certificate) -> bool {
        self.cert_buffers == other.cert_buffers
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
