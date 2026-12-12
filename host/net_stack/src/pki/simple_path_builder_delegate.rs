//! SimplePathBuilderDelegate (BoringSSL pki/simple_path_builder_delegate.cc): default policies for verifying a
//! chain. RSA keys of at least a minimum modulus length; RSA PKCS#1, RSASSA-PSS, ECDSA and ML-DSA signatures,
//! SHA-1 ones only under DigestPolicy::WeakAllowSha1; ECDSA on P-256, P-384 and P-521; no cache, no debug
//! log, no precertificates, no additional MTC cosigners and no cosigner requirement.
//! As a CertPathBuilderDelegate it checks nothing after verification and has no deadline.

use super::cert_error_id::CertErrorId;
use super::cert_error_params::create_cert_error_params_2_size_t;
use super::cert_errors::CertErrors;
use super::path_builder::{CertPathBuilder, CertPathBuilderDelegate, CertPathBuilderResultPath};
use super::signature_algorithm::SignatureAlgorithm;
use super::trust_store::MtcAnchor;
use super::verify_certificate_chain::{MtcCosigner, VerifyCertificateChainDelegate};
use super::verify_signed_data::{PublicKey, SignatureVerifyCache};
use crate::ssl::ssl_privkey::PeerKey;

/// SimplePathBuilderDelegate::kRsaModulusTooSmall.
pub static RSA_MODULUS_TOO_SMALL: CertErrorId = CertErrorId::new("RSA modulus too small");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestPolicy {
    /// SHA-256, SHA-384 and SHA-512.
    Strong,
    /// Strong's, and SHA-1.
    WeakAllowSha1,
}

pub struct SimplePathBuilderDelegate {
    min_rsa_modulus_length_bits: usize,
    digest_policy: DigestPolicy,
}

impl SimplePathBuilderDelegate {
    pub fn new(min_rsa_modulus_length_bits: usize, digest_policy: DigestPolicy) -> Self {
        Self {
            min_rsa_modulus_length_bits,
            digest_policy,
        }
    }
}

/// EVP_PKEY_bits of an RSA key: the bit length of its modulus.
fn rsa_modulus_bits(rsa: &rsa::PublicKey) -> usize {
    use rsa::traits::PublicKeyParts;
    let n = rsa.n_bytes();
    let first = n
        .iter()
        .position(|&b| b != 0)
        .expect("a parsed modulus is not zero");
    (n.len() - first) * 8 - n[first].leading_zeros() as usize
}

impl VerifyCertificateChainDelegate for SimplePathBuilderDelegate {
    fn is_signature_algorithm_acceptable(
        &mut self,
        signature_algorithm: SignatureAlgorithm,
        _errors: &mut CertErrors,
    ) -> bool {
        use SignatureAlgorithm as A;
        match signature_algorithm {
            A::RsaPkcs1Sha1 | A::EcdsaSha1 => self.digest_policy == DigestPolicy::WeakAllowSha1,
            A::RsaPkcs1Sha256
            | A::RsaPkcs1Sha384
            | A::RsaPkcs1Sha512
            | A::EcdsaSha256
            | A::EcdsaSha384
            | A::EcdsaSha512
            | A::RsaPssSha256
            | A::RsaPssSha384
            | A::RsaPssSha512
            | A::MtcProofDraftPlants04
            | A::Mldsa44
            | A::Mldsa65
            | A::Mldsa87 => true,
        }
    }

    /// An RSA modulus below the minimum is refused with a warning saying so. parse_public_key takes EC keys
    /// on P-256, P-384 and P-521 only, the curves BoringSSL's kUnacceptableCurveForEcdsa check allows, so every
    /// EC key passes; it refuses Ed25519, the one type BoringSSL's last arm refuses.
    fn is_public_key_acceptable(
        &mut self,
        public_key: &PublicKey,
        errors: &mut CertErrors,
    ) -> bool {
        match public_key.peer_key() {
            PeerKey::Rsa(rsa) => {
                let modulus_length_bits = rsa_modulus_bits(rsa);
                if modulus_length_bits < self.min_rsa_modulus_length_bits {
                    errors.add_warning_with(
                        &RSA_MODULUS_TOO_SMALL,
                        create_cert_error_params_2_size_t(
                            "actual",
                            modulus_length_bits,
                            "minimum",
                            self.min_rsa_modulus_length_bits,
                        ),
                    );
                    return false;
                }
                true
            }
            PeerKey::EcP256(..) | PeerKey::EcP384(..) | PeerKey::EcP521(..) => true,
            PeerKey::MlDsa44(_) | PeerKey::MlDsa65(_) | PeerKey::MlDsa87(_) => true,
            PeerKey::Ed25519(_) => unreachable!("parse_public_key refuses Ed25519"),
        }
    }

    fn get_verify_cache(&mut self) -> Option<&mut dyn SignatureVerifyCache> {
        None
    }

    fn accept_pre_certificates(&mut self) -> bool {
        false
    }

    fn get_mtc_cosigner(&mut self, _cosigner_id: &[u8]) -> Option<MtcCosigner> {
        None
    }

    fn is_cosignature_verification_result_acceptable(
        &mut self,
        _mtc_anchor: &MtcAnchor,
        _valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool {
        true
    }

    fn is_debug_log_enabled(&mut self) -> bool {
        false
    }

    fn debug_log(&mut self, _msg: &str) {}
}

impl CertPathBuilderDelegate for SimplePathBuilderDelegate {
    fn check_path_after_verification(
        &mut self,
        _path_builder: &CertPathBuilder<'_>,
        _path: &mut CertPathBuilderResultPath,
    ) {
    }

    fn is_deadline_expired(&mut self) -> bool {
        false
    }
}

/// pki/simple_path_builder_delegate_unittest.cc at b780f192.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::signature_algorithm::parse_signature_algorithm;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};
    use crate::pki::verify_signed_data::parse_public_key;

    /// ReadTestCase: the key and algorithm of verify_signed_data_unittest/`file_name`.
    fn read_test_case(file_name: &str) -> (SignatureAlgorithm, PublicKey) {
        let blocks = read_test_data_from_pem_file(
            &format!("testdata/verify_signed_data_unittest/{file_name}"),
            &[required("PUBLIC KEY"), required("ALGORITHM")],
        );
        let algorithm = parse_signature_algorithm(&blocks["ALGORITHM"]).expect("an algorithm");
        let public_key = parse_public_key(&blocks["PUBLIC KEY"]).expect("a key");
        (algorithm, public_key)
    }

    /// SimplePathBuilderDelegate1024SuccessTest.IsAcceptableSignatureAndKey, over kSuccess1024Filenames.
    #[test]
    fn success_1024_is_acceptable_signature_and_key() {
        for file_name in [
            "rsa-pkcs1-sha1.pem",
            "rsa-pkcs1-sha256.pem",
            "rsa2048-pkcs1-sha512.pem",
            "ecdsa-secp384r1-sha256.pem",
            "ecdsa-prime256v1-sha512.pem",
            "rsa-pss-sha256.pem",
            "ecdsa-secp384r1-sha256.pem",
            "ecdsa-prime256v1-sha512.pem",
        ] {
            let (algorithm, public_key) = read_test_case(file_name);
            let mut errors = CertErrors::new();
            let mut delegate = SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1);
            assert!(
                delegate.is_signature_algorithm_acceptable(algorithm, &mut errors),
                "{file_name}"
            );
            assert!(
                delegate.is_public_key_acceptable(&public_key, &mut errors),
                "{file_name}"
            );
        }
    }

    /// SimplePathBuilderDelegate2048FailTest.RsaKeySmallerThan2048, over kFail2048Filenames.
    #[test]
    fn fail_2048_rsa_key_smaller_than_2048() {
        for file_name in ["rsa-pkcs1-sha1.pem", "rsa-pkcs1-sha256.pem"] {
            let (algorithm, public_key) = read_test_case(file_name);
            let mut errors = CertErrors::new();
            let mut delegate = SimplePathBuilderDelegate::new(2048, DigestPolicy::WeakAllowSha1);
            assert!(
                delegate.is_signature_algorithm_acceptable(algorithm, &mut errors),
                "{file_name}"
            );
            assert!(
                !delegate.is_public_key_acceptable(&public_key, &mut errors),
                "{file_name}"
            );
        }
    }
}
