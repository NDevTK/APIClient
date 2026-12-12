//! X.509 certificate verification as Chrome runs it: a port of BoringSSL's pki/ library at b780f192, one module
//! per BoringSSL file and named as it is (docs/net-stack-verify-design.md §3). der::Input is a byte slice here,
//! its comparisons and string views the slice's own.
//!
//! Named residual. Not covered: everything above the DER layer (parse_certificate and the rest of the design's
//! step 1, then chain verification, path building and Chrome's net/cert layer). Next diff: parse_certificate.rs
//! with its pki/testdata cases. Its absence shows as the network process having no verifier to ask, so a
//! handshake's certificate wait is answered only by test code.

pub mod parse_values;
pub mod parser;
