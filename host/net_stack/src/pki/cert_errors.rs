//! CertError and CertErrors (BoringSSL pki/cert_errors.cc): the errors and warnings parsing and verification
//! record, in order, each an id with optional parameters. Their debug string is what pki/testdata's ERRORS
//! blocks hold, compared byte for byte (test_helpers.cc's VerifyCertErrors).

use super::cert_error_id::CertErrorId;
use super::cert_error_params::CertErrorParams;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::cert_error_params::{
        create_cert_error_params_1_der, create_cert_error_params_2_size_t,
    };

    static UNUSED: CertErrorId = CertErrorId::new("unused");
    static OTHER: CertErrorId = CertErrorId::new("unused");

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
