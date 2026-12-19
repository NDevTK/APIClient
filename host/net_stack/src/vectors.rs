//! Gate G3: every crypto primitive the stack uses, run on Wycheproof's vectors (C2SP/wycheproof testvectors_v1)
//! and NIST ACVP's (usnistgov/ACVP-Server gen-val/json-files) through the calls the stack makes: the record
//! AEADs, AES-CBC and HMAC, HKDF, X25519 and ECDH as SslKeyShare, ECDSA, RSA PKCS#1 v1.5 and PSS, and ML-DSA as
//! ssl_parse_peer_subject_public_key_info and ssl_public_key_verify, and ML-KEM-768 as the hybrid share runs it;
//! also ML-DSA key generation from a seed, which only the pki tests call. A primitive ported from BoringSSL
//! (crypto/) also runs BoringSSL's own vector files and accumulated tests at the revision lib.rs names, and
//! NIST CAVP's SHAVS vectors (shabytetestvectors) run crypto/fipsmodule/sha's hashes.
//! testing/net_stack_vectors.sh fetches the files at pinned commits, checks their digests, and runs these
//! ignored tests with NET_STACK_VECTORS naming the directory.
//!
//! A vector "valid" must pass and "invalid" must fail; "acceptable" ones are counted by outcome. A vector for a
//! parameter the stack never uses is excluded with its reason. Each test prints its census and fails on any
//! disagreement.

use std::collections::BTreeMap;

use aes_gcm::aead::{AeadInOut, KeyInit};
use serde_json::Value;

use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::keccak::{KeccakConfig, KeccakSt, boringssl_keccak};
use crate::crypto::fipsmodule::mlkem::{
    Mlkem768PrivateKey, mlkem768_decap, mlkem768_encap_external_entropy,
    mlkem768_generate_key_external_seed, mlkem768_marshal_private_key, mlkem768_marshal_public_key,
    mlkem768_parse_private_key, mlkem768_parse_public_key, mlkem768_private_key_from_seed,
};
use crate::ssl::key_share::SslKeyShare;
use crate::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use crate::ssl::ssl_privkey::{ssl_parse_peer_subject_public_key_info, ssl_public_key_verify};
use crate::ssl::tls_cbc::TlsCbcSha1;
use crate::ssl::tls13_enc::{hkdf_expand, hkdf_extract};

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "{s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn load(dir: &str, file: &str) -> Value {
    let root = std::env::var("NET_STACK_VECTORS")
        .expect("NET_STACK_VECTORS names the directory testing/net_stack_vectors.sh fetched");
    let path = format!("{root}/{dir}/{file}");
    serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn field(v: &Value, name: &str) -> Vec<u8> {
    hex(v[name]
        .as_str()
        .unwrap_or_else(|| panic!("{name} is a hex string in {v}")))
}

/// The (name, value) lines of CAVP's SHAVS response file `file` (NIST's shabytetestvectors), in order, with
/// comments and section headers skipped.
fn cavp_sha_records(file: &str) -> Vec<(String, String)> {
    let root = std::env::var("NET_STACK_VECTORS")
        .expect("NET_STACK_VECTORS names the directory testing/net_stack_vectors.sh fetched");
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
    use crate::crypto::fipsmodule::sha::{sha1::ShaCtx, sha256::Sha256Ctx, sha512::Sha512Ctx};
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
/// test. SHA-224, SHA-512/224 and SHA-512/256, which the stack never names, are not ported.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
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

/// One file's census: passes and failures by expected result, acceptable vectors by outcome, exclusions by
/// reason. A failure is a vector whose outcome contradicts its expected result.
#[derive(Default)]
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
            ..Self::default()
        }
    }

    /// Records a Wycheproof vector whose stack outcome is `ok` (accepted and, where the vector carries an
    /// output, equal to it); acceptable vectors by outcome and flags.
    fn record(&mut self, test: &Value, ok: bool) {
        let result = test["result"].as_str().expect("a result");
        let id = test["tcId"].as_u64().expect("a tcId");
        match (result, ok) {
            ("valid", true) | ("invalid", false) => {
                *self.passed.entry(result.into()).or_default() += 1
            }
            ("acceptable", _) => {
                let outcome = if ok { "accepted" } else { "refused" };
                *self
                    .acceptable
                    .entry(format!("{outcome} {}", test["flags"]))
                    .or_default() += 1;
            }
            _ => self.failed.push(format!(
                "tcId {id} ({result}, {}, flags {}): the stack {}",
                test["comment"],
                test["flags"],
                if ok { "accepted it" } else { "refused it" }
            )),
        }
    }

    /// Records a vector without a Wycheproof result: one whose outcome `ok` matches its `expectation`, or a
    /// failure named by `id`.
    fn expect(&mut self, expectation: &str, ok: bool, id: impl std::fmt::Display) {
        if ok {
            *self.passed.entry(expectation.into()).or_default() += 1;
        } else {
            self.failed.push(format!("{expectation} vector {id}"));
        }
    }

    fn exclude(&mut self, reason: &str, n: usize) {
        *self.excluded.entry(reason.into()).or_default() += n;
    }

    /// Prints the census and fails on any disagreement.
    fn finish(self) {
        let passed: usize = self.passed.values().sum();
        let excluded: usize = self.excluded.values().sum();
        let acceptable: usize = self.acceptable.values().sum();
        let total = passed + self.failed.len() + acceptable + excluded;
        println!(
            "{}: {passed} of {} run pass {:?}, {} fail; acceptable {:?}; {excluded} excluded {:?}; {total} in all",
            self.name,
            passed + self.failed.len() + acceptable,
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
    }
}

/// Every test of a Wycheproof file with its group.
fn wycheproof_tests(file: &str) -> Vec<(Value, Value)> {
    let doc = load("wycheproof", file);
    let mut out = Vec::new();
    for group in doc["testGroups"].as_array().expect("testGroups") {
        for test in group["tests"].as_array().expect("tests") {
            out.push((group.clone(), test.clone()));
        }
    }
    assert_eq!(
        out.len() as u64,
        doc["numberOfTests"].as_u64().expect("numberOfTests"),
        "{file}'s count"
    );
    out
}

/// The record AEADs as ssl_aead_ctx.rs keys them: AES-128-GCM, AES-256-GCM and ChaCha20-Poly1305 with 96-bit
/// nonces and 128-bit tags, sealed and opened in place.
fn aead(file: &str) {
    fn run<A: KeyInit + AeadInOut>(
        key: &[u8],
        iv: &[u8],
        aad: &[u8],
        msg: &[u8],
        ct: &[u8],
    ) -> bool {
        let a = A::new_from_slice(key).expect("the key length was checked");
        let mut sealed = msg.to_vec();
        let encrypted = a
            .encrypt_in_place(iv.try_into().expect("96 bits"), aad, &mut sealed)
            .is_ok();
        let mut opened = ct.to_vec();
        let decrypted = a.decrypt_in_place(iv.try_into().expect("96 bits"), aad, &mut opened);
        encrypted && sealed == ct && decrypted.is_ok() && opened == msg
    }
    let mut c = Census::new(file);
    for (g, t) in wycheproof_tests(file) {
        let (key_bits, iv_bits, tag_bits) = (
            g["keySize"].as_u64().unwrap(),
            g["ivSize"].as_u64().unwrap(),
            g["tagSize"].as_u64().unwrap(),
        );
        if iv_bits != 96 || tag_bits != 128 {
            c.exclude(
                "a nonce other than 96 bits or a tag other than 128, which no TLS suite uses",
                1,
            );
            continue;
        }
        let (key, iv, aad, msg) = (
            field(&t, "key"),
            field(&t, "iv"),
            field(&t, "aad"),
            field(&t, "msg"),
        );
        let ct = [field(&t, "ct"), field(&t, "tag")].concat();
        let ok = match (file, key_bits) {
            ("aes_gcm_test.json", 128) => run::<aes_gcm::Aes128Gcm>(&key, &iv, &aad, &msg, &ct),
            ("aes_gcm_test.json", 256) => run::<aes_gcm::Aes256Gcm>(&key, &iv, &aad, &msg, &ct),
            ("aes_gcm_test.json", _) => {
                c.exclude("AES-192, which no TLS suite uses", 1);
                continue;
            }
            _ => run::<chacha20poly1305::ChaCha20Poly1305>(&key, &iv, &aad, &msg, &ct),
        };
        c.record(&t, ok);
    }
    c.finish();
}

#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_aes_gcm() {
    aead("aes_gcm_test.json");
}

#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_chacha20_poly1305() {
    aead("chacha20_poly1305_test.json");
}

/// tls_cbc.rs's AES-CBC chaining over AES-128 and AES-256, the vector's PKCS#5 padding applied by the test. The
/// invalid vectors test PKCS#5 padding, which TLS's CBC records do not use (tls_cbc.rs's padding check is run
/// on BoringSSL's own TLS vectors).
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_aes_cbc() {
    let mut c = Census::new("aes_cbc_pkcs5_test.json");
    for (g, t) in wycheproof_tests("aes_cbc_pkcs5_test.json") {
        if !matches!(g["keySize"].as_u64(), Some(128 | 256)) {
            c.exclude("AES-192, which no TLS suite uses", 1);
            continue;
        }
        if t["result"] != "valid" {
            c.exclude("PKCS#5 padding checks, which TLS records do not use", 1);
            continue;
        }
        let (key, iv, msg, ct) = (
            field(&t, "key"),
            field(&t, "iv"),
            field(&t, "msg"),
            field(&t, "ct"),
        );
        let cbc = TlsCbcSha1::new(&[0; 20], &key);
        let iv: [u8; 16] = iv.try_into().expect("a 16-byte IV");
        let pad = 16 - msg.len() % 16;
        let mut sealed = msg.clone();
        sealed.resize(msg.len() + pad, pad as u8);
        cbc.cbc_encrypt(&iv, &mut sealed);
        let mut opened = ct.clone();
        cbc.cbc_decrypt(&iv, &mut opened);
        c.record(&t, sealed == ct && opened[..msg.len()] == msg[..]);
    }
    c.finish();
}

/// HMAC as the stack computes it: tls13_enc's hmac for the PRF hashes, and tls_cbc.rs's HMAC-SHA1 (the hmac
/// crate over sha1, as seal computes the record MAC). Only full-length tags are ever compared.
fn hmac(file: &str, md: Option<EvpMd>) {
    use hmac::{KeyInit as _, Mac as _};
    let mut c = Census::new(file);
    for (g, t) in wycheproof_tests(file) {
        let (key, msg, tag) = (field(&t, "key"), field(&t, "msg"), field(&t, "tag"));
        let full = match md {
            Some(md) => md.size(),
            None => 20,
        };
        if g["tagSize"].as_u64() != Some(8 * full as u64) {
            c.exclude("a truncated tag, which TLS never compares", 1);
            continue;
        }
        let mac = match md {
            Some(md) => crate::ssl::tls13_enc::hmac(md, &key, &msg),
            None => {
                let mut m = hmac::Hmac::<sha1::Sha1>::new_from_slice(&key).expect("any key");
                m.update(&msg);
                m.finalize().into_bytes().to_vec()
            }
        };
        c.record(&t, mac == tag);
    }
    c.finish();
}

#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_hmac() {
    hmac("hmac_sha1_test.json", None);
    hmac("hmac_sha256_test.json", Some(EvpMd::Sha256));
    hmac("hmac_sha384_test.json", Some(EvpMd::Sha384));
}

/// HKDF as tls13_enc.rs's key schedule runs it: Extract, then Expand of the PRK.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_hkdf() {
    for (file, md) in [
        ("hkdf_sha256_test.json", EvpMd::Sha256),
        ("hkdf_sha384_test.json", EvpMd::Sha384),
    ] {
        let mut c = Census::new(file);
        for (_, t) in wycheproof_tests(file) {
            let size = t["size"].as_u64().expect("a size") as usize;
            if size > 255 * md.size() {
                c.exclude(
                    "an output longer than HKDF allows, which TLS never asks for",
                    1,
                );
                continue;
            }
            let prk = hkdf_extract(md, &field(&t, "ikm"), &field(&t, "salt"));
            let okm = hkdf_expand(md, &prk, &field(&t, "info"), size);
            c.record(&t, okm == field(&t, "okm"));
        }
        c.finish();
    }
}

/// X25519 as SslKeyShare::decap runs it, refusing the all-zero shared secret as BoringSSL does.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_x25519() {
    let mut c = Census::new("x25519_test.json");
    for (_, t) in wycheproof_tests("x25519_test.json") {
        let private: [u8; 32] = field(&t, "private").try_into().expect("32 bytes");
        let share = SslKeyShare::X25519(x25519_dalek::StaticSecret::from(private));
        let ok = share.decap(&field(&t, "public")).ok() == Some(field(&t, "shared"));
        c.record(&t, ok);
    }
    c.finish();
}

/// ECDH over P-256 and P-384 as SslKeyShare::decap runs it: an uncompressed point on the curve, the shared
/// point's x-coordinate.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ecdh() {
    for (file, len) in [
        ("ecdh_secp256r1_ecpoint_test.json", 32),
        ("ecdh_secp384r1_ecpoint_test.json", 48),
    ] {
        let mut c = Census::new(file);
        for (_, t) in wycheproof_tests(file) {
            let mut private = field(&t, "private");
            while private.len() > len && private[0] == 0 {
                private.remove(0);
            }
            let mut scalar = vec![0u8; len - private.len()];
            scalar.extend(&private);
            let share = if len == 32 {
                SslKeyShare::P256(
                    p256::NonZeroScalar::try_from(scalar.as_slice()).expect("a scalar"),
                )
            } else {
                SslKeyShare::P384(
                    p384::NonZeroScalar::try_from(scalar.as_slice()).expect("a scalar"),
                )
            };
            let ok = share.decap(&field(&t, "public")).ok() == Some(field(&t, "shared"));
            c.record(&t, ok);
        }
        c.finish();
    }
}

/// A signature file through ssl_parse_peer_subject_public_key_info and ssl_public_key_verify at `version`,
/// with `sigalg` for the group's hash, or the group excluded when `sigalg` answers None.
fn signatures(file: &str, version: u16, sigalg: impl Fn(&Value) -> Result<u16, &'static str>) {
    let mut c = Census::new(file);
    for (g, t) in wycheproof_tests(file) {
        let alg = match sigalg(&g) {
            Ok(alg) => alg,
            Err(reason) => {
                c.exclude(reason, 1);
                continue;
            }
        };
        let Ok(key) = ssl_parse_peer_subject_public_key_info(&field(&g, "publicKeyDer")) else {
            c.failed.push(format!(
                "tcId {}: the group's key does not parse",
                t["tcId"]
            ));
            continue;
        };
        let ok = ssl_public_key_verify(&key, alg, version, &field(&t, "sig"), &field(&t, "msg"));
        c.record(&t, ok);
    }
    c.finish();
}

/// ECDSA as Chrome verifies it: P-256 with SHA-256 (ecdsa_secp256r1_sha256), P-384 with SHA-384, and at TLS
/// 1.2, where the algorithm does not fix the curve, P-384 with SHA-256. DER signatures.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ecdsa() {
    signatures("ecdsa_secp256r1_sha256_test.json", TLS1_3_VERSION, |_| {
        Ok(0x0403)
    });
    signatures("ecdsa_secp384r1_sha384_test.json", TLS1_3_VERSION, |_| {
        Ok(0x0503)
    });
    signatures("ecdsa_secp384r1_sha256_test.json", TLS1_2_VERSION, |_| {
        Ok(0x0403)
    });
}

/// A P-521 key parses (ssl_cert_parse_pubkey keeps it), but no signature algorithm Chrome verifies names
/// P-521, and TLS 1.2's ssl_check_leaf_certificate refuses the curve, so its vectors check the key only.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_ecdsa_p521_keys() {
    let mut keys = 0;
    for (g, _) in wycheproof_tests("ecdsa_secp521r1_sha512_test.json") {
        assert!(
            ssl_parse_peer_subject_public_key_info(&field(&g, "publicKeyDer"))
                .ok()
                .and_then(|k| k.ec_group())
                .is_some(),
            "a P-521 key parses as EC"
        );
        keys += 1;
    }
    println!(
        "ecdsa_secp521r1_sha512_test.json: {keys} tests' keys parse; signatures excluded: no algorithm Chrome verifies names P-521"
    );
}

fn hash_of(g: &Value) -> &str {
    g["sha"].as_str().expect("a sha")
}

/// RSA PKCS#1 v1.5 at TLS 1.2 (rsa_pkcs1_sha256/384/512).
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_rsa_pkcs1() {
    let alg = |g: &Value| match hash_of(g) {
        "SHA-256" => Ok(0x0401),
        "SHA-384" => Ok(0x0501),
        "SHA-512" => Ok(0x0601),
        _ => Err("a hash no PKCS#1 algorithm Chrome verifies uses"),
    };
    for file in [
        "rsa_signature_2048_sha256_test.json",
        "rsa_signature_2048_sha384_test.json",
        "rsa_signature_2048_sha512_test.json",
        "rsa_signature_3072_sha384_test.json",
        "rsa_signature_4096_sha512_test.json",
    ] {
        signatures(file, TLS1_2_VERSION, alg);
    }
}

/// RSA-PSS as rsa_pss_rsae_* at TLS 1.3: MGF1 with the message hash and a salt of the hash's length.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_rsa_pss() {
    let alg = |g: &Value| {
        let (alg, len) = match hash_of(g) {
            "SHA-256" => (0x0804, 32),
            "SHA-384" => (0x0805, 48),
            "SHA-512" => (0x0806, 64),
            _ => return Err("a hash no PSS algorithm Chrome verifies uses"),
        };
        if g["mgfSha"] != g["sha"] || g["sLen"].as_u64() != Some(len) {
            return Err("MGF1 or salt parameters TLS's rsae algorithms do not use");
        }
        Ok(alg)
    };
    for file in [
        "rsa_pss_2048_sha256_mgf1_32_test.json",
        "rsa_pss_2048_sha384_mgf1_48_test.json",
        "rsa_pss_3072_sha256_mgf1_32_test.json",
        "rsa_pss_4096_sha512_mgf1_64_test.json",
    ] {
        signatures(file, TLS1_3_VERSION, alg);
    }
}

/// ML-DSA-44, -65 and -87 as Chrome verifies them in TLS 1.3, with the empty context; a vector with a context
/// runs on the ml-dsa crate's verify_with_context, the call the stack makes.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mldsa() {
    for (file, alg) in [
        ("mldsa_44_verify_test.json", 0x0904),
        ("mldsa_65_verify_test.json", 0x0905),
        ("mldsa_87_verify_test.json", 0x0906),
    ] {
        let mut c = Census::new(file);
        for (g, t) in wycheproof_tests(file) {
            let ctx = t.get("ctx").map(|_| field(&t, "ctx")).unwrap_or_default();
            let Ok(key) = ssl_parse_peer_subject_public_key_info(&field(&g, "publicKeyDer")) else {
                // A key that does not parse is refused before any signature is read.
                c.record(&t, false);
                continue;
            };
            let (msg, sig) = (field(&t, "msg"), field(&t, "sig"));
            let ok = if ctx.is_empty() {
                ssl_public_key_verify(&key, alg, TLS1_3_VERSION, &sig, &msg)
            } else {
                mldsa_verify_with_context(alg, &field(&g, "publicKey"), &msg, &ctx, &sig)
            };
            c.record(&t, ok);
        }
        c.finish();
    }
}

/// ML-DSA's external, pure verification with `ctx` (FIPS 204 §5.3), for the parameter set `alg` names.
fn mldsa_verify_with_context(alg: u16, pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    fn run<P: ml_dsa::MlDsaParams>(pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
        let (Ok(pk), Ok(sig)) = (
            ml_dsa::EncodedVerifyingKey::<P>::try_from(pk),
            ml_dsa::EncodedSignature::<P>::try_from(sig),
        ) else {
            return false;
        };
        let key = ml_dsa::VerifyingKey::<P>::decode(&pk);
        ml_dsa::Signature::<P>::decode(&sig).is_some_and(|s| key.verify_with_context(msg, ctx, &s))
    }
    match alg {
        0x0904 => run::<ml_dsa::MlDsa44>(pk, msg, ctx, sig),
        0x0905 => run::<ml_dsa::MlDsa65>(pk, msg, ctx, sig),
        _ => run::<ml_dsa::MlDsa87>(pk, msg, ctx, sig),
    }
}

/// The ML-KEM-768 decapsulation of `ciphertext`, refused when it is not a whole ciphertext: SslKeyShare::decap
/// checks the length before decapsulating, as BCM_mlkem768_decap refuses it.
fn mlkem768_decap_slice(ciphertext: &[u8], key: &Mlkem768PrivateKey) -> Option<Vec<u8>> {
    Some(mlkem768_decap(ciphertext.try_into().ok()?, key).to_vec())
}

/// MLKEMWycheproofDecapTest: ML-KEM-768 as the X25519MLKEM768 share runs it, the decapsulation key from its
/// 64-byte seed, the encapsulation key the hello carries, and decapsulation of the server's ciphertext.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768() {
    let mut c = Census::new("mlkem_768_test.json");
    for (_, t) in wycheproof_tests("mlkem_768_test.json") {
        let Some(key) = mlkem768_private_key_from_seed(&field(&t, "seed")) else {
            c.record(&t, false);
            continue;
        };
        let ek_ok = mlkem768_marshal_public_key(key.public_key()) == field(&t, "ek").as_slice();
        let k = mlkem768_decap_slice(&field(&t, "c"), &key);
        c.record(&t, ek_ok && k == Some(field(&t, "K")));
    }
    c.finish();
}

/// MLKEMWycheproofKeyGenSeedTest: the expanded decapsulation key and the encapsulation key from a seed.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_keygen_seed() {
    let file = "mlkem_768_keygen_seed_test.json";
    let mut c = Census::new(file);
    for (_, t) in wycheproof_tests(file) {
        let ok = mlkem768_private_key_from_seed(&field(&t, "seed")).is_some_and(|key| {
            mlkem768_marshal_private_key(&key) == field(&t, "dk")
                && mlkem768_marshal_public_key(key.public_key()) == field(&t, "ek").as_slice()
        });
        c.record(&t, ok);
    }
    c.finish();
}

/// MLKEMWycheproofEncapTest: encapsulation with the randomness m to an encapsulation key, which is refused
/// when it does not parse (a coefficient of q or more, a wrong length).
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_encaps() {
    let file = "mlkem_768_encaps_test.json";
    let mut c = Census::new(file);
    for (_, t) in wycheproof_tests(file) {
        let ok = mlkem768_parse_public_key(&field(&t, "ek")).is_some_and(|key| {
            let m = field(&t, "m");
            let (ct, k) = mlkem768_encap_external_entropy(
                &key,
                m.as_slice().try_into().expect("a 32-byte m"),
            );
            ct.as_slice() == field(&t, "c") && k.as_slice() == field(&t, "K")
        });
        c.record(&t, ok);
    }
    c.finish();
}

/// MLKEMWycheproofSemiExpandedDecapTest: decapsulation with an expanded decapsulation key, which is refused
/// when its hash of ek is wrong, a coefficient is q or more, or a length is wrong.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_mlkem768_semi_expanded_decaps() {
    let file = "mlkem_768_semi_expanded_decaps_test.json";
    let mut c = Census::new(file);
    for (_, t) in wycheproof_tests(file) {
        let ok = mlkem768_parse_private_key(&field(&t, "dk")).is_some_and(|key| {
            assert_eq!(
                mlkem768_marshal_public_key(key.public_key()).as_slice(),
                field(&t, "ek"),
                "tcId {}'s ek",
                t["tcId"]
            );
            mlkem768_decap_slice(&field(&t, "c"), &key).is_some_and(|k| k == field(&t, "K"))
        });
        c.record(&t, ok);
    }
    c.finish();
}

/// NIST ACVP ML-KEM-768: keyGen from (d, z), encapsulation with m, decapsulation with the expanded key, and
/// the key checks of FIPS 203 §7.2 (the encapsulation key's modulus check) and §7.3 (the decapsulation key's
/// hash check), which parsing performs. ML-KEM-512 and -1024 are not in Chrome's groups.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_mlkem768() {
    let mut c = Census::new("ML-KEM-keyGen-FIPS203 and ML-KEM-encapDecap-FIPS203 (ACVP)");
    for doc in [
        load("acvp", "ML-KEM-keyGen-FIPS203.json"),
        load("acvp", "ML-KEM-encapDecap-FIPS203.json"),
    ] {
        for g in doc["testGroups"].as_array().expect("testGroups") {
            let tests = g["tests"].as_array().expect("tests");
            if g["parameterSet"] != "ML-KEM-768" {
                c.exclude(
                    "ML-KEM-512 and ML-KEM-1024, not in Chrome's groups",
                    tests.len(),
                );
                continue;
            }
            let function = g["function"].as_str().unwrap_or("keyGen");
            for t in tests {
                let ok = match function {
                    "keyGen" => {
                        let seed = [field(t, "d"), field(t, "z")].concat();
                        let key = mlkem768_private_key_from_seed(&seed).expect("a 64-byte seed");
                        mlkem768_marshal_public_key(key.public_key()) == field(t, "ek").as_slice()
                            && mlkem768_marshal_private_key(&key) == field(t, "dk")
                    }
                    "encapsulation" => {
                        let key = mlkem768_parse_public_key(&field(t, "ek")).expect("a valid ek");
                        let m = field(t, "m");
                        let (ct, k) = mlkem768_encap_external_entropy(
                            &key,
                            m.as_slice().try_into().expect("32 bytes"),
                        );
                        ct.as_slice() == field(t, "c") && k.as_slice() == field(t, "k")
                    }
                    "decapsulation" => {
                        let key = mlkem768_parse_private_key(&field(t, "dk")).expect("a valid dk");
                        mlkem768_decap_slice(&field(t, "c"), &key) == Some(field(t, "k"))
                    }
                    "encapsulationKeyCheck" => {
                        let passed = t["testPassed"].as_bool().expect("testPassed");
                        mlkem768_parse_public_key(&field(t, "ek")).is_some() == passed
                    }
                    "decapsulationKeyCheck" => {
                        let passed = t["testPassed"].as_bool().expect("testPassed");
                        mlkem768_parse_private_key(&field(t, "dk")).is_some() == passed
                    }
                    other => panic!("ACVP ML-KEM function {other}"),
                };
                c.expect(function, ok, &t["tcId"]);
            }
        }
    }
    c.finish();
}

/// One test of a BoringSSL FileTest file (crypto/test/file_test.h): its `key: value` or `key = value`
/// attributes, and the `[key: value]` instructions in force for it.
struct FileTestCase {
    line: usize,
    attributes: BTreeMap<String, String>,
    instructions: BTreeMap<String, String>,
}

impl FileTestCase {
    fn bytes(&self, key: &str) -> Vec<u8> {
        let value = self
            .attributes
            .get(key)
            .or_else(|| self.instructions.get(key));
        hex(value.unwrap_or_else(|| panic!("line {}: no {key}", self.line)))
    }

    fn attribute(&self, key: &str) -> &str {
        self.attributes
            .get(key)
            .unwrap_or_else(|| panic!("line {}: no {key}", self.line))
    }
}

/// The tests of BoringSSL's FileTest file `file` at the revision testing/net_stack_vectors.sh pins. Tests are
/// separated by blank lines and `#` starts a comment; an instruction block that follows a test replaces the
/// instructions in force.
fn boringssl_file_tests(file: &str) -> Vec<FileTestCase> {
    let root = std::env::var("NET_STACK_VECTORS")
        .expect("NET_STACK_VECTORS names the directory testing/net_stack_vectors.sh fetched");
    let path = format!("{root}/boringssl/{file}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let split = |line: &str| {
        let at = line
            .find([':', '='])
            .unwrap_or_else(|| panic!("{path}: `{line}` is not a key and value"));
        (
            line[..at].trim().to_owned(),
            line[at + 1..].trim().to_owned(),
        )
    };
    let mut tests = Vec::new();
    let mut instructions = BTreeMap::new();
    let mut current: Option<FileTestCase> = None;
    let mut after_test = false;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            tests.extend(current.take());
        } else if line.starts_with('#') {
        } else if let Some(instruction) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if after_test {
                instructions.clear();
                after_test = false;
            }
            let (key, value) = split(instruction);
            instructions.insert(key, value);
        } else {
            after_test = true;
            let test = current.get_or_insert_with(|| FileTestCase {
                line: n + 1,
                attributes: BTreeMap::new(),
                instructions: instructions.clone(),
            });
            let (key, value) = split(line);
            test.attributes.insert(key, value);
        }
    }
    tests.extend(current);
    tests
}

/// KeccakTestVectors: SHA3-256, SHA3-512, and 512 bytes of SHAKE128 and SHAKE256 output, over each input of
/// crypto/fipsmodule/keccak/keccak_tests.txt.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn boringssl_keccak_tests() {
    let file = "crypto/fipsmodule/keccak/keccak_tests.txt";
    let mut c = Census::new(file);
    for t in boringssl_file_tests(file) {
        let input = t.bytes("Input");
        let ok = [
            (KeccakConfig::Sha3_256, "SHA3-256", 32),
            (KeccakConfig::Sha3_512, "SHA3-512", 64),
            (KeccakConfig::Shake128, "SHAKE-128", 512),
            (KeccakConfig::Shake256, "SHAKE-256", 512),
        ]
        .into_iter()
        .all(|(config, key, len)| {
            let mut out = vec![0; len];
            boringssl_keccak(&mut out, &input, config);
            out == t.bytes(key)
        });
        c.expect("expected", ok, t.line);
    }
    c.finish();
}

/// BoringSSL's ML-KEM-768 vector files (crypto/mlkem/mlkem_test.cc): KeyGen768TestVectors and
/// NISTKeyGen768TestVectors from a seed, Encap768TestVectors and Decap768TestVectors with their expected
/// refusals of unparsable keys and wrong-length ciphertexts, and NistDecap768TestVectors.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn boringssl_mlkem768() {
    let keygen = |t: &FileTestCase, seed: Vec<u8>, pk: &str, sk: &str| {
        let key = mlkem768_private_key_from_seed(&seed).expect("a 64-byte seed");
        mlkem768_marshal_public_key(key.public_key()) == t.bytes(pk).as_slice()
            && mlkem768_marshal_private_key(&key) == t.bytes(sk)
    };
    for file in [
        "crypto/mlkem/mlkem768_keygen_tests.txt",
        "crypto/mlkem/mlkem768_nist_keygen_tests.txt",
        "crypto/mlkem/mlkem768_encap_tests.txt",
        "crypto/mlkem/mlkem768_decap_tests.txt",
        "crypto/mlkem/mlkem768_nist_decap_tests.txt",
    ] {
        let mut c = Census::new(file);
        for t in boringssl_file_tests(file) {
            let (expectation, ok) = match file {
                "crypto/mlkem/mlkem768_keygen_tests.txt" => (
                    "expected",
                    keygen(&t, t.bytes("seed"), "public_key", "private_key"),
                ),
                "crypto/mlkem/mlkem768_nist_keygen_tests.txt" => (
                    "expected",
                    keygen(&t, [t.bytes("d"), t.bytes("z")].concat(), "ek", "dk"),
                ),
                "crypto/mlkem/mlkem768_encap_tests.txt" => {
                    let result = t.attribute("result");
                    let ok = match mlkem768_parse_public_key(&t.bytes("public_key")) {
                        None => result == "fail",
                        Some(key) => {
                            let entropy = t.bytes("entropy");
                            let (ct, k) = mlkem768_encap_external_entropy(
                                &key,
                                entropy.as_slice().try_into().expect("32 bytes of entropy"),
                            );
                            result == "pass"
                                && ct.as_slice() == t.bytes("ciphertext")
                                && k.as_slice() == t.bytes("shared_secret")
                        }
                    };
                    (result, ok)
                }
                "crypto/mlkem/mlkem768_decap_tests.txt" => {
                    let result = t.attribute("result");
                    let k = mlkem768_parse_private_key(&t.bytes("private_key"))
                        .and_then(|key| mlkem768_decap_slice(&t.bytes("ciphertext"), &key));
                    let ok = match k {
                        None => result == "fail",
                        Some(k) => result == "pass" && k == t.bytes("shared_secret"),
                    };
                    (result, ok)
                }
                _ => {
                    let key = mlkem768_parse_private_key(&t.bytes("dk")).expect("a valid dk");
                    (
                        "expected",
                        mlkem768_decap_slice(&t.bytes("c"), &key) == Some(t.bytes("k")),
                    )
                }
            };
            c.expect(expectation, ok, t.line);
        }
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

/// NIST ACVP ML-DSA sigVer, external pure interface with its context: the verification TLS uses. The internal
/// and HashML-DSA interfaces are never called.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_mldsa() {
    let mut c = Census::new("ML-DSA-sigVer-FIPS204 (ACVP)");
    let doc = load("acvp", "ML-DSA-sigVer-FIPS204.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        let tests = g["tests"].as_array().expect("tests");
        if g["signatureInterface"] != "external" || g["preHash"] != "pure" {
            c.exclude(
                "the internal or HashML-DSA interface, which TLS never calls",
                tests.len(),
            );
            continue;
        }
        let alg = match g["parameterSet"].as_str() {
            Some("ML-DSA-44") => 0x0904,
            Some("ML-DSA-65") => 0x0905,
            _ => 0x0906,
        };
        for t in tests {
            let ok = mldsa_verify_with_context(
                alg,
                &field(t, "pk"),
                &field(t, "message"),
                &field(t, "context"),
                &field(t, "signature"),
            );
            if ok == t["testPassed"].as_bool().expect("testPassed") {
                *c.passed
                    .entry(format!("testPassed {}", t["testPassed"]))
                    .or_default() += 1;
            } else {
                c.failed
                    .push(format!("tcId {} ({})", t["tcId"], t["reason"]));
            }
        }
    }
    c.finish();
}

/// NIST ACVP ML-DSA keyGen: SigningKey::from_seed is FIPS 204's ML-DSA.KeyGen_internal (Algorithm 6) on the
/// seed, as BoringSSL's EVP_PKEY_from_private_seed is. The stack never generates an ML-DSA key; the pki tests
/// derive their MTC cosigner keys from seeds with it.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_mldsa_keygen() {
    fn run<P: ml_dsa::MlDsaParams>(seed: &[u8], pk: &[u8], sk: &[u8]) -> bool {
        use ml_dsa::Keypair;
        let seed = ml_dsa::Seed::try_from(seed).expect("a 32-byte seed");
        let key = ml_dsa::SigningKey::<P>::from_seed(&seed);
        // The expanded encoding is deprecated in ml-dsa 0.1 in favour of seeds; ACVP's keyGen vectors carry it.
        #[allow(deprecated)]
        let expanded = key.expanded_key().to_expanded();
        key.verifying_key().encode().as_slice() == pk && expanded.as_slice() == sk
    }
    let mut c = Census::new("ML-DSA-keyGen-FIPS204 (ACVP)");
    let doc = load("acvp", "ML-DSA-keyGen-FIPS204.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        for t in g["tests"].as_array().expect("tests") {
            let (seed, pk, sk) = (field(t, "seed"), field(t, "pk"), field(t, "sk"));
            let ok = match g["parameterSet"].as_str() {
                Some("ML-DSA-44") => run::<ml_dsa::MlDsa44>(&seed, &pk, &sk),
                Some("ML-DSA-65") => run::<ml_dsa::MlDsa65>(&seed, &pk, &sk),
                Some("ML-DSA-87") => run::<ml_dsa::MlDsa87>(&seed, &pk, &sk),
                other => panic!("parameter set {other:?}"),
            };
            if ok {
                *c.passed.entry("expected".into()).or_default() += 1;
            } else {
                c.failed.push(format!("tcId {}", t["tcId"]));
            }
        }
    }
    c.finish();
}
