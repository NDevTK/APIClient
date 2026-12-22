//! Chromium //net/cert at 159.0.8154.112: the certificate verifier Chrome runs over pki/, CertVerifyProcBuiltin,
//! one module per Chromium file and named as it is (docs/net-stack-verify-design.md §3).
//!
//! CT's production pieces are MultiLogCTVerifier and components/certificate_transparency's ChromeCTPolicyEnforcer
//! over Chrome's built-in log list (services/cert_verifier's update_ct_log_list).
//!
//! Named residual. Not covered: a component CRLSet's delivery, named in crl_set.rs. Next diff: design step 7, named
//! at its own site. Absence shows as a chain a component CRLSet revokes verified where Chrome refuses it.

pub mod asn1_util;
pub mod cert_status_flags;
pub mod cert_verify_proc;
#[rustfmt::skip]
pub mod cert_verify_proc_blocklist_inc;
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
#[cfg(test)]
mod crl_set_unittest;
pub mod ct_log_verifier;
#[cfg(test)]
mod ct_log_verifier_unittest;
pub mod ct_log_verifier_util;
pub mod ct_objects_extractor;
#[cfg(test)]
mod ct_objects_extractor_unittest;
pub mod ct_policy_enforcer;
pub mod ct_policy_status;
pub mod ct_serialization;
#[cfg(test)]
mod ct_serialization_unittest;
pub mod ct_verifier;
pub mod do_nothing_ct_verifier;
pub mod ev_root_ca_metadata;
pub mod internal;
pub mod merkle_audit_proof;
pub mod merkle_consistency_proof;
pub mod merkle_tree_leaf;
#[cfg(test)]
mod merkle_tree_leaf_unittest;
pub mod multi_log_ct_verifier;
#[cfg(test)]
mod multi_log_ct_verifier_unittest;
pub mod require_ct_delegate;
pub mod sct_status_flags;
pub mod signed_certificate_timestamp;
pub mod signed_certificate_timestamp_and_status;
pub mod signed_tree_head;
pub mod time_conversions;
pub mod x509_cert_types;
pub mod x509_certificate;
#[cfg(test)]
mod x509_certificate_unittest;
pub mod x509_util;
