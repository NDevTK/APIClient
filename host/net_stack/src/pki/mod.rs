//! X.509 certificate verification as Chrome runs it: a port of BoringSSL's pki/ library at b780f192, one module
//! per BoringSSL file and named as it is (docs/net-stack-verify-design.md §3). der::Input is a byte slice here,
//! its comparisons and string views the slice's own.
//!
//! Named residual. Not covered: Chrome's net/cert layer above the path builder (the design's steps 4 to 8),
//! including CertVerifyProcBuiltin's 60 s kMaxVerificationTime, which its delegate's IsDeadlineExpired reads
//! from the wall clock and which is reproduced only as the iteration limit's count. Next diff:
//! CertVerifyProcBuiltin's PathBuilderDelegateImpl, in cert/, whose residual names what follows it.
//! Its absence shows as the network process having no verifier to ask, so a handshake's certificate wait is
//! answered only by test code; and a chain Chrome abandons at the deadline (kDeadlineExceeded) is searched on.

pub mod cert_error_id;
pub mod cert_error_params;
pub mod cert_errors;
pub mod cert_issuer_source;
pub mod cert_issuer_source_static;
pub mod certificate_policies;
pub mod common_cert_errors;
pub mod crl;
pub mod encode_values;
pub mod extended_key_usage;
pub mod general_names;
pub mod ip_util;
pub mod merkle_tree;
pub mod name_constraints;
pub mod ocsp;
pub mod parse_certificate;
pub mod parse_name;
pub mod parse_values;
pub mod parsed_certificate;
pub mod parser;
pub mod path_builder;
pub mod posix_time;
pub mod revocation_util;
pub mod signature_algorithm;
pub mod simple_path_builder_delegate;
pub mod string_util;
pub mod trust_store;
pub mod trust_store_collection;
pub mod trust_store_in_memory;
pub mod verify_certificate_chain;
pub mod verify_error;
pub mod verify_name_match;
pub mod verify_signed_data;

#[cfg(test)]
mod crl_unittest;
#[cfg(test)]
mod mock_signature_verify_cache;
#[cfg(test)]
mod nist_pkits_unittest;
#[cfg(test)]
mod ocsp_unittest;
#[cfg(test)]
mod path_builder_pkits_unittest;
#[cfg(test)]
mod path_builder_unittest;
#[cfg(test)]
mod path_builder_verify_certificate_chain_unittest;
#[cfg(test)]
pub(crate) mod pem;
#[cfg(test)]
pub(crate) mod test_helpers;
#[cfg(test)]
mod verify_certificate_chain_pkits_unittest;
#[cfg(test)]
mod verify_certificate_chain_typed_unittest;
