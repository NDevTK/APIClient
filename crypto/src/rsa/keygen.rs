//! rsa_impl.cc.inc's RSA_generate_key_ex (FIPS 186-5 §A.1.3 Generation of Random Primes that are Probably Prime) with prime.cc.inc's primality
//! test (§B.3.1 Miller-Rabin Probabilistic Primality Test), in steps, since it takes long and how long is chance. A number that is found to be
//! no prime is no secret, by which the test ends early for it.
//!
//! testing/net_stack_constant_time.sh runs the arithmetic below alone, and no generation or check of a key: both branch on whether a number is
//! prime.

use std::sync::LazyLock;

use super::private::{RsaCrt, RsaNumbers, RsaPrivateKey, to_bytes};
use super::{OPENSSL_RSA_MAX_MODULUS_BITS, OPENSSL_RSA_MIN_MODULUS_BITS, RsaError};
use crate::bn::consttime::{
    ModExp, Mont, SmallDivisor, assign_if, is_equal, is_less, lcm, mul, shr_secret, sub_assign,
};

/// Where a generation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// A number is to be drawn.
    Draw,
    /// The power of a witness is being taken.
    Power,
    /// It is being squared.
    Square,
    /// q^-1 modulo p is being taken.
    Inverse,
}

const PHASES: [Phase; 4] = [Phase::Draw, Phase::Power, Phase::Square, Phase::Inverse];

/// A key that is being generated, to be kept between two calls of `step`.
#[derive(Clone)]
pub struct RsaGeneration {
    /// The words of a prime.
    width: usize,
    /// The public exponent, 3 or 65537.
    e: u32,
    phase: Phase,
    /// How many numbers were tried for this prime, and how often the whole began anew.
    tries: usize,
    failures: usize,
    /// The witnesses that were begun, and those of them that were drawn in range.
    witnesses: usize,
    uniform: usize,
    /// The squarings of this witness's power, and whether the number may be a prime by them.
    squarings: usize,
    is_possible: bool,
    /// The number, less one, is `odd` times 2^`shift`.
    number: Vec<u64>,
    odd: Vec<u64>,
    shift: usize,
    /// `Mont::rr` of the number.
    rr: Vec<u64>,
    /// The witness's power, in Montgomery form.
    power: Vec<u64>,
    exponentiation: ModExp,
    /// The primes that are found.
    primes: Vec<Vec<u64>>,
}

/// BN_PRIME_CHECKS_BLINDED: the witnesses that every prime is tested with at least.
const WITNESSES: usize = 16;

/// BN_prime_checks_for_size: how many of them have to be drawn in range.
fn uniform_witnesses(bits: usize) -> usize {
    match bits {
        3747.. => 3,
        1345.. => 4,
        476.. => 5,
        400.. => 6,
        347.. => 7,
        308.. => 8,
        _ => 27,
    }
}

/// kPrimes without 2: the odd primes among the first 1024, of which numbers of at most 1024 bits are divided by the first half.
static SMALL_PRIMES: LazyLock<Vec<SmallDivisor>> = LazyLock::new(|| {
    let divisors = |n: u32| (3..).step_by(2).take_while(move |d| d * d <= n);
    let primes = (3..)
        .step_by(2)
        .filter(|n| divisors(*n).all(|d| n % d != 0));
    primes.take(1023).map(SmallDivisor::new).collect()
});

/// One less than an odd number.
fn less_one(n: &[u64]) -> Vec<u64> {
    let mut out = n.to_vec();
    out[0] ^= 1;
    out
}

fn is_one_at(a: &[u64], i: usize) -> u64 {
    a[i / 64] >> (i % 64) & 1
}

impl RsaGeneration {
    /// A key of `bits` bits, rounded down to a multiple of 128 as BoringSSL does it, whose public exponent is 3 or 65537.
    pub fn new(bits: usize, e: u32) -> Result<RsaGeneration, RsaError> {
        if bits > OPENSSL_RSA_MAX_MODULUS_BITS {
            return Err(RsaError::ModulusTooLarge);
        }
        let width = bits / 128;
        if 128 * width < OPENSSL_RSA_MIN_MODULUS_BITS {
            return Err(RsaError::KeySizeTooSmall);
        }
        if e != 3 && e != 65537 {
            return Err(RsaError::BadEValue);
        }
        Ok(RsaGeneration {
            width,
            e,
            phase: Phase::Draw,
            tries: 0,
            failures: 0,
            witnesses: 0,
            uniform: 0,
            squarings: 0,
            is_possible: false,
            number: Vec::new(),
            odd: Vec::new(),
            shift: 0,
            rr: Vec::new(),
            power: Vec::new(),
            exponentiation: ModExp::default(),
            primes: Vec::new(),
        })
    }

    /// The products of two words of 64 bits that a step is.
    pub fn cost(&self) -> usize {
        2 * self.width * self.width
    }

    /// Plain words, which `from_words` reads. They are as secret as the key.
    pub fn to_words(&self) -> Vec<u64> {
        let counts = [
            self.width,
            self.e as usize,
            self.phase as usize,
            self.tries,
            self.failures,
            self.witnesses,
            self.uniform,
            self.squarings,
            usize::from(self.is_possible),
            self.shift,
            self.primes.len(),
        ];
        let mut words = counts.map(|count| count as u64).to_vec();
        let numbers = [&self.number, &self.odd, &self.rr, &self.power];
        for number in numbers.into_iter().chain(&self.primes) {
            let mut number = number.clone();
            number.resize(self.width, 0);
            words.extend(number);
        }
        if self.phase != Phase::Draw && self.phase != Phase::Square {
            words.extend(self.exponentiation.to_words());
        }
        words
    }

    pub fn from_words(words: &[u64]) -> RsaGeneration {
        let (counts, rest) = words.split_first_chunk::<11>().expect("the counts");
        let [
            width,
            e,
            phase,
            tries,
            failures,
            witnesses,
            uniform,
            squarings,
            is_possible,
            shift,
            primes,
        ] = counts.map(|count| count as usize);
        let (numbers, rest) = rest.split_at((4 + primes) * width);
        let mut numbers = numbers.chunks_exact(width).map(<[u64]>::to_vec);
        let mut number = || numbers.next().expect("as many as there are");
        let phase = PHASES[phase];
        RsaGeneration {
            width,
            e: e as u32,
            phase,
            tries,
            failures,
            witnesses,
            uniform,
            squarings,
            is_possible: is_possible == 1,
            shift,
            number: number(),
            odd: number(),
            rr: number(),
            power: number(),
            primes: (0..primes).map(|_| number()).collect(),
            exponentiation: match rest {
                [] => ModExp::default(),
                rest => ModExp::from_words(rest, width),
            },
        }
    }

    /// About so many steps, each a Montgomery multiplication of numbers of a prime's width, with bytes from what `random` fills them with: the
    /// key where they are the last.
    pub fn step(
        &mut self,
        steps: usize,
        mut random: impl FnMut(&mut [u8]),
    ) -> Option<Result<RsaNumbers, RsaError>> {
        let mut left = steps;
        while left > 0 {
            match self.phase {
                Phase::Draw => {
                    let cost = self.draw(&mut random);
                    left = left.saturating_sub(cost);
                    if self.tries >= self.limit() {
                        self.failures += 1;
                        if self.failures == 4 {
                            return Some(Err(RsaError::TooManyIterations));
                        }
                        self.begin_anew();
                    }
                }
                Phase::Power => {
                    let mont = Mont::with_rr(&self.number, &self.rr);
                    let (one, minus_one) = Self::ends(&mont);
                    while left > 0 && self.exponentiation.step(&mont, &self.odd) {
                        left -= 1;
                    }
                    if left > 0 {
                        self.power = self.exponentiation.result().to_vec();
                        let is_end =
                            is_equal(&self.power, &one) | is_equal(&self.power, &minus_one);
                        self.is_possible = is_end == 1;
                        self.squarings = 1;
                        self.phase = Phase::Square;
                    }
                }
                Phase::Square => {
                    let mont = Mont::with_rr(&self.number, &self.rr);
                    let (one, minus_one) = Self::ends(&mont);
                    let mut is_prime = None;
                    while left > 0 && is_prime.is_none() {
                        is_prime = self.square(&mont, &one, &minus_one);
                        left -= 1;
                    }
                    match is_prime {
                        None => {}
                        Some(false) => self.reject(),
                        Some(true) if self.needs_witness() => self.witness(&mont, &mut random),
                        Some(true) => self.accept(),
                    }
                }
                Phase::Inverse => {
                    let mont = Mont::with_rr(&self.primes[0], &self.rr);
                    while left > 0 && self.exponentiation.step(&mont, &self.odd) {
                        left -= 1;
                    }
                    if left > 0 {
                        let iqmp = mont.from_montgomery(self.exponentiation.result());
                        return Some(self.key(&iqmp));
                    }
                }
            }
        }
        None
    }

    /// 1 and -1 in Montgomery form.
    fn ends(mont: &Mont) -> (Vec<u64>, Vec<u64>) {
        let one = mont.one();
        let mut minus_one = mont.n().to_vec();
        sub_assign(&mut minus_one, &one);
        (one, minus_one)
    }

    /// generate_prime's limit, past which a prime would not be found but once in 2^20.
    fn limit(&self) -> usize {
        64 * self.width * if self.e == 3 { 8 } else { 5 }
    }

    fn begin_anew(&mut self) {
        (self.tries, self.phase) = (0, Phase::Draw);
        self.primes.clear();
    }

    fn reject(&mut self) {
        self.tries += 1;
        self.phase = Phase::Draw;
    }

    /// generate_prime's steps 4.2 to 4.5 and 5.2 to 5.6 for one number: what it cost.
    fn draw(&mut self, random: &mut impl FnMut(&mut [u8])) -> usize {
        self.number = self.random_words(random);
        self.number[0] |= 1;
        // The two highest bits make a number past the square root of 2 times 2^(bits - 1), and a product of all the bits.
        self.number[self.width - 1] |= 3 << 62;
        if let Some(other) = self.primes.first() {
            // Step 5.5: the primes are more than 2^(bits - 100) apart.
            let (mut above, mut below) = (self.number.clone(), other.clone());
            let borrow = sub_assign(&mut above, other);
            sub_assign(&mut below, &self.number);
            assign_if(0u64.wrapping_sub(borrow), &mut above, &below);
            let high = above[self.width - 1] | above[self.width - 2] >> 28;
            if high == 0 {
                return 1;
            }
        }
        // bn_odd_number_is_obviously_composite. A division is two products for each word.
        let width = self.width;
        let cost = |divided: usize| 1 + divided / width;
        let count = if width > 16 { 1023 } else { 511 };
        for (i, prime) in SMALL_PRIMES[..count].iter().enumerate() {
            if prime.rem_of(&self.number) == 0 {
                self.reject();
                return cost(i);
            }
        }
        let less = less_one(&self.number);
        if SmallDivisor::new(self.e).rem_of(&less) == 0 {
            self.reject();
            return cost(count);
        }
        // bn_miller_rabin_init, with BN_count_low_zero_bits.
        let (mut shift, mut is_seen) = (0, 0);
        for i in 0..64 * self.width {
            is_seen |= is_one_at(&less, i);
            shift += (is_seen ^ 1) as usize;
        }
        self.shift = shift;
        self.odd = less;
        shr_secret(&mut self.odd, shift as u32);
        let mont = Mont::new(&self.number);
        self.rr = mont.rr().to_vec();
        (self.witnesses, self.uniform) = (0, 0);
        self.witness(&mont, random);
        // `Mont::new` doubles a number 128 times for each word.
        cost(count) + 128
    }

    fn random_words(&self, random: &mut impl FnMut(&mut [u8])) -> Vec<u64> {
        let mut bytes = vec![0; 8 * self.width];
        random(&mut bytes);
        let words = bytes.as_chunks().0.iter();
        let words = words.map(|word| u64::from_le_bytes(*word)).collect();
        crate::mem::openssl_cleanse(&mut bytes);
        words
    }

    /// Steps 4.1 and 4.2 with bn_rand_secret_range: a witness from 2 to the number less 2, by making one of what was drawn out of range.
    fn witness(&mut self, mont: &Mont, random: &mut impl FnMut(&mut [u8])) {
        let mut witness = self.random_words(random);
        let is_past_one = 1 ^ is_less(&witness, &[&[2], &vec![0; self.width - 1][..]].concat());
        let is_in_range = is_past_one & is_less(&witness, &less_one(&self.number));
        let mut other = witness.clone();
        other[0] |= 2;
        other[self.width - 1] &= u64::MAX >> 1;
        assign_if(is_in_range.wrapping_sub(1), &mut witness, &other);
        self.witnesses += 1;
        self.uniform += is_in_range as usize;
        self.exponentiation = ModExp::new(mont, &witness);
        self.phase = Phase::Power;
    }

    /// BN_primality_test's loop: whether another witness is asked for.
    fn needs_witness(&self) -> bool {
        self.witnesses < WITNESSES || self.uniform < uniform_witnesses(64 * self.width)
    }

    /// A turn of step 4.5 of bn_miller_rabin_iteration: whether the number is a prime by this witness, where that is known. For a prime every
    /// turn is taken, since how many the standard takes tells something of it.
    fn square(&mut self, mont: &Mont, one: &[u64], minus_one: &[u64]) -> Option<bool> {
        if self.squarings == 64 * self.width {
            return Some(self.is_possible);
        }
        let is_end = usize::from(self.squarings == self.shift);
        if is_end & usize::from(!self.is_possible) == 1 {
            return Some(false);
        }
        let mut square = vec![0; self.width];
        mont.mul(&mut square, &self.power, &self.power);
        self.power = square;
        self.squarings += 1;
        self.is_possible |= is_equal(&self.power, minus_one) == 1;
        let is_one = is_equal(&self.power, one) == 1;
        (is_one & !self.is_possible).then_some(false)
    }

    /// The number is a prime. Behind the second, d is e^-1 modulo the least common multiple of the two less one, which is to be past 2^bits
    /// (FIPS 186-5 §A.1.1), or else both are drawn anew.
    fn accept(&mut self) {
        self.primes.push(std::mem::take(&mut self.number));
        (self.tries, self.phase) = (0, Phase::Draw);
        let [p, q] = &mut self.primes[..] else {
            return;
        };
        // The greater one is p.
        let is_less = 0u64.wrapping_sub(is_less(p, q));
        let kept = p.clone();
        assign_if(is_less, p, q);
        assign_if(is_less, q, &kept);
        if self.d()[self.width..].iter().all(|word| *word == 0) {
            self.begin_anew();
            return;
        }
        // bn_mod_inverse_secret_prime: q^(p - 2) modulo p.
        let [p, q] = &self.primes[..] else {
            unreachable!("both are still there")
        };
        let mont = Mont::new(p);
        self.rr = mont.rr().to_vec();
        self.exponentiation = ModExp::new(&mont, q);
        self.odd = p.clone();
        sub_assign(&mut self.odd, &[2]);
        self.phase = Phase::Inverse;
    }

    fn d(&self) -> Vec<u64> {
        let totient = lcm(&less_one(&self.primes[0]), &less_one(&self.primes[1]));
        SmallDivisor::new(self.e).inverse_modulo(&totient)
    }

    /// The numbers, which RSA_check_key goes over once more.
    fn key(&self, iqmp: &[u64]) -> Result<RsaNumbers, RsaError> {
        let (p, q) = (&self.primes[0], &self.primes[1]);
        let e = SmallDivisor::new(self.e);
        let half = |words: &[u64]| to_bytes(words, 8 * self.width);
        let whole = |words: &[u64]| to_bytes(words, 16 * self.width);
        let numbers = RsaNumbers {
            n: whole(&mul(p, q)),
            e: if self.e == 3 { vec![3] } else { vec![1, 0, 1] },
            d: whole(&self.d()),
            crt: Some(RsaCrt {
                p: half(p),
                q: half(q),
                dmp1: half(&e.inverse_modulo(&less_one(p))),
                dmq1: half(&e.inverse_modulo(&less_one(q))),
                iqmp: half(iqmp),
            }),
        };
        RsaPrivateKey::new(&numbers).map(|_| numbers)
    }
}
