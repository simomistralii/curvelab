//! Toy curves: group law, point enumeration, scalar-multiplication trace, and
//! the two attacks, all written so a single step can be taken at a time.
//!
//! STUB LAYER. Reference implementation behind `engine::Engine` until the real
//! crates land. Deliberately small: the point is to make the screens real, not
//! to be fast or constant-time.

use std::collections::HashMap;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Pt {
    pub x: u64,
    pub y: u64,
    pub inf: bool,
}

impl Pt {
    pub fn inf() -> Pt { Pt { x: 0, y: 0, inf: true } }
    pub fn new(x: u64, y: u64) -> Pt { Pt { x, y, inf: false } }
}

#[derive(Copy, Clone, Debug)]
pub struct Curve {
    pub p: u64,
    pub a: u64,
    pub b: u64,
    pub n: u64,
    pub gx: u64,
    pub gy: u64,
}

pub fn mulmod(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % (m as u128)) as u64
}

pub fn addmod(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 + b as u128) % (m as u128)) as u64
}

pub fn submod(a: u64, b: u64, m: u64) -> u64 {
    ((a as i128 - b as i128).rem_euclid(m as i128)) as u64
}

pub fn invmod(a: u64, m: u64) -> Option<u64> {
    let (mut t, mut newt) = (0i128, 1i128);
    let (mut r, mut newr) = (m as i128, (a % m) as i128);
    while newr != 0 {
        let q = r / newr;
        let tmp = t - q * newt; t = newt; newt = tmp;
        let tmp = r - q * newr; r = newr; newr = tmp;
    }
    if r != 1 { return None; }
    if t < 0 { t += m as i128; }
    Some(t as u64)
}

impl Curve {
    pub fn on_curve(&self, q: &Pt) -> bool {
        if q.inf { return true; }
        let lhs = mulmod(q.y, q.y, self.p);
        let rhs = addmod(addmod(mulmod(mulmod(q.x, q.x, self.p), q.x, self.p),
                                mulmod(self.a, q.x, self.p), self.p), self.b, self.p);
        lhs == rhs
    }

    pub fn neg(&self, q: &Pt) -> Pt {
        if q.inf { return Pt::inf(); }
        Pt::new(q.x, submod(0, q.y, self.p))
    }

    pub fn add(&self, p1: &Pt, p2: &Pt) -> Pt {
        if p1.inf { return *p2; }
        if p2.inf { return *p1; }
        let p = self.p;
        if p1.x == p2.x {
            if addmod(p1.y, p2.y, p) == 0 { return Pt::inf(); }
            // doubling
            let num = addmod(mulmod(3, mulmod(p1.x, p1.x, p), p), self.a, p);
            let den = mulmod(2, p1.y, p);
            let lam = match invmod(den, p) { Some(i) => mulmod(num, i, p), None => return Pt::inf() };
            let x3 = submod(submod(mulmod(lam, lam, p), p1.x, p), p2.x, p);
            let y3 = submod(mulmod(lam, submod(p1.x, x3, p), p), p1.y, p);
            return Pt::new(x3, y3);
        }
        let num = submod(p2.y, p1.y, p);
        let den = submod(p2.x, p1.x, p);
        let lam = match invmod(den, p) { Some(i) => mulmod(num, i, p), None => return Pt::inf() };
        let x3 = submod(submod(mulmod(lam, lam, p), p1.x, p), p2.x, p);
        let y3 = submod(mulmod(lam, submod(p1.x, x3, p), p), p1.y, p);
        Pt::new(x3, y3)
    }

    pub fn mul(&self, k: u64, base: &Pt) -> Pt {
        let mut r = Pt::inf();
        let mut acc = *base;
        let mut kk = k;
        while kk > 0 {
            if kk & 1 == 1 { r = self.add(&r, &acc); }
            acc = self.add(&acc, &acc);
            kk >>= 1;
        }
        r
    }

    pub fn points(&self) -> Vec<Pt> {
        let mut out = Vec::new();
        for x in 0..self.p {
            let rhs = addmod(addmod(mulmod(mulmod(x, x, self.p), x, self.p),
                                    mulmod(self.a, x, self.p), self.p), self.b, self.p);
            if rhs == 0 { out.push(Pt::new(x, 0)); continue; }
            // sqrt mod p (all our toy primes are 3 mod 4)
            let y = powmod(rhs, (self.p + 1) / 4, self.p);
            if mulmod(y, y, self.p) == rhs {
                out.push(Pt::new(x, y.min(self.p - y)));
                if y != self.p - y { out.push(Pt::new(x, self.p - y)); }
            }
        }
        out
    }
}

pub fn powmod(mut base: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1u64;
    base %= m;
    while e > 0 {
        if e & 1 == 1 { r = mulmod(r, base, m); }
        base = mulmod(base, base, m);
        e >>= 1;
    }
    r
}

pub fn toy_curve(bits: u32) -> Option<Curve> {
    let table = [
        Curve { p: 4099, a: 3, b: 11, n: 4027, gx: 0, gy: 930 },
        Curve { p: 16411, a: 2, b: 11, n: 16339, gx: 0, gy: 8036 },
        Curve { p: 65539, a: 0, b: 11, n: 65287, gx: 2, gy: 29831 },
        Curve { p: 262147, a: 0, b: 2, n: 262657, gx: 2, gy: 103214 },
        Curve { p: 1048583, a: 3, b: 6, n: 1047667, gx: 0, gy: 405977 },
    ];
    let idx = match bits {
        0..=13 => 0,
        14..=15 => 1,
        16..=17 => 2,
        18..=19 => 3,
        _ => 4,
    };
    Some(table[idx])
}

pub fn visual_curve() -> Curve {
    Curve { p: 97, a: 2, b: 3, n: 100, gx: 3, gy: 6 }
}

/// One step of a scalar-multiplication trace, for the visualiser.
pub struct TraceStep {
    pub op: &'static str,
    pub bit: i32,
    pub from: Pt,
    pub to: Pt,
    pub accum: Pt,
}

pub fn mul_trace(c: &Curve, base: &Pt, k: u64) -> Vec<TraceStep> {
    let mut steps = Vec::new();
    let mut acc = Pt::inf();
    let mut cur = *base;
    let bits = 64 - k.leading_zeros();
    for i in (0..bits).rev() {
        let before = acc;
        acc = c.add(&acc, &acc);
        steps.push(TraceStep {
            op: if before.inf { "start" } else { "double" },
            bit: i as i32,
            from: before,
            to: acc,
            accum: acc,
        });
        if (k >> i) & 1 == 1 {
            let before = acc;
            acc = c.add(&acc, &cur);
            steps.push(TraceStep { op: "add", bit: i as i32, from: before, to: acc, accum: acc });
        }
    }
    steps
}

// ---------------------------------------------------------------------------
// Exhaustive search, one step at a time (the baseline the others beat)
// ---------------------------------------------------------------------------

pub struct BruteForce {
    pub c: Curve,
    pub base: Pt,
    pub target: Pt,
    pub cur: Pt,
    pub k: u64,
    pub found: Option<u64>,
    pub ops: u64,
}

impl BruteForce {
    pub fn new(c: Curve, base: Pt, target: Pt) -> BruteForce {
        BruteForce { c, base, target, cur: Pt::inf(), k: 0, found: None, ops: 0 }
    }
    pub fn step(&mut self, budget: u32) -> Vec<(Pt, &'static str)> {
        let mut touched = Vec::new();
        for _ in 0..budget {
            if self.found.is_some() { break; }
            self.k += 1;
            self.cur = self.c.add(&self.cur, &self.base);
            self.ops += 1;
            if self.cur == self.target { self.found = Some(self.k); }
            touched.push((self.cur, "brute"));
            if self.k >= self.c.n { break; }
        }
        touched
    }
    pub fn done(&self) -> bool { self.found.is_some() || self.k >= self.c.n }
}

// ---------------------------------------------------------------------------
// Baby-step giant-step, one step at a time
// ---------------------------------------------------------------------------

pub struct Bsgs {
    pub c: Curve,
    pub base: Pt,
    pub target: Pt,
    pub m: u64,
    pub baby_built: u64,
    pub giants: u64,
    pub table: HashMap<(u64, u64), u64>,
    pub found: Option<u64>,
    pub ops: u64,
    neg_m_p: Pt,
    cur_baby: Pt,
    cur_giant: Pt,
}

impl Bsgs {
    pub fn new(c: Curve, base: Pt, target: Pt) -> Bsgs {
        let mut m = 1u64;
        while m * m < c.n { m += 1; }
        let neg_m_p = c.neg(&c.mul(m, &base));
        Bsgs {
            c, base, target, m,
            baby_built: 0, giants: 0,
            table: HashMap::new(), found: None, ops: 0,
            neg_m_p, cur_baby: Pt::inf(), cur_giant: target,
        }
    }

    pub fn total_baby(&self) -> u64 { self.m }

    /// Take up to `budget` steps. Returns the points touched in this batch.
    pub fn step(&mut self, budget: u32) -> Vec<(Pt, &'static str)> {
        let mut touched = Vec::new();
        for _ in 0..budget {
            if self.found.is_some() { break; }
            if self.baby_built < self.m {
                // baby step j computes j*P; cur_baby starts at the identity
                let pt = self.c.add(&self.cur_baby, &self.base);
                self.cur_baby = pt;
                self.baby_built += 1;
                let j = self.baby_built;
                self.ops += 1;
                if !pt.inf {
                    self.table.entry((pt.x, pt.y)).or_insert(j);
                }
                touched.push((pt, "baby"));
            } else {
                let i = self.giants;
                if i > self.m {
                    break;
                }
                let pt = self.cur_giant;
                self.giants += 1;
                self.ops += 1;
                if !pt.inf {
                    if let Some(j) = self.table.get(&(pt.x, pt.y)).copied() {
                        let k = addmod(mulmod(i, self.m, self.c.n), j, self.c.n);
                        // verify before reporting, always
                        let check = self.c.mul(k, &self.base);
                        if check == self.target {
                            self.found = Some(k);
                        }
                    }
                }
                self.cur_giant = self.c.add(&pt, &self.neg_m_p);
                touched.push((pt, "giant"));
            }
        }
        touched
    }

    pub fn done(&self) -> bool { self.found.is_some() || self.giants > self.m }
}

// ---------------------------------------------------------------------------
// Pollard's kangaroo, one hop at a time
// ---------------------------------------------------------------------------

pub struct Kangaroo {
    pub c: Curve,
    pub base: Pt,
    pub target: Pt,
    pub bound: u64,
    tame: (Pt, u64),
    wild: (Pt, u64),
    tame_seen: HashMap<(u64, u64), u64>,
    pub found: Option<u64>,
    pub ops: u64,
    pub jumps: u32,
}

fn jump_set(c: &Curve, jumps: u32) -> Vec<u64> {
    // Deterministic small jump distances; average jump is about 2^(bits/2)/2.
    let mut v = Vec::new();
    let mut s = 1u64;
    for _ in 0..jumps {
        v.push(s % c.n);
        s = addmod(mulmod(s, 2, c.n), 1, c.n);
    }
    v
}

impl Kangaroo {
    pub fn new(c: Curve, base: Pt, target: Pt, bound: u64) -> Kangaroo {
        let jumps = 12;
        let js = jump_set(&c, jumps);
        let _ = js;
        Kangaroo {
            c, base, target, bound,
            tame: (c.mul(bound / 2, &base), bound / 2),
            wild: (target, 0),
            tame_seen: HashMap::new(),
            found: None, ops: 0, jumps,
        }
    }

    fn jump(&self, pt: &Pt) -> u64 {
        let idx = (pt.x % self.jumps as u64) as u32;
        let mut s = 1u64;
        for _ in 0..=idx {
            s = addmod(mulmod(s, 2, self.c.n), 1, self.c.n);
        }
        s
    }

    pub fn step(&mut self, budget: u32) -> Vec<(Pt, &'static str)> {
        let mut touched = Vec::new();
        for _ in 0..budget {
            if self.found.is_some() || self.ops > self.bound.saturating_mul(8).max(64) { break; }
            // tame hop
            let d = self.jump(&self.tame.0);
            let np = self.c.add(&self.tame.0, &self.c.mul(d, &self.base));
            self.tame = (np, addmod(self.tame.1, d, self.c.n));
            self.ops += 1;
            if !np.inf {
                self.tame_seen.entry((np.x, np.y)).or_insert(self.tame.1);
            }
            touched.push((np, "tame"));
            // wild hop
            let d = self.jump(&self.wild.0);
            let np = self.c.add(&self.wild.0, &self.c.mul(d, &self.base));
            self.wild = (np, addmod(self.wild.1, d, self.c.n));
            self.ops += 1;
            if !np.inf {
                if let Some(t) = self.tame_seen.get(&(np.x, np.y)).copied() {
                    let k = submod(t, self.wild.1, self.c.n);
                    let check = self.c.mul(k, &self.base);
                    if check == self.target {
                        self.found = Some(k);
                        touched.push((np, "meet"));
                        break;
                    }
                }
            }
            touched.push((np, "wild"));
        }
        touched
    }

    pub fn done(&self) -> bool { self.found.is_some() || self.ops > self.bound.saturating_mul(8).max(64) }
}
