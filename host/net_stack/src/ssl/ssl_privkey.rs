//! A peer's public key and the signatures checked with it, as BoringSSL's ssl/ssl_privkey.cc does for a client:
//! the SubjectPublicKeyInfo forms a server's key may take (ssl_parse_peer_subject_public_key_info over
//! crypto/evp's decoders), which signature algorithm fits which key (ssl_pkey_supports_algorithm), and the
//! verification itself (ssl_public_key_verify).

use ml_dsa::{MlDsa44, MlDsa65, MlDsa87, MlDsaParams};
use rsa::BoxedUint;
use sha2::Digest as _;

use super::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_NULL, CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbs,
};
use super::cipher_suites::Auth;
use super::ssl_config::{SSL_GROUP_SECP256R1, SSL_GROUP_SECP384R1, TLS1_3_VERSION};
use super::tls_record::Reason;

/// secp521r1's TLS group codepoint (RFC 8422 §5.1.1), which no Chrome configuration lists.
const SSL_GROUP_SECP521R1: u16 = 25;

/// RFC 8446 §4.2.3 SignatureScheme values (BoringSSL's SSL_SIGN_*).
pub const SSL_SIGN_RSA_PKCS1_SHA256: u16 = 0x0401;
pub const SSL_SIGN_RSA_PKCS1_SHA384: u16 = 0x0501;
pub const SSL_SIGN_RSA_PKCS1_SHA512: u16 = 0x0601;
pub const SSL_SIGN_ECDSA_SECP256R1_SHA256: u16 = 0x0403;
pub const SSL_SIGN_ECDSA_SECP384R1_SHA384: u16 = 0x0503;
pub const SSL_SIGN_RSA_PSS_RSAE_SHA256: u16 = 0x0804;
pub const SSL_SIGN_RSA_PSS_RSAE_SHA384: u16 = 0x0805;
pub const SSL_SIGN_RSA_PSS_RSAE_SHA512: u16 = 0x0806;
pub const SSL_SIGN_ML_DSA_44: u16 = 0x0904;
pub const SSL_SIGN_ML_DSA_65: u16 = 0x0905;
pub const SSL_SIGN_ML_DSA_87: u16 = 0x0906;

/// The signature algorithms Chrome verifies (SSLClientSocketImpl::Init's kVerifyPrefs, set with
/// SSL_set_verify_algorithm_prefs): ML-DSA-44/65/87, then ECDSA P-256, RSA-PSS and PKCS#1 at SHA-256, -384, -512.
/// The ClientHello's signature_algorithms lists them, and tls12_check_peer_sigalg refuses any other.
pub const VERIFY_PREFS: [u16; 11] = [
    SSL_SIGN_ML_DSA_44,
    SSL_SIGN_ML_DSA_65,
    SSL_SIGN_ML_DSA_87,
    SSL_SIGN_ECDSA_SECP256R1_SHA256,
    SSL_SIGN_RSA_PSS_RSAE_SHA256,
    SSL_SIGN_RSA_PKCS1_SHA256,
    SSL_SIGN_ECDSA_SECP384R1_SHA384,
    SSL_SIGN_RSA_PSS_RSAE_SHA384,
    SSL_SIGN_RSA_PKCS1_SHA384,
    SSL_SIGN_RSA_PSS_RSAE_SHA512,
    SSL_SIGN_RSA_PKCS1_SHA512,
];

/// The curves a peer's EC key may name (crypto/fipsmodule/ec's NIST groups, which libssl reaches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    P256,
    P384,
    P521,
}

/// How an EC public key's point was encoded (EVP_PKEY_get_ec_point_conv_form, X9.62 §4.3.6), which TLS 1.2's
/// ssl_check_leaf_certificate reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointConversion {
    Compressed,
    Uncompressed,
}

/// A peer's public key, by the key types ssl_parse_peer_subject_public_key_info accepts (EVP_PKEY).
#[derive(Clone, Debug)]
pub enum PeerKey {
    Rsa(Box<rsa::PublicKey>),
    EcP256(p256::ecdsa::VerifyingKey, PointConversion),
    EcP384(p384::ecdsa::VerifyingKey, PointConversion),
    EcP521(Box<p521::ecdsa::VerifyingKey>, PointConversion),
    /// An Ed25519 key parses, as BoringSSL's does, but no verify preference names Ed25519, so it never checks a
    /// signature: tls12_check_peer_sigalg refuses every algorithm for it.
    Ed25519([u8; 32]),
    MlDsa44(Box<ml_dsa::VerifyingKey<MlDsa44>>),
    MlDsa65(Box<ml_dsa::VerifyingKey<MlDsa65>>),
    MlDsa87(Box<ml_dsa::VerifyingKey<MlDsa87>>),
}

/// EVP_PKEY_id's key types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyType {
    Rsa,
    Ec,
    MlDsa44,
    MlDsa65,
    MlDsa87,
}

/// The EVP_MDs a peer's signature is verified with: SHA-1 for the certificate verifier's legacy algorithms,
/// and SHA-2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Md {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Md {
    fn size(self) -> usize {
        match self {
            Md::Sha1 => 20,
            Md::Sha256 => 32,
            Md::Sha384 => 48,
            Md::Sha512 => 64,
        }
    }

    fn hash(self, data: &[u8]) -> Vec<u8> {
        match self {
            Md::Sha1 => sha1::Sha1::digest(data).to_vec(),
            Md::Sha256 => sha2::Sha256::digest(data).to_vec(),
            Md::Sha384 => sha2::Sha384::digest(data).to_vec(),
            Md::Sha512 => sha2::Sha512::digest(data).to_vec(),
        }
    }
}

/// RFC 8017 §9.2 note 1's DigestInfo prefix for SHA-1, as BoringSSL's RSA_add_pkcs1_prefix writes it (with the
/// NULL parameters); sha1 is built without its OID table, so the prefix is spelled here.
const SHA1_DIGEST_INFO_PREFIX: [u8; 15] = [
    0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14,
];

/// SSL_SIGNATURE_ALGORITHM.
struct SignatureAlgorithm {
    sigalg: u16,
    pkey_type: KeyType,
    curve: Option<Curve>,
    /// None for the algorithms that sign the message itself (ML-DSA).
    digest: Option<Md>,
    is_rsa_pss: bool,
    tls12_ok: bool,
    tls13_ok: bool,
}

/// kSignatureAlgorithms' rows for the algorithms in VERIFY_PREFS, which are the only ones this client verifies:
/// tls12_check_peer_sigalg refuses any other before ssl_pkey_supports_algorithm reads the table, so BoringSSL's
/// other rows (SHA-1, the TLS 1.0 MD5-SHA1 pair, P-521 with SHA-512, Ed25519, the legacy PKCS#1 code point
/// clients sign with) decide nothing here. No row is client-only, the one property a client's verify reads that
/// these rows do not carry.
const K_SIGNATURE_ALGORITHMS: [SignatureAlgorithm; 11] = {
    const fn row(
        sigalg: u16,
        pkey_type: KeyType,
        curve: Option<Curve>,
        digest: Option<Md>,
        is_rsa_pss: bool,
        tls12_ok: bool,
    ) -> SignatureAlgorithm {
        SignatureAlgorithm {
            sigalg,
            pkey_type,
            curve,
            digest,
            is_rsa_pss,
            tls12_ok,
            // PKCS#1 v1.5 is TLS 1.2 only (RFC 8446 §4.2.3); every other row here is allowed in TLS 1.3.
            tls13_ok: !(matches!(pkey_type, KeyType::Rsa) && !is_rsa_pss),
        }
    }
    use KeyType::*;
    [
        row(
            SSL_SIGN_RSA_PKCS1_SHA256,
            Rsa,
            None,
            Some(Md::Sha256),
            false,
            true,
        ),
        row(
            SSL_SIGN_RSA_PKCS1_SHA384,
            Rsa,
            None,
            Some(Md::Sha384),
            false,
            true,
        ),
        row(
            SSL_SIGN_RSA_PKCS1_SHA512,
            Rsa,
            None,
            Some(Md::Sha512),
            false,
            true,
        ),
        row(
            SSL_SIGN_RSA_PSS_RSAE_SHA256,
            Rsa,
            None,
            Some(Md::Sha256),
            true,
            true,
        ),
        row(
            SSL_SIGN_RSA_PSS_RSAE_SHA384,
            Rsa,
            None,
            Some(Md::Sha384),
            true,
            true,
        ),
        row(
            SSL_SIGN_RSA_PSS_RSAE_SHA512,
            Rsa,
            None,
            Some(Md::Sha512),
            true,
            true,
        ),
        row(
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            Ec,
            Some(Curve::P256),
            Some(Md::Sha256),
            false,
            true,
        ),
        row(
            SSL_SIGN_ECDSA_SECP384R1_SHA384,
            Ec,
            Some(Curve::P384),
            Some(Md::Sha384),
            false,
            true,
        ),
        row(SSL_SIGN_ML_DSA_44, MlDsa44, None, None, false, false),
        row(SSL_SIGN_ML_DSA_65, MlDsa65, None, None, false, false),
        row(SSL_SIGN_ML_DSA_87, MlDsa87, None, None, false, false),
    ]
};

fn get_signature_algorithm(sigalg: u16) -> Option<&'static SignatureAlgorithm> {
    K_SIGNATURE_ALGORITHMS.iter().find(|a| a.sigalg == sigalg)
}

/// DER OIDs of the key types (the OBJECT IDENTIFIER contents).
const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const OID_EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_PRIME256V1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const OID_SECP384R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x22];
const OID_SECP521R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x23];
const OID_ED25519: &[u8] = &[0x2b, 0x65, 0x70];
const OID_ML_DSA_44: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11];
const OID_ML_DSA_65: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12];
const OID_ML_DSA_87: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13];

/// RSA_parse_public_key and rsa_check_public_key: RSAPublicKey { modulus, publicExponent } (RFC 8017 §A.1.1)
/// with a modulus of 512 to 16384 bits (OPENSSL_RSA_MIN/MAX_MODULUS_BITS) that is odd, and an odd exponent of 2
/// to 33 bits. A peer's key is input, so every bound is a refusal.
fn rsa_public_key_from_bytes(key: &[u8]) -> Option<rsa::PublicKey> {
    let mut cbs = Cbs::new(key);
    let mut seq = cbs.get_asn1(CBS_ASN1_SEQUENCE)?;
    let mut integer = || {
        let i = seq.get_asn1(super::bytestring::CBS_ASN1_INTEGER)?;
        i.is_unsigned_asn1_integer().then_some(i.data())
    };
    let (n, e) = (integer()?, integer()?);
    if !seq.is_empty() || !cbs.is_empty() {
        return None;
    }
    let bits = |v: &[u8]| {
        let v = &v[v.iter().position(|&b| b != 0).unwrap_or(v.len())..];
        v.first()
            .map_or(0, |&b| 8 * v.len() - b.leading_zeros() as usize)
    };
    let odd = |v: &[u8]| v.last().is_some_and(|b| b & 1 == 1);
    let (n_bits, e_bits) = (bits(n), bits(e));
    if !(512..=16384).contains(&n_bits) || !odd(n) || !(2..=33).contains(&e_bits) || !odd(e) {
        return None;
    }
    let n = BoxedUint::from_be_slice_vartime(n);
    let e = BoxedUint::from_be_slice_vartime(e);
    // The bounds above are BoringSSL's, which the crate's own checks (e < n, both odd, e within 33 bits) admit.
    Some(
        rsa::PublicKey::new_with_size_limits(n, e, 512..=16384)
            .expect("a key within BoringSSL's bounds is within the crate's"),
    )
}

/// EC_POINT_oct2point's encodings (X9.62 §4.3.6): uncompressed (04, x, y) or compressed (02 or 03, x), each
/// field element the curve's field length, on the curve; no point at infinity.
fn ec_key_from_bytes(curve: Curve, key: &[u8]) -> Option<PeerKey> {
    let field_len = match curve {
        Curve::P256 => 32,
        Curve::P384 => 48,
        Curve::P521 => 66,
    };
    let well_formed = match key.first() {
        Some(4) => key.len() == 1 + 2 * field_len,
        Some(2 | 3) => key.len() == 1 + field_len,
        _ => false,
    };
    if !well_formed {
        return None;
    }
    let form = if key[0] == 4 {
        PointConversion::Uncompressed
    } else {
        PointConversion::Compressed
    };
    Some(match curve {
        Curve::P256 => PeerKey::EcP256(p256::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()?, form),
        Curve::P384 => PeerKey::EcP384(p384::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()?, form),
        Curve::P521 => PeerKey::EcP521(
            Box::new(p521::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()?),
            form,
        ),
    })
}

/// FIPS 204's pkEncode: a public key is exactly the parameter set's length, and every such string decodes.
fn ml_dsa_key<P: MlDsaParams>(key: &[u8]) -> Option<Box<ml_dsa::VerifyingKey<P>>> {
    let enc = ml_dsa::EncodedVerifyingKey::<P>::try_from(key).ok()?;
    Some(Box::new(ml_dsa::VerifyingKey::decode(&enc)))
}

/// ssl_parse_peer_subject_public_key_info (EVP_PKEY_from_subject_public_key_info over RSA, P-256, P-384,
/// P-521, Ed25519 and ML-DSA-44/65/87): a DER SubjectPublicKeyInfo (RFC 5280 §4.1.2.7) and nothing after it.
/// The refusal is the EVP reason BoringSSL queues: an algorithm or curve not in that list is
/// EVP_UNSUPPORTED_ALGORITHM, and anything else that does not decode (the key's BIT STRING padding byte is
/// read once the algorithm is known) is EVP_DECODE_ERROR, which also stands for the EC library's reason when
/// the point itself is refused.
pub fn ssl_parse_peer_subject_public_key_info(spki: &[u8]) -> Result<PeerKey, Reason> {
    use Reason::{EVP_DECODE_ERROR, EVP_UNSUPPORTED_ALGORITHM};
    let mut cbs = Cbs::new(spki);
    let mut seq = cbs.get_asn1(CBS_ASN1_SEQUENCE).ok_or(EVP_DECODE_ERROR)?;
    let mut algorithm = seq.get_asn1(CBS_ASN1_SEQUENCE).ok_or(EVP_DECODE_ERROR)?;
    let oid = algorithm
        .get_asn1(CBS_ASN1_OBJECT)
        .ok_or(EVP_DECODE_ERROR)?;
    let key = seq.get_asn1(CBS_ASN1_BITSTRING).ok_or(EVP_DECODE_ERROR)?;
    if !seq.is_empty() || !cbs.is_empty() {
        return Err(EVP_DECODE_ERROR);
    }
    if ![
        OID_RSA_ENCRYPTION,
        OID_EC_PUBLIC_KEY,
        OID_ED25519,
        OID_ML_DSA_44,
        OID_ML_DSA_65,
        OID_ML_DSA_87,
    ]
    .contains(&oid.data())
    {
        return Err(EVP_UNSUPPORTED_ALGORITHM);
    }
    // Every supported key is a byte string, the BIT STRING with no unused bits.
    let mut key_bytes = key;
    if key_bytes.get_u8() != Some(0) {
        return Err(EVP_DECODE_ERROR);
    }
    let key = key_bytes.data();
    let mut params = algorithm;
    let decoded = match oid.data() {
        // RFC 3279 §2.3.1: the parameters are NULL.
        OID_RSA_ENCRYPTION => {
            let null = params.get_asn1(CBS_ASN1_NULL).ok_or(EVP_DECODE_ERROR)?;
            if !null.is_empty() || !params.is_empty() {
                return Err(EVP_DECODE_ERROR);
            }
            rsa_public_key_from_bytes(key).map(|k| PeerKey::Rsa(Box::new(k)))
        }
        // RFC 5480 §2.1.1: the namedCurve form only; a curve outside the list is EC_R_UNKNOWN_GROUP, which
        // eckey_pub_decode turns into an unsupported algorithm.
        OID_EC_PUBLIC_KEY => {
            let curve = match params
                .get_asn1(CBS_ASN1_OBJECT)
                .ok_or(EVP_DECODE_ERROR)?
                .data()
            {
                OID_PRIME256V1 => Curve::P256,
                OID_SECP384R1 => Curve::P384,
                OID_SECP521R1 => Curve::P521,
                _ => return Err(EVP_UNSUPPORTED_ALGORITHM),
            };
            if !params.is_empty() {
                return Err(EVP_DECODE_ERROR);
            }
            ec_key_from_bytes(curve, key)
        }
        // RFC 8410 §3 and FIPS 204 keys (draft-ietf-lamps-dilithium-certificates): the parameters are absent.
        _ if !params.is_empty() => return Err(EVP_DECODE_ERROR),
        OID_ED25519 => key.try_into().ok().map(PeerKey::Ed25519),
        OID_ML_DSA_44 => ml_dsa_key(key).map(PeerKey::MlDsa44),
        OID_ML_DSA_65 => ml_dsa_key(key).map(PeerKey::MlDsa65),
        OID_ML_DSA_87 => ml_dsa_key(key).map(PeerKey::MlDsa87),
        _ => unreachable!("the algorithm was checked above"),
    };
    decoded.ok_or(EVP_DECODE_ERROR)
}

impl PeerKey {
    /// ssl_cipher_auth_mask_for_key with signing allowed: an RSA key both signs and decrypts, an EC or Ed25519
    /// key signs for the ECDSA suites, and no other key serves TLS 1.2.
    pub fn serves_auth(&self, auth: Auth) -> bool {
        match self {
            PeerKey::Rsa(_) => matches!(auth, Auth::RsaSign | Auth::RsaDecrypt),
            PeerKey::EcP256(..)
            | PeerKey::EcP384(..)
            | PeerKey::EcP521(..)
            | PeerKey::Ed25519(_) => auth == Auth::Ecdsa,
            PeerKey::MlDsa44(_) | PeerKey::MlDsa65(_) | PeerKey::MlDsa87(_) => false,
        }
    }

    /// An EC key's curve as a TLS group (ssl_nid_to_group_id: secp521r1 is group 25) and how its point was
    /// encoded; None for any other key.
    pub fn ec_group(&self) -> Option<(u16, PointConversion)> {
        match self {
            PeerKey::EcP256(_, form) => Some((SSL_GROUP_SECP256R1, *form)),
            PeerKey::EcP384(_, form) => Some((SSL_GROUP_SECP384R1, *form)),
            PeerKey::EcP521(_, form) => Some((SSL_GROUP_SECP521R1, *form)),
            _ => None,
        }
    }

    fn key_type(&self) -> Option<KeyType> {
        Some(match self {
            PeerKey::Rsa(_) => KeyType::Rsa,
            PeerKey::EcP256(..) | PeerKey::EcP384(..) | PeerKey::EcP521(..) => KeyType::Ec,
            PeerKey::MlDsa44(_) => KeyType::MlDsa44,
            PeerKey::MlDsa65(_) => KeyType::MlDsa65,
            PeerKey::MlDsa87(_) => KeyType::MlDsa87,
            PeerKey::Ed25519(_) => return None,
        })
    }

    fn curve(&self) -> Option<Curve> {
        match self {
            PeerKey::EcP256(..) => Some(Curve::P256),
            PeerKey::EcP384(..) => Some(Curve::P384),
            PeerKey::EcP521(..) => Some(Curve::P521),
            _ => None,
        }
    }
}

/// ssl_pkey_supports_algorithm for a signature this client verifies, at negotiated `version` (TLS 1.2 or
/// later): the algorithm's key type is the key's, an RSA key is long enough for PSS at the algorithm's hash
/// (emLen of at least twice the hash plus 2), TLS 1.3 allows the algorithm, and in TLS 1.3 an ECDSA algorithm
/// names the key's curve.
pub fn ssl_pkey_supports_algorithm(key: &PeerKey, sigalg: u16, version: u16) -> bool {
    let Some(alg) = get_signature_algorithm(sigalg) else {
        return false;
    };
    if key.key_type() != Some(alg.pkey_type) {
        return false;
    }
    if let (true, PeerKey::Rsa(rsa), Some(md)) = (alg.is_rsa_pss, key, alg.digest) {
        use rsa::traits::PublicKeyParts;
        if rsa.size() < 2 * md.size() + 2 {
            return false;
        }
    }
    if version >= TLS1_3_VERSION {
        alg.tls13_ok && (alg.pkey_type != KeyType::Ec || key.curve() == alg.curve)
    } else {
        alg.tls12_ok
    }
}

/// ECDSA_SIG_parse: Ecdsa-Sig-Value ::= SEQUENCE { r INTEGER, s INTEGER } (RFC 3279 §2.2.3) in DER, nothing
/// after it, each integer non-negative; r and s as big-endian magnitudes.
fn ecdsa_sig_parse(signature: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut cbs = Cbs::new(signature);
    let mut seq = cbs.get_asn1(CBS_ASN1_SEQUENCE)?;
    let mut integer = || {
        let i = seq.get_asn1(super::bytestring::CBS_ASN1_INTEGER)?;
        let d = i.data();
        i.is_unsigned_asn1_integer()
            .then(|| &d[d.iter().position(|&b| b != 0).unwrap_or(d.len())..])
    };
    let (r, s) = (integer()?, integer()?);
    (seq.is_empty() && cbs.is_empty()).then_some((r, s))
}

/// ECDSA_do_verify over a digest: r and s in [1, n-1], then the verification equation; the digest is used as
/// FIPS 186-5 §6.4.2 takes it, its leftmost bits up to the order's length.
fn ecdsa_verify<C>(key: &ecdsa::VerifyingKey<C>, digest: &[u8], r: &[u8], s: &[u8]) -> bool
where
    C: ecdsa::EcdsaCurve + elliptic_curve::CurveArithmetic,
{
    use ecdsa::signature::hazmat::PrehashVerifier;
    let field_len = <C::FieldBytesSize as elliptic_curve::array::typenum::Unsigned>::USIZE;
    if r.len() > field_len || s.len() > field_len {
        return false;
    }
    let pad = |v: &[u8]| {
        let mut out = elliptic_curve::FieldBytes::<C>::default();
        out[field_len - v.len()..].copy_from_slice(v);
        out
    };
    // from_scalars refuses zero and anything not below the order.
    let Ok(sig) = ecdsa::Signature::<C>::from_scalars(pad(r), pad(s)) else {
        return false;
    };
    key.verify_prehash(digest, &sig).is_ok()
}

fn ml_dsa_verify<P: MlDsaParams>(
    key: &ml_dsa::VerifyingKey<P>,
    signature: &[u8],
    input: &[u8],
) -> bool {
    let Ok(enc) = ml_dsa::EncodedSignature::<P>::try_from(signature) else {
        return false;
    };
    // FIPS 204 §5.3 ML-DSA.Verify with the empty context string TLS uses (RFC 9881 / BoringSSL's MLDSA*_verify).
    ml_dsa::Signature::<P>::decode(&enc)
        .is_some_and(|sig| key.verify_with_context(input, &[], &sig))
}

/// ssl_public_key_verify: whether `signature` is `key`'s signature of `input` under `sigalg`, which
/// ssl_pkey_supports_algorithm admitted for the key.
pub fn ssl_public_key_verify(
    key: &PeerKey,
    sigalg: u16,
    version: u16,
    signature: &[u8],
    input: &[u8],
) -> bool {
    if !ssl_pkey_supports_algorithm(key, sigalg, version) {
        return false;
    }
    let alg = get_signature_algorithm(sigalg).expect("supported algorithms have a row");
    evp_digest_verify(key, alg.digest, alg.is_rsa_pss, signature, input)
}

/// EVP_DigestVerify: whether `signature` is `key`'s signature of `input`, hashed with `md`, which is None
/// exactly for ML-DSA, which signs the message itself (FIPS 204 §5.3 with the empty context). RSA-PSS uses MGF1
/// with `md` and a salt of its length (RSA_PSS_SALTLEN_DIGEST). Callers pair the key's type with `md` and
/// `is_rsa_pss` before asking, and no caller verifies with an Ed25519 key.
pub fn evp_digest_verify(
    key: &PeerKey,
    md: Option<Md>,
    is_rsa_pss: bool,
    signature: &[u8],
    input: &[u8],
) -> bool {
    let digest = md.map(|md| md.hash(input));
    match (key, md, digest.as_deref()) {
        (PeerKey::Rsa(rsa), Some(md), Some(hashed)) => {
            let ok = if is_rsa_pss {
                match md {
                    Md::Sha1 => {
                        rsa.verify(rsa::Pss::<sha1::Sha1>::new_with_salt(20), hashed, signature)
                    }
                    Md::Sha256 => rsa.verify(
                        rsa::Pss::<sha2::Sha256>::new_with_salt(32),
                        hashed,
                        signature,
                    ),
                    Md::Sha384 => rsa.verify(
                        rsa::Pss::<sha2::Sha384>::new_with_salt(48),
                        hashed,
                        signature,
                    ),
                    Md::Sha512 => rsa.verify(
                        rsa::Pss::<sha2::Sha512>::new_with_salt(64),
                        hashed,
                        signature,
                    ),
                }
            } else {
                let scheme = match md {
                    Md::Sha1 => rsa::Pkcs1v15Sign {
                        hash_len: Some(md.size()),
                        prefix: SHA1_DIGEST_INFO_PREFIX.into(),
                    },
                    Md::Sha256 => rsa::Pkcs1v15Sign::new::<sha2::Sha256>(),
                    Md::Sha384 => rsa::Pkcs1v15Sign::new::<sha2::Sha384>(),
                    Md::Sha512 => rsa::Pkcs1v15Sign::new::<sha2::Sha512>(),
                };
                rsa.verify(scheme, hashed, signature)
            };
            ok.is_ok()
        }
        (
            PeerKey::EcP256(..) | PeerKey::EcP384(..) | PeerKey::EcP521(..),
            Some(_),
            Some(hashed),
        ) if !is_rsa_pss => {
            let Some((r, s)) = ecdsa_sig_parse(signature) else {
                return false;
            };
            match key {
                PeerKey::EcP256(k, _) => ecdsa_verify(k, hashed, r, s),
                PeerKey::EcP384(k, _) => ecdsa_verify(k, hashed, r, s),
                PeerKey::EcP521(k, _) => ecdsa_verify(k, hashed, r, s),
                _ => unreachable!("matched as an EC key"),
            }
        }
        (PeerKey::MlDsa44(k), None, None) if !is_rsa_pss => ml_dsa_verify(k, signature, input),
        (PeerKey::MlDsa65(k), None, None) if !is_rsa_pss => ml_dsa_verify(k, signature, input),
        (PeerKey::MlDsa87(k), None, None) if !is_rsa_pss => ml_dsa_verify(k, signature, input),
        _ => unreachable!("a caller paired {md:?} (PSS {is_rsa_pss}) with a key it does not fit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::bytestring::Cbb;
    use crate::ssl::ssl_cert::{KeyUsage, ssl_cert_check_key_usage, ssl_cert_parse_pubkey};
    use crate::ssl::ssl_config::TLS1_2_VERSION;
    use crate::ssl::test_vector;

    const RFC8448: &str = include_str!("testdata/rfc8448_simple_1rtt_messages.txt");

    /// A DER SubjectPublicKeyInfo of `algorithm` (the AlgorithmIdentifier's contents) and `key`.
    fn spki(algorithm: &[u8], key: &[u8]) -> Vec<u8> {
        let mut c = Cbb::new();
        der(&mut c, 0x30, |c| {
            der(c, 0x30, |c| c.add_bytes(algorithm));
            der(c, 0x03, |c| {
                c.add_u8(0);
                c.add_bytes(key);
            });
        });
        c.into_bytes()
    }

    /// One DER element with a short or one-byte long form length.
    fn der(c: &mut Cbb, tag: u8, body: impl FnOnce(&mut Cbb)) {
        let mut inner = Cbb::new();
        body(&mut inner);
        let inner = inner.into_bytes();
        c.add_u8(tag);
        match inner.len() {
            n @ 0..128 => c.add_u8(n as u8),
            n @ 128..256 => {
                c.add_u8(0x81);
                c.add_u8(n as u8);
            }
            n => {
                c.add_u8(0x82);
                c.add_u16(n as u16);
            }
        }
        c.add_bytes(&inner);
    }

    fn oid(c: &mut Cbb, oid: &[u8]) {
        der(c, 0x06, |c| c.add_bytes(oid));
    }

    /// RFC 8446 §4.4.3: 64 spaces, the server's context string and a zero byte, then the transcript hash.
    fn server_signature_input(transcript_hash: &[u8]) -> Vec<u8> {
        let mut input = vec![0x20; 64];
        input.extend_from_slice(b"TLS 1.3, server CertificateVerify\0");
        input.extend_from_slice(transcript_hash);
        input
    }

    /// RFC 8448 §3's server CertificateVerify, byte for byte: rsa_pss_rsae_sha256 by the leaf's 1024-bit RSA key
    /// over the transcript through Certificate.
    #[test]
    fn rfc8448_certificate_verify() {
        let certificate = test_vector(RFC8448, "certificate");
        // Certificate: context 00, a 0x1b5-byte list, one entry with its 0x1b0-byte certificate and no extensions.
        assert_eq!(certificate[4..11], [0, 0, 1, 0xb5, 0, 1, 0xb0]);
        let leaf = &certificate[11..11 + 0x1b0];
        let key = ssl_cert_parse_pubkey(leaf).expect("the RFC's leaf parses");
        assert!(matches!(&key, PeerKey::Rsa(k) if rsa::traits::PublicKeyParts::size(&**k) == 128));
        assert_eq!(
            ssl_cert_check_key_usage(leaf, KeyUsage::DigitalSignature),
            Ok(())
        );

        let transcript: Vec<u8> = [
            "client_hello",
            "server_hello",
            "encrypted_extensions",
            "certificate",
        ]
        .iter()
        .flat_map(|m| test_vector(RFC8448, m))
        .collect();
        let input = server_signature_input(&sha2::Sha256::digest(&transcript));
        let cv = test_vector(RFC8448, "certificate_verify");
        assert_eq!(cv[4..8], [0x08, 0x04, 0x00, 0x80]);
        let signature = &cv[8..];
        assert!(ssl_public_key_verify(
            &key,
            SSL_SIGN_RSA_PSS_RSAE_SHA256,
            TLS1_3_VERSION,
            signature,
            &input
        ));
        let mut bad = signature.to_vec();
        bad[5] ^= 1;
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_RSA_PSS_RSAE_SHA256,
            TLS1_3_VERSION,
            &bad,
            &input
        ));
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_RSA_PSS_RSAE_SHA256,
            TLS1_3_VERSION,
            &signature[1..],
            &input
        ));
        // A 1024-bit key is too short for PSS with SHA-512 (2 * 64 + 2 > 128); PKCS#1 is TLS 1.2 only.
        assert!(!ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_RSA_PSS_RSAE_SHA512,
            TLS1_3_VERSION
        ));
        assert!(ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_RSA_PSS_RSAE_SHA384,
            TLS1_3_VERSION
        ));
        assert!(!ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_RSA_PKCS1_SHA256,
            TLS1_3_VERSION
        ));
        assert!(ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_RSA_PKCS1_SHA256,
            TLS1_2_VERSION
        ));
        assert!(!ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_2_VERSION
        ));
    }

    /// Every algorithm Chrome lists has a row, so tls12_check_peer_sigalg's admission reaches a verifier.
    #[test]
    fn every_verify_pref_has_a_row() {
        for s in VERIFY_PREFS {
            assert!(get_signature_algorithm(s).is_some(), "{s:#06x}");
        }
    }

    fn rsa_spki(n: &[u8], e: &[u8]) -> Vec<u8> {
        let mut alg = Cbb::new();
        oid(&mut alg, OID_RSA_ENCRYPTION);
        der(&mut alg, 0x05, |_| {});
        let mut key = Cbb::new();
        der(&mut key, 0x30, |c| {
            der(c, 0x02, |c| c.add_bytes(n));
            der(c, 0x02, |c| c.add_bytes(e));
        });
        spki(&alg.into_bytes(), &key.into_bytes())
    }

    /// rsa_check_public_key's bounds, and RFC 3279's NULL parameters.
    #[test]
    fn rsa_keys() {
        let n = test_vector(RFC8448, "server_rsa_modulus");
        let n_der = [&[0][..], &n].concat();
        assert!(ssl_parse_peer_subject_public_key_info(&rsa_spki(&n_der, &[1, 0, 1])).is_ok());
        let refused =
            |n: &[u8], e: &[u8]| ssl_parse_peer_subject_public_key_info(&rsa_spki(n, e)).is_err();
        assert!(
            refused(&n, &[1, 0, 1]),
            "a modulus with its high bit set is negative without a leading zero"
        );
        assert!(refused(&n_der, &[1]), "e = 1");
        assert!(refused(&n_der, &[1, 0, 0]), "an even e");
        assert!(refused(&n_der, &[2, 0, 0, 0, 1]), "a 34-bit e");
        assert!(!refused(&n_der, &[1, 0, 0, 0, 1]), "a 33-bit e");
        let mut even = n_der.clone();
        *even.last_mut().unwrap() &= 0xfe;
        assert!(refused(&even, &[3]), "an even modulus");
        let mut small = vec![0, 0x80];
        small.extend([0u8; 63]);
        *small.last_mut().unwrap() = 1;
        assert!(!refused(&small, &[3]), "512 bits");
        assert!(
            refused(&small[1..], &[3]) && refused(&small[..small.len() - 1], &[3]),
            "511 bits, or negative"
        );
        // Parameters other than NULL.
        let mut alg = Cbb::new();
        oid(&mut alg, OID_RSA_ENCRYPTION);
        let mut key = Cbb::new();
        der(&mut key, 0x30, |c| {
            der(c, 0x02, |c| c.add_bytes(&n_der));
            der(c, 0x02, |c| c.add_bytes(&[3]));
        });
        assert!(
            ssl_parse_peer_subject_public_key_info(&spki(&alg.into_bytes(), &key.into_bytes()))
                .is_err()
        );
    }

    fn ec_spki(curve_oid: &[u8], point: &[u8]) -> Vec<u8> {
        let mut alg = Cbb::new();
        oid(&mut alg, OID_EC_PUBLIC_KEY);
        oid(&mut alg, curve_oid);
        spki(&alg.into_bytes(), point)
    }

    fn ecdsa_der(r: &[u8], s: &[u8]) -> Vec<u8> {
        let int = |c: &mut Cbb, v: &[u8]| {
            let v = &v[v.iter().position(|&b| b != 0).unwrap_or(v.len() - 1)..];
            der(c, 0x02, |c| {
                if v[0] & 0x80 != 0 {
                    c.add_u8(0);
                }
                c.add_bytes(v);
            })
        };
        let mut c = Cbb::new();
        der(&mut c, 0x30, |c| {
            int(c, r);
            int(c, s);
        });
        c.into_bytes()
    }

    /// ECDSA P-256 and P-384: points in both encodings, the TLS 1.3 curve rule, TLS 1.2's free choice of hash,
    /// and DER signatures with r and s in range.
    #[test]
    fn ecdsa() {
        use ecdsa::signature::hazmat::PrehashSigner;
        let sk = p256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap();
        let point = sk.verifying_key().to_sec1_point(false);
        let key =
            ssl_parse_peer_subject_public_key_info(&ec_spki(OID_PRIME256V1, point.as_bytes()))
                .unwrap();
        let compressed = sk.verifying_key().to_sec1_point(true);
        assert!(
            ssl_parse_peer_subject_public_key_info(&ec_spki(OID_PRIME256V1, compressed.as_bytes()))
                .is_ok()
        );
        let input = b"signed bytes";
        let sign = |md: Md| {
            let sig: p256::ecdsa::Signature = sk.sign_prehash(&md.hash(input)).unwrap();
            let (r, s) = sig.split_bytes();
            (r.to_vec(), s.to_vec())
        };
        let (r, s) = sign(Md::Sha256);
        let sig = ecdsa_der(&r, &s);
        assert!(ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &sig,
            input
        ));
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &sig,
            b"other"
        ));
        let (r384, s384) = sign(Md::Sha384);
        let sig384 = ecdsa_der(&r384, &s384);
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP384R1_SHA384,
            TLS1_3_VERSION,
            &sig384,
            input
        ));
        assert!(ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP384R1_SHA384,
            TLS1_2_VERSION,
            &sig384,
            input
        ));
        // A non-minimal INTEGER, trailing data, r = 0 and r = n are refused.
        let mut padded = Cbb::new();
        der(&mut padded, 0x30, |c| {
            der(c, 0x02, |c| {
                c.add_bytes(&[0, 0]);
                c.add_bytes(&r);
            });
            der(c, 0x02, |c| c.add_bytes(&[&[0][..], &s].concat()));
        });
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &padded.into_bytes(),
            input
        ));
        let trailing = [&sig[..], &[0]].concat();
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &trailing,
            input
        ));
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &ecdsa_der(&[0], &s),
            input
        ));
        let order = hex_to_vec("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551");
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION,
            &ecdsa_der(&order, &s),
            input
        ));
        // X9.62's hybrid (06) and the sec1 crate's compact (05) forms, and a point off the curve.
        for tag in [5, 6] {
            let mut p = point.as_bytes().to_vec();
            p[0] = tag;
            assert!(ssl_parse_peer_subject_public_key_info(&ec_spki(OID_PRIME256V1, &p)).is_err());
        }
        let mut off = point.as_bytes().to_vec();
        off[64] ^= 1;
        assert!(ssl_parse_peer_subject_public_key_info(&ec_spki(OID_PRIME256V1, &off)).is_err());
        assert!(
            ssl_parse_peer_subject_public_key_info(&ec_spki(OID_SECP384R1, point.as_bytes()))
                .is_err()
        );

        let sk = p384::ecdsa::SigningKey::from_slice(&[9u8; 48]).unwrap();
        let point = sk.verifying_key().to_sec1_point(false);
        let key = ssl_parse_peer_subject_public_key_info(&ec_spki(OID_SECP384R1, point.as_bytes()))
            .unwrap();
        let sig: p384::ecdsa::Signature = sk.sign_prehash(&Md::Sha384.hash(input)).unwrap();
        let (r, s) = sig.split_bytes();
        let sig = ecdsa_der(&r, &s);
        assert!(ssl_public_key_verify(
            &key,
            SSL_SIGN_ECDSA_SECP384R1_SHA384,
            TLS1_3_VERSION,
            &sig,
            input
        ));
        assert!(!ssl_pkey_supports_algorithm(
            &key,
            SSL_SIGN_ECDSA_SECP256R1_SHA256,
            TLS1_3_VERSION
        ));
    }

    fn hex_to_vec(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// ML-DSA-65 (FIPS 204) with the empty context, its key exactly 1952 bytes with absent parameters.
    #[test]
    fn ml_dsa() {
        let seed = ml_dsa::SigningKey::<MlDsa65>::from_seed(&[3u8; 32].into());
        let sk = seed.expanded_key();
        let vk = sk.verifying_key().encode();
        let mut alg = Cbb::new();
        oid(&mut alg, OID_ML_DSA_65);
        let alg = alg.into_bytes();
        let key = ssl_parse_peer_subject_public_key_info(&spki(&alg, &vk)).unwrap();
        let input = b"signed bytes";
        let sig = sk.sign_deterministic(input, &[]).unwrap().encode();
        assert!(ssl_public_key_verify(
            &key,
            SSL_SIGN_ML_DSA_65,
            TLS1_3_VERSION,
            &sig,
            input
        ));
        assert!(
            !ssl_public_key_verify(&key, SSL_SIGN_ML_DSA_65, TLS1_2_VERSION, &sig, input),
            "TLS 1.3 only"
        );
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ML_DSA_44,
            TLS1_3_VERSION,
            &sig,
            input
        ));
        let ctx_sig = sk.sign_deterministic(input, b"ctx").unwrap().encode();
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ML_DSA_65,
            TLS1_3_VERSION,
            &ctx_sig,
            input
        ));
        assert!(!ssl_public_key_verify(
            &key,
            SSL_SIGN_ML_DSA_65,
            TLS1_3_VERSION,
            &sig[1..],
            input
        ));
        assert!(ssl_parse_peer_subject_public_key_info(&spki(&alg, &vk[1..])).is_err());
        let mut with_params = alg.clone();
        with_params.extend([5, 0]);
        assert!(ssl_parse_peer_subject_public_key_info(&spki(&with_params, &vk)).is_err());
    }
}
