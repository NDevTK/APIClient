//! Chromium //net/cert at 155.0.8059.84: the certificate verifier Chrome runs over pki/, CertVerifyProcBuiltin,
//! one module per Chromium file and named as it is (docs/net-stack-verify-design.md §3).
//!
//! Named residual. Not covered: CertVerifyProcBuiltin itself, its PathBuilderDelegateImpl and AssignVerifyResult;
//! only the result mapping (cert_status bits and the net error) is built. Next diff: the delegate over the
//! path builder, with kMaxVerificationTime as pki/mod.rs names it, then AssignVerifyResult. Its absence shows as
//! no cert_status or net error computed for any chain outside the mapping's own tests.

pub mod cert_status_flags;
pub mod cert_verify_proc_builtin;
