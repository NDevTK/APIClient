//! Chromium net/base/features.cc at 155.0.8059.84: the features the stack reads, at their defaults. A feature a
//! field trial turns on in shipping Chrome is a measured difference, recorded where it is read.

use std::cell::{Cell, RefCell};

use super::time::TimeDelta;

/// kSelfSignedLocalNetworkInterstitial: FEATURE_DISABLED_BY_DEFAULT.
pub const SELF_SIGNED_LOCAL_NETWORK_INTERSTITIAL: bool = false;

/// kVerifyQWACs: FEATURE_DISABLED_BY_DEFAULT.
pub const VERIFY_QWACS: bool = false;

/// kVerifyMTCs: FEATURE_DISABLED_BY_DEFAULT.
pub const VERIFY_MTCS: bool = false;

/// kTruncateBodyToContentLength: FEATURE_ENABLED_BY_DEFAULT.
pub const TRUNCATE_BODY_TO_CONTENT_LENGTH: bool = true;

/// kCertificateTransparencyIgnoreOcspScts: FEATURE_ENABLED_BY_DEFAULT, so MultiLogCTVerifier reads no SCT from a
/// stapled OCSP response.
pub const CERTIFICATE_TRANSPARENCY_IGNORE_OCSP_SCTS: bool = true;

/// kEnforceOneRfc6962CtPolicy: FEATURE_DISABLED_BY_DEFAULT, so no SCT need come from an RFC 6962 log.
pub const ENFORCE_ONE_RFC6962_CT_POLICY: bool = false;

/// kAlpsParsing: FEATURE_ENABLED_BY_DEFAULT, so AlpsDecoder parses ACCEPT_CH frames.
pub const ALPS_PARSING: bool = true;

/// kAlpsClientHintParsing: FEATURE_ENABLED_BY_DEFAULT.
pub const ALPS_CLIENT_HINT_PARSING: bool = true;

/// kInitialDelayForBrokenAlternativeService and kMaxDelayForBrokenAlternativeService, both
/// FEATURE_DISABLED_BY_DEFAULT, each with its TimeDelta param: Some(the param) while the feature is enabled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrokenAlternativeServiceFeatures {
    pub initial_delay_for_broken_alternative_service: Option<TimeDelta>,
    pub max_delay_for_broken_alternative_service: Option<TimeDelta>,
}

thread_local! {
    static BROKEN_ALTERNATIVE_SERVICE_FEATURES: Cell<BrokenAlternativeServiceFeatures> =
        Cell::new(BrokenAlternativeServiceFeatures::default());
}

fn broken_alternative_service_features() -> BrokenAlternativeServiceFeatures {
    BROKEN_ALTERNATIVE_SERVICE_FEATURES.with(Cell::get)
}

/// FeatureList::IsEnabled(kInitialDelayForBrokenAlternativeService).
pub fn initial_delay_for_broken_alternative_service_enabled() -> bool {
    broken_alternative_service_features()
        .initial_delay_for_broken_alternative_service
        .is_some()
}

/// kInitialDelayForBrokenAlternativeServiceParam.Get(): the param, or its default of 300 seconds while the
/// feature is disabled.
pub fn initial_delay_for_broken_alternative_service_param() -> TimeDelta {
    broken_alternative_service_features()
        .initial_delay_for_broken_alternative_service
        .unwrap_or(TimeDelta::from_seconds(300))
}

/// kMaxDelayForBrokenAlternativeServiceParam.Get(): the param, or its default of 2 days while the feature is
/// disabled.
pub fn max_delay_for_broken_alternative_service_param() -> TimeDelta {
    broken_alternative_service_features()
        .max_delay_for_broken_alternative_service
        .unwrap_or(TimeDelta::from_days(2))
}

/// The broken alternative service features this thread reads, replaced until the guard drops, as
/// base::test::ScopedFeatureList replaces them for a gtest.
pub struct ScopedBrokenAlternativeServiceFeatures {
    previous: BrokenAlternativeServiceFeatures,
}

impl ScopedBrokenAlternativeServiceFeatures {
    pub fn new(features: BrokenAlternativeServiceFeatures) -> Self {
        Self {
            previous: BROKEN_ALTERNATIVE_SERVICE_FEATURES.with(|f| f.replace(features)),
        }
    }
}

impl Drop for ScopedBrokenAlternativeServiceFeatures {
    fn drop(&mut self) {
        BROKEN_ALTERNATIVE_SERVICE_FEATURES.with(|f| f.set(self.previous));
    }
}

/// kConfigureQuicHints, FEATURE_DISABLED_BY_DEFAULT, with its params kQuicHintHostPortPairs ("quic_hints") and
/// kWildcardQuicHintHostPortPairs ("wildcard_quic_hints"), both empty by default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuicHintsFeature {
    pub enabled: bool,
    pub quic_hints: String,
    pub wildcard_quic_hints: String,
}

thread_local! {
    static QUIC_HINTS_FEATURE: RefCell<QuicHintsFeature> = RefCell::new(QuicHintsFeature::default());
}

/// FeatureList::IsEnabled(kConfigureQuicHints).
pub fn configure_quic_hints_enabled() -> bool {
    QUIC_HINTS_FEATURE.with(|f| f.borrow().enabled)
}

/// kQuicHintHostPortPairs.Get(): the param while the feature is enabled, else its default.
pub fn quic_hint_host_port_pairs() -> String {
    QUIC_HINTS_FEATURE.with(|f| {
        let f = f.borrow();
        if f.enabled {
            f.quic_hints.clone()
        } else {
            String::new()
        }
    })
}

/// kWildcardQuicHintHostPortPairs.Get().
pub fn wildcard_quic_hint_host_port_pairs() -> String {
    QUIC_HINTS_FEATURE.with(|f| {
        let f = f.borrow();
        if f.enabled {
            f.wildcard_quic_hints.clone()
        } else {
            String::new()
        }
    })
}

/// kConfigureQuicHints and its params replaced on this thread until the guard drops (ScopedFeatureList).
pub struct ScopedQuicHintsFeature {
    previous: QuicHintsFeature,
}

impl ScopedQuicHintsFeature {
    pub fn new(feature: QuicHintsFeature) -> Self {
        Self {
            previous: QUIC_HINTS_FEATURE.with(|f| f.replace(feature)),
        }
    }
}

impl Drop for ScopedQuicHintsFeature {
    fn drop(&mut self) {
        let previous = std::mem::take(&mut self.previous);
        QUIC_HINTS_FEATURE.with(|f| f.replace(previous));
    }
}

thread_local! {
    static USE_STRUCTURED_DNS_ERRORS: Cell<bool> = const { Cell::new(false) };
}

/// FeatureList::IsEnabled(kUseStructuredDnsErrors), FEATURE_DISABLED_BY_DEFAULT: whether a query asks for Extended
/// DNS Errors and an EDE option's extra text is read for filtering details.
pub fn use_structured_dns_errors() -> bool {
    USE_STRUCTURED_DNS_ERRORS.with(Cell::get)
}

/// kUseStructuredDnsErrors replaced on this thread until the guard drops (ScopedFeatureList).
pub struct ScopedUseStructuredDnsErrors {
    previous: bool,
}

impl ScopedUseStructuredDnsErrors {
    pub fn new(enabled: bool) -> Self {
        Self {
            previous: USE_STRUCTURED_DNS_ERRORS.with(|f| f.replace(enabled)),
        }
    }
}

impl Drop for ScopedUseStructuredDnsErrors {
    fn drop(&mut self) {
        USE_STRUCTURED_DNS_ERRORS.with(|f| f.set(self.previous));
    }
}

/// kDnsTransactionTimeoutMultiplier.Get(): a transaction's timeout over its shortest fallback period. Its feature,
/// kDnsTransactionDynamicTimeouts, is FEATURE_DISABLED_BY_DEFAULT, so the param is its default.
pub const DNS_TRANSACTION_TIMEOUT_MULTIPLIER: f64 = 7.5;

/// kDnsMinTransactionTimeout.Get(), a param of the same feature: a transaction's least timeout.
pub const DNS_MIN_TRANSACTION_TIMEOUT: TimeDelta = TimeDelta::from_seconds(12);
