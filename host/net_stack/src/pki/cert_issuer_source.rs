//! CertIssuerSource (BoringSSL pki/cert_issuer_source.h): where the path builder looks up the issuers of a
//! certificate, synchronously first and then through requests that may wait on a fetch (AIA).
//!
//! BoringSSL's Request::GetNext blocks until its source has results. Here it answers Pending instead, and the
//! path builder suspends with every certificate and iterator it holds in its own value, to be resumed once the
//! fetch the request waits on has been answered; so a verification waiting on the network holds no thread.

use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};

/// What a request's get_next did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetNextResult {
    /// Results were appended, or none were and the request is exhausted, as GetNext answers.
    Ready,
    /// The request waits on a fetch; nothing was appended and get_next is asked again on resume.
    Pending,
}

/// CertIssuerSource::Request: an outstanding issuer lookup. Dropping it cancels it.
pub trait CertIssuerSourceRequest {
    /// GetNext: appends the next issuers to `issuers`. Ready with nothing appended means the request is
    /// exhausted and is not asked again.
    fn get_next(&mut self, issuers: &mut ParsedCertificateList) -> GetNextResult;
}

/// CertIssuerSource: finds certificates whose Subject matches a certificate's Issuer. A source may answer from
/// either method or both.
pub trait CertIssuerSource {
    /// SyncGetIssuersOf: appends matches to `issuers`, leaving what it holds unchanged.
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    );

    /// AsyncGetIssuersOf: a request whose results are read through get_next, or None when the source has no
    /// asynchronous lookup or knows it would find nothing.
    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>>;
}
