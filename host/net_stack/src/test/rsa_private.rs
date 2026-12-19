//! A test server's RSA private key. Its private operation is a plain exponentiation by d (bn_mod_exp_mont), not
//! BoringSSL's blinded CRT transform (rsa_default_private_transform): a test key is not secret, and only its
//! outputs, which both compute alike, are compared.

use crate::crypto::fipsmodule::bn::Bignum;
use crate::crypto::fipsmodule::bn::exponentiation::bn_mod_exp_mont;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::rsa::padding::{
    rsa_padding_add_pkcs1_pss_mgf1, rsa_padding_add_pkcs1_type_1,
};
use crate::crypto::fipsmodule::rsa::{PssSaltLen, Rsa, rsa_add_pkcs1_prefix};

pub struct RsaPrivateKey {
    public: Rsa,
    d: Bignum,
}

impl RsaPrivateKey {
    /// The key (n, e, d), each big-endian.
    pub fn new(n: &[u8], e: &[u8], d: &[u8]) -> Self {
        Self {
            public: Rsa::new_public_key(Bignum::bin2bn(n), Bignum::bin2bn(e))
                .expect("a test key's public half is valid"),
            d: Bignum::bin2bn(d),
        }
    }

    /// The key's n, e and d from a DER RSAPrivateKey (RFC 8017 §A.1.2), the start of RSA_parse_private_key.
    pub fn from_der(der: &[u8]) -> Self {
        use crate::ssl::bytestring::{CBS_ASN1_INTEGER, CBS_ASN1_SEQUENCE, Cbs};
        let mut cbs = Cbs::new(der);
        let mut seq = cbs.get_asn1(CBS_ASN1_SEQUENCE).expect("an RSAPrivateKey");
        let mut integer = || {
            seq.get_asn1(CBS_ASN1_INTEGER)
                .expect("an INTEGER")
                .data()
                .to_vec()
        };
        let (version, n, e, d) = (integer(), integer(), integer(), integer());
        assert_eq!(version, [0], "a two-prime key");
        Self::new(&n, &e, &d)
    }

    pub fn public(&self) -> &Rsa {
        &self.public
    }

    /// `input`^d mod n, RSA_size bytes.
    fn private_transform(&self, input: &[u8]) -> Vec<u8> {
        let rsa = &self.public;
        let result = bn_mod_exp_mont(&Bignum::bin2bn(input), &self.d, rsa.mont_n())
            .expect("the input is below n");
        let mut out = vec![0u8; rsa.size()];
        assert!(result.bn2bin_padded(&mut out));
        out
    }

    /// RSA_sign: the PKCS#1 v1.5 signature of `digest` under `md`.
    pub fn sign_pkcs1(&self, md: EvpMd, digest: &[u8]) -> Vec<u8> {
        let mut em = vec![0u8; self.public.size()];
        let msg = rsa_add_pkcs1_prefix(md, digest).expect("a digest of md's length");
        rsa_padding_add_pkcs1_type_1(&mut em, &msg).expect("a DigestInfo fits the key");
        self.private_transform(&em)
    }

    /// RSA_sign_pss_mgf1 with RSA_PSS_SALTLEN_DIGEST and MGF1 over `md`, the salt from the OS.
    pub fn sign_pss(&self, md: EvpMd, digest: &[u8]) -> Vec<u8> {
        let mut em = vec![0u8; self.public.size()];
        let mut rand_bytes = |out: &mut [u8]| getrandom::fill(out).expect("the OS's entropy");
        rsa_padding_add_pkcs1_pss_mgf1(
            &self.public,
            &mut em,
            digest,
            md,
            None,
            PssSaltLen::Digest,
            &mut rand_bytes,
        )
        .expect("a PSS encoding fits the key");
        self.private_transform(&em)
    }

    /// RSA_decrypt with RSA_PKCS1_PADDING: the message after 00 02, the non-zero padding and 00.
    pub fn decrypt_pkcs1(&self, ciphertext: &[u8]) -> Vec<u8> {
        let em = self.private_transform(ciphertext);
        assert_eq!(&em[..2], &[0, 2], "a PKCS#1 v1.5 encryption block");
        let zero = 2 + em[2..]
            .iter()
            .position(|&b| b == 0)
            .expect("the 00 after the padding");
        assert!(zero >= 10, "at least eight padding bytes");
        em[zero + 1..].to_vec()
    }
}
