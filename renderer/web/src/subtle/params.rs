//! Web Cryptography API §18.4 Algorithm Normalization: what a script names as an algorithm, read as Chrome 159 reads it: the name first, and
//! then the members that the operation has for that algorithm, in its order.

use super::curves::Curve;
use super::hash_named;
use super::work::copied;
use crate::member::web;
use crate::{encoding, exception, platform};
use renderer_heap::{Cells, List, Mem, Value};
use renderer_idl::Home;
use renderer_js::convert::Unary;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::text;

/// §18.4.2 The operations.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Operation {
    Encrypt = 0,
    Decrypt,
    Sign,
    Verify,
    Digest,
    GenerateKey,
    ImportKey,
    ExportKey,
    DeriveBits,
    /// "Get key length", for the algorithm of a key that is derived.
    KeyLength,
    WrapKey,
    UnwrapKey,
}
use Operation::*;

const OPERATIONS: [(Operation, &str); 12] = [
    (Encrypt, "encrypt"),
    (Decrypt, "decrypt"),
    (Sign, "sign"),
    (Verify, "verify"),
    (Digest, "digest"),
    (GenerateKey, "generateKey"),
    (ImportKey, "importKey"),
    (ExportKey, "exportKey"),
    (DeriveBits, "deriveBits"),
    (KeyLength, "get key length"),
    (WrapKey, "wrapKey"),
    (UnwrapKey, "unwrapKey"),
];

impl Operation {
    pub fn name(self) -> &'static str {
        OPERATIONS[self as usize].1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Algorithm {
    AesCbc = 0,
    AesCtr,
    AesGcm,
    AesKw,
    Hmac,
    Pbkdf2,
    Hkdf,
    Ecdsa,
    Ecdh,
    X25519,
    Ed25519,
    RsaPkcs1,
    RsaPss,
    RsaOaep,
}
use Algorithm::*;

/// Those that are built, by their names.
const BUILT: [(Algorithm, &str); 14] = [
    (AesCbc, "AES-CBC"),
    (AesCtr, "AES-CTR"),
    (AesGcm, "AES-GCM"),
    (AesKw, "AES-KW"),
    (Hmac, "HMAC"),
    (Pbkdf2, "PBKDF2"),
    (Hkdf, "HKDF"),
    (Ecdsa, "ECDSA"),
    (Ecdh, "ECDH"),
    (X25519, "X25519"),
    (Ed25519, "Ed25519"),
    (RsaPkcs1, "RSASSA-PKCS1-v1_5"),
    (RsaPss, "RSA-PSS"),
    (RsaOaep, "RSA-OAEP"),
];

/// The others that Chrome 159 knows, with what each does.
const OTHERS: [(&str, &[Operation]); 6] = [
    ("ML-KEM-768", &[GenerateKey, ImportKey, ExportKey]),
    ("ML-KEM-1024", &[GenerateKey, ImportKey, ExportKey]),
    (
        "ML-DSA-44",
        &[Sign, Verify, GenerateKey, ImportKey, ExportKey],
    ),
    (
        "ML-DSA-65",
        &[Sign, Verify, GenerateKey, ImportKey, ExportKey],
    ),
    (
        "ML-DSA-87",
        &[Sign, Verify, GenerateKey, ImportKey, ExportKey],
    ),
    (
        "ChaCha20-Poly1305",
        &[
            Encrypt,
            Decrypt,
            WrapKey,
            UnwrapKey,
            GenerateKey,
            ImportKey,
            ExportKey,
            KeyLength,
        ],
    ),
];

impl Algorithm {
    pub const COUNT: usize = BUILT.len();

    pub fn name(self) -> &'static str {
        BUILT[self as usize].1
    }

    /// Whether its keys are secrets that others are derived from, and nothing else is done with them.
    pub fn derives(self) -> bool {
        matches!(self, Pbkdf2 | Hkdf)
    }

    /// Whether its keys are those of `rsa`.
    pub fn is_rsa(self) -> bool {
        matches!(self, RsaPkcs1 | RsaPss | RsaOaep)
    }

    /// Whether they are on a curve.
    pub fn is_on_curve(self) -> bool {
        matches!(self, Ecdsa | Ecdh | X25519 | Ed25519)
    }

    pub fn numbered(number: Value) -> Algorithm {
        BUILT[number.as_int().expect("one of them") as usize].0
    }
}

/// What a member is read as.
#[derive(Clone, Copy)]
enum Kind {
    /// The bytes of a buffer or a view.
    Bytes,
    /// The place of a hash in `HASHES`.
    Hash,
    /// The number of a NamedCurve.
    Curve,
    /// A CryptoKey.
    Key,
    /// A BigInteger, as its bytes.
    Exponent,
    /// "[EnforceRange]" up to this.
    Number(f64),
}

/// A member, and whether it has to be there.
type Field = (&'static str, Kind, bool);

const OCTET: Kind = Kind::Number(255.0);
const SHORT: Kind = Kind::Number(65535.0);
const LONG: Kind = Kind::Number(4294967295.0);

/// The dictionary of an algorithm for an operation, or none where it does not do that.
fn fields(of: Algorithm, operation: Operation) -> Option<(&'static str, &'static [Field])> {
    const NONE: (&str, &[Field]) = ("", &[]);
    Some(match (of, operation) {
        (AesCbc, Encrypt | Decrypt | WrapKey | UnwrapKey) => {
            ("AesCbcParams", &[("iv", Kind::Bytes, true)])
        }
        (AesCtr, Encrypt | Decrypt | WrapKey | UnwrapKey) => (
            "AesCtrParams",
            &[("counter", Kind::Bytes, true), ("length", OCTET, true)],
        ),
        (AesGcm, Encrypt | Decrypt | WrapKey | UnwrapKey) => (
            "AeadParams",
            &[
                ("iv", Kind::Bytes, true),
                ("additionalData", Kind::Bytes, false),
                ("tagLength", OCTET, false),
            ],
        ),
        (AesKw, WrapKey | UnwrapKey) => NONE,
        (AesCbc | AesCtr | AesGcm | AesKw, GenerateKey) => {
            ("AesKeyGenParams", &[("length", SHORT, true)])
        }
        (AesCbc | AesCtr | AesGcm | AesKw, KeyLength) => {
            ("AesDerivedKeyParams", &[("length", SHORT, true)])
        }
        (AesCbc | AesCtr | AesGcm | AesKw, ImportKey | ExportKey) => NONE,
        (Hmac, Sign | Verify | ExportKey) => NONE,
        (Hmac, GenerateKey) => (
            "HmacKeyGenParams",
            &[("hash", Kind::Hash, true), ("length", LONG, false)],
        ),
        (Hmac, ImportKey | KeyLength) => (
            "HmacImportParams",
            &[("hash", Kind::Hash, true), ("length", LONG, false)],
        ),
        (Pbkdf2 | Hkdf, ImportKey | KeyLength) => NONE,
        (Ecdsa | Ecdh, GenerateKey) => ("EcKeyGenParams", &[("namedCurve", Kind::Curve, true)]),
        (Ecdsa | Ecdh, ImportKey) => ("EcKeyImportParams", &[("namedCurve", Kind::Curve, true)]),
        (X25519 | Ed25519, GenerateKey | ImportKey) | (Ed25519, Sign | Verify) => NONE,
        (Ecdsa | Ecdh | X25519 | Ed25519, ExportKey) => NONE,
        (RsaPkcs1 | RsaPss | RsaOaep, GenerateKey) => (
            "RsaHashedKeyGenParams",
            &[
                ("modulusLength", LONG, true),
                ("publicExponent", Kind::Exponent, true),
                ("hash", Kind::Hash, true),
            ],
        ),
        (RsaPkcs1 | RsaPss | RsaOaep, ImportKey) => {
            ("RsaHashedImportParams", &[("hash", Kind::Hash, true)])
        }
        (RsaPkcs1 | RsaPss | RsaOaep, ExportKey) | (RsaPkcs1, Sign | Verify) => NONE,
        (RsaPss, Sign | Verify) => ("RsaPssParams", &[("saltLength", LONG, true)]),
        (RsaOaep, Encrypt | Decrypt | WrapKey | UnwrapKey) => {
            ("RsaOaepParams", &[("label", Kind::Bytes, false)])
        }
        (Ecdsa, Sign | Verify) => ("EcdsaParams", &[("hash", Kind::Hash, true)]),
        (Ecdh | X25519, DeriveBits) => ("EcdhKeyDeriveParams", &[("public", Kind::Key, true)]),
        (Pbkdf2, DeriveBits) => (
            "Pbkdf2Params",
            &[
                ("salt", Kind::Bytes, true),
                ("iterations", LONG, true),
                ("hash", Kind::Hash, true),
            ],
        ),
        (Hkdf, DeriveBits) => (
            "HkdfParams",
            &[
                ("hash", Kind::Hash, true),
                ("salt", Kind::Bytes, true),
                ("info", Kind::Bytes, true),
            ],
        ),
        _ => return None,
    })
}

/// Why an operation is none of an algorithm's.
pub fn unsupported(name: &str, operation: Operation) -> String {
    format!("{name}: Unsupported operation: {}", operation.name())
}

/// What `normalize` gave.
#[derive(Clone, Copy)]
pub struct Params(Cells<Value>);

impl Params {
    pub fn of(mem: &Mem, row: Value) -> Params {
        Params(*mem.get(Row::at(row)).cells)
    }

    pub fn algorithm(&self, mem: &Mem) -> Algorithm {
        Algorithm::numbered(self.0.get(mem, 0).expect("the algorithm"))
    }

    /// The member at this place of its dictionary, or a hole.
    pub fn at(&self, mem: &Mem, place: u32) -> Value {
        self.0.get(mem, 1 + place).expect("each member has a place")
    }

    /// The place of the hash of a key that is imported or generated, or a hole where it has none.
    pub fn hash_place(&self, mem: &Mem) -> Value {
        match self.algorithm(mem) {
            Hmac => self.at(mem, 0),
            of if of.is_rsa() => self.0.iter(mem).last().expect("the algorithm"),
            _ => Value::HOLE,
        }
    }

    pub fn hash(&self, mem: &Mem) -> Option<usize> {
        self.hash_place(mem).as_int().map(|place| place as usize)
    }

    /// The curve of a key of two parts, as it is imported or generated.
    pub fn curve(&self, mem: &Mem) -> Option<Curve> {
        match self.algorithm(mem) {
            X25519 => Some(Curve::X25519),
            Ed25519 => Some(Curve::Ed25519),
            Ecdsa | Ecdh => self.at(mem, 0).as_int().map(Curve::numbered),
            _ => None,
        }
    }

    pub fn number(&self, mem: &Mem, place: u32) -> Option<f64> {
        self.at(mem, place).as_number()
    }
}

/// The machine: `A` is an AlgorithmIdentifier, `B` the operation, and `C` the context of the member whose error it is. It gives a `Row`: the
/// algorithm's number and the members, or for a digest the hash's place.
///
/// Residual. Not covered: the algorithms of `OTHERS`, of which a page is told that they are not supported. The next diff builds:
/// ChaCha20-Poly1305, then ML-KEM and ML-DSA. Absence shows as: a page that agrees on a key against quantum computers goes on without.
pub fn normalize(s: &mut Step<'_, '_>) -> Next {
    const NAME: usize = OWN;
    const FOUND: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    /// Which member is read.
    const AT: usize = OWN + 3;
    const READ: i32 = 1;
    const NAMED: i32 = 2;
    const NEXT: i32 = 3;
    const HAS: i32 = 4;
    const GOT: i32 = 5;
    const COUNTED: i32 = 6;
    const HASH: i32 = 7;
    const HASH_NAMED: i32 = 8;
    const CURVE: i32 = 9;
    let store = s.interpreter.store;
    let context = s.at(C).as_int().expect("the member's context");
    let given = s.at(A);
    let operation = OPERATIONS[s.at(B).as_int().expect("an operation") as usize].0;
    let as_text = |s: &mut Step<'_, '_>, cell: usize, into: usize, then: i32| {
        let given = [s.at(cell), Value::int(renderer_idl::TEXT.into()), s.at(C)];
        s.run(web(store).convert, given, into, then)
    };
    match s.stage() {
        0 => match given.as_object() {
            Some(_) => return s.get(given, Key::Name(store.name("name")), NAME, READ),
            None => return s.give(NAME, given, NAMED),
        },
        READ => {
            if s.at(NAME) == Value::UNDEFINED {
                let why = "Algorithm: name: Missing or not a string";
                return s.type_error(&web(store).refusal(context, why));
            }
            return as_text(s, NAME, NAME, NAMED);
        }
        NAMED => {
            let name = text::whole(store, s.mem, s.at(NAME)).to_string();
            let hash = hash_named(&name);
            if let (Digest, Some((_, place))) = (operation, hash) {
                return Next::Return(Value::int(place as i32));
            }
            let is_it = |of: &str| of.eq_ignore_ascii_case(&name);
            let built = BUILT.iter().find(|of| is_it(of.1));
            let Some((of, _)) = built.filter(|of| fields(of.0, operation).is_some()) else {
                let other = OTHERS.iter().find(|of| is_it(of.0));
                let does = other.is_some_and(|of| of.1.contains(&operation));
                if does {
                    crate::boxes::missed(
                        s.interpreter,
                        "crypto.subtle with ChaCha20-Poly1305, ML-KEM or ML-DSA",
                    );
                }
                let known = built
                    .map(|of| of.1)
                    .or(other.map(|of| of.0))
                    .or(hash.map(|of| of.0));
                let why = known.map(|name| unsupported(name, operation));
                let why = why.unwrap_or("Algorithm: Unrecognized name".to_owned());
                return exception::next_of(s, context, "NotSupportedError", &why);
            };
            let found = List::default().extend(s.mem, [Value::int(*of as i32)]);
            let found = Row::value(Row::of(s.mem, found));
            s.set(FOUND, found);
            s.set(AT, Value::int(0));
            return s.to(NEXT);
        }
        _ => {}
    }
    let found = s.row(FOUND);
    let of = Params::of(s.mem, s.at(FOUND)).algorithm(s.mem);
    let (dictionary, all) = fields(of, operation).expect("asked before");
    let at = s.at(AT).as_int().expect("a place") as usize;
    let Some((name, kind, is_required)) = all.get(at) else {
        return Next::Return(s.at(FOUND));
    };
    let wrong = |s: &mut Step<'_, '_>, why: &str| {
        let why = format!("{dictionary}: {name}: {why}");
        s.type_error(&web(store).refusal(context, &why))
    };
    let keep = |s: &mut Step<'_, '_>, value: Value| {
        Row::push(s.mem, found, value);
        s.give(AT, Value::int(at as i32 + 1), NEXT)
    };
    const NO_ARRAY: &str = "Missing or not a Uint8Array";
    const NO_HASH: &str = "Missing or not an AlgorithmIdentifier";
    match s.stage() {
        NEXT => match given.as_object() {
            Some(r) => s.has(r, Key::Name(store.name(name)), NOW, HAS),
            None => s.give(NOW, Value::FALSE, HAS),
        },
        HAS => match (s.at(NOW) == Value::TRUE, kind) {
            (true, _) => s.get(given, Key::Name(store.name(name)), NOW, GOT),
            (false, Kind::Hash) => wrong(s, NO_HASH),
            (false, Kind::Curve) => wrong(s, "Missing or not a string"),
            (false, Kind::Exponent) => wrong(s, NO_ARRAY),
            (false, _) if *is_required => wrong(s, "Missing required property"),
            (false, _) => keep(s, Value::HOLE),
        },
        GOT => match kind {
            Kind::Bytes if encoding::is_bytes(s.mem, s.at(NOW)) => {
                let bytes = copied(s, s.at(NOW));
                keep(s, bytes)
            }
            Kind::Bytes => wrong(s, "Not a BufferSource"),
            Kind::Exponent if encoding::is_array(s.mem, s.at(NOW)) => {
                let bytes = copied(s, s.at(NOW));
                keep(s, bytes)
            }
            Kind::Exponent => wrong(s, NO_ARRAY),
            Kind::Number(_) => s.convert(Unary::Number, NOW, COUNTED),
            Kind::Curve => as_text(s, NOW, NOW, CURVE),
            Kind::Key => {
                let is_one = |r| platform::implements(store, s.mem, r, Home::CryptoKey);
                match s.at(NOW).as_object().is_some_and(is_one) {
                    true => keep(s, s.at(NOW)),
                    false => wrong(s, "Must be a CryptoKey"),
                }
            }
            Kind::Hash => match s.at(NOW).as_object() {
                Some(_) => {
                    let hash = s.at(NOW);
                    s.get(hash, Key::Name(store.name("name")), NOW, HASH)
                }
                None if text::is_text(s.at(NOW)) => s.to(HASH_NAMED),
                None => wrong(s, NO_HASH),
            },
        },
        COUNTED => {
            let Kind::Number(most) = kind else {
                unreachable!("a number is counted")
            };
            let given = s.number(NOW);
            if !given.is_finite() {
                return wrong(s, "Is not a number");
            }
            let given = given.trunc();
            if !(0.0..=*most).contains(&given) {
                return wrong(s, "Outside of numeric range");
            }
            keep(s, Value::number(given + 0.0))
        }
        CURVE => {
            let given = text::whole(store, s.mem, s.at(NOW)).to_string();
            let Some(curve) = Curve::named(&given) else {
                let why = format!("{dictionary}: Unrecognized namedCurve");
                return exception::next_of(s, context, "NotSupportedError", &why);
            };
            keep(s, Value::int(curve as i32))
        }
        HASH => as_text(s, NOW, NOW, HASH_NAMED),
        _ => {
            let hash = text::whole(store, s.mem, s.at(NOW)).to_string();
            let Some((_, place)) = hash_named(&hash) else {
                let why = format!("{dictionary}: {name}: Algorithm: Unrecognized name");
                return exception::next_of(s, context, "NotSupportedError", &why);
            };
            keep(s, Value::int(place as i32))
        }
    }
}
