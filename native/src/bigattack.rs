//! The same three searches, on secp256k1 itself.
//!
//! The toy curves in `toy` are small enough that a search ends, which is what
//! makes them teachable. They are also the reason the app read as though it
//! stopped at 63 bits. It does not: every walk here runs on the 256-bit curve
//! Bitcoin uses, with the real group arithmetic from `k1`, and the only thing
//! that changes with the slider is how wide the interval holding the key is.
//!
//! A search over a narrow interval ends, on the 256-bit curve, in seconds. A
//! search over the whole group does not end, and nothing here pretends it
//! does: the run keeps its measured rate, and the cost quote beside it says
//! what the size would take. That is the honest difference between a curve
//! being small and a key being guessable.

use crate::k1::{self, Affine};
use crate::u256::{self, U256};
use std::collections::HashMap;

/// The widest interval the engine takes: the whole group.
pub const MAX_BITS: u32 = 256;
pub const MIN_BITS: u32 = 1;

/// Entries the baby-step table is allowed. A 256-bit point key and a 256-bit
/// value cost 64 bytes before the map's own overhead, so this is about 17 MB
/// at the cap, the same order as the toy table's.
pub const TABLE_CAP_BITS: u32 = 18;
pub const BIG_TABLE_ENTRY_BYTES: u64 = 72;

/// The width of the interval the key is drawn from: 2^bits, or the group
/// order once that is larger than the group itself.
pub fn width(bits: u32) -> U256 {
    let b = bits.clamp(MIN_BITS, MAX_BITS);
    if b >= 256 {
        return u256::n();
    }
    let mut w = u256::ONE;
    for _ in 0..b {
        w = w.add(&w).0;
    }
    w
}

/// A key inside [1, 2^bits), derived from a seed so a run can be repeated.
/// It is not a secret and is not meant to be one: the point of the screen is
/// that the search finds it when the interval is narrow and never finds it
/// when the interval is the whole group.
pub fn key_from_seed(bits: u32, seed: u64) -> U256 {
    let h = crate::hashes::sha256(&seed.to_be_bytes());
    // Fold the digest down to the interval. A power-of-two width makes this a
    // mask, which is exact: no modulo bias to argue about.
    let mut k = U256::from_be_bytes(&h);
    let b = bits.clamp(MIN_BITS, MAX_BITS);
    if b < 256 {
        let mut mask = u256::ONE;
        for _ in 0..b {
            mask = mask.add(&mask).0;
        }
        let (m1, _) = mask.sub(&u256::ONE);
        k = U256([k.0[0] & m1.0[0], k.0[1] & m1.0[1], k.0[2] & m1.0[2], k.0[3] & m1.0[3]]);
    }
    // Zero is not a key. One is inside every interval, however narrow, so a
    // fold that lands on zero takes it rather than a second digest that might
    // not fit.
    if k.is_zero() {
        k = u256::ONE;
    }
    k
}

fn eq_pt(a: &Affine, b: &Affine) -> bool {
    a.inf == b.inf && (a.inf || (a.x.eq_u(&b.x) && a.y.eq_u(&b.y)))
}

// ---------------------------------------------------------------------------
// Exhaustive search on the real curve
// ---------------------------------------------------------------------------

pub struct BigBrute {
    pub target: Affine,
    pub bits: u32,
    cur: Affine,
    pub k: U256,
    pub found: Option<U256>,
    pub ops: u64,
    bound: U256,
}

impl BigBrute {
    pub fn new(target: Affine, bits: u32) -> BigBrute {
        BigBrute {
            target, bits, cur: Affine::INF, k: u256::ZERO,
            found: None, ops: 0, bound: width(bits),
        }
    }
    pub fn step(&mut self, budget: u32) -> usize {
        let g = k1::g();
        for _ in 0..budget {
            if self.done() { break; }
            self.k = self.k.add(&u256::ONE).0;
            self.cur = k1::add(&self.cur, &g);
            self.ops += 1;
            if eq_pt(&self.cur, &self.target) {
                self.found = Some(self.k);
            }
        }
        0
    }
    pub fn done(&self) -> bool { self.found.is_some() || !self.k.lt(&self.bound) }
}

// ---------------------------------------------------------------------------
// Baby-step giant-step on the real curve
// ---------------------------------------------------------------------------

pub struct BigBsgs {
    pub target: Affine,
    pub bits: u32,
    /// Baby steps held: 2^m_bits.
    pub m_bits: u32,
    pub m: U256,
    pub baby_built: u64,
    pub giants: u64,
    pub giant_total: u64,
    table: HashMap<[u64; 4], U256>,
    pub found: Option<U256>,
    pub ops: u64,
    neg_mg: Affine,
    cur_baby: Affine,
    cur_giant: Affine,
}

impl BigBsgs {
    pub fn new(target: Affine, bits: u32) -> BigBsgs {
        let b = bits.clamp(MIN_BITS, MAX_BITS);
        // The interval is a power of two, so its square root is exact: no
        // integer-sqrt routine to get wrong.
        let m_bits = b.div_ceil(2).min(TABLE_CAP_BITS);
        let m = width(m_bits);
        // How many giant steps cover the interval with this table.
        let giant_total = if b.saturating_sub(m_bits) >= 63 {
            u64::MAX
        } else {
            1u64 << b.saturating_sub(m_bits)
        };
        let neg_mg = k1::neg(&k1::scalar_mul(&m, &k1::g()));
        BigBsgs {
            target, bits: b, m_bits, m,
            baby_built: 0, giants: 0, giant_total,
            table: HashMap::new(), found: None, ops: 0,
            neg_mg, cur_baby: Affine::INF, cur_giant: target,
        }
    }
    pub fn table_len(&self) -> usize { self.table.len() }
    pub fn table_bytes(&self) -> u64 { self.table.len() as u64 * BIG_TABLE_ENTRY_BYTES }
    pub fn total_baby(&self) -> u64 { 1u64 << self.m_bits }

    pub fn step(&mut self, budget: u32) -> usize {
        let g = k1::g();
        for _ in 0..budget {
            if self.found.is_some() { break; }
            if self.baby_built < self.total_baby() {
                let pt = k1::add(&self.cur_baby, &g);
                self.cur_baby = pt;
                self.baby_built += 1;
                self.ops += 1;
                if !pt.inf {
                    self.table.entry(pt.x.0).or_insert(U256::from_u64(self.baby_built));
                }
            } else {
                if self.giants >= self.giant_total { break; }
                let pt = self.cur_giant;
                let i = self.giants;
                self.giants += 1;
                self.ops += 1;
                if !pt.inf {
                    if let Some(j) = self.table.get(&pt.x.0).copied() {
                        let k = u256::nadd(&u256::nmul(&U256::from_u64(i), &self.m), &j);
                        // Verified before it is reported, always: a matching x
                        // can be the point or its negative.
                        if eq_pt(&k1::scalar_mul(&k, &g), &self.target) {
                            self.found = Some(k);
                        }
                    }
                }
                self.cur_giant = k1::add(&self.cur_giant, &self.neg_mg);
            }
        }
        0
    }
    pub fn done(&self) -> bool {
        self.found.is_some()
            || (self.baby_built >= self.total_baby() && self.giants >= self.giant_total)
    }
}

// ---------------------------------------------------------------------------
// Pollard's kangaroo on the real curve
// ---------------------------------------------------------------------------

pub struct BigKangaroo {
    pub target: Affine,
    pub bits: u32,
    pub mean_jump_bits: u32,
    jumps: Vec<(U256, Affine)>,
    dp_mask: u64,
    tame: (Affine, U256),
    wild: (Affine, U256),
    tame_dp: HashMap<[u64; 4], U256>,
    wild_dp: HashMap<[u64; 4], U256>,
    pub found: Option<U256>,
    pub ops: u64,
    pub dp_hits: u64,
    pub budget_ops: u64,
}

impl BigKangaroo {
    pub fn new(target: Affine, bits: u32) -> BigKangaroo {
        let b = bits.clamp(MIN_BITS, MAX_BITS);
        let g = k1::g();
        // Pollard's choice: a mean hop of sqrt(w)/2 makes the two kangaroos
        // meet in about 2*sqrt(w) hops. The hops are powers of two, whose mean
        // is (2^L - 1)/L, so pick the L whose mean sits closest to that. Done
        // in the exponent, because sqrt(w) can be 2^127.
        let want_log2 = (b as f64) / 2.0 - 1.0;
        let mut len = 1usize;
        let mut best = f64::MAX;
        for l in 1..=160usize {
            let mean_log2 = l as f64 - (l as f64).log2();
            let d = (mean_log2 - want_log2).abs();
            if d < best { best = d; len = l; }
        }
        let mut jumps = Vec::with_capacity(len);
        let mut d = u256::ONE;
        for _ in 0..len {
            jumps.push((d, k1::scalar_mul(&d, &g)));
            d = d.add(&d).0;
        }
        // Store about 2^12 points of a run expected to be 2*sqrt(w) long.
        let expected_log2 = (b as f64) / 2.0 + 1.0;
        let dp_bits = (expected_log2 - 12.0).max(0.0).ceil() as u32;
        let dp_mask = if dp_bits == 0 { 0 } else { (1u64 << dp_bits.min(32)) - 1 };
        // The tame kangaroo starts in the middle of the interval.
        let half = width(b.saturating_sub(1).max(1));
        // A run that has not collided after this many hops has fallen into a
        // cycle rather than been unlucky. Capped, because 16*2*sqrt(2^256)
        // does not fit anywhere.
        let budget_ops = if expected_log2 + 4.0 >= 63.0 {
            u64::MAX
        } else {
            ((2f64.powf(expected_log2) * 16.0) as u64).max(1024)
        };
        BigKangaroo {
            target, bits: b, mean_jump_bits: len as u32,
            jumps, dp_mask,
            tame: (k1::scalar_mul(&half, &g), half),
            wild: (target, u256::ZERO),
            tame_dp: HashMap::new(), wild_dp: HashMap::new(),
            found: None, ops: 0, dp_hits: 0, budget_ops,
        }
    }
    pub fn table_len(&self) -> usize { self.tame_dp.len() + self.wild_dp.len() }
    pub fn table_bytes(&self) -> u64 { self.table_len() as u64 * BIG_TABLE_ENTRY_BYTES }

    fn hop(&self, pt: &Affine) -> (U256, Affine) {
        let idx = (pt.x.0[0] % self.jumps.len() as u64) as usize;
        self.jumps[idx]
    }
    fn distinguished(&self, pt: &Affine) -> bool {
        !pt.inf && (pt.x.0[0] & self.dp_mask) == 0
    }
    fn settle(&mut self, tame_dist: &U256, wild_dist: &U256) -> bool {
        let k = u256::nsub(tame_dist, wild_dist);
        if eq_pt(&k1::scalar_mul(&k, &k1::g()), &self.target) {
            self.found = Some(k);
            true
        } else {
            false
        }
    }

    pub fn step(&mut self, budget: u32) -> usize {
        for _ in 0..budget {
            if self.done() { break; }

            let (d, dp) = self.hop(&self.tame.0);
            let np = k1::add(&self.tame.0, &dp);
            self.tame = (np, u256::nadd(&self.tame.1, &d));
            self.ops += 1;
            if self.distinguished(&np) {
                self.dp_hits += 1;
                if let Some(wd) = self.wild_dp.get(&np.x.0).copied() {
                    let td = self.tame.1;
                    if self.settle(&td, &wd) { break; }
                }
                let td = self.tame.1;
                self.tame_dp.insert(np.x.0, td);
            }

            let (d, dp) = self.hop(&self.wild.0);
            let np = k1::add(&self.wild.0, &dp);
            self.wild = (np, u256::nadd(&self.wild.1, &d));
            self.ops += 1;
            if self.distinguished(&np) {
                self.dp_hits += 1;
                if let Some(td) = self.tame_dp.get(&np.x.0).copied() {
                    let wd = self.wild.1;
                    if self.settle(&td, &wd) { break; }
                }
                let wd = self.wild.1;
                self.wild_dp.insert(np.x.0, wd);
            }
        }
        0
    }
    pub fn done(&self) -> bool { self.found.is_some() || self.ops >= self.budget_ops }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point_for(k: u64) -> Affine {
        k1::scalar_mul(&U256::from_u64(k), &k1::g())
    }

    #[test]
    fn a_key_drawn_from_a_seed_stays_inside_its_interval() {
        for bits in [1u32, 8, 20, 32, 64, 128, 255] {
            let k = key_from_seed(bits, 7);
            assert!(!k.is_zero(), "{bits} bits gave zero");
            assert!(k.lt(&width(bits)), "{bits} bits escaped its interval");
        }
        // The whole group is the widest interval there is.
        assert!(width(256).eq_u(&u256::n()));
    }

    #[test]
    fn brute_force_finds_a_small_key_on_the_real_curve() {
        let mut run = BigBrute::new(point_for(37), 8);
        while !run.done() { run.step(64); }
        assert_eq!(run.found.map(|k| k.0[0]), Some(37));
        // 37 additions on secp256k1, not one more.
        assert_eq!(run.ops, 37);
    }

    #[test]
    fn baby_step_giant_step_finds_a_key_on_the_real_curve() {
        let secret = 50_021u64; // inside [1, 2^16)
        let mut run = BigBsgs::new(point_for(secret), 16);
        assert_eq!(run.total_baby(), 256);
        while !run.done() { run.step(256); }
        assert_eq!(run.found.map(|k| k.0[0]), Some(secret));
        assert!(run.ops < 600, "took {} operations", run.ops);
    }

    #[test]
    fn the_kangaroo_finds_a_key_on_the_real_curve() {
        let secret = 700_003u64; // inside [1, 2^20)
        let mut run = BigKangaroo::new(point_for(secret), 20);
        while !run.done() { run.step(512); }
        assert_eq!(run.found.map(|k| k.0[0]), Some(secret),
            "after {} hops", run.ops);
    }

    #[test]
    fn a_256_bit_interval_runs_on_the_real_curve_and_does_not_finish() {
        let secret = key_from_seed(256, 11);
        let target = k1::scalar_mul(&secret, &k1::g());
        let mut run = BigKangaroo::new(target, 256);
        run.step(200);
        assert_eq!(run.ops, 400, "each hop moves both herds");
        assert!(run.found.is_none());
        assert!(!run.done(), "a 256-bit interval must not report itself finished");
        // Every hop was real work on the real curve: the herds moved.
        assert!(!eq_pt(&run.tame.0, &k1::scalar_mul(&width(255), &k1::g())));

        // Baby-step giant-step is held to its table, and says so by never
        // covering the interval.
        let big = BigBsgs::new(target, 256);
        assert_eq!(big.m_bits, TABLE_CAP_BITS);
        assert_eq!(big.giant_total, u64::MAX);
    }
}
