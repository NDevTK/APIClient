//! CertError, CertErrors and CertPathErrors (BoringSSL pki/cert_errors.cc): the errors and warnings parsing and
//! verification record, in order, each an id with optional parameters, and for a path one bucket per
//! certificate. Their debug string is what pki/testdata's ERRORS blocks hold, compared byte for byte
//! (test_helpers.cc's VerifyCertErrors).

use std::fmt::Write;

use super::cert_error_id::CertErrorId;
use super::cert_error_params::CertErrorParams;
use super::parse_name::{convert_to_rfc2253, parse_name};
use super::parsed_certificate::ParsedCertificateList;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    High,
    Warning,
}

#[derive(Debug)]
pub struct CertError {
    pub severity: Severity,
    pub id: &'static CertErrorId,
    pub params: Option<CertErrorParams>,
}

impl CertError {
    /// ToDebugString: `ERROR: ` or `WARNING: `, the id's text, then each line of the parameters indented by two
    /// spaces.
    pub fn to_debug_string(&self) -> String {
        let mut result = String::from(match self.severity {
            Severity::Warning => "WARNING: ",
            Severity::High => "ERROR: ",
        });
        result += self.id.to_debug_string();
        result.push('\n');
        if let Some(params) = &self.params {
            // AppendLinesWithIndentation reads lines with std::getline, so a trailing newline adds no line.
            for line in params.to_debug_string().split_terminator('\n') {
                result += "  ";
                result += line;
                result.push('\n');
            }
        }
        result
    }
}

#[derive(Debug, Default)]
pub struct CertErrors {
    nodes: Vec<CertError>,
}

impl CertErrors {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add.
    pub fn add(
        &mut self,
        severity: Severity,
        id: &'static CertErrorId,
        params: Option<CertErrorParams>,
    ) {
        self.nodes.push(CertError {
            severity,
            id,
            params,
        });
    }

    /// AddError(id).
    pub fn add_error(&mut self, id: &'static CertErrorId) {
        self.add(Severity::High, id, None);
    }

    /// AddError(id, params).
    pub fn add_error_with(&mut self, id: &'static CertErrorId, params: CertErrorParams) {
        self.add(Severity::High, id, Some(params));
    }

    /// AddWarning(id).
    pub fn add_warning(&mut self, id: &'static CertErrorId) {
        self.add(Severity::Warning, id, None);
    }

    /// AddWarning(id, params).
    pub fn add_warning_with(&mut self, id: &'static CertErrorId, params: CertErrorParams) {
        self.add(Severity::Warning, id, Some(params));
    }

    /// ToDebugString: each error's, in the order they were added.
    pub fn to_debug_string(&self) -> String {
        self.nodes.iter().map(CertError::to_debug_string).collect()
    }

    /// ContainsErrorWithSeverity.
    pub fn contains_error_with_severity(
        &self,
        id: &'static CertErrorId,
        severity: Severity,
    ) -> bool {
        self.nodes
            .iter()
            .any(|node| node.id == id && node.severity == severity)
    }

    /// ContainsError: `id` at high severity.
    pub fn contains_error(&self, id: &'static CertErrorId) -> bool {
        self.contains_error_with_severity(id, Severity::High)
    }

    /// ContainsAnyErrorWithSeverity.
    pub fn contains_any_error_with_severity(&self, severity: Severity) -> bool {
        self.nodes.iter().any(|node| node.severity == severity)
    }
}

/// CertPathErrors: a CertErrors per certificate of a path, indexed from the target at 0, and one for errors
/// that belong to no single certificate.
#[derive(Debug, Default)]
pub struct CertPathErrors {
    cert_errors: Vec<CertErrors>,
    other_errors: CertErrors,
}

impl CertPathErrors {
    pub fn new() -> Self {
        Self::default()
    }

    /// GetErrorsForCert: the bucket for `cert_index`, created with any below it when absent.
    pub fn get_errors_for_cert(&mut self, cert_index: usize) -> &mut CertErrors {
        if cert_index >= self.cert_errors.len() {
            self.cert_errors
                .resize_with(cert_index + 1, CertErrors::new);
        }
        &mut self.cert_errors[cert_index]
    }

    /// The const GetErrorsForCert: the bucket for `cert_index` if one was created.
    pub fn errors_for_cert(&self, cert_index: usize) -> Option<&CertErrors> {
        self.cert_errors.get(cert_index)
    }

    /// GetOtherErrors.
    pub fn get_other_errors(&mut self) -> &mut CertErrors {
        &mut self.other_errors
    }

    pub fn other_errors(&self) -> &CertErrors {
        &self.other_errors
    }

    fn buckets(&self) -> impl Iterator<Item = &CertErrors> {
        self.cert_errors
            .iter()
            .chain(std::iter::once(&self.other_errors))
    }

    /// ContainsError: `id` at high severity in any bucket.
    pub fn contains_error(&self, id: &'static CertErrorId) -> bool {
        self.buckets().any(|errors| errors.contains_error(id))
    }

    /// ContainsAnyErrorWithSeverity.
    pub fn contains_any_error_with_severity(&self, severity: Severity) -> bool {
        self.buckets()
            .any(|errors| errors.contains_any_error_with_severity(severity))
    }

    /// ContainsHighSeverityErrors.
    pub fn contains_high_severity_errors(&self) -> bool {
        self.contains_any_error_with_severity(Severity::High)
    }

    /// FindSingleHighSeverityError: the one high-severity id the path holds, however many times, with the
    /// index of the certificate it is first seen at, the other errors first (None); None when there are
    /// none or several.
    pub fn find_single_high_severity_error(&self) -> Option<(&'static CertErrorId, Option<usize>)> {
        let buckets = std::iter::once((None, &self.other_errors)).chain(
            self.cert_errors
                .iter()
                .enumerate()
                .map(|(i, e)| (Some(i), e)),
        );
        let mut id_seen: Option<(&'static CertErrorId, Option<usize>)> = None;
        for (depth, errors) in buckets {
            for node in errors.nodes.iter().filter(|n| n.severity == Severity::High) {
                match id_seen {
                    None => id_seen = Some((node.id, depth)),
                    Some((id, _)) if id != node.id => return None,
                    Some(_) => {}
                }
            }
        }
        id_seen
    }

    /// ToDebugString: each non-empty bucket under a header naming its certificate, by its subject in RFC 2253
    /// form when `certs` has it and it converts, then the other errors; empty when there are none.
    pub fn to_debug_string(&self, certs: &ParsedCertificateList) -> String {
        let mut result = String::new();
        for (i, errors) in self.cert_errors.iter().enumerate() {
            let cert_errors_string = errors.to_debug_string();
            if cert_errors_string.is_empty() {
                continue;
            }
            let cert_name_debug_str = certs
                .get(i)
                .and_then(|cert| convert_to_rfc2253(&parse_name(cert.tbs().subject_tlv)?))
                .map(|name| format!(" ({name})"))
                .unwrap_or_default();
            writeln!(result, "----- Certificate i={i}{cert_name_debug_str} -----")
                .expect("a String takes every write");
            writeln!(result, "{cert_errors_string}").expect("a String takes every write");
        }
        let other_errors = self.other_errors.to_debug_string();
        if !other_errors.is_empty() {
            result += "----- Other errors (not certificate specific) -----\n";
            writeln!(result, "{other_errors}").expect("a String takes every write");
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::cert_error_params::{
        create_cert_error_params_1_der, create_cert_error_params_2_size_t,
    };

    static UNUSED: CertErrorId = CertErrorId::new("unused");
    static OTHER: CertErrorId = CertErrorId::new("unused");

    static THIRD: CertErrorId = CertErrorId::new("third");

    /// CertPathErrors::ToDebugString names a bucket's certificate by its subject in RFC 2253 form, here as
    /// `openssl x509 -subject -nameopt RFC2253` prints key_usage.pem's, and skips empty buckets.
    #[test]
    fn path_errors_debug_string() {
        use crate::pki::parse_certificate::ParseCertificateOptions;
        use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
        use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

        let path = "testdata/parse_certificate_unittest/key_usage.pem";
        let blocks = read_test_data_from_pem_file(path, &[required("CERTIFICATE")]);
        let cert = ParsedCertificate::create(
            std::sync::Arc::from(blocks["CERTIFICATE"].as_slice()),
            &ParseCertificateOptions::default(),
            &mut CertErrors::new(),
        )
        .unwrap();
        let certs: ParsedCertificateList = vec![cert];

        let mut errors = CertPathErrors::new();
        assert_eq!(errors.to_debug_string(&certs), "");
        errors.get_errors_for_cert(2).add_warning(&UNUSED);
        errors.get_errors_for_cert(0).add_error(&OTHER);
        errors.get_other_errors().add_error(&THIRD);
        assert!(
            errors
                .errors_for_cert(1)
                .is_some_and(|e| e.to_debug_string().is_empty())
        );
        assert!(errors.errors_for_cert(3).is_none());
        assert_eq!(
            errors.to_debug_string(&certs),
            "----- Certificate i=0 (O=Internet Widgits Pty Ltd,ST=Some-State,C=AU) -----\n\
             ERROR: unused\n\n\
             ----- Certificate i=2 -----\n\
             WARNING: unused\n\n\
             ----- Other errors (not certificate specific) -----\n\
             ERROR: third\n\n"
        );
        assert!(errors.contains_error(&OTHER));
        assert!(errors.contains_error(&THIRD));
        assert!(!errors.contains_error(&UNUSED));
        assert!(errors.contains_high_severity_errors());
    }

    /// FindSingleHighSeverityError: one id, however repeated, with its first depth, the other errors first.
    #[test]
    fn find_single_high_severity_error() {
        let mut errors = CertPathErrors::new();
        assert_eq!(errors.find_single_high_severity_error(), None);
        errors.get_errors_for_cert(0).add_warning(&UNUSED);
        assert_eq!(errors.find_single_high_severity_error(), None);
        errors.get_errors_for_cert(1).add_error(&OTHER);
        errors.get_errors_for_cert(0).add_error(&OTHER);
        assert_eq!(
            errors.find_single_high_severity_error(),
            Some((&OTHER, Some(0)))
        );
        errors.get_other_errors().add_error(&OTHER);
        assert_eq!(
            errors.find_single_high_severity_error(),
            Some((&OTHER, None))
        );
        errors.get_errors_for_cert(1).add_error(&THIRD);
        assert_eq!(errors.find_single_high_severity_error(), None);
    }

    /// test_helpers.cc's VerifyCertChainTest::HasHighSeverityErrors checks these two strings.
    #[test]
    fn severity_prefixes() {
        let mut errors = CertErrors::new();
        errors.add_error(&UNUSED);
        assert_eq!(errors.to_debug_string(), "ERROR: unused\n");
        let mut warnings = CertErrors::new();
        warnings.add_warning(&UNUSED);
        assert_eq!(warnings.to_debug_string(), "WARNING: unused\n");
        assert!(errors.contains_error(&UNUSED));
        assert!(!errors.contains_error(&OTHER));
        assert!(!warnings.contains_error(&UNUSED));
        assert!(warnings.contains_any_error_with_severity(Severity::Warning));
    }

    #[test]
    fn params_are_indented_line_by_line() {
        let mut errors = CertErrors::new();
        errors.add_error_with(&UNUSED, create_cert_error_params_2_size_t("a", 1, "b", 20));
        errors.add_warning_with(&OTHER, create_cert_error_params_1_der("der", &[0xab, 0x01]));
        assert_eq!(
            errors.to_debug_string(),
            "ERROR: unused\n  a: 1\n  b: 20\nWARNING: unused\n  der: AB01\n"
        );
    }
}
