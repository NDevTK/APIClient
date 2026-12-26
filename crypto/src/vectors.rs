//! The vector files that are too large to keep beside the code: Wycheproof's as BoringSSL's third_party/wycheproof_testvectors has them, BoringSSL's
//! own, and NIST CAVP's SHAVS archive (shabytetestvectors). testing/net_stack_vectors.sh fetches them at pinned commits, checks their digests and
//! runs these ignored tests with CRYPTO_VECTORS naming the directory. NIST ACVP's files, which are JSON, are read by host/net_stack's vectors.rs.
//!
//! A vector "valid" must pass and "invalid" must fail; "acceptable" ones are counted by outcome. A vector for a parameter that is not here is
//! excluded with its reason. Each test prints its census and fails on any disagreement.

use std::collections::BTreeMap;

use crate::aes::AesKey;
use crate::aes::gcm::{AesGcm, GCM_TAG_SIZE};
use crate::bytestring::{CBS_ASN1_BITSTRING, CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbs};
use crate::cipher::{EvpAead, EvpAeadCtx};
use crate::curve25519::curve25519::x25519;
use crate::curve25519::ed25519::{Ed25519PrivateKey, ed25519_verify};
use crate::digest::EvpMd;
use crate::ec::{Curve, EcPrivateKey, EcPublicKey, P256, P384, P521, field_len};
use crate::ecdsa::ecdsa_verify;
use crate::file_test::FileTest;
use crate::hkdf::hkdf;
use crate::hmac::hmac;
use crate::keccak::{KeccakConfig, KeccakSt, boringssl_keccak};
use crate::mlkem::{
    Mlkem768PrivateKey, mlkem768_decap, mlkem768_encap_external_entropy,
    mlkem768_generate_key_external_seed, mlkem768_marshal_private_key, mlkem768_marshal_public_key,
    mlkem768_parse_private_key, mlkem768_parse_public_key, mlkem768_private_key_from_seed,
};
use crate::rsa::private::{RsaCrt, RsaNumbers, RsaPrivateKey};
use crate::rsa::rsa_crypt::rsa_padding_check_pkcs1_oaep_mgf1;

/// One file's census: passes and failures by expected result, acceptable vectors by outcome, exclusions by reason. A failure is a vector whose
/// outcome contradicts its expected result.
struct Census {
    name: String,
    passed: BTreeMap<String, usize>,
    failed: Vec<String>,
    acceptable: BTreeMap<String, usize>,
    excluded: BTreeMap<String, usize>,
}

impl Census {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            passed: BTreeMap::new(),
            failed: Vec::new(),
            acceptable: BTreeMap::new(),
            excluded: BTreeMap::new(),
        }
    }

    /// A Wycheproof vector whose outcome is `ok`: accepted and, where the vector has an output, equal to it.
    fn record(&mut self, t: &FileTest, ok: bool) {
        let flags = if t.has_attribute("flags") {
            t.get("flags")
        } else {
            ""
        };
        match (t.get("result"), ok) {
            (result @ "valid", true) | (result @ "invalid", false) => self.pass(result),
            ("acceptable", _) => {
                let outcome = if ok { "accepted" } else { "refused" };
                let counted = self.acceptable.entry(format!("{outcome} {flags}"));
                *counted.or_default() += 1;
            }
            (result, _) => {
                let line = t.start_line();
                self.failed
                    .push(format!("line {line} ({result}, {flags}): accepted is {ok}"));
            }
        }
    }

    fn pass(&mut self, expectation: &str) {
        *self.passed.entry(expectation.into()).or_default() += 1;
    }

    /// A vector without a Wycheproof result, whose outcome is as the file says where `ok`.
    fn expect(&mut self, expectation: &str, ok: bool, id: impl std::fmt::Display) {
        if ok {
            self.pass(expectation);
        } else {
            self.failed.push(format!("{expectation} vector {id}"));
        }
    }

    fn exclude(&mut self, reason: &str) {
        *self.excluded.entry(reason.into()).or_default() += 1;
    }

    /// Prints the census and fails on any disagreement, and where nothing passed.
    fn finish(self) {
        let passed: usize = self.passed.values().sum();
        println!(
            "{}: {passed} pass {:?}, {} fail; acceptable {:?}; excluded {:?}",
            self.name,
            self.passed,
            self.failed.len(),
            self.acceptable,
            self.excluded,
        );
        assert!(
            self.failed.is_empty(),
            "{}:\n{}",
            self.name,
            self.failed.join("\n")
        );
        assert!(
            passed + self.acceptable.len() > 0,
            "{}: no vector ran",
            self.name
        );
    }
}

/// Runs `run_test` on each case of BoringSSL's Wycheproof file `name`; it gives whether the case was accepted, or the reason that it is left out.
/// What a case has that `run_test` does not read is no failure, since the files describe their keys in several ways.
fn wycheproof(name: &str, mut run_test: impl FnMut(&FileTest) -> Result<bool, &'static str>) {
    let mut c = Census::new(name);
    let file = format!("third_party/wycheproof_testvectors/{name}_test.txt");
    boringssl_file_test(&file, |t| {
        match run_test(t) {
            Ok(ok) => c.record(t, ok),
            Err(reason) => c.exclude(reason),
        }
        t.ignore_all_unused();
    });
    c.finish();
}

/// The hash that an instruction names.
fn md_of(t: &FileTest, key: &str) -> Result<EvpMd, &'static str> {
    match t.get_instruction(key) {
        "SHA-1" => Ok(EvpMd::Sha1),
        "SHA-256" => Ok(EvpMd::Sha256),
        "SHA-384" => Ok(EvpMd::Sha384),
        "SHA-512" => Ok(EvpMd::Sha512),
        "SHA-224" | "SHA-512/224" | "SHA-512/256" | "SHA3-256" | "SHA3-384" | "SHA3-512" => {
            Err("a hash that neither TLS nor the Web Cryptography API names")
        }
        other => panic!("a hash {other}"),
    }
}

/// AES-GCM with nonces of any length, by the parts and, where the processor has them, by the instructions for AES: the page's AES-GCM, and TLS's
/// where the nonce is of 96 bits.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_aes_gcm() {
    wycheproof("aes_gcm", |t| {
        let (key, iv, aad) = (t.get_bytes("key"), t.get_bytes("iv"), t.get_bytes("aad"));
        let (msg, ct, tag) = (t.get_bytes("msg"), t.get_bytes("ct"), t.get_bytes("tag"));
        assert_eq!(tag.len(), GCM_TAG_SIZE, "each tag of the file is whole");
        if iv.is_empty() {
            // Who has a nonce from outside refuses it ahead of the key.
            return Ok(false);
        }
        let [Some(key), Some(portable)] = [AesGcm::new(&key), AesGcm::portable(&key)] else {
            return Err("AES-192");
        };
        let accepted = [key, portable].map(|key| {
            let mut sealed = msg.clone();
            let made = key.seal(&iv, &aad, &mut sealed);
            let mut opened = ct.clone();
            let opens = key.open(
                &iv,
                &aad,
                &mut opened,
                &tag[..].try_into().expect("16 bytes"),
            );
            opens && opened == msg && sealed == ct && made[..] == tag[..]
        });
        assert_eq!(
            accepted[0],
            accepted[1],
            "line {}: the paths differ",
            t.start_line()
        );
        Ok(accepted[0])
    });
}

#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_chacha20_poly1305() {
    wycheproof("chacha20_poly1305", |t| {
        let (iv, aad, msg) = (t.get_bytes("iv"), t.get_bytes("aad"), t.get_bytes("msg"));
        let Ok(iv) = iv[..].try_into() else {
            // A nonce of another length than 96 bits is refused, and here it has no type.
            return Ok(false);
        };
        let sealed = [t.get_bytes("ct"), t.get_bytes("tag")].concat();
        let key = EvpAeadCtx::new(EvpAead::ChaCha20Poly1305, &t.get_bytes("key")).expect("a key");
        let opened = key.open_vec(iv, &aad, &sealed);
        Ok(key.seal_vec(iv, &aad, &msg) == sealed && opened.as_ref() == Some(&msg))
    });
}

/// AES-CBC with PKCS#5's padding, which is checked here as the Web Cryptography API's decryption does it.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_aes_cbc() {
    wycheproof("aes_cbc_pkcs5", |t| {
        let (iv, msg, ct) = (t.get_bytes("iv"), t.get_bytes("msg"), t.get_bytes("ct"));
        let iv = iv[..].try_into().expect("16 bytes");
        let key = t.get_bytes("key");
        let [Some(key), Some(portable)] = [AesKey::new(&key), AesKey::portable(&key)] else {
            return Err("AES-192");
        };
        let accepted = [key, portable].map(|key| {
            let pad = 16 - msg.len() % 16;
            let mut sealed = [&msg[..], &vec![pad as u8; pad]].concat();
            key.cbc_encrypt(&iv, sealed.as_chunks_mut().0);
            let mut opened = ct.clone();
            let (blocks, rest) = opened.as_chunks_mut();
            if !rest.is_empty() || blocks.is_empty() {
                return false;
            }
            key.cbc_decrypt(&iv, blocks);
            let pad = usize::from(opened[opened.len() - 1]);
            let holds = (1..=16).contains(&pad)
                && opened[opened.len() - pad..]
                    .iter()
                    .all(|byte| usize::from(*byte) == pad);
            holds && opened[..opened.len() - pad] == msg && sealed == ct
        });
        assert_eq!(
            accepted[0],
            accepted[1],
            "line {}: the paths differ",
            t.start_line()
        );
        Ok(accepted[0])
    });
}

/// HMAC as hmac_test.cc runs these files: a tag is compared with the first bytes of the MAC.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_hmac() {
    for (name, md) in [
        ("hmac_sha1", EvpMd::Sha1),
        ("hmac_sha256", EvpMd::Sha256),
        ("hmac_sha384", EvpMd::Sha384),
        ("hmac_sha512", EvpMd::Sha512),
    ] {
        wycheproof(name, |t| {
            let tag = t.get_bytes("tag");
            let mac = hmac(md, &t.get_bytes("key"), &t.get_bytes("msg"));
            Ok(mac[..tag.len()] == tag[..])
        });
    }
}

/// HKDF, which refuses an output longer than 255 hashes (RFC 5869 §2.3 Step 2: Expand).
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_hkdf() {
    for (name, md) in [
        ("hkdf_sha1", EvpMd::Sha1),
        ("hkdf_sha256", EvpMd::Sha256),
        ("hkdf_sha384", EvpMd::Sha384),
        ("hkdf_sha512", EvpMd::Sha512),
    ] {
        wycheproof(name, |t| {
            let [ikm, salt, info] = ["ikm", "salt", "info"].map(|key| t.get_bytes(key));
            let mut okm = vec![0; t.get_u64("size") as usize];
            Ok(hkdf(&mut okm, md, &ikm, &salt, &info).is_ok() && okm == t.get_bytes("okm"))
        });
    }
}

/// X25519, which refuses a shared secret of zeros.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_x25519() {
    wycheproof("x25519", |t| {
        let [private, public, shared] = ["private", "public", "shared"]
            .map(|key| <[u8; 32]>::try_from(t.get_bytes(key)).expect("32 bytes"));
        Ok(x25519(&private, &public) == Some(shared))
    });
}

#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ed25519() {
    wycheproof("ed25519", |t| {
        let public = t
            .get_instruction_bytes("publicKey.pk")
            .try_into()
            .expect("32 bytes");
        // A signature of another length is refused, and here it has no type.
        let signature = t.get_bytes("sig").try_into();
        Ok(signature
            .is_ok_and(|signature| ed25519_verify(&t.get_bytes("msg"), &signature, &public)))
    });
}

/// ed25519_test.cc's file: signatures of ed25519.cr.yp.to's sign.input.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn boringssl_ed25519() {
    let mut c = Census::new("crypto/curve25519/ed25519_tests.txt");
    boringssl_file_test("crypto/curve25519/ed25519_tests.txt", |t| {
        let [private, public, message, signature] =
            ["PRIV", "PUB", "MESSAGE", "SIG"].map(|key| t.get_bytes(key));
        let key = Ed25519PrivateKey::from_seed(private[..32].try_into().expect("32 bytes"));
        let made = key.sign(&message);
        let ok = key.public()[..] == public
            && made[..] == signature
            && ed25519_verify(&message, &made, key.public());
        c.expect("expected", ok, t.start_line());
    });
    c.finish();
}

/// The point of a SubjectPublicKeyInfo (RFC 5480 §2) on the named curve whose object identifier is `curve`.
fn ec_point(spki: &[u8], curve: &[u8]) -> Option<Vec<u8>> {
    const EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
    let mut cbs = Cbs::new(spki);
    let mut info = cbs.get_asn1(CBS_ASN1_SEQUENCE)?;
    let mut algorithm = info.get_asn1(CBS_ASN1_SEQUENCE)?;
    let named = algorithm
        .get_asn1(CBS_ASN1_OBJECT)?
        .mem_equal(EC_PUBLIC_KEY)
        && algorithm.get_asn1(CBS_ASN1_OBJECT)?.mem_equal(curve)
        && algorithm.is_empty();
    let mut point = info.get_asn1(CBS_ASN1_BITSTRING)?;
    let whole = point.get_u8()? == 0 && info.is_empty() && cbs.is_empty();
    (named && whole).then(|| point.data().to_vec())
}

fn ecdh<C: Curve<N>, const N: usize>(name: &str, curve: &[u8]) {
    wycheproof(name, |t| {
        let point = ec_point(&t.get_bytes("public"), curve);
        let Some(public) = point.and_then(|point| EcPublicKey::<C, N>::from_bytes(&point)) else {
            return Ok(false);
        };
        let private = t.get_bytes("private");
        let first = private.len().saturating_sub(field_len::<C, N>());
        assert!(
            private[..first].iter().all(|byte| *byte == 0),
            "a scalar is below the order"
        );
        let mut scalar = vec![0; field_len::<C, N>() - (private.len() - first)];
        scalar.extend(&private[first..]);
        let private = EcPrivateKey::<C, N>::from_bytes(&scalar).expect("a scalar");
        Ok(private.ecdh(&public) == t.get_bytes("shared"))
    });
}

/// ECDH with a peer whose key is a SubjectPublicKeyInfo of a named curve.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ecdh() {
    ecdh::<P256, 4>(
        "ecdh_secp256r1",
        &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07],
    );
    ecdh::<P384, 6>("ecdh_secp384r1", &[0x2b, 0x81, 0x04, 0x00, 0x22]);
    ecdh::<P521, 9>("ecdh_secp521r1", &[0x2b, 0x81, 0x04, 0x00, 0x23]);
}

fn ecdsa<C: Curve<N>, const N: usize>(name: &str) {
    wycheproof(&format!("{name}_p1363"), |t| {
        let point = t.get_instruction_bytes("publicKey.uncompressed");
        let key = EcPublicKey::<C, N>::from_bytes(&point).expect("a point");
        let digest = md_of(t, "sha")?.digest(&t.get_bytes("msg"));
        let signature = t.get_bytes("sig");
        let len = field_len::<C, N>();
        Ok(signature.len() == 2 * len
            && ecdsa_verify(&key, &digest, &signature[..len], &signature[len..]))
    });
}

/// ECDSA with signatures of IEEE P1363's form, which the Web Cryptography API has: r and s, each as long as the order.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ecdsa() {
    ecdsa::<P256, 4>("ecdsa_secp256r1_sha256");
    ecdsa::<P256, 4>("ecdsa_secp256r1_sha512");
    ecdsa::<P384, 6>("ecdsa_secp384r1_sha384");
    ecdsa::<P384, 6>("ecdsa_secp384r1_sha512");
    ecdsa::<P521, 9>("ecdsa_secp521r1_sha512");
}

/// Runs `run_test` on each case of a file of RSA private keys with the key, made once for all cases of it in a row.
fn wycheproof_rsa(
    name: &str,
    mut run_test: impl FnMut(&FileTest, &RsaPrivateKey) -> Result<bool, &'static str>,
) {
    let mut last: Option<(RsaNumbers, RsaPrivateKey)> = None;
    wycheproof(name, |t| {
        let number = |name: &str| t.get_instruction_bytes(&format!("privateKey.{name}"));
        let crt = t.has_instruction("privateKey.prime1").then(|| RsaCrt {
            p: number("prime1"),
            q: number("prime2"),
            dmp1: number("exponent1"),
            dmq1: number("exponent2"),
            iqmp: number("coefficient"),
        });
        let numbers = RsaNumbers {
            n: number("modulus"),
            e: number("publicExponent"),
            d: number("privateExponent"),
            crt,
        };
        if last.as_ref().is_none_or(|(last, _)| *last != numbers) {
            let key = RsaPrivateKey::new(&numbers).expect("a key that holds");
            last = Some((numbers, key));
        }
        run_test(t, &last.as_ref().expect("it was made").1)
    });
}

#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_rsa_oaep() {
    for name in [
        "2048_sha1_mgf1sha1",
        "2048_sha256_mgf1sha1",
        "2048_sha256_mgf1sha256",
        "2048_sha384_mgf1sha1",
        "2048_sha384_mgf1sha384",
        "2048_sha512_mgf1sha1",
        "2048_sha512_mgf1sha512",
        "3072_sha256_mgf1sha256",
        "3072_sha512_mgf1sha512",
        "4096_sha256_mgf1sha256",
        "4096_sha512_mgf1sha512",
        "misc",
    ] {
        wycheproof_rsa(&format!("rsa_oaep_{name}"), |t, key| {
            let (md, mgf1_md) = (md_of(t, "sha")?, md_of(t, "mgfSha")?);
            let label_hash = md.digest(&t.get_bytes("label"));
            let made = key.transform(&t.get_bytes("ct")).and_then(|padded| {
                rsa_padding_check_pkcs1_oaep_mgf1(&padded, &label_hash, md, mgf1_md)
            });
            Ok(made == Ok(t.get_bytes("msg")))
        });
    }
}

/// RSASSA-PKCS1-v1_5's signing, which is deterministic.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_rsa_pkcs1_sign() {
    for bits in [1024, 1536, 2048, 3072, 4096] {
        wycheproof_rsa(&format!("rsa_pkcs1_{bits}_sig_gen"), |t, key| {
            let md = md_of(t, "sha")?;
            let made = key.sign_pkcs1(md, &md.digest(&t.get_bytes("msg")));
            assert_eq!(made, Ok(t.get_bytes("sig")), "line {}", t.start_line());
            Ok(true)
        });
    }
}

/// MLKEMWycheproofDecapTest: the keys from the seed, and the ciphertext's secret.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768() {
    wycheproof("mlkem_768", |t| {
        Ok(
            mlkem768_private_key_from_seed(&t.get_bytes("seed")).is_some_and(|key| {
                mlkem768_marshal_public_key(key.public_key())[..] == t.get_bytes("ek")
                    && mlkem768_decap_slice(&t.get_bytes("c"), &key) == Some(t.get_bytes("K"))
            }),
        )
    });
}

/// MLKEMWycheproofKeyGenSeedTest: the keys from the seed.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_keygen_seed() {
    wycheproof("mlkem_768_keygen_seed", |t| {
        Ok(
            mlkem768_private_key_from_seed(&t.get_bytes("seed")).is_some_and(|key| {
                mlkem768_marshal_private_key(&key) == t.get_bytes("dk")
                    && mlkem768_marshal_public_key(key.public_key())[..] == t.get_bytes("ek")
            }),
        )
    });
}

/// MLKEMWycheproofEncapTest: encapsulation with the randomness m to a key, which is refused when a coefficient is q or more or its length is wrong.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_encaps() {
    wycheproof("mlkem_768_encaps", |t| {
        Ok(
            mlkem768_parse_public_key(&t.get_bytes("ek")).is_some_and(|key| {
                let m = t.get_bytes("m").try_into().expect("a 32-byte m");
                let (ciphertext, secret) = mlkem768_encap_external_entropy(&key, &m);
                ciphertext[..] == t.get_bytes("c") && secret[..] == t.get_bytes("K")
            }),
        )
    });
}

/// MLKEMWycheproofSemiExpandedDecapTest: decapsulation with an expanded key, which is refused when its hash of ek is wrong, a coefficient is q or
/// more, or a length is wrong.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_semi_expanded_decaps() {
    wycheproof("mlkem_768_semi_expanded_decaps", |t| {
        Ok(
            mlkem768_parse_private_key(&t.get_bytes("dk")).is_some_and(|key| {
                let ek = mlkem768_marshal_public_key(key.public_key());
                assert_eq!(ek[..], t.get_bytes("ek"), "line {}'s ek", t.start_line());
                mlkem768_decap_slice(&t.get_bytes("c"), &key)
                    .is_some_and(|secret| secret == t.get_bytes("K"))
            }),
        )
    });
}

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "{s}");
    let byte = |i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex");
    (0..s.len()).step_by(2).map(byte).collect()
}

/// The (name, value) lines of CAVP's SHAVS response file `file` (NIST's shabytetestvectors), in order, with
/// comments and section headers skipped.
fn cavp_sha_records(file: &str) -> Vec<(String, String)> {
    let root = std::env::var("CRYPTO_VECTORS")
        .expect("CRYPTO_VECTORS names the directory testing/net_stack_vectors.sh fetched");
    let path = format!("{root}/cavp/shabytetestvectors/{file}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('['))
        .map(|l| {
            let (name, value) = l.split_once(" = ").unwrap_or_else(|| panic!("{file}: {l}"));
            (name.to_owned(), value.to_owned())
        })
        .collect()
}

/// crypto/fipsmodule/sha's hash `md` over `parts`, one update per part.
fn sha_parts(md: &str, parts: &[&[u8]]) -> Vec<u8> {
    use crate::sha::{sha1::ShaCtx, sha256::Sha256Ctx, sha512::Sha512Ctx};
    match md {
        "SHA1" => {
            let mut c = ShaCtx::sha1_init();
            parts.iter().for_each(|p| c.sha1_update(p));
            c.sha1_final().to_vec()
        }
        "SHA256" => {
            let mut c = Sha256Ctx::sha256_init();
            parts.iter().for_each(|p| c.sha256_update(p));
            c.sha256_final().to_vec()
        }
        "SHA384" => {
            let mut c = Sha512Ctx::sha384_init();
            parts.iter().for_each(|p| c.sha512_update(p));
            c.sha384_final().to_vec()
        }
        "SHA512" => {
            let mut c = Sha512Ctx::sha512_init();
            parts.iter().for_each(|p| c.sha512_update(p));
            c.sha512_final().to_vec()
        }
        _ => unreachable!("{md} is not ported"),
    }
}

/// SHA-1, SHA-256, SHA-384 and SHA-512 on NIST CAVP's SHAVS vectors. Each ShortMsg and LongMsg message is
/// hashed whole and in pieces of a length that varies by vector; each Monte file runs SHAVS §6.4's Monte Carlo
/// test. SHA-224, SHA-512/224 and SHA-512/256, which neither TLS nor the Web Cryptography API names, are not here.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn cavp_sha() {
    for md in ["SHA1", "SHA256", "SHA384", "SHA512"] {
        for kind in ["ShortMsg", "LongMsg"] {
            let file = format!("{md}{kind}.rsp");
            let records = cavp_sha_records(&file);
            let (mut run, mut failed) = (0, Vec::new());
            for (i, rec) in records.chunks(3).enumerate() {
                let [(l, len), (m, msg), (d, want)] = rec else {
                    panic!("{file}: a Len, Msg, MD triple")
                };
                assert_eq!((l.as_str(), m.as_str(), d.as_str()), ("Len", "Msg", "MD"));
                let len: usize = len.parse().expect("a bit length");
                let msg = &hex(msg)[..len / 8];
                let want = hex(want);
                let stride = 1 + i % 131;
                let pieces: Vec<&[u8]> = msg.chunks(stride).collect();
                run += 1;
                if sha_parts(md, &[msg]) != want || sha_parts(md, &pieces) != want {
                    failed.push(len);
                }
            }
            println!("{file}: {} of {run} pass", run - failed.len());
            assert!(failed.is_empty(), "{file}: bit lengths {failed:?} fail");
        }
        let file = format!("{md}Monte.rsp");
        let records = cavp_sha_records(&file);
        let (seed_name, seed) = &records[0];
        assert_eq!(seed_name, "Seed");
        let mut seed = hex(seed);
        let mut run = 0;
        for (j, rec) in records[1..].chunks(2).enumerate() {
            let [(c, count), (d, want)] = rec else {
                panic!("{file}: a COUNT, MD pair")
            };
            assert_eq!(
                (c.as_str(), d.as_str(), count.parse()),
                ("COUNT", "MD", Ok(j))
            );
            let mut md_i = [seed.clone(), seed.clone(), seed.clone()];
            for _ in 3..=1002 {
                let next = sha_parts(md, &[&md_i[0], &md_i[1], &md_i[2]]);
                md_i = [md_i[1].clone(), md_i[2].clone(), next];
            }
            seed = md_i[2].clone();
            assert_eq!(seed, hex(want), "{file}: COUNT = {j}");
            run += 1;
        }
        println!("{file}: {run} of {run} pass");
    }
}

/// The ML-KEM-768 decapsulation of `ciphertext`, refused when it is not a whole one, as BCM_mlkem768_decap refuses it.
fn mlkem768_decap_slice(ciphertext: &[u8], key: &Mlkem768PrivateKey) -> Option<Vec<u8>> {
    Some(mlkem768_decap(ciphertext.try_into().ok()?, key).to_vec())
}

/// BoringSSL's FileTest file `file`, at the revision testing/net_stack_vectors.sh pins, run case by case
/// through FileTestGTest.
fn boringssl_file_test(file: &str, run_test: impl FnMut(&FileTest)) {
    let root = std::env::var("CRYPTO_VECTORS")
        .expect("CRYPTO_VECTORS names the directory testing/net_stack_vectors.sh fetched");
    let path = format!("{root}/boringssl/{file}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    FileTest::run(file, &text, run_test);
}

/// KeccakTestVectors: SHA3-256, SHA3-512, and 512 bytes of SHAKE128 and SHAKE256 output, over each input of
/// crypto/fipsmodule/keccak/keccak_tests.txt.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn boringssl_keccak_tests() {
    let file = "crypto/fipsmodule/keccak/keccak_tests.txt";
    let mut c = Census::new(file);
    boringssl_file_test(file, |t| {
        let input = t.get_bytes("Input");
        let ok = [
            (KeccakConfig::Sha3_256, "SHA3-256", 32),
            (KeccakConfig::Sha3_384, "SHA3-384", 48),
            (KeccakConfig::Sha3_512, "SHA3-512", 64),
            (KeccakConfig::Shake128, "SHAKE-128", 512),
            (KeccakConfig::Shake256, "SHAKE-256", 512),
        ]
        .into_iter()
        .map(|(config, key, len)| {
            let mut out = vec![0; len];
            boringssl_keccak(&mut out, &input, config);
            out == t.get_bytes(key)
        })
        .collect::<Vec<_>>();
        c.expect("expected", ok.iter().all(|&ok| ok), t.start_line());
    });
    c.finish();
}

/// BoringSSL's ML-KEM-768 vector files (crypto/mlkem/mlkem_test.cc): KeyGen768TestVectors and
/// NISTKeyGen768TestVectors from a seed, Encap768TestVectors and Decap768TestVectors with their expected
/// refusals of unparsable keys and wrong-length ciphertexts, and NistDecap768TestVectors.
#[test]
#[ignore = "needs CRYPTO_VECTORS; testing/net_stack_vectors.sh"]
fn boringssl_mlkem768() {
    let keygen = |seed: Vec<u8>, pk: Vec<u8>, sk: Vec<u8>| {
        let key = mlkem768_private_key_from_seed(&seed).expect("a 64-byte seed");
        mlkem768_marshal_public_key(key.public_key()) == pk.as_slice()
            && mlkem768_marshal_private_key(&key) == sk
    };
    for file in [
        "crypto/mlkem/mlkem768_keygen_tests.txt",
        "crypto/mlkem/mlkem768_nist_keygen_tests.txt",
        "crypto/mlkem/mlkem768_encap_tests.txt",
        "crypto/mlkem/mlkem768_decap_tests.txt",
        "crypto/mlkem/mlkem768_nist_decap_tests.txt",
    ] {
        let mut c = Census::new(file);
        boringssl_file_test(file, |t| {
            let (expectation, ok) = match file {
                "crypto/mlkem/mlkem768_keygen_tests.txt" => (
                    "expected",
                    keygen(
                        t.get_bytes("seed"),
                        t.get_bytes("public_key"),
                        t.get_bytes("private_key"),
                    ),
                ),
                "crypto/mlkem/mlkem768_nist_keygen_tests.txt" => {
                    let (z, d) = (t.get_bytes("z"), t.get_bytes("d"));
                    let ok = keygen([d, z].concat(), t.get_bytes("ek"), t.get_bytes("dk"));
                    ("expected", ok)
                }
                "crypto/mlkem/mlkem768_encap_tests.txt" => {
                    let entropy = t.get_bytes("entropy");
                    let public_key = t.get_bytes("public_key");
                    let ciphertext = t.get_bytes("ciphertext");
                    let shared_secret = t.get_bytes("shared_secret");
                    let result = t.get("result");
                    let ok = match mlkem768_parse_public_key(&public_key) {
                        None => result == "fail",
                        Some(key) => {
                            let (ct, k) = mlkem768_encap_external_entropy(
                                &key,
                                entropy.as_slice().try_into().expect("32 bytes of entropy"),
                            );
                            result == "pass"
                                && ct.as_slice() == ciphertext
                                && k.as_slice() == shared_secret
                        }
                    };
                    (result, ok)
                }
                "crypto/mlkem/mlkem768_decap_tests.txt" => {
                    let private_key = t.get_bytes("private_key");
                    let ciphertext = t.get_bytes("ciphertext");
                    let shared_secret = t.get_bytes("shared_secret");
                    let result = t.get("result");
                    let k = mlkem768_parse_private_key(&private_key)
                        .and_then(|key| mlkem768_decap_slice(&ciphertext, &key));
                    let ok = match k {
                        None => result == "fail",
                        Some(k) => result == "pass" && k == shared_secret,
                    };
                    (result, ok)
                }
                _ => {
                    let (ciphertext, k) = (t.get_bytes("c"), t.get_bytes("k"));
                    let dk = t.get_instruction_bytes("dk");
                    let key = mlkem768_parse_private_key(&dk).expect("a valid dk");
                    let ok = mlkem768_decap_slice(&ciphertext, &key) == Some(k);
                    ("expected", ok)
                }
            };
            c.expect(expectation, ok, t.start_line());
        });
        c.finish();
    }
}

/// Iterate768, C2SP CCTV's accumulated vectors with BoringSSL's final value: 10000 rounds of key generation,
/// encapsulation and decapsulation of a valid and an invalid ciphertext, each from a SHAKE128 stream, with
/// every output absorbed into a second SHAKE128 whose first 32 bytes are compared.
#[test]
#[ignore = "BoringSSL runs it only in optimized builds; testing/net_stack_vectors.sh runs it in release"]
fn boringssl_mlkem768_iterate() {
    let mut generate_st = KeccakSt::new(KeccakConfig::Shake128);
    let mut results_st = KeccakSt::new(KeccakConfig::Shake128);
    for _ in 0..10000 {
        let mut seed = [0; 64];
        generate_st.squeeze(&mut seed);
        let mut encoded_pub = [0; 1184];
        let key = mlkem768_generate_key_external_seed(&mut encoded_pub, &seed);
        results_st.absorb(&encoded_pub);
        results_st.absorb(&mlkem768_marshal_private_key(&key));

        let mut encap_entropy = [0; 32];
        generate_st.squeeze(&mut encap_entropy);
        let (ciphertext, shared_secret) =
            mlkem768_encap_external_entropy(key.public_key(), &encap_entropy);
        results_st.absorb(&ciphertext);
        results_st.absorb(&shared_secret);

        let mut invalid_ciphertext = [0; 1088];
        generate_st.squeeze(&mut invalid_ciphertext);
        results_st.absorb(&mlkem768_decap(&invalid_ciphertext, &key));
    }
    let mut result = [0; 32];
    results_st.squeeze(&mut result);
    assert_eq!(
        result.as_slice(),
        hex("f959d18d3d1180121433bf0e05f11e7908cf9d03edc150b2b07cb90bef5bc1c1")
    );
    println!("Iterate768: 10000 rounds, the accumulated SHAKE128 matches");
}
