//! Gate G3: Wycheproof's vectors (C2SP/wycheproof testvectors_v1) and NIST ACVP's (usnistgov/ACVP-Server gen-val/json-files) through the calls the
//! stack makes: ECDSA, RSA PKCS#1 v1.5 and PSS, and ML-DSA as ssl_parse_peer_subject_public_key_info and ssl_public_key_verify and as pki's
//! verify_signed_data, TLS 1.2's PRF as tls1_prf and TLS 1.3's key schedule as KeySchedule; and what ACVP has for SHA-2, ML-KEM-768 and ML-DSA,
//! whose files are JSON. `crypto`'s vectors.rs runs the rest on the primitives themselves. testing/net_stack_vectors.sh fetches the files at pinned
//! commits, checks their digests, and runs these ignored tests with NET_STACK_VECTORS naming the directory.
//!
//! A vector "valid" must pass and "invalid" must fail; "acceptable" ones are counted by outcome. A vector for a
//! parameter the stack never uses is excluded with its reason. Each test prints its census and fails on any
//! disagreement.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::pki::parse_values::BitString;
use crate::pki::signature_algorithm::SignatureAlgorithm;
use crate::pki::verify_signed_data::verify_signed_data;
use crate::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use crate::ssl::ssl_privkey::{ssl_parse_peer_subject_public_key_info, ssl_public_key_verify};
use crate::ssl::t1_enc::{SSL3_MASTER_SECRET_SIZE, tls1_prf};
use crate::ssl::tls13_enc::{
    CLIENT_APPLICATION_TRAFFIC, CLIENT_HANDSHAKE_TRAFFIC, EXPORTER_MASTER, KeySchedule,
    RESUMPTION_MASTER, SERVER_APPLICATION_TRAFFIC, SERVER_HANDSHAKE_TRAFFIC,
};
use crypto::digest::EvpMd;
use crypto::mldsa::{
    InternalInput, mldsa_verify_internal, mldsa44_parse_public_key, mldsa44_public_key_from_seed,
    mldsa44_verify, mldsa65_parse_public_key, mldsa65_public_key_from_seed, mldsa65_verify,
    mldsa87_parse_public_key, mldsa87_public_key_from_seed, mldsa87_verify,
};
use crypto::mlkem::{
    mlkem768_decap, mlkem768_encap_external_entropy, mlkem768_marshal_private_key,
    mlkem768_marshal_public_key, mlkem768_parse_private_key, mlkem768_parse_public_key,
    mlkem768_private_key_from_seed,
};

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

/// Records an ACVP test whose outputs all equal the expected ones.
fn record_acvp(c: &mut Census, id: &Value, ok: bool) {
    if ok {
        *c.passed.entry("expected".into()).or_default() += 1;
    } else {
        c.failed.push(format!("tcId {id}"));
    }
}

/// ACVP's hash name as the stack's EvpMd, or None for one the stack never computes.
fn acvp_md(name: &str) -> Option<EvpMd> {
    match name {
        "SHA2-256" => Some(EvpMd::Sha256),
        "SHA2-384" => Some(EvpMd::Sha384),
        "SHA2-512" => Some(EvpMd::Sha512),
        _ => None,
    }
}

/// NIST ACVP SHA-256, SHA-384 and SHA-512 as EvpMd::digest (EVP_Digest) computes them for transcripts, signatures, OCSP and
/// Merkle tree hashes: the AFT messages and the Monte Carlo test, standard (MSG = A || B || C) or alternate
/// (MSG cut or zero-padded to the seed's length). The large-data tests, gigabytes long, are excluded: the stack
/// never hashes input that long.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_sha2() {
    for file in [
        "SHA2-256-1.0.json",
        "SHA2-384-1.0.json",
        "SHA2-512-1.0.json",
    ] {
        let mut c = Census::new(&format!("{file} (ACVP)"));
        let doc = load("acvp", file);
        for g in doc["testGroups"].as_array().expect("testGroups") {
            let md = acvp_md(&format!(
                "SHA2-{}",
                g["digestSize"].as_str().expect("a size")
            ))
            .expect("a SHA-2 file's digest");
            for t in g["tests"].as_array().expect("tests") {
                let len = t["len"].as_u64().expect("a bit length") as usize;
                match g["testType"].as_str().expect("a test type") {
                    "LDT" => c.exclude(
                        "a large-data test, longer than anything the stack hashes",
                        1,
                    ),
                    _ if !len.is_multiple_of(8) => c.exclude(
                        "a message of a partial byte, which the stack never hashes",
                        1,
                    ),
                    "AFT" => {
                        let msg = field(t, "msg");
                        record_acvp(
                            &mut c,
                            &t["tcId"],
                            md.digest(&msg[..len / 8]) == field(t, "md"),
                        );
                    }
                    "MCT" => {
                        let alternate = g["mctVersion"] == "alternate";
                        let mut seed = field(t, "msg")[..len / 8].to_vec();
                        let mut ok = true;
                        for result in t["resultsArray"].as_array().expect("results") {
                            let (mut a, mut b, mut cc) = (seed.clone(), seed.clone(), seed.clone());
                            for _ in 0..1000 {
                                let mut msg = [a.as_slice(), &b, &cc].concat();
                                if alternate {
                                    msg.resize(len / 8, 0);
                                }
                                let md_i = md.digest(&msg);
                                (a, b, cc) = (b, cc, md_i);
                            }
                            ok &= cc == field(result, "md");
                            seed = cc;
                        }
                        record_acvp(&mut c, &t["tcId"], ok);
                    }
                    other => panic!("{file}: test type {other}"),
                }
            }
        }
        c.finish();
    }
}

/// NIST ACVP TLS 1.2 KDF with RFC 7627's extended master secret, as tls1_prf computes it for
/// tls1_generate_master_secret and the key block: PRF(premaster, "extended master secret", session hash), then
/// PRF(master secret, "key expansion", server random + client random) of keyBlockLength bits.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_tls12_kdf() {
    let mut c = Census::new("TLS-v1.2-KDF-RFC7627 (ACVP)");
    let doc = load("acvp", "TLS-v1.2-KDF-RFC7627.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        let tests = g["tests"].as_array().expect("tests");
        let digest = match g["hashAlg"].as_str().expect("a hash") {
            "SHA2-256" => EvpMd::Sha256,
            "SHA2-384" => EvpMd::Sha384,
            _ => {
                c.exclude(
                    "a PRF hash no TLS 1.2 suite Chrome offers uses",
                    tests.len(),
                );
                continue;
            }
        };
        assert_eq!(g["tlsVersion"], "v1.2_ems", "an RFC 7627 group");
        let key_block_len = g["keyBlockLength"].as_u64().expect("a length") as usize / 8;
        for t in tests {
            let ms = tls1_prf(
                digest,
                SSL3_MASTER_SECRET_SIZE,
                &field(t, "preMasterSecret"),
                b"extended master secret",
                &field(t, "sessionHash"),
                &[],
            );
            let key_block = tls1_prf(
                digest,
                key_block_len,
                &ms,
                b"key expansion",
                &field(t, "serverRandom"),
                &field(t, "clientRandom"),
            );
            record_acvp(
                &mut c,
                &t["tcId"],
                ms == field(t, "masterSecret") && key_block == field(t, "keyBlock"),
            );
        }
    }
    c.finish();
}

/// NIST ACVP TLS 1.3 KDF (RFC 8446 §7.1 Key Schedule) as KeySchedule derives a client's secrets: the early
/// secret from the PSK, the handshake secret from the (EC)DHE input, the master secret, and the handshake and
/// application traffic, exporter and resumption master secrets over transcript hashes of the hello randoms, then
/// the server's and then the client's Finished randoms. A PSK not of the hash's length, which a resumption PSK
/// always is, is excluded, as are the early traffic and early exporter secrets: the client sends no early data.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_tls13_kdf() {
    let mut c = Census::new("TLS-v1.3-KDF-RFC8446 (ACVP)");
    let doc = load("acvp", "TLS-v1.3-KDF-RFC8446.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        let digest = match g["hmacAlg"].as_str().expect("a hash") {
            "SHA2-256" => EvpMd::Sha256,
            "SHA2-384" => EvpMd::Sha384,
            other => panic!("TLS 1.3 hash {other}"),
        };
        let mode = g["runningMode"].as_str().expect("a running mode");
        for t in g["tests"].as_array().expect("tests") {
            let psk = field(t, "psk");
            if mode != "DHE" && psk.len() != digest.size() {
                c.exclude(
                    "an external PSK not of the hash's length, which the stack never takes",
                    1,
                );
                continue;
            }
            let dhe = field(t, "dhe");
            let mut ks = KeySchedule::new(digest, (mode != "DHE").then_some(psk.as_slice()));
            ks.advance(&dhe);
            let hello = [field(t, "helloClientRandom"), field(t, "helloServerRandom")].concat();
            let server_finished = [hello.as_slice(), &field(t, "finishedServerRandom")].concat();
            let client_finished = [
                server_finished.as_slice(),
                &field(t, "finishedClientRandom"),
            ]
            .concat();
            let mut ok = ks.derive_secret(CLIENT_HANDSHAKE_TRAFFIC, &digest.digest(&hello))
                == field(t, "clientHandshakeTrafficSecret")
                && ks.derive_secret(SERVER_HANDSHAKE_TRAFFIC, &digest.digest(&hello))
                    == field(t, "serverHandshakeTrafficSecret");
            ks.advance_to_master();
            let at_server_finished = digest.digest(&server_finished);
            ok &= ks.derive_secret(CLIENT_APPLICATION_TRAFFIC, &at_server_finished)
                == field(t, "clientApplicationTrafficSecret")
                && ks.derive_secret(SERVER_APPLICATION_TRAFFIC, &at_server_finished)
                    == field(t, "serverApplicationTrafficSecret")
                && ks.derive_secret(EXPORTER_MASTER, &at_server_finished)
                    == field(t, "exporterMasterSecret")
                && ks.derive_secret(RESUMPTION_MASTER, &digest.digest(&client_finished))
                    == field(t, "resumptionMasterSecret");
            record_acvp(&mut c, &t["tcId"], ok);
        }
    }
    c.finish();
}

/// A signature file through pki's verify_signed_data, the call a certificate's, CRL's or OCSP response's
/// signature takes: the group's SubjectPublicKeyInfo, the signature as a BIT STRING of whole bytes, and
/// `algorithm` for the group's parameters, or the group excluded when it answers Err.
fn pki_signatures(
    file: &str,
    algorithm: impl Fn(&Value) -> Result<SignatureAlgorithm, &'static str>,
) {
    let mut c = Census::new(&format!("{file} (pki verify_signed_data)"));
    for (g, t) in wycheproof_tests(file) {
        let alg = match algorithm(&g) {
            Ok(alg) => alg,
            Err(reason) => {
                c.exclude(reason, 1);
                continue;
            }
        };
        let sig = field(&t, "sig");
        let ok = verify_signed_data(
            alg,
            &field(&t, "msg"),
            &BitString::new(&sig, 0),
            &field(&g, "publicKeyDer"),
            None,
        );
        c.record(&t, ok);
    }
    c.finish();
}

/// ECDSA, RSA PKCS#1 v1.5 and RSA-PSS as pki verifies them: an EC key on P-256, P-384 or P-521 (the curves
/// SimplePathBuilderDelegate accepts) with any SHA-2 hash, and the RSA algorithms with SHA-256, -384 and -512,
/// PSS with MGF1 over the same hash and a salt of its length (signature_algorithm.rs's RsaPss*). SHA-1, which
/// an OCSP response or CRL may use, has no Wycheproof file.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn wycheproof_pki_signatures() {
    use SignatureAlgorithm as A;
    for (file, alg) in [
        ("ecdsa_secp256r1_sha256_test.json", A::EcdsaSha256),
        ("ecdsa_secp256r1_sha512_test.json", A::EcdsaSha512),
        ("ecdsa_secp384r1_sha256_test.json", A::EcdsaSha256),
        ("ecdsa_secp384r1_sha384_test.json", A::EcdsaSha384),
        ("ecdsa_secp384r1_sha512_test.json", A::EcdsaSha512),
        ("ecdsa_secp521r1_sha512_test.json", A::EcdsaSha512),
    ] {
        pki_signatures(file, |_| Ok(alg));
    }
    let pkcs1 = |g: &Value| match hash_of(g) {
        "SHA-256" => Ok(A::RsaPkcs1Sha256),
        "SHA-384" => Ok(A::RsaPkcs1Sha384),
        "SHA-512" => Ok(A::RsaPkcs1Sha512),
        _ => Err("a hash no PKCS#1 algorithm pki parses uses"),
    };
    for file in RSA_PKCS1_FILES {
        pki_signatures(file, pkcs1);
    }
    let pss = |g: &Value| {
        let (alg, len) = match hash_of(g) {
            "SHA-256" => (A::RsaPssSha256, 32),
            "SHA-384" => (A::RsaPssSha384, 48),
            "SHA-512" => (A::RsaPssSha512, 64),
            _ => return Err("a hash no PSS algorithm pki parses uses"),
        };
        if g["mgfSha"] != g["sha"] || g["sLen"].as_u64() != Some(len) {
            return Err("MGF1 or salt parameters pki's RSA-PSS algorithms do not take");
        }
        Ok(alg)
    };
    for file in RSA_PSS_FILES {
        pki_signatures(file, pss);
    }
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
    for file in RSA_PKCS1_FILES {
        signatures(file, TLS1_2_VERSION, alg);
    }
}

/// Wycheproof's RSA PKCS#1 v1.5 signature files with a SHA-2 hash Chrome verifies, at every modulus size.
const RSA_PKCS1_FILES: [&str; 12] = [
    "rsa_signature_2048_sha256_test.json",
    "rsa_signature_2048_sha384_test.json",
    "rsa_signature_2048_sha512_test.json",
    "rsa_signature_3072_sha256_test.json",
    "rsa_signature_3072_sha384_test.json",
    "rsa_signature_3072_sha512_test.json",
    "rsa_signature_4096_sha256_test.json",
    "rsa_signature_4096_sha384_test.json",
    "rsa_signature_4096_sha512_test.json",
    "rsa_signature_8192_sha256_test.json",
    "rsa_signature_8192_sha384_test.json",
    "rsa_signature_8192_sha512_test.json",
];

/// Wycheproof's RSA-PSS files with MGF1 over the message hash and a salt of its length, and the file of mixed
/// parameters, whose other groups are excluded.
const RSA_PSS_FILES: [&str; 7] = [
    "rsa_pss_2048_sha256_mgf1_32_test.json",
    "rsa_pss_2048_sha384_mgf1_48_test.json",
    "rsa_pss_3072_sha256_mgf1_32_test.json",
    "rsa_pss_4096_sha256_mgf1_32_test.json",
    "rsa_pss_4096_sha384_mgf1_48_test.json",
    "rsa_pss_4096_sha512_mgf1_64_test.json",
    "rsa_pss_misc_test.json",
];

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
    for file in RSA_PSS_FILES {
        signatures(file, TLS1_3_VERSION, alg);
    }
}

/// ML-DSA-44, -65 and -87 as Chrome verifies them in TLS 1.3, with the empty context; a vector with a context
/// runs on MLDSA*_verify with it (BoringSSL's MLDSAWycheproofVerifyTest).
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

/// ML-DSA's external, pure verification with `ctx` (FIPS 204 §5.3), MLDSA*_verify for the parameter set `alg`
/// names; a key that does not parse is refused.
fn mldsa_verify_with_context(alg: u16, pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    match alg {
        0x0904 => mldsa44_parse_public_key(pk).is_some_and(|k| mldsa44_verify(&k, sig, msg, ctx)),
        0x0905 => mldsa65_parse_public_key(pk).is_some_and(|k| mldsa65_verify(&k, sig, msg, ctx)),
        _ => mldsa87_parse_public_key(pk).is_some_and(|k| mldsa87_verify(&k, sig, msg, ctx)),
    }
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
                        let c = field(t, "c").try_into().expect("a ciphertext");
                        mlkem768_decap(&c, &key)[..] == field(t, "k")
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

/// NIST ACVP ML-DSA sigVer: the external pure interface with its context, the verification TLS uses, and the
/// internal interface over the message or over μ given directly (BCM_mldsa*_verify_internal and
/// MLDSA*_verify_message_representative), which run the same verification core. HashML-DSA is never called.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_mldsa() {
    let mut c = Census::new("ML-DSA-sigVer-FIPS204 (ACVP)");
    let doc = load("acvp", "ML-DSA-sigVer-FIPS204.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        let tests = g["tests"].as_array().expect("tests");
        if g["preHash"] == "preHash" {
            c.exclude("HashML-DSA, which TLS never calls", tests.len());
            continue;
        }
        let alg = match g["parameterSet"].as_str() {
            Some("ML-DSA-44") => 0x0904,
            Some("ML-DSA-65") => 0x0905,
            _ => 0x0906,
        };
        for t in tests {
            let (pk, signature) = (field(t, "pk"), field(t, "signature"));
            let ok = match (g["signatureInterface"].as_str(), g["externalMu"].as_bool()) {
                (Some("external"), Some(false)) => mldsa_verify_with_context(
                    alg,
                    &pk,
                    &field(t, "message"),
                    &field(t, "context"),
                    &signature,
                ),
                (Some("internal"), Some(false)) => {
                    let msg = field(t, "message");
                    mldsa_verify_internal(&pk, &signature, InternalInput::Message(&msg))
                }
                (Some("internal"), Some(true)) => {
                    let mu = field(t, "mu");
                    let mu = mu.as_slice().try_into().expect("a 64-byte mu");
                    mldsa_verify_internal(&pk, &signature, InternalInput::Mu(mu))
                }
                other => panic!("ACVP ML-DSA interface {other:?}"),
            };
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

/// NIST ACVP ML-DSA keyGen: the public key ML-DSA.KeyGen_internal (FIPS 204 Algorithm 6) derives from the seed,
/// as BoringSSL's EVP_PKEY_from_private_seed does. The stack never generates an ML-DSA key and the port keeps
/// no private key, so the vectors' sk is not compared; the pki tests derive their MTC cosigner keys from seeds.
#[test]
#[ignore = "needs NET_STACK_VECTORS; testing/net_stack_vectors.sh"]
fn acvp_mldsa_keygen() {
    let mut c = Census::new("ML-DSA-keyGen-FIPS204 (ACVP)");
    let doc = load("acvp", "ML-DSA-keyGen-FIPS204.json");
    for g in doc["testGroups"].as_array().expect("testGroups") {
        for t in g["tests"].as_array().expect("tests") {
            let seed: [u8; 32] = field(t, "seed").try_into().expect("a 32-byte seed");
            let pk = match g["parameterSet"].as_str() {
                Some("ML-DSA-44") => mldsa44_public_key_from_seed(&seed),
                Some("ML-DSA-65") => mldsa65_public_key_from_seed(&seed),
                Some("ML-DSA-87") => mldsa87_public_key_from_seed(&seed),
                other => panic!("parameter set {other:?}"),
            };
            c.expect("public key", pk == field(t, "pk"), &t["tcId"]);
        }
    }
    c.finish();
}
