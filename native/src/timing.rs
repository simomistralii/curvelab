//! On-device timing measurement: a two-class Welch t test in the spirit of
//! dudect, which is less than the protocol the name usually stands for.
//!
//! What this is not. Anthropic's crypto-notes describe their timing test in
//! tools/ct, and state that it departs from dudect "in taking its errors from
//! the data, in measuring what it can detect, and in replicating its findings".
//! This does none of those three: the standard error comes from the two
//! classes' own variance, the detection limit is computed from that rather than
//! measured by inserting known delays, and a finding is reported from one run
//! instead of being replicated in fresh ones. It also times no control
//! operations, so a null result here cannot tell "no difference" apart from "the
//! measurement was broken", and it subtracts no local median, so slow drift sits
//! inside the samples. An earlier version of this file claimed to follow that
//! protocol; it never did, and the screen now says what it leaves out.
//!
//! The operation being measured is `k1::scalar_mul`, the
//! variable-time windowed scalar multiplication. That function stays
//! variable-time on purpose: it skips zero window digits, so its running time
//! depends on the scalar, and this screen exists to show that. Anything that
//! multiplies a private key uses `k1::scalar_mul_ct` instead.

use std::time::Instant;
use crate::k1::{self, Affine};
use crate::u256::U256;

/// The fixed scalar of class A. Parsed once rather than on every sample.
const FIXED_HEX: &str = "5deece66d3a1f4c2b8e0918273645a1b0c9d8e7f6a5b4c3d2e1f001122334455";

pub struct Timing {
    pub base: Affine,
    pub target_per_class: u32,
    pub class_a: u32,
    pub class_b: u32,
    pub max_a: f64,
    pub max_b: f64,
    pub seed: u64,
    fixed: U256,
    /// Welford accumulators: running mean and sum of squared deviations.
    mean_a: f64,
    mean_b: f64,
    m2_a: f64,
    m2_b: f64,
}

impl Timing {
    pub fn new(base: Affine, target_per_class: u32) -> Timing {
        Timing {
            base, target_per_class,
            class_a: 0, class_b: 0,
            max_a: 0.0, max_b: 0.0,
            seed: 0x9E3779B97F4A7C15,
            // from_hex cannot fail on a constant this file owns; falling back
            // to 1 keeps a panic out of a function the JNI boundary can reach.
            fixed: U256::from_hex(FIXED_HEX).unwrap_or(crate::u256::ONE),
            mean_a: 0.0, mean_b: 0.0, m2_a: 0.0, m2_b: 0.0,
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

    /// Fold one sample into a class with Welford's method, which keeps the
    /// running mean and the sum of squared deviations instead of the sum and
    /// the sum of squares. The textbook form, mean(x^2) - mean(x)^2, subtracts
    /// two numbers that are nearly equal: with nanosecond timings around a
    /// million and tens of thousands of samples it loses most of the variance
    /// to cancellation, and the t statistic built on it is wrong by as much.
    fn accumulate(count: u32, mean: &mut f64, m2: &mut f64, x: f64) {
        let d = x - *mean;
        *mean += d / count as f64;
        *m2 += d * (x - *mean);
    }

    /// One measurement pair: a fixed scalar and a varying one. Returns true when
    /// both classes have reached the target.
    pub fn step(&mut self) -> bool {
        if self.done() { return true; }
        // Class A: one fixed 256-bit scalar. Class B: a varying scalar, so the
        // only difference between the classes is the value being multiplied.
        let fixed = self.fixed;
        let t0 = Instant::now();
        let _ = k1::scalar_mul(&fixed, &self.base);
        let dt_a = t0.elapsed().as_nanos() as f64;

        let mut bytes = [0u8; 32];
        for chunk in 0..4 {
            let r = self.next_rand();
            bytes[chunk * 8..chunk * 8 + 8].copy_from_slice(&r.to_be_bytes());
        }
        let varying = U256::from_be_bytes(&bytes);
        let t1 = Instant::now();
        let _ = k1::scalar_mul(&varying, &self.base);
        let dt_b = t1.elapsed().as_nanos() as f64;

        self.class_a += 1;
        Self::accumulate(self.class_a, &mut self.mean_a, &mut self.m2_a, dt_a);
        self.class_b += 1;
        Self::accumulate(self.class_b, &mut self.mean_b, &mut self.m2_b, dt_b);
        if dt_a > self.max_a { self.max_a = dt_a; }
        if dt_b > self.max_b { self.max_b = dt_b; }
        self.done()
    }

    pub fn done(&self) -> bool {
        self.class_a >= self.target_per_class && self.class_b >= self.target_per_class
    }

    pub fn mean_a(&self) -> f64 { if self.class_a == 0 { 0.0 } else { self.mean_a } }
    pub fn mean_b(&self) -> f64 { if self.class_b == 0 { 0.0 } else { self.mean_b } }

    /// Sample variance, dividing by n-1. The population form, dividing by n,
    /// understates the spread and so overstates |t|; Welch's test is defined on
    /// the sample variance.
    pub fn var_a(&self) -> f64 {
        if self.class_a < 2 { return 0.0; }
        (self.m2_a / (self.class_a - 1) as f64).max(0.0)
    }
    pub fn var_b(&self) -> f64 {
        if self.class_b < 2 { return 0.0; }
        (self.m2_b / (self.class_b - 1) as f64).max(0.0)
    }

    /// The standard error of the difference between the two class means:
    /// sqrt(var_a/n_a + var_b/n_b).
    pub fn std_error(&self) -> f64 {
        if self.class_a < 2 || self.class_b < 2 { return 0.0; }
        (self.var_a() / self.class_a as f64 + self.var_b() / self.class_b as f64).sqrt()
    }

    /// Welch t statistic between the two classes.
    pub fn t_value(&self) -> f64 {
        let se = self.std_error();
        if se == 0.0 { return 0.0; }
        (self.mean_a() - self.mean_b()) / se
    }

    /// Smallest timing difference this run could have detected, in nanoseconds:
    /// the effect size that reaches |t| = 4.5 with the noise and sample count
    /// actually observed. This is a detection limit, not a pass mark.
    ///
    /// Setting 4.5 = d / sqrt(var_a/n_a + var_b/n_b) gives
    /// d = 4.5 * sqrt(var_a/n_a + var_b/n_b), which for equal variances and
    /// equal counts is the documented 4.5 * sigma * sqrt(2/n). The earlier form
    /// took sigma as sqrt(var_a + var_b)/2, which is sigma/sqrt(2) rather than
    /// sigma, and so reported a limit a factor of sqrt(2) too small: it claimed
    /// the run could see differences 41% finer than it really could.
    pub fn detection_limit_ns(&self) -> f64 {
        4.5 * self.std_error()
    }

    /// Relative version of the same number, against the mean of class A.
    pub fn detection_limit_frac(&self) -> f64 {
        let m = self.mean_a();
        if m == 0.0 { 0.0 } else { self.detection_limit_ns() / m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed known numbers in and check the statistics against values worked out
    /// by hand, so the formulas are pinned rather than the timer.
    fn fed(a: &[f64], b: &[f64]) -> Timing {
        let mut t = Timing::new(k1::g(), 0);
        for &x in a {
            t.class_a += 1;
            Timing::accumulate(t.class_a, &mut t.mean_a, &mut t.m2_a, x);
        }
        for &x in b {
            t.class_b += 1;
            Timing::accumulate(t.class_b, &mut t.mean_b, &mut t.m2_b, x);
        }
        t
    }

    #[test]
    fn variance_is_the_sample_variance() {
        // 2, 4, 4, 4, 5, 5, 7, 9: mean 5, population variance 4, sample 32/7.
        let s = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let t = fed(&s, &s);
        assert!((t.mean_a() - 5.0).abs() < 1e-12);
        assert!((t.var_a() - 32.0 / 7.0).abs() < 1e-12, "var = {}", t.var_a());
        // Identical classes: no difference, so no signal.
        assert_eq!(t.t_value(), 0.0);
        // Fewer than two samples has no variance to speak of.
        let t = fed(&[1.0], &[1.0]);
        assert_eq!(t.var_a(), 0.0);
        assert_eq!(t.t_value(), 0.0);
        assert_eq!(t.detection_limit_ns(), 0.0);
        let t = fed(&[], &[]);
        assert_eq!(t.mean_a(), 0.0);
        assert_eq!(t.detection_limit_frac(), 0.0);
    }

    #[test]
    fn welch_t_matches_the_definition() {
        let a = [10.0, 12.0, 14.0, 16.0, 18.0];
        let b = [11.0, 13.0, 15.0, 17.0, 19.0];
        let t = fed(&a, &b);
        // Both samples have mean-centred spread 40/4 = 10, means 14 and 15.
        assert!((t.var_a() - 10.0).abs() < 1e-12);
        assert!((t.var_b() - 10.0).abs() < 1e-12);
        let want_se = (10.0f64 / 5.0 + 10.0 / 5.0).sqrt();
        assert!((t.std_error() - want_se).abs() < 1e-12);
        assert!((t.t_value() - (-1.0 / want_se)).abs() < 1e-12);
    }

    /// The detection limit is the difference that would reach |t| = 4.5, so
    /// feeding back exactly that difference must produce exactly that t.
    #[test]
    fn detection_limit_is_the_effect_size_that_reaches_4_5() {
        let a: Vec<f64> = (0..64).map(|i| 1_000_000.0 + (i % 7) as f64 * 13.0).collect();
        let b: Vec<f64> = (0..64).map(|i| 1_000_000.0 + (i % 5) as f64 * 11.0).collect();
        let t = fed(&a, &b);
        let limit = t.detection_limit_ns();
        assert!(limit > 0.0);
        let shifted: Vec<f64> = b.iter().map(|x| x - limit).collect();
        let t2 = fed(&a, &shifted);
        // Shifting one class by the limit leaves the variances alone, so the
        // statistic moves by exactly 4.5.
        assert!(((t2.t_value() - t.t_value()) - 4.5).abs() < 1e-6,
            "moved by {}", t2.t_value() - t.t_value());
        // And for equal variances and counts it is the documented formula.
        let s: Vec<f64> = (0..100).map(|i| (i % 10) as f64).collect();
        let t = fed(&s, &s);
        let sigma = t.var_a().sqrt();
        let want = 4.5 * sigma * (2.0 / 100.0f64).sqrt();
        assert!((t.detection_limit_ns() - want).abs() < 1e-9,
            "{} against {}", t.detection_limit_ns(), want);
        assert!((t.detection_limit_frac() - want / t.mean_a()).abs() < 1e-12);
    }

    /// Welford must survive a large count of large values without the
    /// cancellation the sum-of-squares form suffers.
    #[test]
    fn variance_survives_large_counts_selfconsistency() {
        // Values near 10^9 with a spread of 1: mean(x^2) - mean(x)^2 in f64
        // loses the spread entirely at this offset.
        let n = 20_000;
        let vals: Vec<f64> = (0..n).map(|i| 1e9 + (i % 2) as f64).collect();
        let t = fed(&vals, &vals);
        // Half the values are 10^9 and half 10^9 + 1, so the sample variance is
        // n/(4(n-1)), which is just over a quarter.
        let want = n as f64 / (4.0 * (n as f64 - 1.0));
        assert!((t.var_a() - want).abs() < 1e-6, "var = {}", t.var_a());
        // The naive form on the same data, for comparison.
        let mut sum = 0.0f64;
        let mut sq = 0.0f64;
        for &v in vals.iter() { sum += v; sq += v * v; }
        let naive = sq / n as f64 - (sum / n as f64).powi(2);
        assert!((naive - want).abs() > 0.01, "the naive form was accurate after all: {}", naive);
    }

    /// The measurement itself: a short run must produce finite statistics and
    /// stop at the target. Timings vary by machine, so nothing is asserted
    /// about the size of t.
    #[test]
    fn a_short_run_produces_finite_statistics() {
        let mut t = Timing::new(k1::g(), 4);
        let mut guard = 0;
        while !t.step() && guard < 100 { guard += 1; }
        assert!(t.done());
        assert_eq!(t.class_a, 4);
        assert_eq!(t.class_b, 4);
        assert!(t.mean_a() > 0.0);
        assert!(t.mean_b() > 0.0);
        assert!(t.t_value().is_finite());
        assert!(t.detection_limit_ns().is_finite());
        assert!(t.detection_limit_frac().is_finite());
        // Stepping past the target changes nothing.
        let before = (t.class_a, t.mean_a());
        assert!(t.step());
        assert_eq!((t.class_a, t.mean_a()), before);
    }
}
