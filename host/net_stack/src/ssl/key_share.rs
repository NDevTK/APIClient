//! BoringSSL's SSLKeyShare (ssl/ssl_key_share.cc): the client's half of a key exchange in the group a key share
//! names (RFC 8446 §4.2.8 Key Share), keeping the private key until the server's share arrives.

use elliptic_curve::Generate;
use elliptic_curve::sec1::ToSec1Point;
use rand_core::CryptoRng;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::crypto::fipsmodule::mlkem::{
    MLKEM_SEED_BYTES, MLKEM768_CIPHERTEXT_BYTES, MLKEM768_PUBLIC_KEY_BYTES, Mlkem768PrivateKey,
    mlkem768_decap, mlkem768_generate_key_external_seed,
};
use crate::ssl::ssl_config::{
    SSL_GROUP_SECP256R1, SSL_GROUP_SECP384R1, SSL_GROUP_X25519, SSL_GROUP_X25519_MLKEM768,
};
use crate::ssl::tls_record::{Reason, SSL_AD_ILLEGAL_PARAMETER, SslError};

/// RFC 7748's X25519 public value.
const X25519_PUBLIC_VALUE_LEN: usize = 32;

/// A generated key share and its private key.
pub enum SslKeyShare {
    X25519(StaticSecret),
    /// draft-ietf-tls-ecdhe-mlkem X25519MLKEM768: ML-KEM-768 then X25519 on the wire. The decapsulation key
    /// holds its expanded matrix, kilobytes, so it is boxed.
    X25519MlKem768 {
        mlkem: Box<Mlkem768PrivateKey>,
        x25519: StaticSecret,
    },
    /// ECKeyShare over P-256 or P-384: a scalar in [1, n-1], the public value an uncompressed point.
    P256(p256::NonZeroScalar),
    P384(p384::NonZeroScalar),
}

impl SslKeyShare {
    /// SSLKeyShare::Create and Generate: the share for `group_id` and its key_exchange bytes. Chrome's first
    /// ClientHello shares X25519MLKEM768 and X25519 (SSLContextConfig's send_key_share); a HelloRetryRequest
    /// may ask for any supported group.
    pub fn generate<R: CryptoRng + ?Sized>(group_id: u16, rng: &mut R) -> (Self, Vec<u8>) {
        match group_id {
            SSL_GROUP_X25519 => {
                let secret = StaticSecret::random_from_rng(rng);
                let public = PublicKey::from(&secret).to_bytes().to_vec();
                (SslKeyShare::X25519(secret), public)
            }
            SSL_GROUP_X25519_MLKEM768 => {
                // MLKEM768_generate_key draws a 64-byte seed (FIPS 203 §7.1 ML-KEM.KeyGen's d and z).
                let mut seed = [0u8; MLKEM_SEED_BYTES];
                rng.fill_bytes(&mut seed);
                let mut mlkem_public_key = [0u8; MLKEM768_PUBLIC_KEY_BYTES];
                let mlkem = mlkem768_generate_key_external_seed(&mut mlkem_public_key, &seed);
                let x25519 = StaticSecret::random_from_rng(rng);
                let mut public = mlkem_public_key.to_vec();
                public.extend_from_slice(PublicKey::from(&x25519).as_bytes());
                (SslKeyShare::X25519MlKem768 { mlkem, x25519 }, public)
            }
            SSL_GROUP_SECP256R1 => {
                let k = p256::NonZeroScalar::generate_from_rng(rng);
                let public = p256::PublicKey::from_secret_scalar(&k).to_sec1_point(false);
                (SslKeyShare::P256(k), public.as_bytes().to_vec())
            }
            SSL_GROUP_SECP384R1 => {
                let k = p384::NonZeroScalar::generate_from_rng(rng);
                let public = p384::PublicKey::from_secret_scalar(&k).to_sec1_point(false);
                (SslKeyShare::P384(k), public.as_bytes().to_vec())
            }
            _ => panic!("{group_id:#06x} is not a group this client configures"),
        }
    }

    /// SSLKeyShare::Decap: the shared secret from the server's key_exchange `ciphertext`. A share of the wrong
    /// length, an X25519 result of all zeros (RFC 7748 §6.1 Curve25519's check), or an EC share that is not an
    /// uncompressed point on the curve (RFC 8446 §4.2.8.2) is illegal_parameter. An EC secret is the shared
    /// point's x-coordinate.
    pub fn decap(&self, ciphertext: &[u8]) -> Result<Vec<u8>, SslError> {
        let bad_point = SslError::alert(Reason::BAD_ECPOINT, SSL_AD_ILLEGAL_PARAMETER);
        let x25519 = |secret: &StaticSecret, public: &[u8]| {
            let public: [u8; X25519_PUBLIC_VALUE_LEN] = public.try_into().map_err(|_| bad_point)?;
            let shared = secret.diffie_hellman(&PublicKey::from(public));
            if !shared.was_contributory() {
                return Err(bad_point);
            }
            Ok(shared.to_bytes())
        };
        match self {
            SslKeyShare::X25519(secret) => Ok(x25519(secret, ciphertext)?.to_vec()),
            SslKeyShare::X25519MlKem768 {
                mlkem,
                x25519: secret,
            } => {
                if ciphertext.len() != MLKEM768_CIPHERTEXT_BYTES + X25519_PUBLIC_VALUE_LEN {
                    return Err(bad_point);
                }
                let (ct, public) = ciphertext.split_at(MLKEM768_CIPHERTEXT_BYTES);
                let ct = ct.try_into().expect("the ciphertext's length was checked");
                let mut out = mlkem768_decap(ct, mlkem).to_vec();
                out.extend_from_slice(&x25519(secret, public)?);
                Ok(out)
            }
            SslKeyShare::P256(k) => {
                if ciphertext.first() != Some(&4) {
                    return Err(bad_point);
                }
                let peer = p256::PublicKey::from_sec1_bytes(ciphertext).map_err(|_| bad_point)?;
                Ok(p256::ecdh::diffie_hellman(k, peer.as_affine())
                    .raw_secret_bytes()
                    .to_vec())
            }
            SslKeyShare::P384(k) => {
                if ciphertext.first() != Some(&4) {
                    return Err(bad_point);
                }
                let peer = p384::PublicKey::from_sec1_bytes(ciphertext).map_err(|_| bad_point)?;
                Ok(p384::ecdh::diffie_hellman(k, peer.as_affine())
                    .raw_secret_bytes()
                    .to_vec())
            }
        }
    }

    /// SSLKeyShare::Encap for TLS 1.2's ECDHE: a fresh share in `group_id`, a group tls1_check_group_id
    /// admitted at TLS 1.2, used as the ciphertext, and the secret with the server's `peer_key`, refused as Decap
    /// refuses it. Returns the client's public value and the premaster secret.
    pub fn encap<R: CryptoRng + ?Sized>(
        group_id: u16,
        peer_key: &[u8],
        rng: &mut R,
    ) -> Result<(Vec<u8>, Vec<u8>), SslError> {
        debug_assert_ne!(
            group_id, SSL_GROUP_X25519_MLKEM768,
            "a post-quantum group needs TLS 1.3"
        );
        let (share, public) = Self::generate(group_id, rng);
        Ok((public, share.decap(peer_key)?))
    }

    pub fn group_id(&self) -> u16 {
        match self {
            SslKeyShare::X25519(_) => SSL_GROUP_X25519,
            SslKeyShare::X25519MlKem768 { .. } => SSL_GROUP_X25519_MLKEM768,
            SslKeyShare::P256(_) => SSL_GROUP_SECP256R1,
            SslKeyShare::P384(_) => SSL_GROUP_SECP384R1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key_exchange lengths Chrome 155's ClientHello carries: 1216 for X25519MLKEM768 (FIPS 203's 1184-byte
    /// ML-KEM-768 encapsulation key and X25519's 32), 32 for X25519.
    #[test]
    fn share_lengths() {
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let (k, b) = SslKeyShare::generate(SSL_GROUP_X25519_MLKEM768, &mut rng);
        assert_eq!((k.group_id(), b.len()), (SSL_GROUP_X25519_MLKEM768, 1216));
        let (k, b) = SslKeyShare::generate(SSL_GROUP_X25519, &mut rng);
        assert_eq!((k.group_id(), b.len()), (SSL_GROUP_X25519, 32));
    }

    /// ECDH over P-256 and P-384 agrees with the peer's computation; a compressed or truncated share is refused.
    #[test]
    fn ec_decap() {
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let (share, public) = SslKeyShare::generate(SSL_GROUP_SECP256R1, &mut rng);
        assert_eq!(public.len(), 65);
        let server = p256::NonZeroScalar::generate_from_rng(&mut rng);
        let server_pub = p256::PublicKey::from_secret_scalar(&server);
        let client_pub = p256::PublicKey::from_sec1_bytes(&public).unwrap();
        let expected = p256::ecdh::diffie_hellman(server, client_pub.as_affine());
        let wire = server_pub.to_sec1_point(false);
        assert_eq!(
            share.decap(wire.as_bytes()).unwrap(),
            expected.raw_secret_bytes().to_vec()
        );
        let refused = Err(SslError::alert(
            Reason::BAD_ECPOINT,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
        assert_eq!(
            share.decap(server_pub.to_sec1_point(true).as_bytes()),
            refused
        );
        assert_eq!(share.decap(&wire.as_bytes()[..64]), refused);
        let (share, public) = SslKeyShare::generate(SSL_GROUP_SECP384R1, &mut rng);
        assert_eq!((share.group_id(), public.len()), (SSL_GROUP_SECP384R1, 97));
    }

    /// TLS 1.2's encapsulation: the client's public value and the secret the server derives from it agree;
    /// a bad server point is refused as decap refuses it.
    #[test]
    fn encap() {
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let server = StaticSecret::random_from_rng(&mut rng);
        let server_public = PublicKey::from(&server).to_bytes();
        let (public, secret) =
            SslKeyShare::encap(SSL_GROUP_X25519, &server_public, &mut rng).unwrap();
        let client: [u8; 32] = public.try_into().unwrap();
        assert_eq!(
            server.diffie_hellman(&PublicKey::from(client)).as_bytes()[..],
            secret[..]
        );
        assert_eq!(
            SslKeyShare::encap(SSL_GROUP_SECP384R1, &[4; 97], &mut rng),
            Err(SslError::alert(
                Reason::BAD_ECPOINT,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
    }

    /// RFC 7748 §6.1's Alice and Bob: each side's decap of the other's public value is the shared secret it
    /// prints; the all-zero result of a low-order point is refused.
    #[test]
    fn x25519_decap() {
        let hex = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };
        let alice: [u8; 32] =
            hex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a")
                .try_into()
                .unwrap();
        let bob_public = hex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        let share = SslKeyShare::X25519(StaticSecret::from(alice));
        assert_eq!(
            share.decap(&bob_public).unwrap(),
            hex("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742")
        );
        let refused = Err(SslError::alert(
            Reason::BAD_ECPOINT,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
        assert_eq!(share.decap(&[0; 32]), refused);
        assert_eq!(share.decap(&bob_public[1..]), refused);
    }

    /// The hybrid's secret is ML-KEM-768's shared key then X25519's, from a server encapsulating to the share.
    #[test]
    fn x25519_mlkem768_decap() {
        use crate::crypto::fipsmodule::mlkem::{
            mlkem768_encap_external_entropy, mlkem768_parse_public_key,
        };
        use rand_core::Rng;
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let (share, public) = SslKeyShare::generate(SSL_GROUP_X25519_MLKEM768, &mut rng);
        let ek = mlkem768_parse_public_key(&public[..MLKEM768_PUBLIC_KEY_BYTES]).unwrap();
        let mut entropy = [0; 32];
        rng.fill_bytes(&mut entropy);
        let (ct, kem_secret) = mlkem768_encap_external_entropy(&ek, &entropy);
        let server = StaticSecret::random_from_rng(&mut rng);
        let client_x: [u8; 32] = public[1184..].try_into().unwrap();
        let mut ciphertext = ct.to_vec();
        ciphertext.extend_from_slice(PublicKey::from(&server).as_bytes());
        let mut expected = kem_secret.to_vec();
        expected.extend_from_slice(server.diffie_hellman(&PublicKey::from(client_x)).as_bytes());
        assert_eq!(share.decap(&ciphertext).unwrap(), expected);
        assert_eq!(
            share.decap(&ciphertext[1..]),
            Err(SslError::alert(
                Reason::BAD_ECPOINT,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
    }
}
