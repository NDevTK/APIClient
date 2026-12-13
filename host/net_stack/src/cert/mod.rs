//! Chromium //net/cert at 155.0.8059.84: the certificate verifier Chrome runs over pki/, CertVerifyProcBuiltin,
//! one module per Chromium file and named as it is (docs/net-stack-verify-design.md §3).
//!
//! Named residual. Not covered: the production pieces the verifier is given beside the Chrome Root Store, CT
//! (MultiLogCTVerifier, ChromeCTPolicyEnforcer and the RequireCTDelegate, where DoNothingCTVerifier and
//! DefaultCTPolicyEnforcer can stand) and the component CRLSet's parse. Next diff: design steps 6 and 7, each
//! named at its own site. Absence shows as a chain from a known root without compliant SCTs, or one a
//! component CRLSet revokes, verified where Chrome refuses it.

pub mod asn1_util;
pub mod cert_status_flags;
pub mod cert_verify_proc;
pub mod cert_verify_proc_builtin;
#[cfg(test)]
mod cert_verify_proc_builtin_unittest;
#[cfg(test)]
mod cert_verify_proc_unittest;
pub mod cert_verify_result;
#[rustfmt::skip]
pub mod chrome_ev_roots_inc;
#[rustfmt::skip]
pub mod chrome_root_store_inc;
#[cfg(test)]
#[rustfmt::skip]
pub mod chrome_root_store_test_data_inc;
pub mod crl_set;
pub mod ct_policy_enforcer;
pub mod ct_policy_status;
pub mod ct_verifier;
pub mod do_nothing_ct_verifier;
pub mod ev_root_ca_metadata;
pub mod internal;
pub mod require_ct_delegate;
pub mod sct_status_flags;
pub mod signed_certificate_timestamp;
pub mod signed_certificate_timestamp_and_status;
pub mod time_conversions;
pub mod x509_cert_types;
pub mod x509_certificate;
#[cfg(test)]
mod x509_certificate_unittest;
pub mod x509_util;
