//! RSA's private operation, as rsa_impl.cc.inc's rsa_default_private_transform and rsa_mod_exp_crt compute it: by the Chinese remainder theorem
//! where the key has its primes, in constant time, and checked by the public operation. It goes in steps, since a page may choose the key.

use super::padding::{rsa_padding_add_pkcs1_pss_mgf1, rsa_padding_add_pkcs1_type_1};
use super::{PssSaltLen, Rsa, RsaError, rsa_add_pkcs1_prefix};
use crate::bn::Bignum;
use crate::bn::consttime::{
    ModExp, Mont, add_assign, div, is_equal, is_less, mul, one, sub_assign,
};
use crate::bn::exponentiation::bn_mod_exp_mont;
use crate::digest::EvpMd;

/// RSA_new_private_key's numbers, big endian and of any length: RFC 8017 §3.2 RSA Private Key, of two primes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsaNumbers {
    pub n: Vec<u8>,
    pub e: Vec<u8>,
    pub d: Vec<u8>,
    /// None is RSA_new_private_key_no_crt's key.
    pub crt: Option<RsaCrt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsaCrt {
    pub p: Vec<u8>,
    pub q: Vec<u8>,
    pub dmp1: Vec<u8>,
    pub dmq1: Vec<u8>,
    pub iqmp: Vec<u8>,
}

/// A prime with the private exponent modulo it less one.
struct Prime {
    mont: Mont,
    exponent: Vec<u64>,
}

/// RSA with its private half, which RSA_check_key accepted.
pub struct RsaPrivateKey {
    public: Rsa,
    d: Vec<u64>,
    /// q and p, in the order that rsa_mod_exp_crt takes them, and q^-1 modulo p in Montgomery form.
    crt: Option<([Prime; 2], Vec<u64>)>,
}

/// Bytes as words of the least width, whose zeros ahead are public.
fn words(bytes: &[u8]) -> Vec<u64> {
    let first = bytes.iter().position(|byte| *byte != 0);
    let words = Bignum::bin2bn(&bytes[first.unwrap_or(bytes.len())..]);
    words.words().to_vec()
}

/// The words as so many bytes, big endian. What does not fit is zero.
pub(super) fn to_bytes(words: &[u64], len: usize) -> Vec<u8> {
    let byte = |i: usize| {
        words
            .get(i / 8)
            .map_or(0, |word| (word >> (i % 8 * 8)) as u8)
    };
    (0..len).rev().map(byte).collect()
}

fn widened(mut words: Vec<u64>, width: usize) -> Result<Vec<u64>, RsaError> {
    if words.len() > width {
        return Err(RsaError::DOutOfRange);
    }
    words.resize(width, 0);
    Ok(words)
}

/// Whether `a` b is 1 modulo `m`.
fn is_inverse(a: &[u64], b: &[u64], m: &[u64]) -> bool {
    let [_, rest] = div(&mul(a, b), m);
    is_equal(&rest, &one(m.len())) == 1
}

/// Where a private operation is, to be kept between two calls of `RsaPrivateKey::step`.
#[derive(Clone)]
pub struct RsaWork {
    input: Vec<u64>,
    /// The powers that are done, out of Montgomery form.
    done: Vec<Vec<u64>>,
    power: ModExp,
}

impl RsaWork {
    /// Plain words, which `RsaPrivateKey::work_from_words` reads. They are as secret as the key.
    pub fn to_words(&self) -> Vec<u64> {
        let mut words = vec![self.done.len() as u64];
        words.extend(&self.input);
        words.extend(self.done.iter().flatten());
        words.extend(self.power.to_words());
        words
    }
}

impl RsaPrivateKey {
    /// RSA_new_private_key or RSA_new_private_key_no_crt, with RSA_check_key.
    /// testing/net_stack_constant_time.sh does not run the check, which branches on whether the factors fit.
    pub fn new(numbers: &RsaNumbers) -> Result<RsaPrivateKey, RsaError> {
        let public = Rsa::new_public_key(Bignum::bin2bn(&numbers.n), Bignum::bin2bn(&numbers.e))?;
        let (n, e) = (words(&numbers.n), words(&numbers.e));
        let d = widened(words(&numbers.d), n.len())?;
        if is_less(&d, &n) == 0 {
            return Err(RsaError::DOutOfRange);
        }
        let crt = match &numbers.crt {
            Some(crt) => Some(Self::check_crt(crt, &n, &e, &d)?),
            None => None,
        };
        Ok(RsaPrivateKey { public, d, crt })
    }

    fn check_crt(
        crt: &RsaCrt,
        n: &[u64],
        e: &[u64],
        d: &[u64],
    ) -> Result<([Prime; 2], Vec<u64>), RsaError> {
        let (p, q) = (words(&crt.p), words(&crt.q));
        let is_product = p.len() <= n.len() && q.len() <= n.len() && {
            let product = mul(&p, &q);
            product.len() >= n.len() && {
                let mut n = n.to_vec();
                n.resize(product.len(), 0);
                is_equal(&product, &n) == 1
            }
        };
        if !is_product {
            return Err(RsaError::NNotEqualPQ);
        }
        // Both are odd, as their product is, and neither is 1, since that would make the other's prime n itself.
        let prime = |p: &[u64], exponent: &[u8]| {
            let mut less = p.to_vec();
            sub_assign(&mut less, &[1]);
            if is_equal(&less, &vec![0; less.len()]) == 1 || !is_inverse(d, e, &less) {
                return Err(RsaError::DENotCongruentTo1);
            }
            let exponent = widened(words(exponent), p.len());
            let exponent = exponent.map_err(|_| RsaError::CrtValuesIncorrect)?;
            if is_less(&exponent, &less) == 0 || !is_inverse(&exponent, e, &less) {
                return Err(RsaError::CrtValuesIncorrect);
            }
            Ok(Prime {
                mont: Mont::new(p),
                exponent,
            })
        };
        let primes = [prime(&q, &crt.dmq1)?, prime(&p, &crt.dmp1)?];
        let iqmp = widened(words(&crt.iqmp), p.len()).map_err(|_| RsaError::CrtValuesIncorrect)?;
        if is_less(&iqmp, &p) == 0 || !is_inverse(&iqmp, &q, &p) {
            return Err(RsaError::CrtValuesIncorrect);
        }
        let iqmp = primes[1].mont.to_montgomery(&iqmp);
        Ok((primes, iqmp))
    }

    pub fn public(&self) -> &Rsa {
        &self.public
    }

    /// The primes and their exponents, where they are of one width, by which a number below n is reduced in constant time.
    fn primes(&self) -> Option<&([Prime; 2], Vec<u64>)> {
        let of_one_width = |[q, p]: &[Prime; 2]| q.mont.n().len() == p.mont.n().len();
        self.crt.as_ref().filter(|(primes, _)| of_one_width(primes))
    }

    /// The modulus and the exponent of each power that is taken.
    fn powers(&self) -> Vec<(Mont, &[u64])> {
        match self.primes() {
            Some((primes, _)) => primes
                .iter()
                .map(|prime| (prime.mont.clone(), &prime.exponent[..]))
                .collect(),
            None => vec![(Mont::new(self.public.n().words()), &self.d)],
        }
    }

    /// The steps that the whole operation takes, and the products of two words of 64 bits that one is.
    pub fn cost(&self) -> (usize, usize) {
        let (count, width) = match self.primes() {
            Some(([q, _], _)) => (2, q.exponent.len()),
            None => (1, self.d.len()),
        };
        (count * ModExp::steps(width), 2 * width * width)
    }

    /// The operation on an input of `RSA_size` bytes, which is below n.
    pub fn start(&self, input: &[u8]) -> Result<RsaWork, RsaError> {
        if input.len() != self.public.size() {
            return Err(RsaError::DataLenNotEqualToModLen);
        }
        let n = self.public.n().words();
        let mut input = Bignum::bin2bn(input).words().to_vec();
        input.resize(n.len(), 0);
        // The padding makes an input that is in range, so that whether it is may be known.
        if is_less(&input, n) == 0 {
            return Err(RsaError::DataTooLargeForModulus);
        }
        let (mont, _) = &self.powers()[0];
        let power = ModExp::new(mont, &mont.reduce(&input));
        Ok(RsaWork {
            input,
            done: Vec::new(),
            power,
        })
    }

    pub fn work_from_words(&self, words: &[u64]) -> RsaWork {
        let width = self.powers()[0].1.len();
        let count = words[0] as usize;
        let (input, rest) = words[1..].split_at(self.public.n().words().len());
        let (done, power) = rest.split_at(count * width);
        RsaWork {
            input: input.to_vec(),
            done: done.chunks_exact(width).map(<[u64]>::to_vec).collect(),
            power: ModExp::from_words(power, width),
        }
    }

    /// So many steps, each a Montgomery multiplication: the result, as long as the input, where they are the last.
    pub fn step(&self, work: &mut RsaWork, steps: usize) -> Option<Result<Vec<u8>, RsaError>> {
        let powers = self.powers();
        let (mont, exponent) = &powers[work.done.len()];
        for _ in 0..steps {
            if work.power.step(mont, exponent) {
                continue;
            }
            work.done.push(mont.from_montgomery(work.power.result()));
            let Some((next, _)) = powers.get(work.done.len()) else {
                return Some(self.finish(work));
            };
            work.power = ModExp::new(next, &next.reduce(&work.input));
            return None;
        }
        None
    }

    /// rsa_mod_exp_crt behind its two powers, and the check against faults.
    fn finish(&self, work: &RsaWork) -> Result<Vec<u8>, RsaError> {
        let result = match (self.primes(), &work.done[..]) {
            (Some(([q, p], iqmp)), [by_q, by_p]) => {
                let mut difference = by_p.clone();
                p.mont.sub_assign(&mut difference, &p.mont.reduce(by_q));
                let mut quotient = vec![0; by_p.len()];
                p.mont.mul(&mut quotient, &difference, iqmp);
                let mut result = mul(&quotient, q.mont.n());
                add_assign(&mut result, by_q);
                result
            }
            (_, [result]) => result.clone(),
            _ => unreachable!("each power is done once"),
        };
        let mut result = Bignum { d: result };
        // It is below n, so that the words past n's are zero.
        result.d.resize(work.input.len(), 0);
        let check = bn_mod_exp_mont(&result, self.public.e(), self.public.mont_n());
        let is_it = check.is_some_and(|mut check| {
            check.d.resize(work.input.len(), 0);
            is_equal(&check.d, &work.input) == 1
        });
        if !is_it {
            return Err(RsaError::InternalError);
        }
        Ok(to_bytes(&result.d, self.public.size()))
    }

    /// RSA_private_transform, all at once.
    pub fn transform(&self, input: &[u8]) -> Result<Vec<u8>, RsaError> {
        let mut work = self.start(input)?;
        loop {
            if let Some(result) = self.step(&mut work, usize::MAX) {
                return result;
            }
        }
    }

    /// RSA_sign: the RSASSA-PKCS1-v1_5 signature (RFC 8017 §8.2.1) of a digest under `md`.
    pub fn sign_pkcs1(&self, md: EvpMd, digest: &[u8]) -> Result<Vec<u8>, RsaError> {
        self.transform(&rsa_encode_pkcs1(&self.public, md, digest)?)
    }

    /// RSA_sign_pss_mgf1: the RSASSA-PSS signature (RFC 8017 §8.1.1) of a digest under `md`, with MGF1 over `md` too.
    pub fn sign_pss(
        &self,
        md: EvpMd,
        digest: &[u8],
        salt: PssSaltLen,
        random: impl FnMut(&mut [u8]),
    ) -> Result<Vec<u8>, RsaError> {
        self.transform(&rsa_encode_pss(&self.public, md, digest, salt, random)?)
    }
}

/// What `RsaPrivateKey::sign_pkcs1` gives to the private operation.
pub fn rsa_encode_pkcs1(rsa: &Rsa, md: EvpMd, digest: &[u8]) -> Result<Vec<u8>, RsaError> {
    let mut encoded = vec![0; rsa.size()];
    rsa_padding_add_pkcs1_type_1(&mut encoded, &rsa_add_pkcs1_prefix(md, digest)?)?;
    Ok(encoded)
}

/// What `RsaPrivateKey::sign_pss` gives to the private operation.
pub fn rsa_encode_pss(
    rsa: &Rsa,
    md: EvpMd,
    digest: &[u8],
    salt: PssSaltLen,
    mut random: impl FnMut(&mut [u8]),
) -> Result<Vec<u8>, RsaError> {
    if digest.len() != md.size() {
        return Err(RsaError::InvalidMessageLength);
    }
    let mut encoded = vec![0; rsa.size()];
    rsa_padding_add_pkcs1_pss_mgf1(rsa, &mut encoded, digest, md, None, salt, &mut random)?;
    Ok(encoded)
}
