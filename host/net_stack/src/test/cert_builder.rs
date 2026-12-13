//! CertBuilder (Chromium net/test/cert_builder.cc at 155.0.8059.84): builds certificate chains for tests,
//! each certificate signed by its issuer's key, P-256 with ECDSA-SHA256 by default. Where Chrome draws random
//! subjects, serials, key identifiers and keys, this draws them from a per-thread counter, so every run builds
//! the same chains. A builder whose issuer is None issues itself.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use p256::ecdsa::SigningKey;
use sha2::{Digest, Sha256};

use crate::base::time::{Time, TimeDelta};
use crate::cert::time_conversions::encode_time_as_generalized_time;
use crate::cert::x509_certificate::X509Certificate;
use crate::pki::cert_errors::CertErrors;
use crate::pki::encode_values::{encode_generalized_time, encode_utc_time};
use crate::pki::extended_key_usage::SERVER_AUTH;
use crate::pki::parse_certificate::*;
use crate::pki::signature_algorithm::{SignatureAlgorithm, parse_signature_algorithm};
use crate::ssl::bytestring::*;

/// kSimpleChainHostname: the dNSName CreateSimpleChain's leaf carries.
pub const SIMPLE_CHAIN_HOSTNAME: &str = "www.example.com";

thread_local! {
    static DRAWS: Cell<u64> = const { Cell::new(0) };
}

/// The next `n` bytes of the per-thread stream that stands in for base::RandBytes.
fn draw(n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while out.len() < n {
        let counter = DRAWS.with(|d| {
            d.set(d.get() + 1);
            d.get()
        });
        out.extend_from_slice(&Sha256::digest(counter.to_be_bytes()));
    }
    out.truncate(n);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

#[derive(Clone)]
struct ExtensionValue {
    critical: bool,
    value: Vec<u8>,
}

struct State {
    serial_number: u64,
    signature_algorithm: Option<SignatureAlgorithm>,
    outer_signature_algorithm_tlv: Vec<u8>,
    tbs_signature_algorithm_tlv: Vec<u8>,
    validity_tlv: Vec<u8>,
    subject_tlv: Vec<u8>,
    /// By OID, so they are written in OID order as Chrome's std::map writes them.
    extensions: BTreeMap<Vec<u8>, ExtensionValue>,
    key: Option<SigningKey>,
    cert: Option<Arc<[u8]>>,
}

pub struct CertBuilder {
    issuer: Option<Rc<CertBuilder>>,
    state: RefCell<State>,
}

/// SignatureAlgorithmToDer's AlgorithmIdentifiers for the ECDSA algorithms this builder signs with.
fn signature_algorithm_to_der(signature_algorithm: SignatureAlgorithm) -> Vec<u8> {
    match signature_algorithm {
        SignatureAlgorithm::EcdsaSha1 => {
            vec![
                0x30, 0x09, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x01,
            ]
        }
        SignatureAlgorithm::EcdsaSha256 => vec![
            0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02,
        ],
        other => panic!("this builder signs with ECDSA keys, not {other:?}"),
    }
}

fn der(f: impl FnOnce(&mut Cbb) -> CbbResult) -> Vec<u8> {
    let mut cbb = Cbb::new();
    f(&mut cbb).expect("test DER fits");
    cbb.into_bytes()
}

/// CBBAddTime: UTCTime for the years it holds (RFC 5280 §4.1.2.5), GeneralizedTime otherwise.
fn add_time(cbb: &mut Cbb, time: Time) -> CbbResult {
    let generalized = encode_time_as_generalized_time(time).ok_or(CbbError)?;
    if generalized.in_utc_time_range() {
        let bytes = encode_utc_time(&generalized).ok_or(CbbError)?;
        cbb.add_asn1(CBS_ASN1_UTCTIME, |c| c.add_bytes(&bytes))
    } else {
        let bytes = encode_generalized_time(&generalized).ok_or(CbbError)?;
        cbb.add_asn1(CBS_ASN1_GENERALIZEDTIME, |c| c.add_bytes(&bytes))
    }
}

impl CertBuilder {
    /// CertBuilder(nullptr, issuer): a fresh SKI, and an AKI naming the issuer's.
    pub fn new(issuer: Option<Rc<CertBuilder>>) -> Rc<Self> {
        let builder = Rc::new(Self {
            issuer,
            state: RefCell::new(State {
                serial_number: 0,
                signature_algorithm: None,
                outer_signature_algorithm_tlv: Vec::new(),
                tbs_signature_algorithm_tlv: Vec::new(),
                validity_tlv: Vec::new(),
                subject_tlv: Vec::new(),
                extensions: BTreeMap::new(),
                key: None,
                cert: None,
            }),
        });
        builder.set_subject_key_identifier(&draw(20));
        let issuer_ski = match &builder.issuer {
            Some(issuer) => issuer.get_subject_key_identifier(),
            None => builder.get_subject_key_identifier(),
        };
        builder.set_authority_key_identifier(&issuer_ski);
        builder
    }

    /// CertBuilder(orig_cert, issuer): InitFromCert's copy of `orig_cert`'s signature algorithm, validity and
    /// extensions, then a fresh SKI and an AKI naming the issuer's; the subject, serial and key are not kept.
    pub fn from_cert(orig_cert: &[u8], issuer: Option<Rc<CertBuilder>>) -> Rc<Self> {
        let builder = Self::new(issuer);
        let fields =
            parse_certificate(orig_cert, &mut CertErrors::new()).expect("a test certificate");
        let tbs = parse_tbs_certificate(
            fields.tbs_certificate_tlv,
            &crate::cert::x509_util::default_parse_certificate_options(),
            &mut CertErrors::new(),
        )
        .expect("a test certificate");
        {
            let mut state = builder.state.borrow_mut();
            state.signature_algorithm = Some(
                parse_signature_algorithm(tbs.signature_algorithm_tlv).expect("a known algorithm"),
            );
            state.validity_tlv = tbs.validity_tlv.to_vec();
            state.extensions.clear();
            for ext in parse_extensions(tbs.extensions_tlv.unwrap_or_default())
                .expect("test extensions parse")
                .values()
            {
                state.extensions.insert(
                    ext.oid.to_vec(),
                    ExtensionValue {
                        critical: ext.critical,
                        value: ext.value.to_vec(),
                    },
                );
            }
        }
        builder.set_subject_key_identifier(&draw(20));
        let issuer_ski = match &builder.issuer {
            Some(issuer) => issuer.get_subject_key_identifier(),
            None => builder.get_subject_key_identifier(),
        };
        builder.set_authority_key_identifier(&issuer_ski);
        builder
    }

    /// CreateSimpleChain: `chain_length` certificates, leaf first, valid from `now` - 7 days to `now` + 7
    /// days, the leaf a server certificate for SIMPLE_CHAIN_HOSTNAME.
    pub fn create_simple_chain(chain_length: usize, now: Time) -> Vec<Rc<CertBuilder>> {
        let not_before = now - TimeDelta::from_days(7);
        let not_after = now + TimeDelta::from_days(7);
        let mut chain = Vec::new();
        let mut parent: Option<Rc<CertBuilder>> = None;
        for remaining in (1..=chain_length).rev() {
            let builder = CertBuilder::new(parent.clone());
            builder.set_validity(not_before, not_after);
            if remaining > 1 {
                builder.set_basic_constraints(true, -1);
                builder.set_key_usages(&[KEY_USAGE_BIT_KEY_CERT_SIGN, KEY_USAGE_BIT_CRL_SIGN]);
            } else {
                builder.set_basic_constraints(false, -1);
                builder.set_key_usages(&[KEY_USAGE_BIT_DIGITAL_SIGNATURE]);
                builder.set_extended_key_usages(&[SERVER_AUTH]);
                builder.set_subject_alt_name(SIMPLE_CHAIN_HOSTNAME);
            }
            parent = Some(builder.clone());
            chain.push(builder);
        }
        chain.reverse();
        chain
    }

    /// CreateSimpleChain3: leaf, intermediate and root.
    pub fn create_simple_chain3(now: Time) -> (Rc<Self>, Rc<Self>, Rc<Self>) {
        let c = Self::create_simple_chain(3, now);
        (c[0].clone(), c[1].clone(), c[2].clone())
    }

    /// CreateSimpleChain2: leaf and root.
    pub fn create_simple_chain2(now: Time) -> (Rc<Self>, Rc<Self>) {
        let c = Self::create_simple_chain(2, now);
        (c[0].clone(), c[1].clone())
    }

    fn invalidate(&self) {
        self.state.borrow_mut().cert = None;
    }

    pub fn set_extension(&self, oid: &[u8], value: Vec<u8>, critical: bool) {
        self.state
            .borrow_mut()
            .extensions
            .insert(oid.to_vec(), ExtensionValue { critical, value });
        self.invalidate();
    }

    pub fn erase_extension(&self, oid: &[u8]) {
        self.state.borrow_mut().extensions.remove(oid);
        self.invalidate();
    }

    /// SetBasicConstraints: critical; a negative `path_len` omits pathLenConstraint.
    pub fn set_basic_constraints(&self, is_ca: bool, path_len: i32) {
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |bc| {
                if is_ca {
                    bc.add_asn1(CBS_ASN1_BOOLEAN, |b| b.add_u8(0xff))?;
                }
                if path_len >= 0 {
                    bc.add_asn1_uint64(path_len as u64);
                }
                Ok(())
            })
        });
        self.set_extension(BASIC_CONSTRAINTS_OID, value, true);
    }

    /// SetNameConstraintsDnsNames: critical; both lists empty erases the extension.
    pub fn set_name_constraints_dns_names(&self, permitted: &[&str], excluded: &[&str]) {
        if permitted.is_empty() && excluded.is_empty() {
            self.erase_extension(NAME_CONSTRAINTS_OID);
            return;
        }
        // Chrome tags both subtree lists [0], as AddNameConstraintsSubTrees writes them.
        let subtrees = |c: &mut Cbb, names: &[&str]| {
            c.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED, |s| {
                for name in names {
                    s.add_asn1(CBS_ASN1_SEQUENCE, |st| {
                        st.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 2, |g| {
                            g.add_bytes(name.as_bytes())
                        })
                    })?;
                }
                Ok(())
            })
        };
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |nc| {
                if !permitted.is_empty() {
                    subtrees(nc, permitted)?;
                }
                if !excluded.is_empty() {
                    subtrees(nc, excluded)?;
                }
                Ok(())
            })
        });
        self.set_extension(NAME_CONSTRAINTS_OID, value, true);
    }

    pub fn set_subject_tlv(&self, subject_tlv: &[u8]) {
        self.state.borrow_mut().subject_tlv = subject_tlv.to_vec();
        self.invalidate();
    }

    /// SetSubjectCommonName: a Name of one UTF8String CN.
    pub fn set_subject_common_name(&self, common_name: &str) {
        self.set_subject_tlv(&build_name_with_common_name_of_type(
            common_name,
            CBS_ASN1_UTF8STRING,
        ));
    }

    pub fn set_subject_alt_name(&self, dns_name: &str) {
        self.set_subject_alt_names(&[dns_name], &[]);
    }

    /// SetSubjectAltNames: dNSNames then iPAddresses (each 4 or 16 bytes).
    pub fn set_subject_alt_names(&self, dns_names: &[&str], ip_addresses: &[&[u8]]) {
        assert!(!dns_names.is_empty() || !ip_addresses.is_empty());
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |gn| {
                for name in dns_names {
                    gn.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 2, |g| {
                        g.add_bytes(name.as_bytes())
                    })?;
                }
                for addr in ip_addresses {
                    gn.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 7, |g| g.add_bytes(addr))?;
                }
                Ok(())
            })
        });
        self.set_extension(SUBJECT_ALT_NAME_OID, value, false);
    }

    /// SetKeyUsages: critical, the BIT STRING's unused bits counted after the last set bit.
    pub fn set_key_usages(&self, usages: &[usize]) {
        assert!(!usages.is_empty());
        let mut bytes: Vec<u8> = Vec::new();
        let mut number_of_unused_bits = 0u8;
        for &bit_index in usages {
            let byte_index = bit_index / 8;
            if byte_index + 1 > bytes.len() {
                bytes.resize(byte_index + 1, 0);
                number_of_unused_bits = 8;
            }
            let bit_index_in_byte = (7 - (bit_index - byte_index * 8)) as u8;
            if byte_index + 1 == bytes.len() && bit_index_in_byte < number_of_unused_bits {
                number_of_unused_bits = bit_index_in_byte;
            }
            bytes[byte_index] |= 1 << bit_index_in_byte;
        }
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_BITSTRING, |b| {
                b.add_u8(number_of_unused_bits);
                b.add_bytes(&bytes);
            })
        });
        self.set_extension(KEY_USAGE_OID, value, true);
    }

    pub fn set_extended_key_usages(&self, purpose_oids: &[&[u8]]) {
        assert!(!purpose_oids.is_empty());
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |eku| {
                for oid in purpose_oids {
                    eku.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(oid))?;
                }
                Ok(())
            })
        });
        self.set_extension(EXT_KEY_USAGE_OID, value, false);
    }

    /// SetCertificatePolicies: policies in dotted decimal, without qualifiers; none erases the extension.
    pub fn set_certificate_policies(&self, policy_oids: &[&str]) {
        if policy_oids.is_empty() {
            self.erase_extension(CERTIFICATE_POLICIES_OID);
            return;
        }
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |cp| {
                for oid in policy_oids {
                    cp.add_asn1(CBS_ASN1_SEQUENCE, |pi| {
                        pi.add_asn1(CBS_ASN1_OBJECT, |o| {
                            if o.add_asn1_oid_from_text(oid.as_bytes()) {
                                Ok(())
                            } else {
                                Err(CbbError)
                            }
                        })
                    })?;
                }
                Ok(())
            })
        });
        self.set_extension(CERTIFICATE_POLICIES_OID, value, false);
    }

    pub fn set_validity(&self, not_before: Time, not_after: Time) {
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |v| {
                add_time(v, not_before)?;
                add_time(v, not_after)
            })
        });
        self.state.borrow_mut().validity_tlv = value;
        self.invalidate();
    }

    /// SetSubjectKeyIdentifier: non-critical, as RFC 5280 requires.
    pub fn set_subject_key_identifier(&self, ski: &[u8]) {
        assert!(!ski.is_empty());
        let value = der(|c| c.add_asn1(CBS_ASN1_OCTETSTRING, |o| o.add_bytes(ski)));
        self.set_extension(SUBJECT_KEY_IDENTIFIER_OID, value, false);
    }

    /// SetAuthorityKeyIdentifier: a keyIdentifier only; empty erases the extension.
    pub fn set_authority_key_identifier(&self, aki: &[u8]) {
        if aki.is_empty() {
            self.erase_extension(AUTHORITY_KEY_IDENTIFIER_OID);
            return;
        }
        let value = der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |a| {
                a.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC, |k| k.add_bytes(aki))
            })
        });
        self.set_extension(AUTHORITY_KEY_IDENTIFIER_OID, value, false);
    }

    /// SetSignatureAlgorithm: the algorithm the issuer signs with, and both AlgorithmIdentifiers it writes.
    pub fn set_signature_algorithm(&self, signature_algorithm: SignatureAlgorithm) {
        self.state.borrow_mut().signature_algorithm = Some(signature_algorithm);
        self.invalidate();
    }

    /// SetSignatureAlgorithmTLV: both the outer and the TBSCertificate's AlgorithmIdentifier.
    pub fn set_signature_algorithm_tlv(&self, tlv: &[u8]) {
        self.set_outer_signature_algorithm_tlv(tlv);
        self.set_tbs_signature_algorithm_tlv(tlv);
    }

    pub fn set_outer_signature_algorithm_tlv(&self, tlv: &[u8]) {
        self.state.borrow_mut().outer_signature_algorithm_tlv = tlv.to_vec();
        self.invalidate();
    }

    pub fn set_tbs_signature_algorithm_tlv(&self, tlv: &[u8]) {
        self.state.borrow_mut().tbs_signature_algorithm_tlv = tlv.to_vec();
        self.invalidate();
    }

    pub fn set_key(&self, key: SigningKey) {
        self.state.borrow_mut().key = Some(key);
        self.invalidate();
    }

    /// GetSubject: a CN of 12 drawn bytes in hex when none was set.
    pub fn get_subject(&self) -> Vec<u8> {
        if self.state.borrow().subject_tlv.is_empty() {
            self.set_subject_common_name(&hex(&draw(12)));
        }
        self.state.borrow().subject_tlv.clone()
    }

    pub fn get_serial_number(&self) -> u64 {
        let mut state = self.state.borrow_mut();
        if state.serial_number == 0 {
            state.serial_number = u64::from_be_bytes(draw(8).try_into().expect("eight bytes"));
        }
        state.serial_number
    }

    /// GetSubjectKeyIdentifier: the SKI extension's key identifier, empty without one.
    pub fn get_subject_key_identifier(&self) -> Vec<u8> {
        let state = self.state.borrow();
        state
            .extensions
            .get(SUBJECT_KEY_IDENTIFIER_OID)
            .and_then(|ext| parse_subject_key_identifier(&ext.value))
            .map(<[u8]>::to_vec)
            .unwrap_or_default()
    }

    /// GetKey: a P-256 key, drawn on first use.
    pub fn get_key(&self) -> SigningKey {
        if self.state.borrow().key.is_none() {
            let key = loop {
                if let Ok(key) = SigningKey::from_slice(&draw(32)) {
                    break key;
                }
            };
            self.state.borrow_mut().key = Some(key);
        }
        self.state.borrow().key.clone().expect("set above")
    }

    fn issuer_or_self(&self) -> &CertBuilder {
        self.issuer.as_deref().unwrap_or(self)
    }

    /// The SubjectPublicKeyInfo of this builder's key (EVP_marshal_public_key).
    pub fn spki(&self) -> Vec<u8> {
        let point = self.get_key().verifying_key().to_sec1_point(false);
        der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |spki| {
                spki.add_asn1(CBS_ASN1_SEQUENCE, |alg| {
                    // id-ecPublicKey and prime256v1.
                    alg.add_asn1(CBS_ASN1_OBJECT, |o| {
                        o.add_bytes(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01])
                    })?;
                    alg.add_asn1(CBS_ASN1_OBJECT, |o| {
                        o.add_bytes(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07])
                    })
                })?;
                spki.add_asn1(CBS_ASN1_BITSTRING, |b| {
                    b.add_u8(0);
                    b.add_bytes(point.as_bytes());
                })
            })
        })
    }

    fn build_tbs_certificate(&self, signature_algorithm_tlv: &[u8]) -> Vec<u8> {
        let serial = self.get_serial_number();
        let issuer = self.issuer_or_self().get_subject();
        let subject = self.get_subject();
        let spki = self.spki();
        let state = self.state.borrow();
        der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |tbs| {
                tbs.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED, |v| {
                    v.add_asn1_uint64(2);
                })?;
                tbs.add_asn1_uint64(serial);
                tbs.add_bytes(signature_algorithm_tlv);
                tbs.add_bytes(&issuer);
                tbs.add_bytes(&state.validity_tlv);
                tbs.add_bytes(&subject);
                tbs.add_bytes(&spki);
                if !state.extensions.is_empty() {
                    tbs.add_asn1(
                        CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 3,
                        |ctx| {
                            ctx.add_asn1(CBS_ASN1_SEQUENCE, |exts| {
                                for (oid, ext) in &state.extensions {
                                    exts.add_asn1(CBS_ASN1_SEQUENCE, |e| {
                                        e.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(oid))?;
                                        if ext.critical {
                                            e.add_asn1(CBS_ASN1_BOOLEAN, |b| b.add_u8(0xff))?;
                                        }
                                        e.add_asn1(CBS_ASN1_OCTETSTRING, |o| {
                                            o.add_bytes(&ext.value)
                                        })
                                    })?;
                                }
                                Ok(())
                            })
                        },
                    )?;
                }
                Ok(())
            })
        })
    }

    /// GenerateCertificate: the TBSCertificate signed with the issuer's key.
    fn generate_certificate(&self) -> Arc<[u8]> {
        use p256::ecdsa::signature::Signer;
        let (signature_algorithm, outer, tbs_alg) = {
            let state = self.state.borrow();
            (
                state
                    .signature_algorithm
                    .unwrap_or(SignatureAlgorithm::EcdsaSha256),
                state.outer_signature_algorithm_tlv.clone(),
                state.tbs_signature_algorithm_tlv.clone(),
            )
        };
        let default_tlv = signature_algorithm_to_der(signature_algorithm);
        let outer = if outer.is_empty() {
            default_tlv.clone()
        } else {
            outer
        };
        let tbs_alg = if tbs_alg.is_empty() {
            default_tlv
        } else {
            tbs_alg
        };
        let tbs_cert = self.build_tbs_certificate(&tbs_alg);
        let key = self.issuer_or_self().get_key();
        let signature: Vec<u8> = match signature_algorithm {
            SignatureAlgorithm::EcdsaSha256 => {
                let sig: p256::ecdsa::Signature = key.sign(&tbs_cert);
                sig.to_der().as_bytes().to_vec()
            }
            SignatureAlgorithm::EcdsaSha1 => {
                use p256::ecdsa::signature::hazmat::PrehashSigner;
                let digest = <sha1::Sha1 as sha1::Digest>::digest(&tbs_cert);
                let sig: p256::ecdsa::Signature =
                    key.sign_prehash(&digest).expect("a SHA-1 prehash signs");
                sig.to_der().as_bytes().to_vec()
            }
            other => panic!("this builder signs with ECDSA keys, not {other:?}"),
        };
        der(|c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |cert| {
                cert.add_bytes(&tbs_cert);
                cert.add_bytes(&outer);
                cert.add_asn1(CBS_ASN1_BITSTRING, |b| {
                    b.add_u8(0);
                    b.add_bytes(&signature);
                })
            })
        })
        .into()
    }

    /// GetCertBuffer: the certificate, built on first use after any change.
    pub fn get_cert_buffer(&self) -> Arc<[u8]> {
        if let Some(cert) = &self.state.borrow().cert {
            return cert.clone();
        }
        let cert = self.generate_certificate();
        self.state.borrow_mut().cert = Some(cert.clone());
        cert
    }

    pub fn get_x509_certificate(&self) -> Arc<X509Certificate> {
        X509Certificate::create_from_buffer(self.get_cert_buffer(), Vec::new())
            .expect("a built certificate parses")
    }

    /// GetX509CertificateChain: this certificate with its issuers up to, not including, the self-signed root.
    pub fn get_x509_certificate_chain(&self) -> Arc<X509Certificate> {
        let mut intermediates = Vec::new();
        let mut cert = self.issuer.clone();
        while let Some(c) = cert {
            if c.issuer.is_none() {
                break;
            }
            intermediates.push(c.get_cert_buffer());
            cert = c.issuer.clone();
        }
        X509Certificate::create_from_buffer(self.get_cert_buffer(), intermediates)
            .expect("a built certificate parses")
    }
}

impl CertBuilder {
    /// GetX509CertificateFullChain: this certificate with every issuer, the self-signed root included.
    pub fn get_x509_certificate_full_chain(&self) -> Arc<X509Certificate> {
        let mut intermediates = Vec::new();
        let mut cert = self.issuer.clone();
        while let Some(c) = cert {
            intermediates.push(c.get_cert_buffer());
            cert = c.issuer.clone();
        }
        X509Certificate::create_from_buffer(self.get_cert_buffer(), intermediates)
            .expect("a built certificate parses")
    }
}

/// BuildNameWithCommonNameOfType: a Name of one CN attribute with `tag`.
pub fn build_name_with_common_name_of_type(common_name: &str, tag: Asn1Tag) -> Vec<u8> {
    der(|c| {
        c.add_asn1(CBS_ASN1_SEQUENCE, |rdns| {
            rdns.add_asn1(CBS_ASN1_SET, |rdn| {
                rdn.add_asn1(CBS_ASN1_SEQUENCE, |attr| {
                    attr.add_asn1(CBS_ASN1_OBJECT, |t| t.add_bytes(&[0x55, 0x04, 0x03]))?;
                    attr.add_asn1(tag, |v| v.add_bytes(common_name.as_bytes()))
                })
            })
        })
    })
}
