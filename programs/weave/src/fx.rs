//! The weave's own natural logarithm and exponential.
//!
//! Why its own: `f64::ln` and `f64::exp` are the platform's (MSVC's or glibc's library natively,
//! the one compiled into the wasm in a browser), and libraries round their last bits apart. A
//! node's figure is set beside other devices', so every bit of it must be the same everywhere.
//! These use only IEEE's basic operations, a floor and bit masks, in a fixed order, which every
//! device rounds alike (wasm has no fused multiply-add without relaxed SIMD, and Rust never
//! makes one out of a multiply and an add). Their constants are std's exact ones or written as
//! bits; their series' coefficients are worked out by division when this is compiled.
//!
//! Both hold over their whole range. The weave takes `ln` of a chance plus its floor (from
//! about 1e-9 to 1.2) and `exp` of what is at most 8 (a floor's step; a product's scores are
//! never over 0).

use std::f64::consts::{LOG2_E, SQRT_2};

/// ln 2 in two parts: a high one whose last 21 bits are zeros, so any exponent times it is
/// exact, and the rest (fdlibm's).
const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
/// 2^54, which lifts a subnormal number into the normal ones.
const TWO54: f64 = f64::from_bits(0x4350_0000_0000_0000);
/// Past these `exp` is more than the largest number, or less than half the least.
const OVER: f64 = 709.782712893384;
const UNDER: f64 = -745.1332191019412;

/// 1/3, 1/5, ... 1/25: ln's series, ln m = 2 atanh s = 2 s (1 + s²/3 + s⁴/5 + ...).
const ODD: [f64; 12] = {
    let mut c = [0.0; 12];
    let mut j = 0;
    while j < 12 {
        c[j] = 1.0 / (2 * j + 3) as f64;
        j += 1;
    }
    c
};

/// 1/1!, 1/2!, ... 1/13!: exp's series (13! is a whole number a double holds exactly).
const FACT: [f64; 13] = {
    let mut c = [0.0; 13];
    let (mut k, mut f) = (0, 1u64);
    while k < 13 {
        f *= (k + 1) as u64;
        c[k] = 1.0 / f as f64;
        k += 1;
    }
    c
};

/// The natural logarithm of `x`: -inf at 0, NaN below it (the weave never asks), +inf at +inf.
///
/// `x` is split into 2^e and m in [1/√2, √2]; ln m = 2 atanh((m - 1) / (m + 1)), whose series
/// in s = (m - 1) / (m + 1) (|s| ≤ 0.1716) is summed to its 25th power, then e ln 2 is added
/// in two parts.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == f64::INFINITY {
        return x;
    }
    let (x, mut e) = if x < f64::MIN_POSITIVE { (x * TWO54, -54i64) } else { (x, 0) };
    let bits = x.to_bits();
    e += ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let z = s * s;
    let mut p = ODD[11];
    for c in ODD[..11].iter().rev() {
        p = c + z * p;
    }
    let p = 1.0 + z * p;
    let e = e as f64;
    e * LN2_HI + (e * LN2_LO + 2.0 * s * p)
}

/// e to the `x`: +inf past the largest number, 0 under half the least, NaN for NaN.
///
/// `x` = k ln 2 + r, with k whole and |r| ≤ 0.347 (Cody and Waite's two parts of ln 2); e^r is
/// its series to the 13th power, then scaled by 2^k, built from bits: with one multiply where
/// that is a normal number, else in two steps so that the result rounds once.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > OVER {
        return f64::INFINITY;
    }
    if x < UNDER {
        return 0.0;
    }
    let k = (x * LOG2_E + 0.5).floor();
    let r = (x - k * LN2_HI) - k * LN2_LO;
    let mut p = FACT[12];
    for c in FACT[..12].iter().rev() {
        p = c + r * p;
    }
    let y = 1.0 + r * p;
    let k = k as i64;
    if k > 1023 {
        y * 2.0 * two(1023)
    } else if k < -1022 {
        y * two(k + 64) * two(-64)
    } else {
        y * two(k)
    }
}

/// The base-2 logarithm of `x`: [`ln`] times log2 e.
pub fn log2(x: f64) -> f64 {
    ln(x) * LOG2_E
}

/// 2^k, for k a normal number's exponent (-1022 to 1023).
fn two(k: i64) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}
