//! Web Cryptography API §13 CryptoKey interface: what a key has, and what each can be used for.

use super::curves::Curve;
use super::params::Algorithm;
use super::rsa;
use super::work::{Held, all_of, held, value};
use super::{HASHES, Refused, refused};
use crate::member::{Built, does};
use crate::{encoding, platform};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Step;
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::property::Key as Property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::PLAIN;
use renderer_js::text;

/// §13.2 KeyUsage, in Chrome's order of `usages`, a bit each.
pub const USAGES: [&str; 8] = [
    "encrypt",
    "decrypt",
    "sign",
    "verify",
    "deriveKey",
    "deriveBits",
    "wrapKey",
    "unwrapKey",
];
pub const ENCRYPT: i32 = 1;
pub const DECRYPT: i32 = 2;
pub const SIGN: i32 = 4;
pub const VERIFY: i32 = 8;
pub const DERIVE_KEY: i32 = 16;
pub const DERIVE_BITS: i32 = 32;
pub const WRAP: i32 = 64;
pub const UNWRAP: i32 = 128;
/// Any other that the enumeration has, which no key here can have.
pub const OTHER: i32 = 256;

/// §13.1 KeyType: whether a key is all there is, or which of two parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Part {
    Secret = 0,
    Public,
    Private,
}

pub const PARTS: [(Part, &str); 3] = [
    (Part::Secret, "secret"),
    (Part::Public, "public"),
    (Part::Private, "private"),
];

/// §13.3 The internal slots of a CryptoKey, in the cells of its `Row`: its algorithm, the place of its hash or the number of its curve or
/// a hole, its bytes, its length in bits, its usages, whether it is extractable, its part, and the objects that the getters of
/// `algorithm` and `usages` give. The bytes of a private part have its public one behind them.
#[derive(Clone, Copy)]
pub struct Key(Ref<Row>);

pub const SHOWN: u32 = 7;
pub const LISTED: u32 = 8;

impl Key {
    pub fn new(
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

    /// How many slots tell a key from another.
    pub const SLOTS: usize = 7;
    /// Which of them has the bytes.
    pub const BYTES: usize = 2;

    /// §13.5 Structured serialization: its slots, those that it has not as undefined.
    pub fn slots(self, mem: &Mem) -> [Value; Key::SLOTS] {
        std::array::from_fn(|i| match self.cell(mem, i as u32) {
            Value::HOLE => Value::UNDEFINED,
            slot => slot,
        })
    }

    /// The key of the slots that `slots` gave, or none for those that no key has.
    pub fn of_slots(mem: &mut Mem, slots: [Value; Key::SLOTS]) -> Option<Key> {
        let [of, on, bytes, bits, usages, is_extractable, part] = slots;
        let place = |v: Value, count: usize| {
            let place = usize::try_from(v.as_int()?).ok()?;
            (place < count).then_some(place)
        };
        let of = Algorithm::numbered(Value::int(place(of, Algorithm::COUNT)? as i32));
        let part = PARTS[place(part, PARTS.len())?].0;
        let (bits, usages) = (u32::try_from(bits.as_int()?).ok()?, usages.as_int()?);
        let key = bytes.as_handle::<{ tag::STATE }, Bytes>()?;
        let given = all_of(mem, key);
        let is_private = part == Part::Private;
        let is_one = match of {
            _ if usages & !uses((of, part)) != 0 => false,
            _ if (part == Part::Secret) == (of.is_rsa() || of.is_on_curve()) => false,
            _ if of.is_rsa() => {
                place(on, HASHES.len())?;
                let whole = rsa::unwrapped(&rsa::wrapped(&given, is_private), is_private);
                whole.is_ok() && rsa::bits(&rsa::numbers(&given, is_private)[0]) == bits
            }
            _ if of.is_on_curve() => {
                let curve = Curve::numbered(place(on, Curve::COUNT)? as i32);
                let is_its = match of {
                    Algorithm::X25519 => curve == Curve::X25519,
                    Algorithm::Ed25519 => curve == Curve::Ed25519,
                    _ => curve.is_ec(),
                };
                let (private, public) = match is_private {
                    true => given.split_at_checked(curve.size())?,
                    false => (&[][..], &given[..]),
                };
                let is_point = curve.point(public).is_ok_and(|point| point == public);
                is_its && is_point && (!is_private || curve.public(private)? == public)
            }
            Algorithm::Hmac => {
                place(on, HASHES.len())?;
                bits > 0 && given.len() == bits.div_ceil(8) as usize
            }
            _ => {
                of.derives() || [128, 192, 256].contains(&bits) && given.len() * 8 == bits as usize
            }
        };
        let on = if on == Value::UNDEFINED {
            Value::HOLE
        } else {
            on
        };
        let is_extractable = is_extractable == Value::TRUE;
        is_one.then(|| Key::new(mem, (of, on, part), (key, bits), usages, is_extractable))
    }

    /// That of an object that is converted.
    pub fn of(mem: &Mem, v: Value) -> Key {
        let r = v.as_object().expect("a CryptoKey");
        Key(Row::at(platform::state(mem, r)))
    }

    pub fn cell(self, mem: &Mem, i: u32) -> Value {
        let cells = *mem.get(self.0).cells;
        cells.get(mem, i).expect("each slot has its cell")
    }

    pub fn set(self, mem: &mut Mem, i: u32, to: Value) {
        let cells = *mem.get(self.0).cells;
        cells.set(mem, i, to);
    }

    pub fn algorithm(self, mem: &Mem) -> Algorithm {
        Algorithm::numbered(self.cell(mem, 0))
    }

    pub fn on(self, mem: &Mem) -> Option<i32> {
        self.cell(mem, 1).as_int()
    }

    /// The place of its hash.
    pub fn hash(self, mem: &Mem) -> Option<usize> {
        let of = self.algorithm(mem);
        let place = self
            .on(mem)
            .filter(|_| of == Algorithm::Hmac || of.is_rsa());
        place.map(|place| place as usize)
    }

    /// The curve that it is a part of a key on.
    pub fn curve(self, mem: &Mem) -> Option<Curve> {
        let of = self.on(mem).filter(|_| self.algorithm(mem).is_on_curve());
        of.map(Curve::numbered)
    }

    pub fn part(self, mem: &Mem) -> Part {
        PARTS[self.cell(mem, 6).as_int().expect("its part") as usize].0
    }

    /// The bytes of a key of RSA, as `rsa` has them.
    pub fn rsa(self, mem: &Mem) -> Option<Vec<u8>> {
        let is_one = self.algorithm(mem).is_rsa();
        is_one.then(|| all_of(mem, held(self.bytes(mem))))
    }

    /// The private part, or none, and the public one of a key on a curve.
    pub fn parts(self, mem: &Mem, curve: Curve) -> [Vec<u8>; 2] {
        let mut all = all_of(mem, held(self.bytes(mem)));
        let private = match self.part(mem) {
            Part::Private => curve.size(),
            _ => 0,
        };
        let public = all.split_off(private);
        [all, public]
    }

    pub fn bytes(self, mem: &Mem) -> Value {
        self.cell(mem, 2)
    }

    pub fn bits(self, mem: &Mem) -> i32 {
        self.cell(mem, 3).as_int().expect("a length")
    }

    pub fn usages(self, mem: &Mem) -> i32 {
        self.cell(mem, 4).as_int().expect("its usages")
    }

    pub fn is_extractable(self, mem: &Mem) -> bool {
        self.cell(mem, 5) == Value::TRUE
    }

    pub fn object(self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
        let state = Row::value(self.0);
        Value::object(platform::make(interpreter, mem, Home::CryptoKey, state))
    }

    /// Whether it serves for this, which §14.3 asks of each operation alike.
    pub fn serves(self, mem: &Mem, of: Algorithm, usage: i32) -> Result<(), Refused> {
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

pub fn names_of(usages: i32) -> impl Iterator<Item = &'static str> {
    let has = move |i: &usize| usages & 1 << i != 0;
    (0..USAGES.len()).filter(has).map(|i| USAGES[i])
}

/// A plain object of these members.
pub fn plain(call: &mut Call<'_, '_>, members: &[(&str, Value)]) -> Value {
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

pub fn list(call: &mut Call<'_, '_>, usages: i32) -> Value {
    let store = call.interpreter.store;
    let all = names_of(usages).map(|name| Value::name(store.name(name).0));
    let all = List::default().extend(call.mem, all);
    call.interpreter.array(call.mem, all)
}

pub fn this(call: &Call<'_, '_>) -> Key {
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

pub fn algorithm(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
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
        if curve.is_ec() {
            members.push(("namedCurve", text::of_str(call.mem, curve.name())));
        }
    } else if let Some(der) = key.rsa(call.mem) {
        let is_private = key.part(call.mem) == Part::Private;
        let exponent = &rsa::numbers(&der, is_private)[1];
        let exponent = encoding::array(call.interpreter, call.mem, exponent);
        members.extend([
            ("modulusLength", Value::int(key.bits(call.mem))),
            ("publicExponent", Value::object(exponent)),
        ]);
    } else if !of.derives() {
        members.push(("length", Value::int(key.bits(call.mem))));
    }
    let made = plain(call, &members);
    key.set(call.mem, SHOWN, made);
    Ok(made)
}

/// What a key of the algorithm can be used for.
pub fn uses((of, part): (Algorithm, Part)) -> i32 {
    match (of, part) {
        (Algorithm::AesCbc | Algorithm::AesCtr | Algorithm::AesGcm, _) => {
            ENCRYPT | DECRYPT | WRAP | UNWRAP
        }
        (Algorithm::AesKw, _) => WRAP | UNWRAP,
        (Algorithm::Hmac, _) => SIGN | VERIFY,
        (Algorithm::Ecdsa | Algorithm::Ed25519 | Algorithm::RsaPkcs1 | Algorithm::RsaPss, part) => {
            match part {
                Part::Public => VERIFY,
                _ => SIGN,
            }
        }
        (Algorithm::RsaOaep, Part::Public) => ENCRYPT | WRAP,
        (Algorithm::RsaOaep, _) => DECRYPT | UNWRAP,
        (Algorithm::Ecdh | Algorithm::X25519, Part::Public) => 0,
        (Algorithm::Ecdh | Algorithm::X25519 | Algorithm::Pbkdf2 | Algorithm::Hkdf, _) => {
            DERIVE_KEY | DERIVE_BITS
        }
    }
}

pub fn may_have(of: (Algorithm, Part), usages: i32) -> Result<(), Refused> {
    match usages & !uses(of) {
        0 => Ok(()),
        _ => refused(
            "SyntaxError",
            "Cannot create a key using the specified key usages.",
        ),
    }
}

pub fn has_some(usages: i32) -> Result<(), Refused> {
    match usages {
        0 => refused("SyntaxError", "Usages cannot be empty when creating a key."),
        _ => Ok(()),
    }
}

/// The usages that a list names.
pub fn usages(s: &Step<'_, '_>, given: Value) -> i32 {
    let store = s.interpreter.store;
    let all = *s.mem.get(Row::at(given)).cells;
    let bit = |name: Value| {
        let name = text::whole(store, s.mem, name).to_string();
        let bit = USAGES.iter().position(|of| *of == name);
        bit.map_or(OTHER, |i| 1 << i)
    };
    all.iter(s.mem).map(bit).fold(0, |all, bit| all | bit)
}
