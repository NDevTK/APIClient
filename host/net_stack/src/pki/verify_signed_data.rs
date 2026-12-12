//! VerifySignedData (BoringSSL pki/verify_signed_data.cc): checks a signature over signed data with a
//! SubjectPublicKeyInfo's key, through the stack's own key parser and EVP_DigestVerify (ssl_privkey.rs), with an
//! optional cache of results keyed by everything the result depends on.

use sha2::Digest as _;

use super::parse_values::BitString;
use super::signature_algorithm::SignatureAlgorithm;
use crate::ssl::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_INTEGER, CBS_ASN1_NULL, CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbb,
    CbbResult,
};
use crate::ssl::ssl_privkey::{
    Md, PeerKey, PointConversion, evp_digest_verify, ssl_parse_peer_subject_public_key_info,
};

/// SignatureVerifyCache::Value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureVerifyCacheValue {
    Valid,
    Invalid,
    Unknown,
}

/// SignatureVerifyCache (include/openssl/pki/signature_verify_cache.h): results of signature checks by key.
/// Check answers Unknown when it holds nothing for `key`, and Store records a checked result.
pub trait SignatureVerifyCache {
    fn store(&mut self, key: &[u8], value: SignatureVerifyCacheValue);
    fn check(&mut self, key: &[u8]) -> SignatureVerifyCacheValue;
}

/// VerifyCacheKeyVersion: raised for any incompatible change in the key's computation.
const VERIFY_CACHE_KEY_VERSION: u32 = 1;

/// A public key the certificate verifier accepts: RSA, ECDSA over P-256, P-384 or P-521, or ML-DSA-44/65/87.
#[derive(Clone, Debug)]
pub struct PublicKey(PeerKey);

impl PublicKey {
    pub fn peer_key(&self) -> &PeerKey {
        &self.0
    }
}

/// ParsePublicKey: a DER SubjectPublicKeyInfo of a key type EVP_PKEY_from_subject_public_key_info admits with
/// pki/'s list (rsaEncryption with NULL parameters, as RFC 3279 has it; id-ecPublicKey on a named P-256, P-384
/// or P-521; ML-DSA without parameters). The TLS stack's parser also admits Ed25519, which this list omits.
pub fn parse_public_key(public_key_spki: &[u8]) -> Option<PublicKey> {
    match ssl_parse_peer_subject_public_key_info(public_key_spki).ok()? {
        PeerKey::Ed25519(_) => None,
        key => Some(PublicKey(key)),
    }
}

/// A DER INTEGER of the big-endian magnitude `v`, trimmed and with a leading zero when its high bit is set.
fn add_unsigned_integer(cbb: &mut Cbb, v: &[u8]) -> CbbResult {
    let v = &v[v.iter().position(|&b| b != 0).unwrap_or(v.len())..];
    cbb.add_asn1(CBS_ASN1_INTEGER, |i| {
        if v.first().is_none_or(|&b| b & 0x80 != 0) {
            i.add_u8(0);
        }
        i.add_bytes(v);
    })
}

/// EVP_marshal_public_key: the key as a DER SubjectPublicKeyInfo, an EC point in the form it was parsed in.
/// parse_public_key accepts only this encoding of each key, so this returns the bytes the key was parsed from.
pub fn marshal_public_key(key: &PublicKey) -> Vec<u8> {
    use rsa::traits::PublicKeyParts;
    const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
    const OID_EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
    const OID_PRIME256V1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
    const OID_SECP384R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x22];
    const OID_SECP521R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x23];
    const OID_ML_DSA_44: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11];
    const OID_ML_DSA_65: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12];
    const OID_ML_DSA_87: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13];
    let compress = |form: &PointConversion| *form == PointConversion::Compressed;
    let (oid, curve, key_bytes): (&[u8], Option<&[u8]>, Vec<u8>) = match &key.0 {
        PeerKey::Rsa(rsa) => {
            let mut rsa_public_key = Cbb::new();
            rsa_public_key
                .add_asn1(CBS_ASN1_SEQUENCE, |seq| {
                    add_unsigned_integer(seq, &rsa.n_bytes())?;
                    add_unsigned_integer(seq, &rsa.e_bytes())
                })
                .expect("a parsed RSA key re-marshals within ASN.1's four-octet lengths");
            (OID_RSA_ENCRYPTION, None, rsa_public_key.into_bytes())
        }
        PeerKey::EcP256(k, form) => (
            OID_EC_PUBLIC_KEY,
            Some(OID_PRIME256V1),
            k.to_sec1_point(compress(form)).as_bytes().to_vec(),
        ),
        PeerKey::EcP384(k, form) => (
            OID_EC_PUBLIC_KEY,
            Some(OID_SECP384R1),
            k.to_sec1_point(compress(form)).as_bytes().to_vec(),
        ),
        PeerKey::EcP521(k, form) => (
            OID_EC_PUBLIC_KEY,
            Some(OID_SECP521R1),
            k.to_sec1_point(compress(form)).as_bytes().to_vec(),
        ),
        PeerKey::MlDsa44(k) => (OID_ML_DSA_44, None, k.encode().to_vec()),
        PeerKey::MlDsa65(k) => (OID_ML_DSA_65, None, k.encode().to_vec()),
        PeerKey::MlDsa87(k) => (OID_ML_DSA_87, None, k.encode().to_vec()),
        PeerKey::Ed25519(_) => unreachable!("parse_public_key refuses Ed25519"),
    };
    let mut cbb = Cbb::new();
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |spki| {
        spki.add_asn1(CBS_ASN1_SEQUENCE, |algorithm| {
            algorithm.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(oid))?;
            match (oid, curve) {
                (OID_RSA_ENCRYPTION, _) => algorithm.add_asn1(CBS_ASN1_NULL, |_| {}),
                (_, Some(curve)) => algorithm.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(curve)),
                _ => Ok(()),
            }
        })?;
        spki.add_asn1(CBS_ASN1_BITSTRING, |bits| {
            bits.add_u8(0);
            bits.add_bytes(&key_bytes);
        })
    })
    .expect("a parsed key re-marshals within ASN.1's four-octet lengths");
    cbb.into_bytes()
}

/// SignatureVerifyCacheKey: SHA-256 over the key version, then the algorithm's name, the marshaled key, the
/// signature and the signed data, each after its length as a u64. BoringSSL writes the integers in host order,
/// which is little-endian on every target the host is built for.
fn signature_verify_cache_key(
    algorithm_name: &str,
    signed_data: &[u8],
    signature_value_bytes: &[u8],
    public_key: &PublicKey,
) -> [u8; 32] {
    let mut ctx = sha2::Sha256::new();
    ctx.update(VERIFY_CACHE_KEY_VERSION.to_le_bytes());
    let spki = marshal_public_key(public_key);
    for data in [
        algorithm_name.as_bytes(),
        &spki,
        signature_value_bytes,
        signed_data,
    ] {
        ctx.update(
            u64::try_from(data.len())
                .expect("a length fits u64")
                .to_le_bytes(),
        );
        ctx.update(data);
    }
    ctx.finalize().into()
}

/// VerifySignedData with a parsed key: whether `signature_value` is `public_key`'s signature of `signed_data`
/// under `algorithm`. The key's type must be the algorithm's (RSA for PKCS#1 and PSS, EC for ECDSA, the same
/// ML-DSA parameter set), and the signature a whole number of bytes. A merkle tree certificate proof is not a
/// signature this checks, so it answers false.
pub fn verify_signed_data_with_key(
    algorithm: SignatureAlgorithm,
    signed_data: &[u8],
    signature_value: &BitString<'_>,
    public_key: &PublicKey,
    cache: Option<&mut dyn SignatureVerifyCache>,
) -> bool {
    use SignatureAlgorithm as A;
    let (fits, digest, is_rsa_pss, cache_algorithm_name) = {
        let rsa = matches!(public_key.0, PeerKey::Rsa(_));
        let ec = matches!(
            public_key.0,
            PeerKey::EcP256(..) | PeerKey::EcP384(..) | PeerKey::EcP521(..)
        );
        match algorithm {
            A::RsaPkcs1Sha1 => (rsa, Some(Md::Sha1), false, "RsaPkcs1Sha1"),
            A::RsaPkcs1Sha256 => (rsa, Some(Md::Sha256), false, "RsaPkcs1Sha256"),
            A::RsaPkcs1Sha384 => (rsa, Some(Md::Sha384), false, "RsaPkcs1Sha384"),
            A::RsaPkcs1Sha512 => (rsa, Some(Md::Sha512), false, "RsaPkcs1Sha512"),
            A::EcdsaSha1 => (ec, Some(Md::Sha1), false, "EcdsaSha1"),
            A::EcdsaSha256 => (ec, Some(Md::Sha256), false, "EcdsaSha256"),
            A::EcdsaSha384 => (ec, Some(Md::Sha384), false, "EcdsaSha384"),
            A::EcdsaSha512 => (ec, Some(Md::Sha512), false, "EcdsaSha512"),
            A::RsaPssSha256 => (rsa, Some(Md::Sha256), true, "RsaPssSha256"),
            A::RsaPssSha384 => (rsa, Some(Md::Sha384), true, "RsaPssSha384"),
            A::RsaPssSha512 => (rsa, Some(Md::Sha512), true, "RsaPssSha512"),
            A::MtcProofDraftPlants04 => return false,
            A::Mldsa44 => (
                matches!(public_key.0, PeerKey::MlDsa44(_)),
                None,
                false,
                "Mldsa44",
            ),
            A::Mldsa65 => (
                matches!(public_key.0, PeerKey::MlDsa65(_)),
                None,
                false,
                "Mldsa65",
            ),
            A::Mldsa87 => (
                matches!(public_key.0, PeerKey::MlDsa87(_)),
                None,
                false,
                "Mldsa87",
            ),
        }
    };
    if !fits || signature_value.unused_bits() != 0 {
        return false;
    }
    let signature_value_bytes = signature_value.bytes();

    let mut cache = cache.map(|cache| {
        let key = signature_verify_cache_key(
            cache_algorithm_name,
            signed_data,
            signature_value_bytes,
            public_key,
        );
        (cache, key)
    });
    if let Some((cache, key)) = &mut cache {
        match cache.check(key) {
            SignatureVerifyCacheValue::Valid => return true,
            SignatureVerifyCacheValue::Invalid => return false,
            SignatureVerifyCacheValue::Unknown => {}
        }
    }
    let ret = evp_digest_verify(
        &public_key.0,
        digest,
        is_rsa_pss,
        signature_value_bytes,
        signed_data,
    );
    if let Some((cache, key)) = cache {
        cache.store(
            &key,
            if ret {
                SignatureVerifyCacheValue::Valid
            } else {
                SignatureVerifyCacheValue::Invalid
            },
        );
    }
    ret
}

/// VerifySignedData with the key as a DER SubjectPublicKeyInfo, which must parse (parse_public_key).
pub fn verify_signed_data(
    algorithm: SignatureAlgorithm,
    signed_data: &[u8],
    signature_value: &BitString<'_>,
    public_key_spki: &[u8],
    cache: Option<&mut dyn SignatureVerifyCache>,
) -> bool {
    let Some(public_key) = parse_public_key(public_key_spki) else {
        return false;
    };
    verify_signed_data_with_key(algorithm, signed_data, signature_value, &public_key, cache)
}

/// pki/verify_signed_data_unittest.cc at b780f192, case for case, reading pki/testdata/verify_signed_data_unittest.
#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::pki::parser::Parser;
    use crate::pki::signature_algorithm::parse_signature_algorithm;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    /// MockSignatureVerifyCache (pki/mock_signature_verify_cache.cc): a map, counting hits, misses and stores.
    #[derive(Default)]
    struct MockSignatureVerifyCache {
        cache: HashMap<Vec<u8>, SignatureVerifyCacheValue>,
        hits: usize,
        misses: usize,
        stores: usize,
    }

    impl SignatureVerifyCache for MockSignatureVerifyCache {
        fn store(&mut self, key: &[u8], value: SignatureVerifyCacheValue) {
            self.cache.insert(key.to_vec(), value);
            self.stores += 1;
        }

        fn check(&mut self, key: &[u8]) -> SignatureVerifyCacheValue {
            match self.cache.get(key) {
                Some(&value) => {
                    self.hits += 1;
                    value
                }
                None => {
                    self.misses += 1;
                    SignatureVerifyCacheValue::Unknown
                }
            }
        }
    }

    impl MockSignatureVerifyCache {
        fn counts(&self) -> (usize, usize, usize) {
            (self.hits, self.misses, self.stores)
        }
    }

    const SUCCESS: bool = true;
    const FAILURE: bool = false;

    /// RunTestCase: the file's ALGORITHM, DATA and SIGNATURE checked against its PUBLIC KEY.
    fn run_test_case_with(
        expected_result: bool,
        file_name: &str,
        cache: Option<&mut dyn SignatureVerifyCache>,
    ) {
        let path = format!("testdata/verify_signed_data_unittest/{file_name}");
        let blocks = read_test_data_from_pem_file(
            &path,
            &[
                required("PUBLIC KEY"),
                required("ALGORITHM"),
                required("DATA"),
                required("SIGNATURE"),
            ],
        );
        let signature_algorithm =
            parse_signature_algorithm(&blocks["ALGORITHM"]).expect("a known algorithm");
        let signature_value = Parser::new(&blocks["SIGNATURE"])
            .read_bit_string()
            .expect("The signature value is not a valid BIT STRING");
        let result = verify_signed_data(
            signature_algorithm,
            &blocks["DATA"],
            &signature_value,
            &blocks["PUBLIC KEY"],
            cache,
        );
        assert_eq!(result, expected_result, "{path}");
    }

    fn run_test_case(expected_result: bool, file_name: &str) {
        run_test_case_with(expected_result, file_name, None);
    }

    /// One TEST per line: its expected result and file.
    macro_rules! verify_signed_data_tests {
        ($($name:ident: $expected:ident, $file:literal;)*) => {$(
            #[test]
            fn $name() {
                run_test_case($expected, $file);
            }
        )*};
    }

    verify_signed_data_tests! {
        rsa_pkcs1_sha1: SUCCESS, "rsa-pkcs1-sha1.pem";
        rsa_pkcs1_sha256: SUCCESS, "rsa-pkcs1-sha256.pem";
        rsa2048_pkcs1_sha512: SUCCESS, "rsa2048-pkcs1-sha512.pem";
        rsa_pkcs1_sha256_key_encoded_ber: FAILURE, "rsa-pkcs1-sha256-key-encoded-ber.pem";
        ecdsa_secp384r1_sha256: SUCCESS, "ecdsa-secp384r1-sha256.pem";
        ecdsa_prime256v1_sha512: SUCCESS, "ecdsa-prime256v1-sha512.pem";
        rsa_pss_sha256: SUCCESS, "rsa-pss-sha256.pem";
        rsa_pss_sha256_wrong_salt: FAILURE, "rsa-pss-sha256-wrong-salt.pem";
        ecdsa_secp384r1_sha256_corrupted_data: FAILURE, "ecdsa-secp384r1-sha256-corrupted-data.pem";
        rsa_pkcs1_sha1_wrong_algorithm: FAILURE, "rsa-pkcs1-sha1-wrong-algorithm.pem";
        ecdsa_prime256v1_sha512_wrong_signature_format: FAILURE,
            "ecdsa-prime256v1-sha512-wrong-signature-format.pem";
        ecdsa_using_rsa_key: FAILURE, "ecdsa-using-rsa-key.pem";
        rsa_using_ec_key: FAILURE, "rsa-using-ec-key.pem";
        rsa_pkcs1_sha1_bad_key_der_null: FAILURE, "rsa-pkcs1-sha1-bad-key-der-null.pem";
        rsa_pkcs1_sha1_bad_key_der_length: FAILURE, "rsa-pkcs1-sha1-bad-key-der-length.pem";
        rsa_pkcs1_sha256_using_ecdsa_algorithm: FAILURE, "rsa-pkcs1-sha256-using-ecdsa-algorithm.pem";
        ecdsa_prime256v1_sha512_using_rsa_algorithm: FAILURE,
            "ecdsa-prime256v1-sha512-using-rsa-algorithm.pem";
        ecdsa_prime256v1_sha512_using_ecdh_key: FAILURE, "ecdsa-prime256v1-sha512-using-ecdh-key.pem";
        ecdsa_prime256v1_sha512_using_ecmqv_key: FAILURE, "ecdsa-prime256v1-sha512-using-ecmqv-key.pem";
        rsa_pkcs1_sha1_key_params_absent: FAILURE, "rsa-pkcs1-sha1-key-params-absent.pem";
        rsa_pkcs1_sha1_using_pss_key_no_params: FAILURE, "rsa-pkcs1-sha1-using-pss-key-no-params.pem";
        rsa_pss_sha256_using_pss_key_with_params: FAILURE, "rsa-pss-sha256-using-pss-key-with-params.pem";
        ecdsa_prime256v1_sha512_spki_params_null: FAILURE, "ecdsa-prime256v1-sha512-spki-params-null.pem";
        rsa_pkcs1_sha256_using_id_ea_rsa: FAILURE, "rsa-pkcs1-sha256-using-id-ea-rsa.pem";
        rsa_pkcs1_sha256_spki_non_null_params: FAILURE, "rsa-pkcs1-sha256-spki-non-null-params.pem";
        ecdsa_prime256v1_sha512_unused_bits_signature: FAILURE,
            "ecdsa-prime256v1-sha512-unused-bits-signature.pem";
        mldsa44: SUCCESS, "mldsa-44.pem";
        mldsa65: SUCCESS, "mldsa-65.pem";
        mldsa87: SUCCESS, "mldsa-87.pem";
        mldsa44_null_params: FAILURE, "mldsa-44-spki-params-null.pem";
        mldsa65_null_params: FAILURE, "mldsa-65-spki-params-null.pem";
        mldsa87_null_params: FAILURE, "mldsa-87-spki-params-null.pem";
    }

    /// Ecdsa384: both secp384r1 and prime256v1 are accepted.
    #[test]
    fn ecdsa384() {
        run_test_case(SUCCESS, "ecdsa-secp384r1-sha256.pem");
        run_test_case(SUCCESS, "ecdsa-prime256v1-sha512.pem");
    }

    /// VerifySignedDataTestWithCache.TestVerifyCache.
    #[test]
    fn test_verify_cache() {
        let mut verify_cache = MockSignatureVerifyCache::default();
        run_test_case_with(SUCCESS, "rsa-pss-sha256.pem", None);
        assert_eq!(verify_cache.counts(), (0, 0, 0));

        run_test_case_with(SUCCESS, "rsa-pss-sha256.pem", Some(&mut verify_cache));
        assert_eq!(verify_cache.counts(), (0, 1, 1));

        for _ in 0..3 {
            run_test_case_with(SUCCESS, "rsa-pss-sha256.pem", Some(&mut verify_cache));
        }
        assert_eq!(verify_cache.counts(), (3, 1, 1));

        // A failure that is not a failed signature check is not cached.
        run_test_case_with(
            FAILURE,
            "ecdsa-prime256v1-sha512-using-ecdh-key.pem",
            Some(&mut verify_cache),
        );
        assert_eq!(verify_cache.counts(), (3, 1, 1));

        run_test_case_with(
            FAILURE,
            "ecdsa-secp384r1-sha256-corrupted-data.pem",
            Some(&mut verify_cache),
        );
        assert_eq!(verify_cache.counts(), (3, 2, 2));

        for _ in 0..3 {
            run_test_case_with(
                FAILURE,
                "ecdsa-secp384r1-sha256-corrupted-data.pem",
                Some(&mut verify_cache),
            );
        }
        assert_eq!(verify_cache.counts(), (6, 2, 2));
    }

    /// ECDSA with SHA-1 on P-384 and P-521, a digest shorter than the order, which no pki/testdata or Wycheproof
    /// file covers. OpenSSL 3.0.13 made each case with `openssl ecparam -genkey`, `openssl ec -pubout -outform
    /// DER` and `openssl dgst -sha1 -sign`, and its `dgst -verify` accepted each.
    #[test]
    fn ecdsa_sha1_on_p384_and_p521() {
        use crate::pki::parse_values::parse_bit_string;
        let h = |s: &str| {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect::<Vec<u8>>()
        };
        let cases = [
            (
                "3076301006072a8648ce3d020106052b8104002203620004eca0bb6cfec1a539a7ea222a3de78b84e8b4166a7be787633d\
                 f79e8bdc1fa9be8c3ffb186bf018211780405e31e38f1f3a837441f4816022459c41bc9acbebe44d5fc111d73e2df43cc8d5f\
                 d4daa70976cf1826c8b610783fe8304d57762ac6c",
                "306502302413264c2e78c0dc7a06107bca7bcbd486071b9b8b4fc2b3546ac5ceac2bf9a71c104bbc11de9c0e3f2c3ca37cc0\
                 8b16023100b99c65b5cf6ff103991ac74e88167efbe6728ea3efcff2f397a4f0da5c1ff8d7ce7a84bcdcf4838039412c74687\
                 b7d47",
            ),
            (
                "30819b301006072a8648ce3d020106052b8104002303818600040119c8c2f33ee60cb674b2b1db47cc21174bb323bfebba3d\
                 04827f5faf2f86a3d7f0cff65cdc4313c4778c0fcac5973921df2724abbe026944500583ba0fb3c63d7d01dae1f65ab59b80\
                 7a829e81ff41afc5f716451be2260cd019aadf3841e5c0a7a1ca61b1fe9c1af2cf180bee2892f1e02063a86cba4c80ff22dae\
                 beb09cce63b765c",
                "3081870242019c380e9269c2399e869e5479c9aaae10b8d0a7d40dee5f0e5b78adc3f18d2b0246dd8e1b52230e25d491e41f\
                 51f99c4e3fae8faf5d6f74cd07ef4019129dd27bfa0241128759bb8eb3d2928fd15b032c09ad1d639e4e932c2b623461050b\
                 bea72bea06b00b9cc6aa314d2c1b021a98bd23facbf3c034734b9bb2533287e2ff469314ed8e",
            ),
        ];
        for (spki, sig) in cases {
            let mut bits = vec![0];
            bits.extend(h(sig));
            let signature = parse_bit_string(&bits).unwrap();
            let verify = |msg: &[u8]| {
                verify_signed_data(
                    SignatureAlgorithm::EcdsaSha1,
                    msg,
                    &signature,
                    &h(spki),
                    None,
                )
            };
            assert!(verify(b"net10 sha1 short digest"));
            assert!(!verify(b"net10 sha1 short digesT"));
        }
    }

    /// marshal_public_key gives back the SubjectPublicKeyInfo each parsed key came from.
    #[test]
    fn marshal_round_trips_every_parsed_key() {
        let dir = format!(
            "{}/src/pki/testdata/verify_signed_data_unittest",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut parsed = 0;
        for entry in std::fs::read_dir(&dir).expect("the testdata directory") {
            let name = entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("UTF-8");
            let path = format!("testdata/verify_signed_data_unittest/{name}");
            let blocks = read_test_data_from_pem_file(&path, &[required("PUBLIC KEY")]);
            if let Some(key) = parse_public_key(&blocks["PUBLIC KEY"]) {
                assert_eq!(marshal_public_key(&key), blocks["PUBLIC KEY"], "{name}");
                parsed += 1;
            }
        }
        assert!(parsed > 0);
    }
}
