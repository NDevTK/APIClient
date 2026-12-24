//! The functions of ECMAScript §21.3.2 Function Properties of the Math Object whose results are approximations. Chromium
//! 159 takes them from LLVM's libc, whose double functions give the nearest double.
//!
//! This is the one place that asks the platform for them, which clippy.toml refuses to every other.
//!
//! Residual: they are the platform's here, which may be off by the last bit. The diff that computes them in two doubles
//! and rounds once replaces every one; until then a page that prints a sine may show another last digit than Chrome.
#![expect(clippy::disallowed_methods)]

/// Two to the whole number, zero below what a double holds and infinite above it.
pub const fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(match exponent {
        ..-1074 => 0,
        -1074..-1022 => 1 << (exponent + 1074),
        -1022..1024 => ((exponent + 1023) as u64) << 52,
        1024.. => 0x7FF << 52,
    })
}

/// ECMAScript §6.1.6.1.3 Number::exponentiate ( base, exponent ).
pub fn pow(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() || base.abs() == 1.0 && exponent.is_infinite() {
        return f64::NAN;
    }
    base.powf(exponent)
}

macro_rules! platform {
    ($($name:ident = $of:ident,)*) => { $(pub fn $name(v: f64) -> f64 { v.$of() })* };
}
platform! {
    acos = acos,
    acosh = acosh,
    asin = asin,
    asinh = asinh,
    atan = atan,
    atanh = atanh,
    cbrt = cbrt,
    cos = cos,
    cosh = cosh,
    exp = exp,
    expm1 = exp_m1,
    log = ln,
    log10 = log10,
    log1p = ln_1p,
    log2 = log2,
    sin = sin,
    sinh = sinh,
    tan = tan,
    tanh = tanh,
}

pub fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
