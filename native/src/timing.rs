//! On-device timing measurement.
//!
//! This file used to be a two-class Welch t test and nothing more, and its own
//! header listed what that left out: it reported a finding from one run instead
//! of replicating it, it timed no control operations, so a null result could not
//! be told apart from a broken measurement, it computed its detection limit from
//! the classes' own variance instead of measuring what it could detect, and it
//! dropped no outliers, so one scheduler stall sat inside the samples.
//!
//! All four are now closed, which is the shape Anthropic's crypto-notes describe
//! for their own tool: errors taken from the data, the detectable effect
//! measured rather than assumed, and findings replicated.
//!
//! What a run now does, in each of several independent repetitions:
//!
//! - **four classes, interleaved.** One sample of each per step, so frequency
//!   scaling and scheduler noise land on all four alike.
//!     - A: `scalar_mul` of one fixed scalar.
//!     - B: `scalar_mul` of a varying scalar. A against B is the question.
//!     - C: `scalar_mul` of the same fixed scalar as A. A against C is a
//!       negative control: the two classes do identical work, so a |t| above
//!       the threshold there means the measurement itself is not trustworthy.
//!     - D: class A's work plus a known number of field multiplications. A
//!       against D is a positive control: a difference that is really there, of
//!       a size measured beforehand. If the run cannot see it, it could not have
//!       seen a leak of that size either.
//! - **percentile cropping.** Before each comparison the pair is cropped at a
//!   percentile of its own pooled samples, the same threshold on both sides, so
//!   a stall that lands in one class cannot pass for a difference between them.
//! - **replication.** Each repetition produces its own t, and a finding is
//!   reported by how many repetitions crossed, not by one number.
//!
//! The operation being measured is `k1::scalar_mul`, the variable-time windowed
//! scalar multiplication. That function stays variable-time on purpose: it skips
//! zero window digits, so its running time depends on the scalar, and this
//! screen exists to show that. Anything that multiplies a private key uses
//! `k1::scalar_mul_ct` instead.

use core::hint::black_box;
use std::time::Instant;
use crate::k1::{self, Affine};
use crate::u256::{self, U256};

/// The fixed scalar of classes A, C and D. Parsed once rather than per sample.
const FIXED_HEX: &str = "5deece66d3a1f4c2b8e0918273645a1b0c9d8e7f6a5b4c3d2e1f001122334455";

/// |t| at which a difference is called measured. dudect's figure, kept so a
/// number from this screen can be compared with one from that tool.
pub const THRESHOLD: f64 = 4.5;

/// A run holds four vectors of this many samples at most, so the ceiling is
/// about 32 MB of f64 at the top of the range.
pub const MAX_PER_CLASS: u32 = 1_000_000;
pub const MAX_REPS: u32 = 32;

/// One comparison of two classes, after cropping.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub t: f64,
    pub std_error: f64,
    pub mean_a: f64,
    pub mean_b: f64,
    pub kept: u32,
    pub dropped: u32,
}

impl Pair {
    pub fn detected(&self) -> bool { self.t.abs() >= THRESHOLD }
    /// The effect size this comparison could have detected, in nanoseconds:
    /// what it takes to reach the threshold with the noise actually observed.
    pub fn limit_ns(&self) -> f64 { THRESHOLD * self.std_error }
    pub fn limit_frac(&self) -> f64 {
        if self.mean_a == 0.0 { 0.0 } else { self.limit_ns() / self.mean_a }
    }
    /// The difference actually measured, signed as b - a.
    pub fn effect_ns(&self) -> f64 { self.mean_b - self.mean_a }
}

/// One repetition: the question and its two controls, measured together.
#[derive(Clone, Copy, Debug)]
pub struct Rep {
    pub question: Pair,
    pub negative: Pair,
    pub positive: Pair,
}

pub struct Timing {
    base: Affine,
    fixed: U256,
    /// Samples per class per repetition.
    pub per_class: u32,
    pub reps_target: u32,
    /// Where each pair is cropped, as a fraction: 0.95 keeps the fastest 95 %.
    pub crop: f64,
    seed: u64,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    d: Vec<f64>,
    pub reps: Vec<Rep>,
    /// How many field multiplications class D does on top of class A's work.
    pub extra_fmuls: u32,
    /// What one field multiplication costs on this device, measured in `new`.
    pub fmul_ns: f64,
    /// What the extra work costs, from the same measurement: the size of the
    /// difference the positive control is asking the test to find.
    pub expected_effect_ns: f64,
}

/// Mean and sample variance of a slice, by Welford's method.
///
/// The textbook form, mean(x^2) - mean(x)^2, subtracts two numbers that are
/// nearly equal: with nanosecond timings around a million and tens of thousands
/// of samples it loses most of the variance to cancellation, and any statistic
/// built on it is wrong by as much.
fn mean_var(xs: &[f64]) -> (f64, f64) {
    if xs.is_empty() { return (0.0, 0.0); }
    let mut mean = 0.0f64;
    let mut m2 = 0.0f64;
    for (i, &x) in xs.iter().enumerate() {
        let d = x - mean;
        mean += d / (i + 1) as f64;
        m2 += d * (x - mean);
    }
    // The sample variance, dividing by n-1. The population form understates the
    // spread and so overstates |t|; Welch's test is defined on this one.
    let var = if xs.len() < 2 { 0.0 } else { (m2 / (xs.len() - 1) as f64).max(0.0) };
    (mean, var)
}

/// The value at a fraction of the way through a sorted copy of `xs`.
fn percentile(xs: &[f64], frac: f64) -> f64 {
    if xs.is_empty() { return f64::INFINITY; }
    let mut v = xs.to_vec();
    v.sort_by(|p, q| p.partial_cmp(q).unwrap_or(core::cmp::Ordering::Equal));
    let f = frac.clamp(0.0, 1.0);
    let idx = ((v.len() - 1) as f64 * f).round() as usize;
    v[idx.min(v.len() - 1)]
}

pub fn median(xs: &[f64]) -> f64 {
    if xs.is_empty() { return 0.0; }
    let mut v = xs.to_vec();
    v.sort_by(|p, q| p.partial_cmp(q).unwrap_or(core::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// Welch's t test on two classes, after cropping both at one threshold taken
/// from their pooled samples.
///
/// Cropping each class at its own percentile would move the two thresholds
/// apart exactly when the classes differ, which is the case the test is for.
/// One pooled threshold removes the stalls without touching the difference.
pub fn compare(a: &[f64], b: &[f64], crop: f64) -> Pair {
    let cut = if crop >= 1.0 {
        f64::INFINITY
    } else {
        let mut pooled = Vec::with_capacity(a.len() + b.len());
        pooled.extend_from_slice(a);
        pooled.extend_from_slice(b);
        percentile(&pooled, crop)
    };
    let ka: Vec<f64> = a.iter().copied().filter(|&x| x <= cut).collect();
    let kb: Vec<f64> = b.iter().copied().filter(|&x| x <= cut).collect();
    let dropped = (a.len() + b.len() - ka.len() - kb.len()) as u32;
    let (mean_a, var_a) = mean_var(&ka);
    let (mean_b, var_b) = mean_var(&kb);
    let se = if ka.len() < 2 || kb.len() < 2 {
        0.0
    } else {
        (var_a / ka.len() as f64 + var_b / kb.len() as f64).sqrt()
    };
    let t = if se == 0.0 { 0.0 } else { (mean_b - mean_a) / se };
    Pair {
        t,
        std_error: se,
        mean_a,
        mean_b,
        kept: (ka.len() + kb.len()) as u32,
        dropped,
    }
}

/// What a whole run came to.
#[derive(Clone, Copy, Debug)]
pub struct Summary {
    pub reps: u32,
    /// Median |t| of the question across repetitions.
    pub median_t: f64,
    /// How many repetitions crossed the threshold on the question.
    pub crossed: u32,
    /// How many crossed on the negative control, where none should.
    pub negative_crossed: u32,
    /// How many found the positive control's known difference.
    pub positive_detected: u32,
    pub median_limit_ns: f64,
    pub median_limit_frac: f64,
    pub median_positive_effect_ns: f64,
    pub mean_ns: f64,
    pub dropped: u32,
}

impl Timing {
    pub fn new(base: Affine, per_class: u32, reps: u32, crop: f64) -> Timing {
        let per_class = per_class.clamp(1, MAX_PER_CLASS);
        let reps = reps.clamp(1, MAX_REPS);
        let crop = if crop.is_finite() { crop.clamp(0.5, 1.0) } else { 1.0 };
        let fixed = U256::from_hex(FIXED_HEX).unwrap_or(u256::ONE);
        let (fmul_ns, extra_fmuls) = Self::calibrate(&base, &fixed);
        Timing {
            base,
            fixed,
            per_class,
            reps_target: reps,
            crop,
            // xorshift64*, seeded by a constant so a run is reproducible.
            seed: 0x9E37_79B9_7F4A_7C15,
            a: Vec::with_capacity(per_class as usize),
            b: Vec::with_capacity(per_class as usize),
            c: Vec::with_capacity(per_class as usize),
            d: Vec::with_capacity(per_class as usize),
            reps: Vec::new(),
            extra_fmuls,
            fmul_ns,
            expected_effect_ns: fmul_ns * extra_fmuls as f64,
        }
    }

    /// Measures one field multiplication and one scalar multiplication, then
    /// picks how much extra work the positive control should do: about one part
    /// in fifty of a scalar multiplication, which is coarse enough that a sound
    /// measurement must see it and fine enough that it is not the whole run.
    ///
    /// Both timings go through `black_box` so the optimiser cannot drop work
    /// whose result is thrown away.
    fn calibrate(base: &Affine, fixed: &U256) -> (f64, u32) {
        let x = u256::fadd(&k1::gx(), &u256::ONE);
        let y = k1::gy();
        // Warm up: the first calls pay for page faults and branch predictors.
        for _ in 0..64 { black_box(u256::fmul(black_box(&x), black_box(&y))); }
        let n = 20_000u32;
        let t0 = Instant::now();
        for _ in 0..n { black_box(u256::fmul(black_box(&x), black_box(&y))); }
        let fmul_ns = t0.elapsed().as_nanos() as f64 / n as f64;

        black_box(k1::scalar_mul(fixed, base));
        let t1 = Instant::now();
        for _ in 0..3 { black_box(k1::scalar_mul(black_box(fixed), black_box(base))); }
        let mul_ns = t1.elapsed().as_nanos() as f64 / 3.0;

        let want = mul_ns / 50.0;
        let count = if fmul_ns > 0.0 { (want / fmul_ns).round() as i64 } else { 0 };
        (fmul_ns, count.clamp(1, 100_000) as u32)
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn varying(&mut self) -> U256 {
        let mut bytes = [0u8; 32];
        for chunk in 0..4 {
            let r = self.next_rand();
            bytes[chunk * 8..chunk * 8 + 8].copy_from_slice(&r.to_be_bytes());
        }
        U256::from_be_bytes(&bytes)
    }

    /// The known extra work of class D: `extra_fmuls` field multiplications,
    /// chained so none of them can be hoisted out or skipped.
    fn extra_work(&self) -> U256 {
        let mut acc = k1::gy();
        let m = k1::gx();
        for _ in 0..self.extra_fmuls {
            acc = u256::fmul(black_box(&acc), black_box(&m));
        }
        acc
    }

    /// One sample of every class, in one order, so the four share whatever the
    /// device was doing at that moment.
    pub fn step(&mut self) -> bool {
        if self.done() { return true; }
        let fixed = self.fixed;
        let varying = self.varying();

        let t0 = Instant::now();
        black_box(k1::scalar_mul(black_box(&fixed), black_box(&self.base)));
        self.a.push(t0.elapsed().as_nanos() as f64);

        let t1 = Instant::now();
        black_box(k1::scalar_mul(black_box(&varying), black_box(&self.base)));
        self.b.push(t1.elapsed().as_nanos() as f64);

        let t2 = Instant::now();
        black_box(k1::scalar_mul(black_box(&fixed), black_box(&self.base)));
        self.c.push(t2.elapsed().as_nanos() as f64);

        let t3 = Instant::now();
        black_box(k1::scalar_mul(black_box(&fixed), black_box(&self.base)));
        black_box(self.extra_work());
        self.d.push(t3.elapsed().as_nanos() as f64);

        if self.a.len() >= self.per_class as usize { self.close_rep(); }
        self.done()
    }

    /// Reduces the finished repetition to its three comparisons and frees its
    /// samples, so memory does not grow with the repetition count.
    fn close_rep(&mut self) {
        let rep = Rep {
            question: compare(&self.a, &self.b, self.crop),
            negative: compare(&self.a, &self.c, self.crop),
            positive: compare(&self.a, &self.d, self.crop),
        };
        self.reps.push(rep);
        self.a.clear();
        self.b.clear();
        self.c.clear();
        self.d.clear();
    }

    pub fn done(&self) -> bool { self.reps.len() >= self.reps_target as usize }

    /// Samples taken in the repetition now running.
    pub fn samples_in_rep(&self) -> u32 { self.a.len() as u32 }
    pub fn reps_done(&self) -> u32 { self.reps.len() as u32 }

    pub fn summary(&self) -> Summary {
        let ts: Vec<f64> = self.reps.iter().map(|r| r.question.t.abs()).collect();
        let limits: Vec<f64> = self.reps.iter().map(|r| r.question.limit_ns()).collect();
        let fracs: Vec<f64> = self.reps.iter().map(|r| r.question.limit_frac()).collect();
        let effects: Vec<f64> = self.reps.iter().map(|r| r.positive.effect_ns()).collect();
        let means: Vec<f64> = self.reps.iter().map(|r| r.question.mean_a).collect();
        Summary {
            reps: self.reps.len() as u32,
            median_t: median(&ts),
            crossed: self.reps.iter().filter(|r| r.question.detected()).count() as u32,
            negative_crossed: self.reps.iter().filter(|r| r.negative.detected()).count() as u32,
            positive_detected: self.reps.iter().filter(|r| r.positive.detected()).count() as u32,
            median_limit_ns: median(&limits),
            median_limit_frac: median(&fracs),
            median_positive_effect_ns: median(&effects),
            mean_ns: median(&means),
            dropped: self.reps.iter().map(|r| r.question.dropped).sum(),
        }
    }

    /// Whether the run is worth reading at all: the negative control must stay
    /// below the threshold in every repetition, and the positive control must
    /// be found in more than half of them. A run that fails either says nothing
    /// about the operation, only about the device it ran on.
    pub fn trustworthy(&self) -> bool {
        if self.reps.is_empty() { return false; }
        let s = self.summary();
        s.negative_crossed == 0 && s.positive_detected * 2 > s.reps
    }

    /// One row per repetition, for whatever reads the run afterwards.
    pub fn csv(&self) -> String {
        let mut out = String::from(
            "# Curve Lab timing run. Welch t over interleaved classes, \
             cropped at a pooled percentile, replicated. A is a fixed scalar, \
             B varying, C the negative control (identical work), D the positive \
             control (A plus known extra work).\n");
        out.push_str(&format!(
            "# samples_per_class={} reps={} crop={:.3} extra_fmuls={} fmul_ns={:.2} expected_effect_ns={:.1}\n",
            self.per_class, self.reps_target, self.crop,
            self.extra_fmuls, self.fmul_ns, self.expected_effect_ns));
        out.push_str("rep,t_question,limit_ns,limit_frac,mean_a_ns,mean_b_ns,dropped,t_negative,t_positive,positive_effect_ns\n");
        for (i, r) in self.reps.iter().enumerate() {
            out.push_str(&format!(
                "{},{:.4},{:.3},{:.6},{:.1},{:.1},{},{:.4},{:.4},{:.1}\n",
                i + 1, r.question.t, r.question.limit_ns(), r.question.limit_frac(),
                r.question.mean_a, r.question.mean_b, r.question.dropped,
                r.negative.t, r.positive.t, r.positive.effect_ns()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_and_variance_are_the_sample_forms() {
        // 2, 4, 4, 4, 5, 5, 7, 9: mean 5, population variance 4, sample 32/7.
        let s = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let (m, v) = mean_var(&s);
        assert!((m - 5.0).abs() < 1e-12);
        assert!((v - 32.0 / 7.0).abs() < 1e-12, "var = {}", v);
        assert_eq!(mean_var(&[]), (0.0, 0.0));
        assert_eq!(mean_var(&[7.0]), (7.0, 0.0));
    }

    #[test]
    fn variance_survives_large_counts() {
        // Values near 10^9 with a spread of 1: mean(x^2) - mean(x)^2 in f64
        // loses the spread entirely at this offset.
        let n = 20_000;
        let vals: Vec<f64> = (0..n).map(|i| 1e9 + (i % 2) as f64).collect();
        let (_, v) = mean_var(&vals);
        let want = n as f64 / (4.0 * (n as f64 - 1.0));
        assert!((v - want).abs() < 1e-6, "var = {}", v);
        let mut sum = 0.0f64;
        let mut sq = 0.0f64;
        for &x in vals.iter() { sum += x; sq += x * x; }
        let naive = sq / n as f64 - (sum / n as f64).powi(2);
        assert!((naive - want).abs() > 0.01, "the naive form was accurate after all: {}", naive);
    }

    #[test]
    fn welch_matches_the_definition() {
        let a = [10.0, 12.0, 14.0, 16.0, 18.0];
        let b = [11.0, 13.0, 15.0, 17.0, 19.0];
        let p = compare(&a, &b, 1.0);
        assert!((p.mean_a - 14.0).abs() < 1e-12);
        assert!((p.mean_b - 15.0).abs() < 1e-12);
        let want_se = (10.0f64 / 5.0 + 10.0 / 5.0).sqrt();
        assert!((p.std_error - want_se).abs() < 1e-12);
        assert!((p.t - 1.0 / want_se).abs() < 1e-12);
        assert_eq!(p.dropped, 0);
        assert_eq!(p.kept, 10);
        // Identical classes carry no signal.
        let same = compare(&a, &a, 1.0);
        assert_eq!(same.t, 0.0);
        assert_eq!(same.limit_ns(), THRESHOLD * same.std_error);
    }

    /// The limit is the effect that would reach the threshold, so adding
    /// exactly that much must move the statistic by exactly the threshold.
    #[test]
    fn the_limit_is_the_effect_that_reaches_the_threshold() {
        let a: Vec<f64> = (0..64).map(|i| 1_000_000.0 + (i % 7) as f64 * 13.0).collect();
        let b: Vec<f64> = (0..64).map(|i| 1_000_000.0 + (i % 5) as f64 * 11.0).collect();
        let p = compare(&a, &b, 1.0);
        let limit = p.limit_ns();
        assert!(limit > 0.0);
        let shifted: Vec<f64> = b.iter().map(|x| x + limit).collect();
        let q = compare(&a, &shifted, 1.0);
        assert!(((q.t - p.t) - THRESHOLD).abs() < 1e-6, "moved by {}", q.t - p.t);
        // For equal variances and counts it is the documented 4.5 sigma sqrt(2/n).
        let s: Vec<f64> = (0..100).map(|i| (i % 10) as f64).collect();
        let r = compare(&s, &s, 1.0);
        let (_, var) = mean_var(&s);
        let want = THRESHOLD * var.sqrt() * (2.0 / 100.0f64).sqrt();
        assert!((r.limit_ns() - want).abs() < 1e-9, "{} against {}", r.limit_ns(), want);
        assert!((r.limit_frac() - want / r.mean_a).abs() < 1e-12);
    }

    /// Cropping must take the same threshold off both sides and must not be
    /// able to invent a difference where the classes agree.
    #[test]
    fn cropping_uses_one_pooled_threshold() {
        let mut a: Vec<f64> = vec![100.0; 99];
        a.push(10_000.0);
        let b: Vec<f64> = vec![100.0; 100];
        let kept_all = compare(&a, &b, 1.0);
        // The stall alone makes the classes look different.
        assert!(kept_all.t.abs() > 0.0);
        let cropped = compare(&a, &b, 0.95);
        assert!(cropped.dropped >= 1, "dropped {}", cropped.dropped);
        assert!((cropped.mean_a - 100.0).abs() < 1e-12);
        assert!((cropped.mean_b - 100.0).abs() < 1e-12);
        assert_eq!(cropped.t, 0.0);
        // A real difference survives the crop: both sides lose the same cut.
        let slow: Vec<f64> = (0..100).map(|i| 200.0 + (i % 3) as f64).collect();
        let fast: Vec<f64> = (0..100).map(|i| 100.0 + (i % 3) as f64).collect();
        let real = compare(&fast, &slow, 0.95);
        assert!(real.t > THRESHOLD, "t = {}", real.t);
    }

    #[test]
    fn percentile_and_median_pick_the_right_element() {
        let xs = [5.0, 1.0, 4.0, 2.0, 3.0];
        assert_eq!(percentile(&xs, 0.0), 1.0);
        assert_eq!(percentile(&xs, 1.0), 5.0);
        assert_eq!(percentile(&xs, 0.5), 3.0);
        assert_eq!(median(&xs), 3.0);
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
        assert!(percentile(&[], 0.5).is_infinite());
    }

    #[test]
    fn arguments_are_clamped_to_what_the_run_can_hold() {
        let t = Timing::new(k1::g(), 0, 0, f64::NAN);
        assert_eq!(t.per_class, 1);
        assert_eq!(t.reps_target, 1);
        assert_eq!(t.crop, 1.0);
        let t = Timing::new(k1::g(), MAX_PER_CLASS + 1, MAX_REPS + 1, 0.1);
        assert_eq!(t.per_class, MAX_PER_CLASS);
        assert_eq!(t.reps_target, MAX_REPS);
        assert_eq!(t.crop, 0.5);
        assert!(t.extra_fmuls >= 1);
        assert!(t.fmul_ns > 0.0, "a field multiplication took no time at all");
        assert!(t.expected_effect_ns > 0.0);
    }

    /// The measurement itself. Timings vary by machine, so nothing is asserted
    /// about the size of t, only that a run completes and answers finite
    /// numbers for every field the screen reads.
    #[test]
    fn a_short_run_replicates_and_reports() {
        let mut t = Timing::new(k1::g(), 3, 2, 0.95);
        let mut guard = 0;
        while !t.step() && guard < 200 { guard += 1; }
        assert!(t.done());
        assert_eq!(t.reps_done(), 2);
        assert_eq!(t.samples_in_rep(), 0, "the last repetition should have been closed");
        let s = t.summary();
        assert_eq!(s.reps, 2);
        assert!(s.median_t.is_finite());
        assert!(s.median_limit_ns.is_finite());
        assert!(s.median_limit_frac.is_finite());
        assert!(s.mean_ns > 0.0);
        assert!(s.crossed <= 2 && s.negative_crossed <= 2 && s.positive_detected <= 2);
        // Stepping past the target changes nothing.
        let before = t.reps_done();
        assert!(t.step());
        assert_eq!(t.reps_done(), before);
        // The CSV has a row per repetition under two comment lines and a header.
        let csv = t.csv();
        let rows: Vec<&str> = csv.trim_end().lines().collect();
        assert!(rows[0].starts_with('#'));
        assert!(rows[1].starts_with("# samples_per_class=3"));
        assert!(rows[2].starts_with("rep,t_question,"));
        assert_eq!(rows.len(), 5);
        assert!(rows[3].starts_with("1,"));
        assert_eq!(rows[3].split(',').count(), 10);
    }

    /// A run with nothing in it must not claim to be trustworthy.
    #[test]
    fn an_empty_run_is_not_trustworthy() {
        let t = Timing::new(k1::g(), 4, 1, 1.0);
        assert!(!t.trustworthy());
        assert_eq!(t.summary().reps, 0);
        assert_eq!(t.summary().median_t, 0.0);
    }
}
