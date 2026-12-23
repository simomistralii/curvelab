//! On-device timing measurement, following the dudect protocol described in
//! Anthropic's crypto-notes (note 000002, timing chapter).
//!
//! STUB LAYER: the operation being measured is the toy scalar multiplication
//! from `toy.rs`. When the real crates land, the measured operation becomes
//! their secp256k1 scalar multiplication. The measurement itself does not change.

use std::time::Instant;
use crate::k1::{self, Affine};
use crate::u256::U256;

pub struct Timing {
    pub base: Affine,
    pub target_per_class: u32,
    pub class_a: u32,
    pub class_b: u32,
    pub sum_a: f64,
    pub sum_b: f64,
    pub sq_a: f64,
    pub sq_b: f64,
    pub max_a: f64,
    pub max_b: f64,
    pub seed: u64,
}

impl Timing {
    pub fn new(base: Affine, target_per_class: u32) -> Timing {
        Timing {
            base, target_per_class,
            class_a: 0, class_b: 0,
            sum_a: 0.0, sum_b: 0.0, sq_a: 0.0, sq_b: 0.0,
            max_a: 0.0, max_b: 0.0,
            seed: 0x9E3779B97F4A7C15,
        }
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*, deterministic so a run is reproducible
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    /// One measurement pair: a fixed scalar and a varying one of the same bit
    /// length. Returns true when both classes reached the target.
    pub fn step(&mut self) -> bool {
        if self.done() { return true; }
        // Class A: one fixed 256-bit scalar. Class B: a varying scalar with the
        // same bit length, so the only difference between classes is the value.
        let fixed = U256::from_hex(
            "5deece66d3a1f4c2b8e0918273645a1b0c9d8e7f6a5b4c3d2e1f001122334455",
        )
        .unwrap();
        let t0 = Instant::now();
        let _ = k1::scalar_mul(&fixed, &self.base);
        let dt_a = t0.elapsed().as_nanos() as f64;

        let r = self.next_rand();
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&r.to_be_bytes());
        bytes[8..16].copy_from_slice(&self.next_rand().to_be_bytes());
        bytes[16..24].copy_from_slice(&self.next_rand().to_be_bytes());
        bytes[24..].copy_from_slice(&self.next_rand().to_be_bytes());
        let varying = U256::from_be_bytes(&bytes);
        let t1 = Instant::now();
        let _ = k1::scalar_mul(&varying, &self.base);
        let dt_b = t1.elapsed().as_nanos() as f64;

        self.class_a += 1;
        self.class_b += 1;
        self.sum_a += dt_a;
        self.sq_a += dt_a * dt_a;
        self.sum_b += dt_b;
        self.sq_b += dt_b * dt_b;
        if dt_a > self.max_a { self.max_a = dt_a; }
        if dt_b > self.max_b { self.max_b = dt_b; }
        self.done()
    }

    pub fn done(&self) -> bool {
        self.class_a >= self.target_per_class && self.class_b >= self.target_per_class
    }

    pub fn mean_a(&self) -> f64 { if self.class_a == 0 { 0.0 } else { self.sum_a / self.class_a as f64 } }
    pub fn mean_b(&self) -> f64 { if self.class_b == 0 { 0.0 } else { self.sum_b / self.class_b as f64 } }

    pub fn var_a(&self) -> f64 {
        if self.class_a < 2 { return 0.0; }
        let m = self.mean_a();
        ((self.sq_a / self.class_a as f64) - m * m).max(0.0)
    }
    pub fn var_b(&self) -> f64 {
        if self.class_b < 2 { return 0.0; }
        let m = self.mean_b();
        ((self.sq_b / self.class_b as f64) - m * m).max(0.0)
    }

    /// Welch t statistic between the two classes.
    pub fn t_value(&self) -> f64 {
        if self.class_a < 2 || self.class_b < 2 { return 0.0; }
        let d = self.mean_a() - self.mean_b();
        let se = (self.var_a() / self.class_a as f64 + self.var_b() / self.class_b as f64).sqrt();
        if se == 0.0 { 0.0 } else { d / se }
    }

    /// Smallest timing difference this run could have detected, in nanoseconds:
    /// the effect size that reaches |t| = 4.5 with the noise and sample count
    /// actually observed. This is a detection limit, not a pass mark.
    pub fn detection_limit_ns(&self) -> f64 {
        if self.class_a < 2 || self.class_b < 2 { return 0.0; }
        let n = self.class_a.min(self.class_b) as f64;
        let sd = (self.var_a() + self.var_b()).sqrt() / 2.0;
        4.5 * sd * (2.0 / n).sqrt()
    }

    /// Relative version of the same number, against the mean of class A.
    pub fn detection_limit_frac(&self) -> f64 {
        let m = self.mean_a();
        if m == 0.0 { 0.0 } else { self.detection_limit_ns() / m }
    }
}
