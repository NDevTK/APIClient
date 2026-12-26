//! Web Cryptography API §13 CryptoKey interface and §14 SubtleCrypto interface.
//!
//! Chrome has each result before it returns the promise, so nothing of the page runs between the read of the algorithm and the end. An
//! error of the arguments names the method, and one of the operation does not.
//!
//! Residual. Not covered: a message of which something is unknown, of whose result only the example is known. The next diff builds: a
//! digest and a code that name the message they are of. Absence shows as: a value that a page sends hashed or signed is not said to come
//! from its source.

use crate::given::Given;
use crate::member::{Built, does, next_type_error, steps, web};
use crate::subtle_pairs::Curve;
use crate::subtle_params::{Algorithm, Operation, Params};
use crate::subtle_work::{Held, all_of, buffer_of, copied, held, hold, read, value, write};
use crate::{base64, exception, platform};
use crypto::digest::EvpMd;
use renderer_base::Text;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::property::Key as Property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::PLAIN;
use renderer_js::text;

/// The hashes by their names.
pub const HASHES: [(&str, EvpMd); 4] = [
    ("SHA-1", EvpMd::Sha1),
    ("SHA-256", EvpMd::Sha256),
    ("SHA-384", EvpMd::Sha384),
    ("SHA-512", EvpMd::Sha512),
];

/// The hash that a script means, and its place.
pub fn hash_named(name: &str) -> Option<(&'static str, usize)> {
    let place = HASHES.iter().position(|of| of.0.eq_ignore_ascii_case(name));
    place.map(|place| (HASHES[place].0, place))
}

/// §13.2 KeyUsage, in Chrome's order of `usages`, a bit each.
const USAGES: [&str; 8] = [
    "encrypt",
    "decrypt",
    "sign",
    "verify",
    "deriveKey",
    "deriveBits",
    "wrapKey",
    "unwrapKey",
];
const ENCRYPT: i32 = 1;
const DECRYPT: i32 = 2;
const SIGN: i32 = 4;
const VERIFY: i32 = 8;
const DERIVE_KEY: i32 = 16;
const DERIVE_BITS: i32 = 32;
const WRAP: i32 = 64;
const UNWRAP: i32 = 128;
/// Any other that the enumeration has, which no key here can have.
const OTHER: i32 = 256;

/// Why an operation ends: the error's name and its message.
pub struct Refused(pub &'static str, pub String);

fn refused<T>(name: &'static str, why: &str) -> Result<T, Refused> {
    Err(Refused(name, why.to_owned()))
}

/// An error of an operation, whose message does not name the method.
pub fn fails(s: &mut Step<'_, '_>, name: &str, why: &str) -> Next {
    if name == "TypeError" {
        return s.type_error(why);
    }
    Next::Throw(Value::object(exception::object(
        s.interpreter,
        s.mem,
        name,
        why,
    )))
}

fn ends(s: &mut Step<'_, '_>, why: Refused) -> Next {
    fails(s, why.0, &why.1)
}

/// §13.1 KeyType: whether a key is all there is, or which of two parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
enum Part {
    Secret = 0,
    Public,
    Private,
}

const PARTS: [(Part, &str); 3] = [
    (Part::Secret, "secret"),
    (Part::Public, "public"),
    (Part::Private, "private"),
];

/// §13.3 The internal slots of a CryptoKey, in the cells of its `Row`: its algorithm, the place of its hash or the number of its curve or
/// a hole, its bytes, its length in bits, its usages, whether it is extractable, its part, and the objects that the getters of
/// `algorithm` and `usages` give. The bytes of a private part have its public one behind them.
#[derive(Clone, Copy)]
struct Key(Ref<Row>);

const SHOWN: u32 = 7;
const LISTED: u32 = 8;

impl Key {
    fn new(
        mem: &mut Mem,
        (of, on, part): (Algorithm, Value, Part),
        (key, bits): (Held, u32),
        usages: i32,
        is_extractable: bool,
    ) -> Key {
        let cells = [
            Value::int(of as i32),
            on,
            value(key),
            Value::int(bits as i32),
            Value::int(usages),
            Value::boolean(is_extractable),
            Value::int(part as i32),
            Value::HOLE,
            Value::HOLE,
        ];
        let cells = List::default().extend(mem, cells);
        Key(Row::of(mem, cells))
    }

    /// That of an object that is converted.
    fn of(mem: &Mem, v: Value) -> Key {
        let r = v.as_object().expect("a CryptoKey");
        Key(Row::at(platform::state(mem, r)))
    }

    fn cell(self, mem: &Mem, i: u32) -> Value {
        let cells = mem.get(self.0).cells;
        cells.get(mem, i).expect("each slot has its cell")
    }

    fn set(self, mem: &mut Mem, i: u32, to: Value) {
        let cells = mem.get(self.0).cells;
        cells.set(mem, i, to);
    }

    fn algorithm(self, mem: &Mem) -> Algorithm {
        Algorithm::numbered(self.cell(mem, 0))
    }

    fn on(self, mem: &Mem) -> Option<i32> {
        self.cell(mem, 1).as_int()
    }

    /// The place of its hash.
    fn hash(self, mem: &Mem) -> Option<usize> {
        let of = self.algorithm(mem);
        let place = self.on(mem).filter(|_| of == Algorithm::Hmac);
        place.map(|place| place as usize)
    }

    /// The curve that it is a part of a key on.
    fn curve(self, mem: &Mem) -> Option<Curve> {
        let of = self.on(mem).filter(|_| self.part(mem) != Part::Secret);
        of.map(Curve::numbered)
    }

    fn part(self, mem: &Mem) -> Part {
        PARTS[self.cell(mem, 6).as_int().expect("its part") as usize].0
    }

    /// The private part, or none, and the public one of a key on a curve.
    fn parts(self, mem: &Mem, curve: Curve) -> [Vec<u8>; 2] {
        let mut all = all_of(mem, held(self.bytes(mem)));
        let private = match self.part(mem) {
            Part::Private => curve.size(),
            _ => 0,
        };
        let public = all.split_off(private);
        [all, public]
    }

    fn bytes(self, mem: &Mem) -> Value {
        self.cell(mem, 2)
    }

    fn bits(self, mem: &Mem) -> i32 {
        self.cell(mem, 3).as_int().expect("a length")
    }

    fn usages(self, mem: &Mem) -> i32 {
        self.cell(mem, 4).as_int().expect("its usages")
    }

    fn is_extractable(self, mem: &Mem) -> bool {
        self.cell(mem, 5) == Value::TRUE
    }

    fn object(self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
        let state = Row::value(self.0);
        Value::object(platform::make(interpreter, mem, Home::CryptoKey, state))
    }

    /// Whether it serves for this, which §14.3 asks of each operation alike.
    fn serves(self, mem: &Mem, of: Algorithm, usage: i32) -> Result<(), Refused> {
        if self.algorithm(mem) != of {
            let why = "key.algorithm does not match that of operation";
            return refused("InvalidAccessError", why);
        }
        if self.usages(mem) & usage == 0 {
            let why = "key.usages does not permit this operation";
            return refused("InvalidAccessError", why);
        }
        Ok(())
    }
}

/// §13.5 Structured serialization of a key: another of the same slots.
pub fn same_key(mem: &mut Mem, state: Value) -> Value {
    let old = Key(Row::at(state));
    let mut cells: Vec<Value> = mem.get(old.0).cells.iter(mem).collect();
    cells[SHOWN as usize..].fill(Value::HOLE);
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn names_of(usages: i32) -> impl Iterator<Item = &'static str> {
    let has = move |i: &usize| usages & 1 << i != 0;
    (0..USAGES.len()).filter(has).map(|i| USAGES[i])
}

/// A plain object of these members.
fn plain(call: &mut Call<'_, '_>, members: &[(&str, Value)]) -> Value {
    let above = call
        .interpreter
        .intrinsic(call.mem, Intrinsic::ObjectPrototype);
    let made = call
        .interpreter
        .object_of(call.mem, Class::Ordinary, above, &[]);
    for (name, value) in members {
        let name = Property::Name(call.store().name(name));
        call.interpreter
            .define_own(call.mem, made, name, *value, PLAIN);
    }
    Value::object(made)
}

fn list(call: &mut Call<'_, '_>, usages: i32) -> Value {
    let store = call.interpreter.store;
    let all = names_of(usages).map(|name| Value::name(store.name(name).0));
    let all = List::default().extend(call.mem, all);
    call.interpreter.array(call.mem, all)
}

fn this(call: &Call<'_, '_>) -> Key {
    Key::of(call.mem, call.this)
}

/// §13.4 CryptoKey interface members.
pub const KEY: &[Built] = &[
    does("type", |call| {
        let name = PARTS[this(call).part(call.mem) as usize].1;
        Ok(Value::name(call.store().name(name).0))
    }),
    does("extractable", |call| {
        Ok(Value::boolean(this(call).is_extractable(call.mem)))
    }),
    does("algorithm", algorithm),
    does("usages", |call| {
        let key = this(call);
        if key.cell(call.mem, LISTED) == Value::HOLE {
            let usages = key.usages(call.mem);
            let made = list(call, usages);
            key.set(call.mem, LISTED, made);
        }
        Ok(key.cell(call.mem, LISTED))
    }),
];

fn algorithm(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let key = this(call);
    if key.cell(call.mem, SHOWN) != Value::HOLE {
        return Ok(key.cell(call.mem, SHOWN));
    }
    let of = key.algorithm(call.mem);
    let name = text::of_str(call.mem, of.name());
    let mut members = vec![("name", name)];
    if let Some(hash) = key.hash(call.mem) {
        let name = text::of_str(call.mem, HASHES[hash].0);
        members.push(("hash", plain(call, &[("name", name)])));
    }
    if let Some(curve) = key.curve(call.mem) {
        if curve != Curve::X25519 {
            members.push(("namedCurve", text::of_str(call.mem, curve.name())));
        }
    } else if !of.derives() {
        members.push(("length", Value::int(key.bits(call.mem))));
    }
    let made = plain(call, &members);
    key.set(call.mem, SHOWN, made);
    Ok(made)
}

/// What an import is given: bytes, or the members of a JsonWebKey.
#[derive(Clone, Copy)]
enum Source {
    Bytes(Held),
    Fields(List<Value>),
}

/// The members of a JsonWebKey that are read, by their places.
const ALG: u32 = 0;
const CRV: u32 = 1;
const D: u32 = 2;
const EXT: u32 = 6;
const K: u32 = 7;
const KEY_OPS: u32 = 8;
const KTY: u32 = 9;
const USE: u32 = 17;
const X: u32 = 18;
const Y: u32 = 19;

/// RFC 7518 §3.1 and §7.1.1: the name of the algorithm in a JWK.
fn name_in_jwk(of: Algorithm, hash: Option<usize>, bytes: u32) -> String {
    let kind = match of {
        Algorithm::Hmac => {
            let name = HASHES[hash.expect("HMAC has a hash")].0;
            return name.replace("SHA-", "HS");
        }
        Algorithm::AesCbc => "CBC",
        Algorithm::AesCtr => "CTR",
        Algorithm::AesGcm => "GCM",
        Algorithm::AesKw => "KW",
        _ => unreachable!("such a key has another form"),
    };
    format!("A{}{kind}", bytes * 8)
}

/// What a page wants to have made: an algorithm with its members, its usages, and whether it is extractable.
#[derive(Clone, Copy)]
struct Wanted {
    of: Params,
    usages: i32,
    is_extractable: bool,
}

const IS_OTHER: &str = "inconsistent with that specified by the Web Crypto call";

/// The text of a member of a JsonWebKey, or none where it has none.
fn said(s: &Step<'_, '_>, fields: List<Value>, i: u32) -> Option<Text> {
    let v = fields.get(s.mem, i).expect("each member of a JsonWebKey");
    (v != Value::HOLE).then(|| text::whole(s.interpreter.store, s.mem, v))
}

/// The bytes of a member that has to be there, RFC 7515 §2 "Base64url Encoding".
fn decoded(
    s: &mut Step<'_, '_>,
    fields: List<Value>,
    (i, name): (u32, &str),
) -> Result<Vec<u8>, Refused> {
    let Some(of) = said(s, fields, i) else {
        let why = format!("The required JWK member \"{name}\" was missing");
        return refused("DataError", &why);
    };
    let (work, bytes) = (of.len(), base64::of_url(of.units()));
    s.work.charge(u64::from(work as u32));
    bytes.ok_or_else(|| {
        let why = format!(
            "The JWK member \"{name}\" could not be base64url decoded or contained padding"
        );
        Refused("DataError", why)
    })
}

/// Whether its `alg`, where it has one, is this.
fn has_alg(s: &Step<'_, '_>, fields: List<Value>, name: &str) -> Result<(), Refused> {
    match said(s, fields, ALG).is_some_and(|alg| alg.to_string() != name) {
        true => refused(
            "DataError",
            &format!("The JWK \"alg\" member was {IS_OTHER}"),
        ),
        false => Ok(()),
    }
}

/// Whether the members of a JsonWebKey, RFC 7517, agree with what is wanted.
fn agrees(
    s: &Step<'_, '_>,
    fields: List<Value>,
    kind: &str,
    wanted: Wanted,
) -> Result<(), Refused> {
    let store = s.interpreter.store;
    let at = |mem: &Mem, i| fields.get(mem, i).expect("each member of a JsonWebKey");
    match said(s, fields, KTY).map(|kty| kty.to_string()) {
        None => return refused("DataError", "The required JWK member \"kty\" was missing"),
        Some(kty) if kty != kind => {
            let why = format!("The JWK \"kty\" member was not \"{kind}\"");
            return refused("DataError", &why);
        }
        Some(_) => {}
    }
    if at(s.mem, EXT) == Value::FALSE && wanted.is_extractable {
        let why = "The \"ext\" member of the JWK dictionary is inconsistent what that specified by the Web Crypto call";
        return refused("DataError", why);
    }
    let superset = "The JWK usage must be a superset of those requested";
    if let Some(of) = said(s, fields, USE) {
        let may = match of.to_string().as_str() {
            "enc" => ENCRYPT | DECRYPT | WRAP | UNWRAP,
            "sig" => SIGN | VERIFY,
            _ => return refused("DataError", "The JWK \"use\" member could not be parsed"),
        };
        if wanted.usages & !may != 0 {
            let why = format!("The JWK \"use\" member was {IS_OTHER}. {superset}");
            return refused("DataError", &why);
        }
    }
    if let Some(all) = at(s.mem, KEY_OPS).as_handle::<{ tag::STATE }, Row>() {
        let mut may = 0;
        for name in s.mem.get(all).cells.iter(s.mem) {
            let name = text::whole(store, s.mem, name).to_string();
            let bit = USAGES.iter().position(|of| *of == name);
            let bit = bit.map_or(0, |i| 1 << i);
            if may & bit != 0 {
                let why = "The \"key_ops\" member of the JWK dictionary contains duplicate usages.";
                return refused("DataError", why);
            }
            may |= bit;
        }
        if wanted.usages & !may != 0 {
            let why = format!("The JWK \"key_ops\" member was {IS_OTHER}. {superset}");
            return refused("DataError", &why);
        }
    }
    Ok(())
}

/// The bytes of a JsonWebKey of a secret.
fn from_jwk(s: &mut Step<'_, '_>, fields: List<Value>, wanted: Wanted) -> Result<Held, Refused> {
    agrees(s, fields, "oct", wanted)?;
    let bytes = decoded(s, fields, (K, "k"))?;
    let of = wanted.of.algorithm(s.mem);
    let hash = wanted.of.hash(s.mem);
    if of != Algorithm::Hmac {
        fits_aes(bytes.len() as u32)?;
    }
    let name = name_in_jwk(of, hash, bytes.len() as u32);
    has_alg(s, fields, &name)?;
    Ok(hold(s.mem, &bytes))
}

/// The kind of key and the algorithm in a JWK for a curve: RFC 7518 §3.1 and §6.2, and RFC 8037 §2.
fn pair_in_jwk(of: Algorithm, curve: Curve) -> (&'static str, Option<&'static str>) {
    let alg = match curve {
        Curve::P256 => "ES256",
        Curve::P384 => "ES384",
        Curve::P521 => "ES512",
        Curve::X25519 => return ("OKP", None),
    };
    ("EC", (of == Algorithm::Ecdsa).then_some(alg))
}

/// The part that a JsonWebKey of a key on a curve is, with its private and its public bytes.
fn pair_from_jwk(
    s: &mut Step<'_, '_>,
    fields: List<Value>,
    wanted: Wanted,
    curve: Curve,
) -> Result<(Part, [Vec<u8>; 2]), Refused> {
    let of = wanted.of.algorithm(s.mem);
    let (kind, alg) = pair_in_jwk(of, curve);
    agrees(s, fields, kind, wanted)?;
    if let Some(alg) = alg {
        has_alg(s, fields, alg)?;
    }
    match said(s, fields, CRV).map(|crv| crv.to_string()) {
        None => return refused("DataError", "The required JWK member \"crv\" was missing"),
        Some(crv) if crv != curve.name() => {
            let why = "The JWK's \"crv\" member specifies a different curve than requested";
            return refused("DataError", why);
        }
        Some(_) => {}
    }
    let part = match said(s, fields, D) {
        Some(_) => Part::Private,
        None => Part::Public,
    };
    may_have((of, part), wanted.usages)?;
    let mut read = |i, name: &str| {
        let bytes = decoded(s, fields, (i, name))?;
        let (has, wants) = (bytes.len(), curve.size());
        match has == wants {
            true => Ok(bytes),
            false => refused(
                "DataError",
                &format!(
                    "The JWK's \"{name}\" member defines an octet string of length {has} bytes but should be {wants}"
                ),
            ),
        }
    };
    let public = match curve {
        Curve::X25519 => read(X, "x")?,
        _ => [vec![4], read(X, "x")?, read(Y, "y")?].concat(),
    };
    let public = curve.point(&public)?;
    if part == Part::Public {
        return Ok((part, [Vec::new(), public]));
    }
    let private = read(D, "d")?;
    match curve.public(&private) {
        None => refused("OperationError", ""),
        Some(of) if of == public => Ok((part, [private, public])),
        Some(_) if curve == Curve::X25519 => refused("DataError", ""),
        Some(_) => refused("DataError", "The imported EC key is invalid"),
    }
}

fn fits_aes(bytes: u32) -> Result<(), Refused> {
    match bytes {
        16 | 32 => Ok(()),
        24 => refused("OperationError", "192-bit AES keys are not supported"),
        _ => refused("DataError", "AES key data must be 128 or 256 bits"),
    }
}

/// What a key of the algorithm can be used for.
fn uses((of, part): (Algorithm, Part)) -> i32 {
    match (of, part) {
        (Algorithm::AesCbc | Algorithm::AesCtr | Algorithm::AesGcm, _) => {
            ENCRYPT | DECRYPT | WRAP | UNWRAP
        }
        (Algorithm::AesKw, _) => WRAP | UNWRAP,
        (Algorithm::Hmac, _) => SIGN | VERIFY,
        (Algorithm::Ecdsa, Part::Public) => VERIFY,
        (Algorithm::Ecdsa, _) => SIGN,
        (Algorithm::Ecdh | Algorithm::X25519, Part::Public) => 0,
        (Algorithm::Ecdh | Algorithm::X25519 | Algorithm::Pbkdf2 | Algorithm::Hkdf, _) => {
            DERIVE_KEY | DERIVE_BITS
        }
    }
}

fn may_have(of: (Algorithm, Part), usages: i32) -> Result<(), Refused> {
    match usages & !uses(of) {
        0 => Ok(()),
        _ => refused(
            "SyntaxError",
            "Cannot create a key using the specified key usages.",
        ),
    }
}

fn has_some(usages: i32) -> Result<(), Refused> {
    match usages {
        0 => refused("SyntaxError", "Usages cannot be empty when creating a key."),
        _ => Ok(()),
    }
}

/// §14.3.9 The importKey method, behind its arguments, whose bytes are no one else's.
fn import(
    s: &mut Step<'_, '_>,
    format: &str,
    from: Source,
    wanted: Wanted,
) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    if let Some(curve) = wanted.of.curve(s.mem) {
        return import_part(s, format, from, (wanted, curve));
    }
    let is_raw = matches!(format, "raw" | "raw-secret");
    if !is_raw && (format != "jwk" || of.derives()) {
        let why = "Unsupported import key format for algorithm";
        return refused("NotSupportedError", why);
    }
    may_have((of, Part::Secret), wanted.usages)?;
    if of.derives() && wanted.is_extractable {
        return refused("SyntaxError", "KDF keys must set extractable=false");
    }
    let key = match from {
        Source::Bytes(bytes) => bytes,
        Source::Fields(fields) => from_jwk(s, fields, wanted)?,
    };
    let length = s.mem.get(key).length();
    let mut bits = length * 8;
    if of == Algorithm::Hmac {
        if length == 0 {
            return refused("DataError", "HMAC key data must not be empty");
        }
        if let Some(asked) = wanted.of.number(s.mem, 1) {
            if asked > f64::from(bits) || asked <= f64::from(bits - 8) {
                let why = "The optional HMAC key length must be shorter than the key data, and by no more than 7 bits.";
                return refused("DataError", why);
            }
            bits = asked as u32;
            cut(s.mem, key, bits);
        }
    } else if !of.derives() {
        fits_aes(length)?;
    }
    has_some(wanted.usages)?;
    let hash = wanted.of.hash_place(s.mem);
    let new = (key, bits);
    Ok(Key::new(
        s.mem,
        (of, hash, Part::Secret),
        new,
        wanted.usages,
        wanted.is_extractable,
    ))
}

/// The same for a part of a key on a curve.
fn import_part(
    s: &mut Step<'_, '_>,
    format: &str,
    from: Source,
    (wanted, curve): (Wanted, Curve),
) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    let (part, bytes) = match (format, from) {
        ("jwk", Source::Fields(fields)) => pair_from_jwk(s, fields, wanted, curve)?,
        ("raw" | "raw-public" | "spki", Source::Bytes(bytes)) => {
            may_have((of, Part::Public), wanted.usages)?;
            let bytes = all_of(s.mem, bytes);
            s.work.charge(bytes.len() as u64);
            let public = match format {
                "spki" => curve.of_spki(&bytes)?,
                _ => curve.point(&bytes)?,
            };
            (Part::Public, [Vec::new(), public])
        }
        ("pkcs8", Source::Bytes(bytes)) => {
            may_have((of, Part::Private), wanted.usages)?;
            let bytes = all_of(s.mem, bytes);
            s.work.charge(bytes.len() as u64);
            (Part::Private, curve.of_pkcs8(&bytes)?)
        }
        _ => {
            let why = "Unsupported import key format for algorithm";
            return refused("NotSupportedError", why);
        }
    };
    if part == Part::Private {
        s.work.charge(curve.cost());
        has_some(wanted.usages)?;
    }
    let bytes = hold(s.mem, &bytes.concat());
    let of = (of, Value::int(curve as i32), part);
    let Wanted {
        usages,
        is_extractable,
        ..
    } = wanted;
    Ok(Key::new(s.mem, of, (bytes, 0), usages, is_extractable))
}

/// The private and the public part of a new key on a curve, of which the public one always goes out.
fn generate_pair(s: &mut Step<'_, '_>, wanted: Wanted, curve: Curve) -> Result<[Key; 2], Refused> {
    let of = wanted.of.algorithm(s.mem);
    let [private, public] = [Part::Private, Part::Public].map(|part| uses((of, part)));
    if wanted.usages & !(private | public) != 0 {
        may_have((of, Part::Private), wanted.usages)?;
    }
    has_some(wanted.usages & private)?;
    let parts = {
        let Step {
            interpreter, mem, ..
        } = s;
        curve.generate(&mut |bytes: &mut [u8]| draw(interpreter, mem, bytes))
    };
    s.work.charge(curve.cost());
    let on = Value::int(curve as i32);
    let bytes = hold(s.mem, &parts.concat());
    let kept = (of, on, Part::Private);
    let usages = wanted.usages & private;
    let kept = Key::new(s.mem, kept, (bytes, 0), usages, wanted.is_extractable);
    let bytes = hold(s.mem, &parts[1]);
    let given = (of, on, Part::Public);
    let given = Key::new(s.mem, given, (bytes, 0), wanted.usages & public, true);
    Ok([kept, given])
}

/// Fills bytes with what no one is to guess.
fn draw(interpreter: &Interpreter<'_>, mem: &mut Mem, bytes: &mut [u8]) {
    for some in bytes.chunks_mut(8) {
        let draw = interpreter.draw_secret(mem).to_le_bytes();
        some.copy_from_slice(&draw[..some.len()]);
    }
}

/// The bits behind these of the last byte are none of the key's.
fn cut(mem: &mut Mem, key: Held, bits: u32) {
    if !bits.is_multiple_of(8) {
        let last = Bytes::read(mem, key, bits / 8, 1);
        let mask = !(0xFF >> (bits % 8));
        Bytes::write(mem, key, bits / 8, 1, last & mask);
    }
}

/// §14.3.6 The generateKey method, behind its arguments.
fn generate(s: &mut Step<'_, '_>, wanted: Wanted) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    may_have((of, Part::Secret), wanted.usages)?;
    let bits = length_of(s.mem, wanted.of)?.expect("a key of a known length");
    if bits == 0 {
        return refused("OperationError", "HMAC key length must not be zero");
    }
    has_some(wanted.usages)?;
    let length = bits.div_ceil(8);
    let key = Bytes::of(s.mem, length, None);
    s.work.charge(length.into());
    for at in (0..length).step_by(8) {
        let draw = s.interpreter.draw_secret(s.mem).to_le_bytes();
        write(s.mem, key, at, &draw[..(length - at).min(8) as usize]);
    }
    cut(s.mem, key, bits);
    let hash = wanted.of.hash_place(s.mem);
    Ok(Key::new(
        s.mem,
        (of, hash, Part::Secret),
        (key, bits),
        wanted.usages,
        wanted.is_extractable,
    ))
}

/// "Get key length", in bits: none where a key can have any.
fn length_of(mem: &Mem, of: Params) -> Result<Option<u32>, Refused> {
    Ok(match of.algorithm(mem) {
        Algorithm::Pbkdf2 | Algorithm::Hkdf => None,
        Algorithm::Hmac => Some(match of.number(mem, 1) {
            Some(given) => given as u32,
            None => {
                HASHES[of.hash(mem).expect("HMAC has a hash")]
                    .1
                    .block_size() as u32
                    * 8
            }
        }),
        _ => match of.number(mem, 0) {
            Some(128.0) => Some(128),
            Some(256.0) => Some(256),
            Some(192.0) => {
                return refused("OperationError", "192-bit AES keys are not supported");
            }
            _ => return refused("OperationError", "AES key length must be 128 or 256 bits"),
        },
    })
}

/// §14.3.10 The exportKey method, behind its arguments: what goes out, as the bytes themselves or as the members of a JsonWebKey.
enum Out {
    Bytes(Held),
    Fields(Vec<(&'static str, Said)>),
}

/// A member of a JsonWebKey that goes out.
enum Said {
    Text(String),
    Flag(bool),
    Usages(i32),
}

/// A part of a key on a curve, as it goes out.
fn export_part(s: &mut Step<'_, '_>, format: &str, key: Key, curve: Curve) -> Result<Out, Refused> {
    let part = key.part(s.mem);
    let goes = match format {
        "raw" | "raw-public" | "spki" => part == Part::Public,
        "pkcs8" => part == Part::Private,
        "jwk" => true,
        _ => {
            let why = "Unsupported export key format for algorithm";
            return refused("NotSupportedError", why);
        }
    };
    if !goes {
        let why = "The key is not of the expected type";
        return refused("InvalidAccessError", why);
    }
    let [private, public] = key.parts(s.mem, curve);
    let bytes = match format {
        "spki" => curve.to_spki(&public),
        "pkcs8" => curve.to_pkcs8(&private, &public),
        "jwk" => {
            let (kind, _) = pair_in_jwk(key.algorithm(s.mem), curve);
            let text = |bytes: &[u8]| Said::Text(base64::to_url(bytes));
            let mut members = vec![("crv", Said::Text(curve.name().to_owned()))];
            if part == Part::Private {
                members.push(("d", text(&private)));
            }
            members.extend([
                ("ext", Said::Flag(key.is_extractable(s.mem))),
                ("key_ops", Said::Usages(key.usages(s.mem))),
                ("kty", Said::Text(kind.to_owned())),
            ]);
            match curve {
                Curve::X25519 => members.push(("x", text(&public))),
                _ => {
                    let (x, y) = public[1..].split_at(curve.size());
                    members.extend([("x", text(x)), ("y", text(y))]);
                }
            }
            return Ok(Out::Fields(members));
        }
        _ => public,
    };
    Ok(Out::Bytes(hold(s.mem, &bytes)))
}

fn export(s: &mut Step<'_, '_>, format: &str, key: Key) -> Result<Out, Refused> {
    if let Some(curve) = key.curve(s.mem) {
        return export_part(s, format, key, curve);
    }
    let bytes = held(key.bytes(s.mem));
    let length = s.mem.get(bytes).length();
    s.work.charge(length.into());
    match format {
        "raw" | "raw-secret" => {
            let copy = Bytes::of(s.mem, length, None);
            Bytes::copy(s.mem, bytes, 0, copy, 0, length);
            Ok(Out::Bytes(copy))
        }
        "jwk" => {
            let name = name_in_jwk(key.algorithm(s.mem), key.hash(s.mem), length);
            let k = base64::to_url(&read(s.mem, bytes, 0, length));
            Ok(Out::Fields(vec![
                ("alg", Said::Text(name)),
                ("ext", Said::Flag(key.is_extractable(s.mem))),
                ("k", Said::Text(k)),
                ("key_ops", Said::Usages(key.usages(s.mem))),
                ("kty", Said::Text("oct".to_owned())),
            ]))
        }
        _ => refused(
            "NotSupportedError",
            "Unsupported export key format for algorithm",
        ),
    }
}

/// The usages that a list names.
fn usages(s: &Step<'_, '_>, given: Value) -> i32 {
    let store = s.interpreter.store;
    let all = s.mem.get(Row::at(given)).cells;
    let bit = |name: Value| {
        let name = text::whole(store, s.mem, name).to_string();
        let bit = USAGES.iter().position(|of| *of == name);
        bit.map_or(OTHER, |i| 1 << i)
    };
    all.iter(s.mem).map(bit).fold(0, |all, bit| all | bit)
}

fn context(s: &Step<'_, '_>) -> Value {
    let store = s.interpreter.store;
    Value::int(web(store).context_of(store, s.mem, s.object(A)))
}

/// §18.4.4 Normalizing an algorithm.
fn normalized(s: &mut Step<'_, '_>, given: Value, to: Operation, into: usize, then: i32) -> Next {
    let given = [given, Value::int(to as i32), context(s)];
    s.run(web(s.interpreter.store).normalize, given, into, then)
}

/// A promise of the value, which it has.
fn promised(s: &mut Step<'_, '_>, value: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, value, Value::FALSE, promise];
    s.run_last(web(s.interpreter.store).settled, given)
}

fn promised_key(s: &mut Step<'_, '_>, key: Result<Key, Refused>) -> Next {
    match key {
        Ok(key) => {
            let made = key.object(s.interpreter, s.mem);
            promised(s, made)
        }
        Err(why) => ends(s, why),
    }
}

/// A promise of a buffer of the bytes in a cell.
fn promised_bytes(s: &mut Step<'_, '_>, cell: usize) -> Next {
    let made = buffer_of(s.interpreter, s.mem, held(s.at(cell)));
    promised(s, made)
}

fn format(s: &Step<'_, '_>) -> String {
    text::whole(s.interpreter.store, s.mem, s.given(0)).to_string()
}

/// The cells that the methods have alike: what they were given, copied, then the algorithms as they were normalized, and what was made.
const DATA: usize = OWN;
const PARAMS: usize = OWN + 1;
const MADE: usize = OWN + 2;
const IMPORTS: usize = OWN + 3;

pub const MEMBERS: &[Built] = &[
    steps("digest", 3, digest),
    steps("encrypt", 3, |s| seal(s, Operation::Encrypt, ENCRYPT)),
    steps("decrypt", 3, |s| seal(s, Operation::Decrypt, DECRYPT)),
    steps("sign", 3, sign),
    steps("verify", 4, verify),
    steps("generateKey", 3, |s| {
        if s.stage() == 0 {
            return normalized(s, s.given(0), Operation::GenerateKey, PARAMS, 1);
        }
        let wanted = Wanted {
            of: Params::of(s.mem, s.at(PARAMS)),
            usages: usages(s, s.given(2)),
            is_extractable: s.given(1) == Value::TRUE,
        };
        let Some(curve) = wanted.of.curve(s.mem) else {
            let key = generate(s, wanted);
            return promised_key(s, key);
        };
        match generate_pair(s, wanted, curve) {
            Err(why) => ends(s, why),
            Ok(pair) => {
                let [private, public] = pair.map(|key| key.object(s.interpreter, s.mem));
                let members = [("privateKey", private), ("publicKey", public)];
                let pair = plain(&mut call_of(s), &members);
                promised(s, pair)
            }
        }
    }),
    steps("importKey", 3, import_key),
    steps("exportKey", 0, export_key),
    steps("deriveBits", 3, |s| match s.stage() {
        0 => normalized(s, s.given(0), Operation::DeriveBits, PARAMS, 1),
        1 => {
            let bits = match s.given(2) {
                Value::HOLE => Value::NULL,
                bits => bits,
            };
            derived(s, bits, DERIVE_BITS, 2)
        }
        _ => promised_bytes(s, MADE),
    }),
    steps("deriveKey", 4, derive_key),
    steps("wrapKey", 3, wrap),
    steps("unwrapKey", 5, unwrap),
];

/// §14.3.5 The digest method.
fn digest(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let data = copied(s, s.given(1));
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Digest, PARAMS, 1)
        }
        1 => {
            let given = [s.at(DATA), s.at(PARAMS), Value::HOLE];
            s.run(web(s.interpreter.store).hashes, given, MADE, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// §14.3.1 The encrypt method and §14.3.2 The decrypt method.
fn seal(s: &mut Step<'_, '_>, operation: Operation, usage: i32) -> Next {
    match s.stage() {
        0 => {
            let data = copied(s, s.given(2));
            s.set(DATA, data);
            normalized(s, s.given(0), operation, PARAMS, 1)
        }
        1 => {
            let key = Key::of(s.mem, s.given(1));
            sealed(s, key, usage, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// Has the bytes of `DATA` sealed or opened by the algorithm of `PARAMS` into `MADE`.
fn sealed(s: &mut Step<'_, '_>, key: Key, usage: i32, then: i32) -> Next {
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    let opens = Value::boolean(usage & (DECRYPT | UNWRAP) != 0);
    let given = [s.at(DATA), s.at(PARAMS), key.bytes(s.mem), opens];
    s.run(web(s.interpreter.store).ciphers, given, MADE, then)
}

/// The code of the message in `DATA`, or for a key of two parts its digest by the hash that the algorithm of `PARAMS` names.
fn code(s: &mut Step<'_, '_>, usage: i32, then: i32) -> Next {
    let key = Key::of(s.mem, s.given(1));
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    let given = match key.hash(s.mem) {
        Some(hash) => [s.at(DATA), Value::int(hash as i32), key.bytes(s.mem)],
        None => {
            let hash = Params::of(s.mem, s.at(PARAMS)).at(s.mem, 0);
            [s.at(DATA), hash, Value::HOLE]
        }
    };
    s.run(web(s.interpreter.store).hashes, given, MADE, then)
}

/// §14.3.3 The sign method.
fn sign(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let data = copied(s, s.given(2));
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Sign, PARAMS, 1)
        }
        1 => code(s, SIGN, 2),
        _ => {
            let key = Key::of(s.mem, s.given(1));
            if let Some(curve) = key.curve(s.mem) {
                let [private, _] = key.parts(s.mem, curve);
                let digest = all_of(s.mem, held(s.at(MADE)));
                s.work.charge(curve.cost());
                let Step {
                    interpreter, mem, ..
                } = s;
                let mut random = |bytes: &mut [u8]| draw(interpreter, mem, bytes);
                let signature = curve.sign(&private, &digest, &mut random);
                let signature = hold(s.mem, &signature);
                s.set(MADE, value(signature));
            }
            promised_bytes(s, MADE)
        }
    }
}

/// §14.3.4 The verify method.
fn verify(s: &mut Step<'_, '_>) -> Next {
    const SIGNATURE: usize = OWN + 3;
    match s.stage() {
        0 => {
            let (signature, data) = (copied(s, s.given(2)), copied(s, s.given(3)));
            s.set(SIGNATURE, signature);
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Verify, PARAMS, 1)
        }
        1 => code(s, VERIFY, 2),
        _ => {
            let [made, given] = [MADE, SIGNATURE].map(|cell| all_of(s.mem, held(s.at(cell))));
            let key = Key::of(s.mem, s.given(1));
            let is_it = match key.curve(s.mem) {
                None => made == given,
                Some(curve) => {
                    s.work.charge(2 * curve.cost());
                    curve.verify(&key.parts(s.mem, curve)[1], &made, &given)
                }
            };
            promised(s, Value::boolean(is_it))
        }
    }
}

fn import_key(s: &mut Step<'_, '_>) -> Next {
    let format = format(s);
    if s.stage() == 0 {
        // A JsonWebKey was converted to its members.
        let is_bytes = s.given(1).as_object().is_some();
        if format == "jwk" && is_bytes {
            return next_type_error(s, "Key data must be an object for JWK import");
        }
        if format != "jwk" && !is_bytes {
            return next_type_error(s, "Key data must be a BufferSource for non-JWK formats");
        }
        let data = match is_bytes {
            true => copied(s, s.given(1)),
            false => s.given(1),
        };
        s.set(DATA, data);
        return normalized(s, s.given(2), Operation::ImportKey, PARAMS, 1);
    }
    let from = match format.as_str() {
        "jwk" => Source::Fields(s.mem.get(s.row(DATA)).cells),
        _ => Source::Bytes(held(s.at(DATA))),
    };
    let wanted = Wanted {
        of: Params::of(s.mem, s.at(PARAMS)),
        usages: usages(s, s.given(4)),
        is_extractable: s.given(3) == Value::TRUE,
    };
    let key = import(s, &format, from, wanted);
    promised_key(s, key)
}

fn export_key(s: &mut Step<'_, '_>) -> Next {
    let key = Key::of(s.mem, s.given(1));
    if let Err(why) = goes_out(s.mem, key) {
        return exception::next(s, why.0, &why.1);
    }
    let format = format(s);
    let made = match export(s, &format, key) {
        Err(why) => return ends(s, why),
        Ok(Out::Bytes(bytes)) => buffer_of(s.interpreter, s.mem, bytes),
        Ok(Out::Fields(members)) => {
            let call = &mut call_of(s);
            let mut made = Vec::new();
            for (name, said) in members {
                made.push(match said {
                    Said::Text(of) => (name, text::of_str(call.mem, &of)),
                    Said::Flag(is) => (name, Value::boolean(is)),
                    Said::Usages(all) => (name, list(call, all)),
                });
            }
            plain(call, &made)
        }
    };
    promised(s, made)
}

/// What the functions that make objects are called with.
fn call_of<'a, 'r>(s: &'a mut Step<'_, 'r>) -> Call<'a, 'r> {
    Call {
        callee: s.object(A),
        interpreter: s.interpreter,
        mem: s.mem,
        this: Value::UNDEFINED,
        arguments: &[],
        new_target: Value::UNDEFINED,
        with: Value::HOLE,
    }
}

/// Whether a key may be exported, which its algorithm and it say.
fn goes_out(mem: &Mem, key: Key) -> Result<(), Refused> {
    let of = key.algorithm(mem);
    if of.derives() {
        let why = crate::subtle_params::unsupported(of.name(), Operation::ExportKey);
        return refused("NotSupportedError", &why);
    }
    if !key.is_extractable(mem) {
        return refused("InvalidAccessError", "key is not extractable");
    }
    Ok(())
}

/// Has so many bits derived by the algorithm of `PARAMS` into `MADE`, from the key that is the second argument.
fn derived(s: &mut Step<'_, '_>, bits: Value, usage: i32, then: i32) -> Next {
    let key = Key::of(s.mem, s.given(1));
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    if let Some(curve) = key.curve(s.mem) {
        return match agreed(s, key, curve, bits.as_number()) {
            Ok(bytes) => s.give(MADE, value(bytes), then),
            Err(why) => ends(s, why),
        };
    }
    let given = [s.at(PARAMS), key.bytes(s.mem), bits];
    s.run(web(s.interpreter.store).derives, given, MADE, then)
}

/// §24.4 and §26.4 Derive Bits: so many bits of what the key has in common with the public one of `PARAMS`, or all of them.
fn agreed(
    s: &mut Step<'_, '_>,
    key: Key,
    curve: Curve,
    bits: Option<f64>,
) -> Result<Held, Refused> {
    let of = key.algorithm(s.mem);
    let peer = Params::of(s.mem, s.at(PARAMS)).at(s.mem, 0);
    let peer = Key::of(s.mem, peer);
    let (name, sort) = match curve {
        Curve::X25519 => ("X25519", "a public key"),
        _ => ("ECDH", "a public EC key"),
    };
    let wrong = |what: &str| {
        let why = format!("The public parameter for {name} key derivation {what}");
        refused("InvalidAccessError", &why)
    };
    match peer.part(s.mem) {
        _ if peer.algorithm(s.mem) != of => return wrong(&format!("must be for {name}")),
        Part::Public => {}
        _ => return wrong(&format!("is not {sort}")),
    }
    if peer.curve(s.mem) != Some(curve) {
        return wrong("is for a different named curve");
    }
    let most = curve.size() as u32 * 8;
    let bits = bits.map_or(most, |bits| bits as u32);
    if bits > most {
        let why = match curve {
            Curve::X25519 => "The length provided for X25519 is too large.".to_owned(),
            _ => format!(
                "Length specified for ECDH key derivation is too large. Maximum allowed is {most} bits"
            ),
        };
        return refused("OperationError", &why);
    }
    let ([private, _], [_, public]) = (key.parts(s.mem, curve), peer.parts(s.mem, curve));
    s.work.charge(curve.cost());
    let Some(mut common) = curve.agree(&private, &public) else {
        return refused("OperationError", "");
    };
    common.truncate(bits.div_ceil(8) as usize);
    let made = hold(s.mem, &common);
    cut(s.mem, made, bits);
    Ok(made)
}

/// §14.3.7 The deriveKey method.
fn derive_key(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => normalized(s, s.given(0), Operation::DeriveBits, PARAMS, 1),
        1 => normalized(s, s.given(2), Operation::ImportKey, IMPORTS, 2),
        2 => normalized(s, s.given(2), Operation::KeyLength, MADE, 3),
        3 => match length_of(s.mem, Params::of(s.mem, s.at(MADE))) {
            Ok(Some(0)) => s.type_error("HMAC key length must not be zero"),
            Ok(bits) => {
                let bits = bits.map_or(Value::NULL, |bits| Value::int(bits as i32));
                derived(s, bits, DERIVE_KEY, 4)
            }
            Err(why) => ends(s, why),
        },
        _ => {
            let wanted = Wanted {
                of: Params::of(s.mem, s.at(IMPORTS)),
                usages: usages(s, s.given(4)),
                is_extractable: s.given(3) == Value::TRUE,
            };
            let from = Source::Bytes(held(s.at(MADE)));
            let key = import(s, "raw", from, wanted);
            promised_key(s, key)
        }
    }
}

/// §14.3.11 The wrapKey method.
fn wrap(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => normalized(s, s.given(3), Operation::WrapKey, PARAMS, 1),
        1 => {
            let (key, by) = (Key::of(s.mem, s.given(1)), Key::of(s.mem, s.given(2)));
            let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
            if let Err(why) = by.serves(s.mem, of, WRAP) {
                return ends(s, why);
            }
            if let Err(why) = goes_out(s.mem, key) {
                return ends(s, why);
            }
            let format = format(s);
            let bytes = match export(s, &format, key) {
                Err(why) => return ends(s, why),
                Ok(Out::Bytes(bytes)) => bytes,
                Ok(Out::Fields(members)) => {
                    let quoted = |of: &str| format!("\"{of}\"");
                    let said = |said| match said {
                        Said::Text(of) => quoted(&of),
                        Said::Flag(is) => is.to_string(),
                        Said::Usages(all) => {
                            let all: Vec<String> = names_of(all).map(quoted).collect();
                            format!("[{}]", all.join(","))
                        }
                    };
                    let members = members.into_iter();
                    let members = members.map(|(name, of)| format!("\"{name}\":{}", said(of)));
                    let text = members.collect::<Vec<_>>().join(",");
                    hold(s.mem, format!("{{{text}}}").as_bytes())
                }
            };
            s.set(DATA, value(bytes));
            sealed(s, by, WRAP, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// §14.3.12 The unwrapKey method.
fn unwrap(s: &mut Step<'_, '_>) -> Next {
    /// The members of the JsonWebKey that was in it.
    const FIELDS: usize = OWN + 4;
    const PARSED: i32 = 4;
    const READ: i32 = 5;
    const WRONG: i32 = 6;
    match s.stage() {
        0 => {
            let data = copied(s, s.given(1));
            s.set(DATA, data);
            return normalized(s, s.given(3), Operation::UnwrapKey, PARAMS, 1);
        }
        1 => return normalized(s, s.given(4), Operation::ImportKey, IMPORTS, 2),
        2 => {
            let key = Key::of(s.mem, s.given(2));
            return sealed(s, key, UNWRAP, 3);
        }
        3 if format(s) == "jwk" => {
            let bytes = held(s.at(MADE));
            let length = s.mem.get(bytes).length();
            s.work.charge(length.into());
            let text = read(s.mem, bytes, 0, length);
            let text = text::of_str(s.mem, &String::from_utf8_lossy(&text));
            s.catch_at(WRONG);
            return s.run(Machine::ReadJson, [text], FIELDS, PARSED);
        }
        PARSED if s.at(FIELDS).as_object().is_some() => {
            s.catch_no_more();
            let to = Value::int(renderer_idl::JSON_WEB_KEY.into());
            let given = [s.at(FIELDS), to, context(s)];
            return s.run(web(s.interpreter.store).convert, given, FIELDS, READ);
        }
        PARSED | WRONG => {
            let why = "JWK input could not be parsed to a JSON dictionary";
            return fails(s, "DataError", why);
        }
        _ => {}
    }
    let from = match s.stage() {
        READ => Source::Fields(s.mem.get(s.row(FIELDS)).cells),
        _ => Source::Bytes(held(s.at(MADE))),
    };
    let wanted = Wanted {
        of: Params::of(s.mem, s.at(IMPORTS)),
        usages: usages(s, s.given(6)),
        is_extractable: s.given(5) == Value::TRUE,
    };
    let format = format(s);
    let key = import(s, &format, from, wanted);
    promised_key(s, key)
}
