//! BoringSSL's crypto/rsa/rsa_test.cc at 7968531b: ASN1's and BadExponent's refused keys, KeyLimits over its public keys, the known answers and
//! round trips of RSAEncryptTest and TestDecrypt, CheckKey and the key generation's cases. Each constant is the original's bytes, as hex.

use super::keygen::RsaGeneration;
use super::private::{RsaNumbers, RsaPrivateKey};
use super::rsa_asn1::{rsa_private_numbers_from_bytes, rsa_public_key_from_bytes};
use super::rsa_crypt::{
    rsa_encrypt_pkcs1, rsa_encrypt_raw, rsa_padding_add_pkcs1_oaep_mgf1,
    rsa_padding_check_pkcs1_oaep_mgf1,
};
use super::{PssSaltLen, RsaError, rsa_verify, rsa_verify_pss_mgf1};
use crate::bytestring::{CBS_ASN1_BITSTRING, CBS_ASN1_SEQUENCE, Cbs};
use crate::digest::EvpMd;

/// Bytes that a seed names, in place of random ones.
fn from_seed(seed: u64) -> impl FnMut(&mut [u8]) {
    let mut state = seed;
    move |out| {
        for byte in out {
            // Steele's splitmix64.
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mixed = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            *byte = ((mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb) >> 56) as u8;
        }
    }
}

fn private_key(der: &[&str]) -> RsaPrivateKey {
    let numbers = rsa_private_numbers_from_bytes(&bytes(der)).expect("an RSAPrivateKey");
    RsaPrivateKey::new(&numbers).expect("a key that holds")
}

/// The message of an RSAES-PKCS1-v1_5 block.
fn decrypt_pkcs1(key: &RsaPrivateKey, ciphertext: &[u8]) -> Vec<u8> {
    let block = key.transform(ciphertext).expect("a number below n");
    assert_eq!(block[..2], [0, 2], "a block for encryption");
    let zero = block[2..].iter().position(|byte| *byte == 0);
    let zero = zero.expect("the zero behind the padding");
    assert!(zero >= 8, "eight bytes of padding");
    block[zero + 3..].to_vec()
}

fn bytes(hex: &[&str]) -> Vec<u8> {
    let hex = hex.concat();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

const K_PLAINTEXT: &[&str] = &["54859b342c49ea2a"];

const K_OAEP_CIPHERTEXT1: &[&str] = &[
    "53a30ec79552806f9d4cd287a05d4bee787daa2af6485e83b4c7d582a7e93e4c54a01e5f49172636372209e8de8d5149",
    "0b3427301f12bdf42fed9ecf9eda4169f78664fc7d0a4b28289e3897ae0186beb092fda05c75af0188f724a8cd443c13",
    "42f7039b881c65f483bac810e29a377977ef203d2da4e53ed4183e12c1c36865",
];

const K_OAEP_CIPHERTEXT2: &[&str] = &[
    "5610505b9aa82e3f24065bd30603de1869b21bec121476b98c7bf84aaf87a883491c5eb4e59fff00f2dd34f0109fcac6",
    "025423b2c3dc74a89fd2dc87482f028bf17a918d2d777f6f8f19de90540d1b7b968184f90348efabe507cd7f01eb868d",
    "7e7ef82a5002cdcba5fec2351f82efb91d98d507943708131cc81906132d1cb25034ad993ce6ce4c886d96c885d15ed5",
    "77020aa92af1a34a046587056b34651cef6411ee237e364f4c5db7d67930ecdfde3532d0b07e261feaa278984b779b03",
    "75330872910b77c06ee10f14f1f0b9e55f08c292792e6fef2a1b31643667f81dc8b7c3156cd8353444b291f20786d6fa",
    "4204aec51714616f1284b99947d1dc3c",
];

const K_OAEP_CIPHERTEXT3: &[&str] = &[
    "b8246b56a6ed5881aeb585d9a25b2ad790c417e080681bf1ac2bc3deb69d8bcef0c4366fec400af052a72e9b0effb5b3",
    "f2f192dbeaca03c12740057113bf1f0669ac22e9f3a7852e3c15d913cab0b8863a95c99294ce8674214954610346f4d4",
    "74b26f7c48b42ee68e1f572a1fc4026ac456b4f59f7b621ea1b9d88f64202fb1",
];

const K_KEY1: &[&str] = &[
    "3082025c02010002818100a1719077868ac7b8fc2a45826deeeb353a183fb6b01eb1d3096b054dec1c376f093132da21",
    "8a490e1628ed9a30f31453fd5bb0f64a5d52e1dae1406e65bfca45d962964a1e11c461831f588d5ed012afa5ec9b972f",
    "6cb2824a73d0d39ac9696b243c826fee4d0c7edfd7aeea3aeb04278d438159a79056c16942b3af1c8d4ebf0203010001",
    "0281806082cd4446cfebf96ff5ad3bfd901857e774db91d0d368a6aa38aa211d06f9348da035b024e0d02f759bddfe91",
    "489f5c5e575400c80fe61e5284d9c9a555f40abe88467afb18378ee66ea25f8048343f5cbe0e1ee82f50ba14963ceafb",
    "d24933dc12b8a78ab527f9004bf5d22ad02c1d9bd56c3e4bb97e39f73e39c9475ebe91024100cd33cf3701d759ccbea0",
    "1cb9f5e7449f6291a7a77b0c52cd7ee631118bd82c8a63e107c9cbce014563f55d44fbeb8d7416207d3bb4a161b0a829",
    "51c9efb6a1d5024100c968a6d388d5499d6b4496fdbf6627b41f9076862fe2ce205dee9bebc4b462477999b199bca2a6",
    "b69664d5779b45d4f099b59e614df512dd8414af1edd832443024060297f59cfcb1392176301134461748f1caa155f2f",
    "12bf5afdb4f219bee73738434619583fe1f2468a6959a4124a78a7861703990f34f18acfc34d48ccc55161024100c212",
    "b35df5e5ffcf4e438372f2f14ea4c41d81f7ff407efab5486cba1c8aec808eedc832a98fd930eb6e323bd444cfd11f6b",
    "e03746d535de799d2cb9831d10dd02400f149596a0e26cd488a70b821410ad260de4a15e013d21d2fb0ef958a5ca1e21",
    "b3f59a6c3d5a72b12dfeac094fdde544d14ef859853a65e2cdbc271d9b489fb9",
];

const K_KEY2: &[&str] = &[
    "308204a10201000282010100933a4fc96a0a6b2804fab70556dfa0aa4faaab94a0a925efc596d2d46616622c137b91d0",
    "360a10116d7a91b6e47457c13d7abe24053a040b739153b17410e187dc91289c1ee5f2b9fca24834b678ed6d95fbf2c0",
    "4e1ca415003c8a682bd6ced5b39f6602a70d08a3239be536961322f969a687889b853f839cab1a1b6d8d16f45ebdee4b",
    "5956f89d58cdd28385594384634fe61a86660db5a08789b6138243da34923b68c495712f15c2e043673c08003610c3b4",
    "464c4e6ef544a904449dcec70579ee11cfaf2cd79a32d3a530d43a784337742290240411d7950852a471416894b0a0c3",
    "ec4ed2c4307198649ce37c76ef33a32bb18763d25c09fc902d92f457020103028201006226dfdb9c06f21aadfc7a038f",
    "3fc0718a71c7b86b1b6e9fd90f3738440eec1d62526135795c0ab648fc6124984d8fd628fc7ec2ae26ad5cf7b637cba2",
    "b5ebafe860c5bd69eea1d15316dacdcefb48f3b952a1d589686d63557db19ac7e489e3cd14eeac6f5e05c217bd4379b9",
    "621750f119afb067ae2a57bdc766bcf3b364a1e316749eea025cab94d89702420c2cba54b9afe04593ad7fb3106a9650",
    "4bafcfc827622d83e926c694c1ef5c8e064253e556afc29901aa9a71bce821332a2da336ac1b8619f8cd1f80a42698b8",
    "9f6262d51a7feedbdf81d321db3392eeffe22f3277736a58ab21f3e3e1bc4f1272a6b5c2fb279ec8caab64a087079def",
    "ca0fdb02818100e6d34dc0a1910e62fdb0ddc630b88ccb14c14b6930ddcd8667cb3714c503d2b469ab3de516810fe550",
    "f418b1ecbc71e9809906e4a3fe44844a2d1e077f22706d4fd4930b8b99ce1eabcd4cd2d310475c099f6d82c00875e33d",
    "83c2195029ec1f8429ccf156eebd545de619df0d1ca4bb0afe8444291df95c80965b24b4f7021b02818100a348f19c58",
    "c25f38fbd81239f18e73a1cf7812e0ed2abbefac23b2bfd60ce96e1eabea3f6836a71fe5abe086a5763298dd75b52bbc",
    "cb8a03007c2ecaf8bc19e4e3a331bd1d202b09ad6f4ced48d4df87f9f046b9864c4b71e74878dcedc7820244d3a6b310",
    "5f6281fcb8e40ef41addab3fbc63795b39695eeaa915fe90ecda750281810099e233d5c10b5eeca92093d975d05ddcb8",
    "80dcf0cb3e8904453224b88357e1cd9bc77e98b9ab5fee35f810769dd2f69bab10af4317fed8583173695a54c1a048df",
    "e30cb25d1134147288dde1e20ada3d5bbf9e572ab04e977e57d6bb8ac69d6a581bddf639f47e383e996694b3686dd207",
    "54582d70bea63dab0ee76dcdfa01670281806cdb4bbd908194d0a7e5617bf65ef7c134fab7409e1c7d4a72c2772a8eb3",
    "464969c7f17f9acf1a1543c7eb046e4ecc65e8f923727ddd06acaafd7487507d669897c22128be157206739f889e308d",
    "ea5aa6a02f265988324bef85a5e89e850156d88d19ccb594ec56a87b42b4a2bc93c77fd2ecfb9226463f471b63ff0b48",
    "91a30281802c4ab9a4467bff507ebf60473b2b6682dc0e536571e9da2ab8329342b7ffea6766f1bc8728652979caab93",
    "56da95c126443d27c191c69bd9ec9db749e716ee9987509581d45c5b5a5d0a43a5a78f5a8049a0b71085c7f4423486b6",
    "5f3f889ec7f55929396848f2d7085b928e6beaa5635fc0fbe4e1b27db740e95506bf58256f",
];

const K_KEY3: &[&str] = &[
    "3082025b02010002818100bbf82f090682ce9c2338ac2b9da871f7368d07eed41043a440d6b6f07454f51fb8dfbaaf03",
    "5c02ab61ea48ceeb6fcd4876ed520d60e1ec4619719d8a5b8b807fafb8e0a3dfc737723ee6b4b7d93a2584ee6a649d06",
    "0953748834b2454598394ee0aab12d7b61a51f527a9a41f6c1687fe2537298ca2a8f5946f8e5fd091dbdcb0201110281",
    "8100a5dafc5341faf289c4b988db30c1cdf83f31251e0668b42784813801579641b29410b3c7998d6bc465745e5c3926",
    "69d6870da2c082a939e37fdcb82ec93edac97ff3ad5950accfbc111c76f1a9529444e56aaf68c56c092cd38dc3bef5d2",
    "0a939926ed4f74a13eddfbe1a1cecc4894af9428c2b7b8883fe4463a4bc85b1cb3c1024100eecfae81b1b9b3c908810b",
    "10a1b5600199eb9f44aef4fda493b81a9e3d84f632124ef0236e5d1e3b7e28fae7aa040a2d5b252176459d1f397541ba",
    "2a58fb6599024100c97fb1f027f453f6341233eaaad1d9353f6c42d08866b1d05a0f2035028b9d869840b41666b42e92",
    "ea0da3b43204b5cfce3352524d0416a5a441e700af461503024054494ca63eba0337e4e24023fcd69a5aeb07dddc0183",
    "a4d0ac9b54b051f2b13ed9490975eab77414ff59c1f7692e9a2e202b38fc910a474174adc93c1f67c9810240471e0290",
    "ff0af0750351b7f878864ca961adbd3a8a7e991c5c0556a94c3146a7f9803f8f6f8ae342e931fd8ae47a220d1b99a495",
    "849807fe39f9245a9836da3d024100b06c4fdabb6301198d265bdbae9423b380f271f73453885093077fcd39e2119fc9",
    "8632154f5883b167a967bf402b4e9e2e0f9656e698ea3666edfb25798039f7",
];

const K_PKCS1_CIPHERTEXT2: &[&str] = &[
    "630a3045431145b7996790353727ffbce0bfa6d14750bb6c1caa66f2ff9d9aa6b41663b0a17c7c0cefb3665242d75ef3",
    "a415334043e8b1fce042834628cede7b01eb289270df8d549eed23b478c3ca855348d68a87f769cd828c4f5c0555a678",
    "89ab4cd8a9d6a5f4294c23c8cff04c646b4e021769d6478330430229dada753bd7a72b31b3e971a441f7269bcd23fa45",
    "3c9b7d28f7f96704bafc4675113cd5274353b1b69e18eb11b42520300be01c173622100f99b550147307f02f5d4ce3f2",
    "86c205c838edeb2a4aab76e31a7544f76e94dc25627e31cac27351b503fbf9f6b58d4e6c210ef9972657f3527207f8b4",
    "cdb439cfbf78ccb687f9b78b6ace9fc8",
];

const K_ESTONIAN_RSA_KEY: &[&str] = &[
    "308201090282010096a62e9c4e6ac3cccd8f70c355bf5e9cd4f317c39770aedf125c158003ef2b189d6acb5222c181b8",
    "7e61e80f79240f8270244e29200554ebd4a96559b63c75952f4cf69dd1af5f1414e725eaa5475dc63e288ddc54872a7c",
    "10e9c6762de779d80ebba9acb51898d6476e0670bf9e8225954efd70d773452ec11f7a9a9d60c01f67062a4e873f1988",
    "69644d9f75f5d31a413d3517b6d1440d258be79439b07caf3e6afa8d90210f8a4394377c2a154ca0faa92f21a66f8e2f",
    "89bcbb33f831fcdfcd689abc750695f13defca7627d2ba8e0e1c43d770b9c615cad54d87b9d1aede6973002a97514b30",
    "01c285d005cc2ee8c742e79451e3f51935dc5796e7d9b4490203010001",
];

const K_EXPONENT1_RSA_KEY: &[&str] = &[
    "308201080282010100cf869a7d5c9fbd33bbc2b106a83ec518f30104dd7a380e8e8d10aaf8644982a6169dd9ae5e7f9b",
    "53cbbb29da984726882e1d64b3bc7e963aa7d687f6f53fa73bd3c5d5613c6305f9bc641d7165f5c8e864413588816b2a",
    "24bbdd9f754fea35e532765a8b7ab5926534b788425d410bd1002d434755603c0e60045c8813c7425516313281badea9",
    "56ebdb667f31bae8871accad90864ba76dd5c1b7e7675641f703b3096163b5b0197bc591c8965b6a80a1530f9a47b59a",
    "4453bd93e3e4ce0c1711511dfd6c74e4ec2ace5727cc839808322cd575a927feaa5e48c9469a293fe6014d974a70d15d",
    "f8c00b23cbbef5700bc2f2c0339cc48b397e3dc623399a98dd020101",
];

/// RSA_public_key_from_bytes over the RSAPublicKey inside a PEM SubjectPublicKeyInfo (PEM_read_bio_RSA_PUBKEY).
fn read_public_key(pem: &str) -> Result<super::Rsa, RsaError> {
    let mut der = Vec::new();
    for line in pem.lines().filter(|line| !line.starts_with('-')) {
        // Base64 (RFC 4648 §4), four digits at a time.
        for digits in line.as_bytes().as_chunks::<4>().0 {
            let value = |digit: &u8| match digit {
                b'A'..=b'Z' => digit - b'A',
                b'a'..=b'z' => digit - b'a' + 26,
                b'0'..=b'9' => digit - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => 0,
            };
            let bits = digits
                .iter()
                .fold(0, |bits, digit| bits << 6 | u32::from(value(digit)));
            let count = 3 - digits.iter().filter(|digit| **digit == b'=').count();
            der.extend(&bits.to_be_bytes()[1..=count]);
        }
    }
    let mut cbs = Cbs::new(&der);
    let mut spki = cbs.get_asn1(CBS_ASN1_SEQUENCE).expect("an SPKI");
    spki.get_asn1(CBS_ASN1_SEQUENCE)
        .expect("an AlgorithmIdentifier");
    let mut key = spki.get_asn1(CBS_ASN1_BITSTRING).expect("a BIT STRING");
    assert_eq!(key.get_u8(), Some(0), "no unused bits");
    rsa_public_key_from_bytes(key.data())
}

/// ASN1's last case: a public key with a negative modulus is invalid.
#[test]
fn asn1_negative_modulus() {
    assert_eq!(
        rsa_public_key_from_bytes(&bytes(K_ESTONIAN_RSA_KEY)).err(),
        Some(RsaError::BadEncoding)
    );
}

/// BadExponent: e = 1 is refused.
#[test]
fn bad_exponent() {
    assert_eq!(
        rsa_public_key_from_bytes(&bytes(K_EXPONENT1_RSA_KEY)).err(),
        Some(RsaError::BadEValue)
    );
}

/// KeyLimits' public keys: RSA-512 through RSA-16384.
#[test]
fn key_limits() {
    assert_eq!(
        read_public_key(include_str!("testdata/rsa511pub.pem")).err(),
        Some(RsaError::KeySizeTooSmall)
    );
    for (pem, bits) in [
        (include_str!("testdata/rsa512pub.pem"), 512),
        (include_str!("testdata/rsa8192pub.pem"), 8192),
        (include_str!("testdata/rsa8193pub.pem"), 8193),
        (include_str!("testdata/rsa16384pub.pem"), 16384),
    ] {
        let rsa = read_public_key(pem).expect("a key within the limits");
        assert_eq!(rsa.bits(), bits);
        assert_eq!(rsa.size(), bits.div_ceil(8));
    }
    assert_eq!(
        read_public_key(include_str!("testdata/rsa16385pub.pem")).err(),
        Some(RsaError::ModulusTooLarge)
    );
}

/// TestDecrypt: kPKCS1Ciphertext2, kKey2's PKCS#1 v1.5 encryption of "hello world", which checks the
/// exponentiation against BoringSSL's answer.
#[test]
fn test_decrypt() {
    let key = private_key(K_KEY2);
    assert_eq!(key.public().bits(), 2048);
    assert_eq!(
        decrypt_pkcs1(&key, &bytes(K_PKCS1_CIPHERTEXT2)),
        b"hello world"
    );
}

/// RSAEncryptTest.TestKey's PKCS#1 v1.5 half: RSA_encrypt with each key's public half round-trips through its
/// private half; and a ciphertext is never the same twice, its padding being random.
#[test]
fn encrypt_round_trip() {
    let mut random = from_seed(1);
    for der in [K_KEY1, K_KEY2, K_KEY3] {
        let key = private_key(der);
        let rsa = key.public();
        let plaintext = bytes(K_PLAINTEXT);
        let ciphertext = rsa_encrypt_pkcs1(rsa, &mut random, &plaintext).expect("a short message");
        assert_eq!(ciphertext.len(), rsa.size());
        assert_eq!(decrypt_pkcs1(&key, &ciphertext), plaintext);
        let again = rsa_encrypt_pkcs1(rsa, &mut random, &plaintext).expect("a short message");
        assert_ne!(ciphertext, again);
        // RSA_PKCS1_PADDING_SIZE bytes of overhead: the longest message fits, one more does not.
        let longest = vec![0x5a; rsa.size() - 11];
        let ct = rsa_encrypt_pkcs1(rsa, &mut random, &longest).expect("fits");
        assert_eq!(decrypt_pkcs1(&key, &ct), longest);
        assert_eq!(
            rsa_encrypt_pkcs1(rsa, &mut random, &vec![0x5a; rsa.size() - 10]).err(),
            Some(RsaError::DataTooLargeForKeySize)
        );
    }
}

/// RSA_verify and RSA_verify_pss_mgf1 on signatures the test key makes: each verifies, and a changed digest or
/// signature, the wrong hash, a wrong salt length or a signature of the wrong length is refused with its reason.
#[test]
fn verify() {
    // kKey2's 2048 bits hold a PSS encoding with SHA-512 and a 64-byte salt; kKey1's 1024 do not.
    let key = private_key(K_KEY2);
    let rsa = key.public();
    for md in [EvpMd::Sha1, EvpMd::Sha256, EvpMd::Sha384, EvpMd::Sha512] {
        let digest = md.digest(b"a message");
        let mut other = digest.clone();
        other[0] ^= 1;

        let sig = key.sign_pkcs1(md, &digest).expect("it fits");
        assert_eq!(rsa_verify(md, &digest, &sig, rsa), Ok(()));
        assert_eq!(
            rsa_verify(md, &other, &sig, rsa),
            Err(RsaError::BadSignature)
        );
        let mut bad = sig.clone();
        bad[5] ^= 1;
        // A changed signature recovers an unrelated block.
        assert!(rsa_verify(md, &digest, &bad, rsa).is_err());
        assert_eq!(
            rsa_verify(md, &digest, &sig[1..], rsa),
            Err(RsaError::DataLenNotEqualToModLen)
        );
        assert_eq!(
            rsa_verify(md, &digest[1..], &sig, rsa),
            Err(RsaError::InvalidMessageLength)
        );

        let pss = key
            .sign_pss(md, &digest, PssSaltLen::Digest, from_seed(2))
            .expect("it fits");
        let verify =
            |digest: &[u8], salt, sig: &[u8]| rsa_verify_pss_mgf1(rsa, digest, md, None, salt, sig);
        assert_eq!(verify(&digest, PssSaltLen::Digest, &pss), Ok(()));
        assert_eq!(verify(&digest, PssSaltLen::Auto, &pss), Ok(()));
        assert_eq!(verify(&digest, PssSaltLen::Len(md.size()), &pss), Ok(()));
        assert_eq!(
            verify(&digest, PssSaltLen::Len(md.size() - 1), &pss),
            Err(RsaError::SlenCheckFailed)
        );
        assert_eq!(
            verify(&other, PssSaltLen::Digest, &pss),
            Err(RsaError::BadSignature)
        );
        // A PKCS#1 v1.5 signature is no PSS encoding, nor the reverse.
        assert!(verify(&digest, PssSaltLen::Auto, &sig).is_err());
        assert!(rsa_verify(md, &digest, &pss, rsa).is_err());
    }
    // A signature not below n.
    let n = rsa.n().bn2bin();
    assert_eq!(
        rsa_verify(EvpMd::Sha256, &EvpMd::Sha256.digest(b""), &n, rsa),
        Err(RsaError::DataTooLargeForModulus)
    );
}

/// RSAEncryptTest.TestKey's OAEP half, with SHA-1 and no label.
#[test]
fn oaep_known_answers_and_round_trips() {
    let label_hash = EvpMd::Sha1.digest(b"");
    let plaintext = bytes(K_PLAINTEXT);
    for (der, ciphertext) in [
        (K_KEY1, K_OAEP_CIPHERTEXT1),
        (K_KEY2, K_OAEP_CIPHERTEXT2),
        (K_KEY3, K_OAEP_CIPHERTEXT3),
    ] {
        let key = private_key(der);
        let decrypt = |ciphertext: &[u8]| {
            let padded = key.transform(ciphertext).expect("a number below n");
            rsa_padding_check_pkcs1_oaep_mgf1(&padded, &label_hash, EvpMd::Sha1, EvpMd::Sha1)
        };
        let mut known = bytes(ciphertext);
        assert_eq!(decrypt(&known), Ok(plaintext.clone()));
        *known.last_mut().expect("a byte") ^= 1;
        assert_eq!(decrypt(&known), Err(RsaError::OaepDecodingError));

        let size = key.public().size();
        let pad = |message: &[u8]| {
            let random = from_seed(3);
            let (md, mgf1_md) = (EvpMd::Sha1, EvpMd::Sha1);
            rsa_padding_add_pkcs1_oaep_mgf1(random, size, message, &label_hash, md, mgf1_md)
        };
        for length in [0, 1, size - 42] {
            let message = vec![0x5a; length];
            let padded = pad(&message).expect("it fits");
            let made = rsa_encrypt_raw(key.public(), &padded).expect("a number below n");
            assert_eq!(decrypt(&made), Ok(message));
        }
        assert_eq!(
            pad(&vec![0; size - 41]),
            Err(RsaError::DataTooLargeForKeySize)
        );
    }
}

/// CheckKey: each number that is changed is found.
#[test]
fn keys_that_do_not_hold_are_refused() {
    let good = rsa_private_numbers_from_bytes(&bytes(K_KEY2)).expect("an RSAPrivateKey");
    let refused = |change: &dyn Fn(&mut RsaNumbers)| {
        let mut numbers = good.clone();
        change(&mut numbers);
        RsaPrivateKey::new(&numbers).err()
    };
    let flip = |number: &mut Vec<u8>| number[40] ^= 4;
    let crt = |numbers: &mut RsaNumbers, change: &dyn Fn(&mut super::private::RsaCrt)| {
        change(numbers.crt.as_mut().expect("it has its primes"));
    };
    assert_eq!(refused(&|_| ()), None);
    assert_eq!(
        refused(&|key| flip(&mut key.n)),
        Some(RsaError::NNotEqualPQ)
    );
    assert_eq!(
        refused(&|key| flip(&mut key.d)),
        Some(RsaError::DENotCongruentTo1)
    );
    assert_eq!(
        refused(&|key| key.d = key.n.clone()),
        Some(RsaError::DOutOfRange)
    );
    assert_eq!(
        refused(&|key| key.e = vec![5]),
        Some(RsaError::DENotCongruentTo1)
    );
    assert_eq!(refused(&|key| key.e = vec![2]), Some(RsaError::BadEValue));
    let n = || RsaError::NNotEqualPQ;
    let value = || RsaError::CrtValuesIncorrect;
    assert_eq!(refused(&|key| crt(key, &|crt| flip(&mut crt.p))), Some(n()));
    assert_eq!(refused(&|key| crt(key, &|crt| crt.q = vec![])), Some(n()));
    assert_eq!(
        refused(&|key| crt(key, &|crt| flip(&mut crt.dmp1))),
        Some(value())
    );
    assert_eq!(
        refused(&|key| crt(key, &|crt| flip(&mut crt.dmq1))),
        Some(value())
    );
    assert_eq!(
        refused(&|key| crt(key, &|crt| flip(&mut crt.iqmp))),
        Some(value())
    );
    let one = |key: &mut RsaNumbers| {
        let n = key.n.clone();
        crt(key, &|crt| (crt.p, crt.q) = (n.clone(), vec![1]));
    };
    assert_eq!(refused(&one), Some(RsaError::DENotCongruentTo1));
}

/// The operation is the same without the primes, and where it is put away and taken up again behind every few steps.
#[test]
fn an_operation_goes_on_from_its_words() {
    let numbers = rsa_private_numbers_from_bytes(&bytes(K_KEY1)).expect("an RSAPrivateKey");
    let whole = RsaPrivateKey::new(&numbers).expect("a key that holds");
    let plain = RsaPrivateKey::new(&RsaNumbers {
        crt: None,
        ..numbers
    })
    .expect("the same");
    let input = [&[0], &vec![0x7b; whole.public().size() - 1][..]].concat();
    let expected = whole.transform(&input);
    assert_eq!(plain.transform(&input), expected);
    for key in [&whole, &plain] {
        let mut words = key.start(&input).expect("a number below n").to_words();
        let mut steps = 0;
        let made = loop {
            let mut work = key.work_from_words(&words);
            let made = key.step(&mut work, 100);
            steps += 100;
            if let Some(made) = made {
                break made;
            }
            words = work.to_words();
        };
        assert_eq!(made, expected);
        let (cost, _) = key.cost();
        assert!(
            (cost..cost + 400).contains(&steps),
            "{steps} steps for {cost}"
        );
    }
    let n = whole.public().n().bn2bin();
    let too_large = Some(RsaError::DataTooLargeForModulus);
    assert_eq!(whole.transform(&n).err(), too_large);
}

/// RoundKeyLengths and KeygenBadExponent, with both exponents; and a generation that is put away behind every few steps is the same.
#[test]
fn keys_are_generated() {
    for (bits, made_bits, e) in [(512, 512, 3), (1151, 1024, 65537), (1152, 1152, 65537)] {
        let mut generation = RsaGeneration::new(bits, e).expect("a size and an exponent");
        let mut random = from_seed(bits as u64);
        let numbers = loop {
            if let Some(numbers) = generation.step(usize::MAX, &mut random) {
                break numbers.expect("a prime is found");
            }
        };
        let key = RsaPrivateKey::new(&numbers).expect("a key that holds");
        assert_eq!(key.public().bits(), made_bits);
        let input = [&[0], &vec![0x7b; key.public().size() - 1][..]].concat();
        let made = key.transform(&input).expect("a number below n");
        assert_eq!(rsa_encrypt_raw(key.public(), &made), Ok(input));

        let mut words = RsaGeneration::new(bits, e).expect("the same").to_words();
        let mut random = from_seed(bits as u64);
        let again = loop {
            let mut generation = RsaGeneration::from_words(&words);
            if let Some(numbers) = generation.step(777, &mut random) {
                break numbers;
            }
            words = generation.to_words();
        };
        assert_eq!(again, Ok(numbers));
    }
    for e in [0, 1, 2, 5, 6] {
        assert_eq!(RsaGeneration::new(1024, e).err(), Some(RsaError::BadEValue));
    }
    let error = |bits| RsaGeneration::new(bits, 3).err();
    assert_eq!(error(511), Some(RsaError::KeySizeTooSmall));
    assert_eq!(error(16385), Some(RsaError::ModulusTooLarge));
}

/// KeygenFail: where every number is the same composite, the generation ends.
#[test]
fn a_generation_without_primes_ends() {
    let mut generation = RsaGeneration::new(512, 65537).expect("a size and an exponent");
    let made = loop {
        // Its digits, but for the highest and the lowest bits, are those of a multiple of 3.
        if let Some(made) = generation.step(usize::MAX, |out| out.fill(0xff)) {
            break made;
        }
    };
    assert_eq!(made, Err(RsaError::TooManyIterations));
}
