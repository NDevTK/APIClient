//! BoringSSL's SSLKeyShare (ssl/ssl_key_share.cc): the client's half of a key exchange in the group a key share
//! names (RFC 8446 §4.2.8 Key Share), keeping the private key until the server's share arrives.

use ml_kem::array::Array;
use ml_kem::{KeyExport, MlKem768};
use rand_core::CryptoRng;
use x25519_dalek::{EphemeralSecret, PublicKey};

use crate::ssl::ssl_config::{SSL_GROUP_X25519, SSL_GROUP_X25519_MLKEM768};

/// A generated key share and its private key.
pub enum SslKeyShare {
    X25519(EphemeralSecret),
    /// draft-ietf-tls-ecdhe-mlkem X25519MLKEM768: ML-KEM-768 then X25519 on the wire. The decapsulation key's
    /// expanded form is kilobytes, so it is boxed.
    X25519MlKem768 {
        mlkem: Box<ml_kem::DecapsulationKey<MlKem768>>,
        x25519: EphemeralSecret,
    },
}

impl SslKeyShare {
    /// SSLKeyShare::Create and Generate: the share for `group_id` and its key_exchange bytes. Chrome's first
    /// ClientHello shares only X25519MLKEM768 and X25519 (SSLContextConfig's send_key_share).
    pub fn generate<R: CryptoRng + ?Sized>(group_id: u16, rng: &mut R) -> (Self, Vec<u8>) {
        match group_id {
            SSL_GROUP_X25519 => {
                let secret = EphemeralSecret::random_from_rng(rng);
                let public = PublicKey::from(&secret).to_bytes().to_vec();
                (SslKeyShare::X25519(secret), public)
            }
            SSL_GROUP_X25519_MLKEM768 => {
                // MLKEM768_generate_key draws a 64-byte seed (FIPS 203 §7.1 ML-KEM.KeyGen's d and z).
                let mut seed = Array::default();
                rng.fill_bytes(&mut seed);
                let mlkem = Box::new(ml_kem::DecapsulationKey::<MlKem768>::from_seed(seed));
                let x25519 = EphemeralSecret::random_from_rng(rng);
                let mut public = mlkem.encapsulation_key().to_bytes().to_vec();
                public.extend_from_slice(PublicKey::from(&x25519).as_bytes());
                (SslKeyShare::X25519MlKem768 { mlkem, x25519 }, public)
            }
            _ => panic!(
                "no key share is built for group {group_id:#06x}: P-256 and P-384 shares arrive with \
                 HelloRetryRequest, which asks for them"
            ),
        }
    }

    pub fn group_id(&self) -> u16 {
        match self {
            SslKeyShare::X25519(_) => SSL_GROUP_X25519,
            SslKeyShare::X25519MlKem768 { .. } => SSL_GROUP_X25519_MLKEM768,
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
}
