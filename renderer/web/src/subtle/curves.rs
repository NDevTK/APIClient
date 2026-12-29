//! The keys of two parts of `subtle` on curves: those of ECDSA and ECDH (Web Cryptography API §23 and §24) and of Ed25519 and X25519 (§25 and
//! §26), with the forms that they go in and out as. A public part is its point, uncompressed, and a private one a number.

use crate::subtle::Refused;
use crypto::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OBJECT,
    CBS_ASN1_OCTETSTRING, CBS_ASN1_SEQUENCE, Cbb, CbbBody, Cbs,
};
use crypto::curve25519::curve25519::{x25519, x25519_keypair, x25519_public_from_private};
use crypto::curve25519::ed25519::Ed25519PrivateKey;
use crypto::ec::{self, EcPrivateKey, EcPublicKey, P256, P384, P521};
use crypto::ecdsa::{ecdsa_sign, ecdsa_verify};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Curve {
    P256 = 0,
    P384,
    P521,
    X25519,
    Ed25519,
}

/// What fills bytes that no one is to guess.
type Random<'a> = &'a mut dyn FnMut(&mut [u8]);

/// What is done over a curve of FIPS 186-5.
struct Calls {
    generate: fn(Random<'_>) -> [Vec<u8>; 2],
    public: fn(&[u8]) -> Option<Vec<u8>>,
    point: fn(&[u8]) -> Option<Vec<u8>>,
    agree: fn(&[u8], &[u8]) -> Vec<u8>,
    sign: fn(&[u8], &[u8], Random<'_>) -> Vec<u8>,
    verify: fn(&[u8], &[u8], &[u8]) -> bool,
}

fn private<C: ec::Curve<N>, const N: usize>(of: &[u8]) -> EcPrivateKey<C, N> {
    EcPrivateKey::from_bytes(of).expect("a key was read as one")
}

fn public<C: ec::Curve<N>, const N: usize>(of: &[u8]) -> EcPublicKey<C, N> {
    EcPublicKey::from_bytes(of).expect("a key was read as one")
}

const fn calls<C: ec::Curve<N>, const N: usize>() -> Calls {
    Calls {
        generate: |random| {
            let size = C::BITS.div_ceil(8);
            // EcPrivateKey does not give its number, so the bytes that made it are what is kept.
            let mut last = vec![0; size];
            let key = EcPrivateKey::<C, N>::generate(|bytes| {
                random(bytes);
                last.copy_from_slice(bytes);
            });
            last[0] &= 0xFF >> (8 * size - C::BITS);
            [last, key.public_key().to_bytes(false)]
        },
        public: |of| {
            let key = EcPrivateKey::<C, N>::from_bytes(of)?;
            Some(key.public_key().to_bytes(false))
        },
        point: |of| EcPublicKey::<C, N>::from_bytes(of).map(|key| key.to_bytes(false)),
        agree: |of, peer| private::<C, N>(of).ecdh(&public::<C, N>(peer)),
        sign: |of, digest, random| ecdsa_sign(&private::<C, N>(of), digest, random).concat(),
        verify: |of, digest, signature| {
            let (r, s) = signature.split_at(signature.len() / 2);
            r.len() == s.len() && ecdsa_verify(&public::<C, N>(of), digest, r, s)
        },
    }
}

const CALLS: [Calls; 3] = [calls::<P256, 4>(), calls::<P384, 6>(), calls::<P521, 9>()];

/// The object identifiers of SEC 1 §C.2 and SEC 2 §A.2, and of RFC 8410 §3.
const EC: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01];
const NAMED: [&[u8]; 5] = [
    &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07],
    &[0x2B, 0x81, 0x04, 0x00, 0x22],
    &[0x2B, 0x81, 0x04, 0x00, 0x23],
    &[0x2B, 0x65, 0x6E],
    &[0x2B, 0x65, 0x70],
];

const ALL: [Curve; 5] = [
    Curve::P256,
    Curve::P384,
    Curve::P521,
    Curve::X25519,
    Curve::Ed25519,
];
const PUBLIC_KEY: u32 = CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1;
const PARAMETERS: u32 = CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED;

/// What Chrome answers where BoringSSL does not read a key.
fn unread() -> Refused {
    Refused("DataError", String::new())
}

fn part(of: &[u8]) -> &[u8; 32] {
    of.try_into().expect("a part of a key of curve25519")
}

/// An element that has others.
fn element<B: CbbBody>(into: &mut Cbb, tag: u32, of: impl FnOnce(&mut Cbb) -> B) {
    into.add_asn1(tag, of).expect("a key is short");
}

/// The bytes of a BIT STRING, RFC 5280 §4.1, of whole bytes.
fn bits<'a>(from: &mut Cbs<'a>) -> Option<Cbs<'a>> {
    let mut bits = from.get_asn1(CBS_ASN1_BITSTRING)?;
    (bits.get_u8()? == 0).then_some(bits)
}

impl Curve {
    pub const COUNT: usize = ALL.len();

    pub fn numbered(number: i32) -> Curve {
        ALL[number as usize]
    }

    /// The curve of Web Cryptography API §23.4 NamedCurve that has this name.
    pub fn named(name: &str) -> Option<Curve> {
        let mut named = ALL[..3].iter().copied();
        named.find(|curve| curve.name() == name)
    }

    pub fn name(self) -> &'static str {
        ["P-256", "P-384", "P-521", "X25519", "Ed25519"][self as usize]
    }

    /// How many bytes a private part and each coordinate have.
    pub fn size(self) -> usize {
        [32, 48, 66, 32, 32][self as usize]
    }

    /// The work of one multiple of a point.
    pub fn cost(self) -> u64 {
        [10_000, 40_000, 120_000, 10_000, 10_000][self as usize]
    }

    /// Whether it is one of FIPS 186-5's.
    pub fn is_ec(self) -> bool {
        self.calls().is_some()
    }

    fn calls(self) -> Option<&'static Calls> {
        const { &CALLS }.get(self as usize)
    }

    /// A new private part and its public one.
    pub fn generate(self, random: Random<'_>) -> [Vec<u8>; 2] {
        match self.calls() {
            Some(calls) => (calls.generate)(random),
            None if self == Curve::Ed25519 => {
                let mut seed = [0; 32];
                random(&mut seed);
                let key = Ed25519PrivateKey::from_seed(&seed);
                [seed.to_vec(), key.public().to_vec()]
            }
            None => {
                let (public, private) = x25519_keypair(random);
                [private.to_vec(), public.to_vec()]
            }
        }
    }

    /// The public part of a private one, or none where that is out of the curve's range.
    pub fn public(self, private: &[u8]) -> Option<Vec<u8>> {
        match self.calls() {
            Some(calls) => (calls.public)(private),
            None if self == Curve::Ed25519 => Some(
                Ed25519PrivateKey::from_seed(part(private))
                    .public()
                    .to_vec(),
            ),
            None => Some(x25519_public_from_private(part(private)).to_vec()),
        }
    }

    /// A public part from its bytes, SEC 1 §2.3.4, RFC 7748 §5 or RFC 8032 §5.1.2.
    pub fn point(self, bytes: &[u8]) -> Result<Vec<u8>, Refused> {
        match self.calls() {
            Some(calls) => (calls.point)(bytes).ok_or_else(unread),
            None if bytes.len() == self.size() => Ok(bytes.to_vec()),
            None => {
                let why = format!("{} key data must be 256 bits", self.name());
                Err(Refused("DataError", why))
            }
        }
    }

    /// What two parties have in common, or none for a public part of small order.
    pub fn agree(self, private: &[u8], peer: &[u8]) -> Option<Vec<u8>> {
        match self.calls() {
            Some(calls) => Some((calls.agree)(private, peer)),
            None => x25519(part(private), part(peer)).map(|common| common.to_vec()),
        }
    }

    pub fn sign(self, private: &[u8], digest: &[u8], random: Random<'_>) -> Vec<u8> {
        let calls = self.calls().expect("a curve that a digest is signed on");
        (calls.sign)(private, digest, random)
    }

    pub fn verify(self, public: &[u8], digest: &[u8], signature: &[u8]) -> bool {
        let calls = self.calls().expect("a curve that a digest is signed on");
        (calls.verify)(public, digest, signature)
    }

    /// Its AlgorithmIdentifier, RFC 5480 §2.1.1 or RFC 8410 §3.
    fn identify(self, into: &mut Cbb) {
        element(into, CBS_ASN1_SEQUENCE, |of| {
            if self.is_ec() {
                element(of, CBS_ASN1_OBJECT, |id| id.add_bytes(EC));
            }
            element(of, CBS_ASN1_OBJECT, |id| id.add_bytes(NAMED[self as usize]));
        });
    }

    /// The curve that an AlgorithmIdentifier names.
    fn identified(from: &mut Cbs<'_>) -> Option<Curve> {
        let mut of = from.get_asn1(CBS_ASN1_SEQUENCE)?;
        let mut id = of.get_asn1(CBS_ASN1_OBJECT)?;
        let is_ec = id.data() == EC;
        if is_ec {
            id = of.get_asn1(CBS_ASN1_OBJECT)?;
        }
        let place = NAMED.iter().position(|named| *named == id.data())?;
        let curve = Curve::numbered(place as i32);
        (of.is_empty() && curve.is_ec() == is_ec).then_some(curve)
    }

    /// Whether a key that was read is on this curve.
    fn has(self, found: Curve) -> Result<(), Refused> {
        if found == self {
            return Ok(());
        }
        Err(match found.is_ec() && self.is_ec() {
            true => {
                let why = "The imported EC key specifies a different curve than requested";
                Refused("DataError", why.to_owned())
            }
            false => unread(),
        })
    }

    /// RFC 5280 §4.1: a SubjectPublicKeyInfo.
    pub fn to_spki(self, public: &[u8]) -> Vec<u8> {
        let mut made = Cbb::new();
        element(&mut made, CBS_ASN1_SEQUENCE, |info| {
            self.identify(info);
            element(info, CBS_ASN1_BITSTRING, |bits| {
                bits.add_u8(0);
                bits.add_bytes(public);
            });
        });
        made.into_bytes()
    }

    /// The public part of a SubjectPublicKeyInfo.
    pub fn of_spki(self, bytes: &[u8]) -> Result<Vec<u8>, Refused> {
        let read = || {
            let mut from = Cbs::new(bytes);
            let mut info = from.get_asn1(CBS_ASN1_SEQUENCE)?;
            let found = Curve::identified(&mut info)?;
            let public = found.point(bits(&mut info)?.data()).ok()?;
            (info.is_empty() && from.is_empty()).then_some((found, public))
        };
        let (found, public) = read().ok_or_else(unread)?;
        self.has(found)?;
        Ok(public)
    }

    /// RFC 5208 §5: a PrivateKeyInfo, with an ECPrivateKey (RFC 5915 §3) or a CurvePrivateKey (RFC 8410 §7) in it.
    pub fn to_pkcs8(self, private: &[u8], public: &[u8]) -> Vec<u8> {
        let mut made = Cbb::new();
        element(&mut made, CBS_ASN1_SEQUENCE, |info| {
            info.add_asn1_uint64(0);
            self.identify(info);
            element(info, CBS_ASN1_OCTETSTRING, |key| {
                if !self.is_ec() {
                    return key.add_asn1_octet_string(private);
                }
                key.add_asn1(CBS_ASN1_SEQUENCE, |key| {
                    key.add_asn1_uint64(1);
                    element(key, CBS_ASN1_OCTETSTRING, |of| of.add_bytes(private));
                    element(key, PUBLIC_KEY, |of| {
                        element(of, CBS_ASN1_BITSTRING, |bits| {
                            bits.add_u8(0);
                            bits.add_bytes(public);
                        });
                    });
                })
            });
        });
        made.into_bytes()
    }

    /// The private and the public part of a PrivateKeyInfo, whose attributes are passed over.
    pub fn of_pkcs8(self, bytes: &[u8]) -> Result<[Vec<u8>; 2], Refused> {
        let read = || {
            let mut from = Cbs::new(bytes);
            let mut info = from.get_asn1(CBS_ASN1_SEQUENCE)?;
            if !from.is_empty() || info.get_asn1_uint64()? != 0 {
                return None;
            }
            let found = Curve::identified(&mut info)?;
            let mut key = info.get_asn1(CBS_ASN1_OCTETSTRING)?;
            let parts = match found.is_ec() {
                true => found.of_ec(&mut key)?,
                false => {
                    let private = key.get_asn1(CBS_ASN1_OCTETSTRING)?.data();
                    if private.len() != found.size() {
                        return None;
                    }
                    [private.to_vec(), found.public(private)?]
                }
            };
            key.is_empty().then_some((found, parts))
        };
        let (found, parts) = read().ok_or_else(unread)?;
        self.has(found)?;
        Ok(parts)
    }

    /// EC_KEY_parse_private_key: the parts of an ECPrivateKey, whose number can have any length.
    fn of_ec(self, from: &mut Cbs<'_>) -> Option<[Vec<u8>; 2]> {
        let mut key = from.get_asn1(CBS_ASN1_SEQUENCE)?;
        if key.get_asn1_uint64()? != 1 {
            return None;
        }
        let number = key.get_asn1(CBS_ASN1_OCTETSTRING)?.data();
        let begins = number.iter().position(|byte| *byte != 0)?;
        let number = &number[begins..];
        let mut private = vec![0; self.size().checked_sub(number.len())?];
        private.extend(number);
        let public = self.public(&private)?;
        if let Some(mut named) = key.get_optional_asn1(PARAMETERS)? {
            let is_it = named.get_asn1(CBS_ASN1_OBJECT)?.data() == NAMED[self as usize];
            if !is_it || !named.is_empty() {
                return None;
            }
        }
        if let Some(mut of) = key.get_optional_asn1(PUBLIC_KEY)? {
            let given = self.point(bits(&mut of)?.data()).ok()?;
            if given != public || !of.is_empty() {
                return None;
            }
        }
        key.is_empty().then_some([private, public])
    }
}
