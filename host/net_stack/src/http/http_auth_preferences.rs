//! Chromium net/http/http_auth_preferences.h at 159.0.8154.112, the preferences the Basic handler and the
//! registry factory read: whether Basic may answer a challenger over cleartext HTTP, the allowed schemes, and the
//! filter of challengers allowed every registered scheme.
//!
//! Named residual. Not covered: the preferences only NTLM and Negotiate read (NTLMv2, the Negotiate service
//! principal's CNAME and port, delegation, the default-credentials allowlist). Next diff: each with the handler
//! that reads it. Absence shows as no NTLM or Negotiate challenge being answered, since no handler reads them.

use std::collections::BTreeSet;

use crate::base::scheme_host_port::SchemeHostPort;

/// The filter of challengers allowed every registered scheme.
pub type HttpAuthSchemeFilter = Box<dyn Fn(&SchemeHostPort) -> bool>;

/// HttpAuthPreferences, with Chrome's defaults.
pub struct HttpAuthPreferences {
    basic_over_http_enabled: bool,
    allowed_schemes: Option<BTreeSet<String>>,
    http_auth_scheme_filter: Option<HttpAuthSchemeFilter>,
}

impl Default for HttpAuthPreferences {
    fn default() -> Self {
        Self {
            basic_over_http_enabled: true,
            allowed_schemes: None,
            http_auth_scheme_filter: None,
        }
    }
}

impl HttpAuthPreferences {
    pub fn basic_over_http_enabled(&self) -> bool {
        self.basic_over_http_enabled
    }

    pub fn set_basic_over_http_enabled(&mut self, allow_http: bool) {
        self.basic_over_http_enabled = allow_http;
    }

    /// The schemes allowed, lower case; None for the registry's default list.
    pub fn allowed_schemes(&self) -> Option<&BTreeSet<String>> {
        self.allowed_schemes.as_ref()
    }

    /// SetAllowedSchemes: the names are lower-cased.
    pub fn set_allowed_schemes(&mut self, allowed_schemes: Option<&[&str]>) {
        self.allowed_schemes =
            allowed_schemes.map(|s| s.iter().map(|n| n.to_ascii_lowercase()).collect());
    }

    pub fn set_http_auth_scheme_filter(&mut self, filter: HttpAuthSchemeFilter) {
        self.http_auth_scheme_filter = Some(filter);
    }

    /// IsAllowedToUseAllHttpAuthSchemes: true with no filter set.
    pub fn is_allowed_to_use_all_http_auth_schemes(
        &self,
        scheme_host_port: &SchemeHostPort,
    ) -> bool {
        self.http_auth_scheme_filter
            .as_ref()
            .is_none_or(|filter| filter(scheme_host_port))
    }
}
