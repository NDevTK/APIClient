//! X.509 certificate verification as Chrome runs it: a port of BoringSSL's pki/ library at b780f192, one module
//! per BoringSSL file and named as it is (docs/net-stack-verify-design.md §3). der::Input is a byte slice here,
//! its comparisons and string views the slice's own.
//!
//! Named residual. Not covered: the rest of the design's step 1 above parse_certificate (parse_name,
//! signature_algorithm, parsed_certificate with CertPathErrors, verify_signed_data), then chain verification,
//! path building and Chrome's net/cert layer. Next diff: parse_name.rs and parsed_certificate.rs with their
//! pki/testdata cases. Its absence shows as the network process having no verifier to ask, so a handshake's
//! certificate wait is answered only by test code.

pub mod cert_error_id;
pub mod cert_error_params;
pub mod cert_errors;
pub mod common_cert_errors;
pub mod general_names;
pub mod ip_util;
pub mod name_constraints;
pub mod parse_certificate;
pub mod parse_name;
pub mod parse_values;
pub mod parser;
pub mod string_util;
pub mod verify_name_match;

#[cfg(test)]
mod pem;
#[cfg(test)]
mod test_helpers;
