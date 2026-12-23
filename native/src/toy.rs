//! Toy curves: group law, point enumeration, scalar-multiplication trace, and
//! the three attacks, all written so a single step can be taken at a time.
//!
//! STUB LAYER. Reference implementation behind `engine::Engine` until the real
//! crates land. Small on purpose: the point is to make the screens real, and to
//! be honest about cost, not to be fast or constant-time.
//!
//! Everything here is u64: the field prime, the coordinates and the group
//! order. Products go through u128, so a prime up to 2^64 would work, but the
//! group order is reported to the UI as a JSON number that Kotlin reads into a
//! signed 64-bit Long, so the ceiling is 63 bits.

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

/// The most points a batch of `step` calls will hand back for drawing. The UI
/// draws at most a screenful; collecting a million of them would cost more than
/// the search itself.
pub const TRACE_MAX: usize = 64;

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
    if m == 0 { return None; }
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

/// Integer square root: the largest x with x*x <= n. No x*x is ever formed, so
/// nothing overflows for n close to 2^64.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 { return n; }
    let mut x = (n as f64).sqrt() as u64;
    // The floating-point estimate is within one or two either way; walk to the
    // exact answer with divisions rather than products.
    while x > 1 && n / x < x { x -= 1; }
    while x < u64::MAX && n / (x + 1) >= x + 1 { x += 1; }
    x
}

/// The smallest x with x*x >= n.
pub fn ceil_sqrt(n: u64) -> u64 {
    let r = isqrt(n);
    if r.checked_mul(r).map_or(true, |sq| sq < n) { r + 1 } else { r }
}

pub fn powmod(mut base: u64, mut e: u64, m: u64) -> u64 {
    if m <= 1 { return 0; }
    let mut r = 1u64;
    base %= m;
    while e > 0 {
        if e & 1 == 1 { r = mulmod(r, base, m); }
        base = mulmod(base, base, m);
        e >>= 1;
    }
    r
}

/// Square root modulo an odd prime, or None when there is none.
///
/// The fast path a^((p+1)/4) only works for p = 3 (mod 4). The visualiser's
/// curve is over F_97, and 97 is 1 (mod 4), so the general Tonelli-Shanks case
/// is not optional: without it the point list comes back nearly empty.
pub fn sqrt_mod(a: u64, p: u64) -> Option<u64> {
    if p == 2 { return Some(a % 2); }
    if p < 2 { return None; }
    let a = a % p;
    if a == 0 { return Some(0); }
    if powmod(a, (p - 1) / 2, p) != 1 { return None; }
    if p % 4 == 3 {
        let r = powmod(a, ((p as u128 + 1) / 4) as u64, p);
        return if mulmod(r, r, p) == a { Some(r) } else { None };
    }
    // p - 1 = q * 2^s with q odd.
    let mut q = p - 1;
    let mut s = 0u32;
    while q % 2 == 0 { q /= 2; s += 1; }
    // Any quadratic non-residue will do as the generator of the 2-part.
    let mut z = 2u64;
    while z < p && powmod(z, (p - 1) / 2, p) != p - 1 { z += 1; }
    if z >= p { return None; }
    let mut m = s;
    let mut c = powmod(z, q, p);
    let mut t = powmod(a, q, p);
    let mut r = powmod(a, (q + 1) / 2, p);
    while t != 1 {
        let mut i = 0u32;
        let mut t2 = t;
        while t2 != 1 {
            t2 = mulmod(t2, t2, p);
            i += 1;
            if i == m { return None; }
        }
        let b = powmod(c, 1u64 << (m - i - 1), p);
        m = i;
        c = mulmod(b, b, p);
        t = mulmod(t, c, p);
        r = mulmod(r, b, p);
    }
    if mulmod(r, r, p) == a { Some(r) } else { None }
}

impl Curve {
    pub fn rhs(&self, x: u64) -> u64 {
        addmod(addmod(mulmod(mulmod(x, x, self.p), x, self.p),
                      mulmod(self.a, x, self.p), self.p), self.b, self.p)
    }

    pub fn on_curve(&self, q: &Pt) -> bool {
        if q.inf { return true; }
        if q.x >= self.p || q.y >= self.p { return false; }
        mulmod(q.y, q.y, self.p) == self.rhs(q.x)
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

    /// Every affine point, for the visualiser. Enumerating the field is only
    /// meaningful for a curve small enough to draw, so a larger one gives back
    /// an empty list instead of looping over 2^63 x values.
    pub fn points(&self) -> Vec<Pt> {
        if self.p > POINTS_MAX_P { return Vec::new(); }
        let mut out = Vec::new();
        for x in 0..self.p {
            let rhs = self.rhs(x);
            if rhs == 0 { out.push(Pt::new(x, 0)); continue; }
            if let Some(y) = sqrt_mod(rhs, self.p) {
                let other = self.p - y;
                out.push(Pt::new(x, y.min(other)));
                if y != other { out.push(Pt::new(x, y.max(other))); }
            }
        }
        out
    }
}

/// The largest prime whose points are enumerated for drawing.
pub const POINTS_MAX_P: u64 = 1 << 16;

/// The smallest and largest curve the attack engine will build. The low end is
/// where a curve stops having enough points to be interesting; the high end is
/// where the order stops fitting in a signed 64-bit integer, which is what the
/// UI reads it into.
pub const MIN_BITS: u32 = 8;
pub const MAX_BITS: u32 = 63;

const fn c(p: u64, a: u64, b: u64, n: u64, gx: u64, gy: u64) -> Curve {
    Curve { p, a, b, n, gx, gy }
}

/// One curve per bit size from MIN_BITS to MAX_BITS, indexed by bits-MIN_BITS.
///
/// Every row was generated and then checked independently: p is prime and 3
/// (mod 4), the curve is non-singular, G is on it, the order n is prime, n*G is
/// the identity, n lies in the Hasse interval around p, and n has exactly the
/// stated number of bits. A prime order means every affine point generates, so
/// the discrete logarithm of any target really is a number in [1, n].
#[rustfmt::skip]
pub const CURVES: [Curve; (MAX_BITS - MIN_BITS + 1) as usize] = [
    c(163, 0, 11, 181, 3, 53), // 8 bits
    c(419, 3, 6, 409, 2, 82), // 9 bits
    c(919, 0, 15, 919, 1, 4), // 10 bits
    c(1907, 7, 18, 1913, 2, 227), // 11 bits
    c(2999, 4, 1, 3011, 0, 1), // 12 bits
    c(6067, 7, 7, 6037, 0, 534), // 13 bits
    c(9511, 4, 8, 9467, 0, 543), // 14 bits
    c(23251, 4, 4, 23297, 0, 2), // 15 bits
    c(58831, 6, 10, 59107, 0, 4790), // 16 bits
    c(130927, 1, 1, 130657, 0, 1), // 17 bits
    c(191999, 7, 7, 191297, 0, 65001), // 18 bits
    c(320647, 2, 8, 320669, 0, 74238), // 19 bits
    c(831139, 6, 15, 831881, 1, 397003), // 20 bits
    c(1961363, 4, 11, 1962911, 0, 969856), // 21 bits
    c(4109383, 6, 9, 4109689, 0, 3), // 22 bits
    c(5371631, 4, 18, 5370679, 0, 1667171), // 23 bits
    c(9824999, 1, 17, 9826433, 0, 1501340), // 24 bits
    c(19518727, 6, 16, 19510553, 0, 4), // 25 bits
    c(59092531, 5, 12, 59086957, 2, 6922587), // 26 bits
    c(122989787, 7, 7, 122994551, 2, 37960117), // 27 bits
    c(151053659, 2, 5, 151071859, 0, 15274951), // 28 bits
    c(490527119, 1, 5, 490550537, 0, 47665933), // 29 bits
    c(563139527, 3, 7, 563114813, 0, 125206000), // 30 bits
    c(1831467331, 5, 16, 1831484339, 0, 4), // 31 bits
    c(2427736111, 0, 15, 2427659161, 1, 4), // 32 bits
    c(4749478687, 4, 14, 4749554827, 2, 888758986), // 33 bits
    c(8971708331, 1, 8, 8971729769, 3, 3893375492), // 34 bits
    c(23898835927, 6, 16, 23898744319, 0, 4), // 35 bits
    c(60284326763, 1, 11, 60284235371, 2, 18361070520), // 36 bits
    c(119703578299, 0, 13, 119704236277, 1, 23271837685), // 37 bits
    c(253171499467, 1, 6, 253171760497, 0, 93291704073), // 38 bits
    c(410915900167, 6, 10, 410915937629, 1, 89919361198), // 39 bits
    c(950464248367, 7, 10, 950465483677, 1, 398678505840), // 40 bits
    c(1220346248687, 2, 5, 1220346126089, 1, 95225377241), // 41 bits
    c(3975490313779, 2, 4, 3975488436547, 0, 2), // 42 bits
    c(5519561019151, 3, 8, 5519560441517, 0, 1475879671149), // 43 bits
    c(17111285449471, 1, 17, 17111281695331, 0, 1277925350063), // 44 bits
    c(26393008266347, 4, 15, 26393013008051, 2, 4880641062798), // 45 bits
    c(39981503566171, 2, 18, 39981502407971, 2, 9880025690782), // 46 bits
    c(126780845091983, 4, 9, 126780827082187, 0, 3), // 47 bits
    c(239607324718219, 7, 15, 239607352392701, 3, 105744567114593), // 48 bits
    c(544683295066387, 6, 8, 544683290018111, 1, 225038529355175), // 49 bits
    c(663257421004699, 0, 3, 663257383577947, 1, 2), // 50 bits
    c(1884515373438371, 4, 14, 1884515340799579, 0, 924300945435143), // 51 bits
    c(3439523646490627, 0, 14, 3439523593020817, 1, 481851535886026), // 52 bits
    c(6686229321881831, 5, 4, 6686229377190739, 0, 2), // 53 bits
    c(15261633747333247, 7, 2, 15261633746118623, 0, 6285984161086787), // 54 bits
    c(20412135466311767, 6, 18, 20412135576081631, 0, 7278391695176164), // 55 bits
    c(64013008961378863, 6, 17, 64013008930419469, 0, 1701236348964407), // 56 bits
    c(78546715723664411, 1, 12, 78546715668572117, 0, 28534955027533480), // 57 bits
    c(286395104213248627, 2, 8, 286395104072049893, 7, 98421733200210503), // 58 bits
    c(484951427454433243, 6, 9, 484951426088729429, 0, 3), // 59 bits
    c(968757162491310671, 4, 6, 968757162455984623, 0, 206101121470785237), // 60 bits
    c(1604992988647929667, 3, 18, 1604992989154281521, 3, 718698957209199107), // 61 bits
    c(4608251153169323783, 1, 7, 4608251153946585569, 1, 3), // 62 bits
    c(8628560327012093059, 3, 17, 8628560328967668079, 1, 2914561131631649856), // 63 bits
];

/// The curve for a requested size, or None when the size is outside the range
/// the engine can honestly build. The old table silently handed back its
/// largest curve for anything above 20 bits, so a 128-bit request looked like
/// it had been honoured and then finished in milliseconds.
pub fn toy_curve(bits: u32) -> Option<Curve> {
    if bits < MIN_BITS || bits > MAX_BITS { return None; }
    Some(CURVES[(bits - MIN_BITS) as usize])
}

/// The curve the Visualiser and the trace draw: y^2 = x^3 + 7 over F_97, the
/// same equation as secp256k1 over a field small enough to plot.
///
/// The curve this used to be, y^2 = x^3 + 2x + 3 over F_97, has 100 points and
/// is not cyclic: it is Z/10 x Z/10, so no point generates it, and the
/// generator it named, (3, 6), has order 5. The trace therefore walked five
/// points however large the scalar was. This curve has 79 points, 79 is prime,
/// and so every affine point generates the whole group.
pub fn visual_curve() -> Curve {
    Curve { p: 97, a: 0, b: 7, n: 79, gx: 1, gy: 28 }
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
    let cur = *base;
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
// What each attack costs
// ---------------------------------------------------------------------------

/// Expected and worst-case group operations for an attack on a group of order
/// `n`, and the peak table size in entries. These are the numbers the UI should
/// quote; they are what the step loops below actually do.
///
/// - brute force walks k = 1, 2, 3, ... so it expects (n+1)/2 additions and at
///   worst n. No table.
/// - baby-step giant-step builds a table of m = min(ceil(sqrt(n)), cap) points,
///   then takes up to ceil(n/m) giant steps. The total is m + n/m, smallest at
///   m = sqrt(n) where it is 2*sqrt(n); the giant phase stops halfway on
///   average, so the expectation is m + n/(2m), or 1.5*sqrt(n) uncapped.
/// - Pollard's kangaroo over an interval of width w expects about 2*sqrt(w)
///   hops with a mean jump of sqrt(w)/2, plus about one distinguished-point
///   interval before the collision is noticed. It needs no table proportional
///   to sqrt(w), which is the whole reason to prefer it on a phone.
pub struct Cost {
    pub expected_ops: f64,
    pub worst_ops: f64,
    pub table_entries: u64,
}

/// Bytes a baby-step table entry costs: two u64 coordinates and a u64 index,
/// plus the hash map's own per-entry overhead. Measured against the standard
/// library's open-addressing map, which keeps one control byte per slot and
/// runs at seven-eighths load at most.
pub const TABLE_ENTRY_BYTES: u64 = 40;

/// The most baby steps BSGS will store. Above this the table stops fitting in
/// a phone's heap, so m stays here and the giant phase grows instead: still
/// exactly the same algorithm and the same answer, just no longer O(sqrt(n)).
pub const BSGS_TABLE_CAP: u64 = 1 << 20;

pub fn cost(kind: &str, n: u64) -> Cost {
    let nf = n as f64;
    match kind {
        "brute" => Cost {
            expected_ops: (nf + 1.0) / 2.0,
            worst_ops: nf,
            table_entries: 0,
        },
        "kangaroo" => Cost {
            // The interval is the whole group here, so w = n.
            expected_ops: 2.0 * nf.sqrt(),
            worst_ops: kangaroo_budget(n) as f64,
            table_entries: KANGAROO_TABLE_TARGET,
        },
        _ => {
            let m = bsgs_table_size(n);
            let mf = m as f64;
            Cost {
                expected_ops: mf + nf / (2.0 * mf),
                worst_ops: mf + (nf / mf).ceil(),
                table_entries: m,
            }
        }
    }
}

/// The same costs for a size given in bits, including sizes this engine will
/// never run.
///
/// `cost` takes the order of a real curve, which stops at 63 bits because the
/// order has to fit a u64 and cross the JNI boundary as a JSON number. A
/// person moving a slider to 256 is asking a different question: not "what
/// will this run do" but "what would it take", and that question has an answer
/// at any size. The formulas are the ones above, over n = 2^bits in f64, so
/// the quote above the ceiling is continuous with the quote below it.
///
/// The BSGS table cap is applied here too: above about 40 bits the table stops
/// growing and the giant phase grows instead, so the honest quote is not
/// sqrt(n) but m + n/(2m) with m held at the cap. The result is a projection
/// and never a measurement.
pub fn cost_for_bits(kind: &str, bits: u32) -> Cost {
    let nf = 2f64.powi(bits as i32);
    match kind {
        "brute" => Cost {
            expected_ops: (nf + 1.0) / 2.0,
            worst_ops: nf,
            table_entries: 0,
        },
        "kangaroo" => Cost {
            expected_ops: 2.0 * nf.sqrt(),
            // The budget this engine would allow is a u64 quantity, so above
            // the ceiling only the expectation is quoted.
            worst_ops: f64::NAN,
            table_entries: KANGAROO_TABLE_TARGET,
        },
        _ => {
            let m = nf.sqrt().ceil().min(BSGS_TABLE_CAP as f64).max(1.0);
            Cost {
                expected_ops: m + nf / (2.0 * m),
                worst_ops: m + (nf / m).ceil(),
                table_entries: m as u64,
            }
        }
    }
}

/// The baby-step count BSGS will use for a group of this size.
pub fn bsgs_table_size(n: u64) -> u64 {
    ceil_sqrt(n.max(1)).clamp(1, BSGS_TABLE_CAP)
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
            if self.done() { break; }
            self.k += 1;
            self.cur = self.c.add(&self.cur, &self.base);
            self.ops += 1;
            if self.cur == self.target { self.found = Some(self.k); }
            if touched.len() < TRACE_MAX { touched.push((self.cur, "brute")); }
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
    /// How many giant steps cover the whole group with this table size.
    pub giant_total: u64,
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
    /// Setting up costs about 2*log2(m) group operations for m*P, which `ops`
    /// does not count: `ops` is the stepping work the Race screen compares
    /// against the theoretical curve.
    pub fn new(c: Curve, base: Pt, target: Pt) -> Bsgs {
        // ceil(sqrt(n)) by integer square root. Walking m up one at a time, as
        // this did before, is itself a sqrt(n) loop, and m*m overflows u64 for
        // an order near 2^64.
        let m = bsgs_table_size(c.n);
        // Giant step i covers k in [i*m + 1, i*m + m], so ceil(n/m) of them
        // cover [1, n]. n is below 2^63 and m is at least 1, so this is exact.
        let giant_total = c.n.div_ceil(m.max(1)).max(1);
        let neg_m_p = c.neg(&c.mul(m, &base));
        Bsgs {
            c, base, target, m, giant_total,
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
                if touched.len() < TRACE_MAX { touched.push((pt, "baby")); }
            } else {
                if self.giants >= self.giant_total { break; }
                let i = self.giants;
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
                if touched.len() < TRACE_MAX { touched.push((pt, "giant")); }
            }
        }
        touched
    }

    pub fn done(&self) -> bool { self.found.is_some() || self.giants >= self.giant_total }

    pub fn table_bytes(&self) -> u64 { self.table.len() as u64 * TABLE_ENTRY_BYTES }
}

// ---------------------------------------------------------------------------
// Pollard's kangaroo, one hop at a time
// ---------------------------------------------------------------------------

/// About how many distinguished points each herd should store. The point of the
/// kangaroo is that it needs almost no memory, so the distinguished-point
/// spacing is chosen from the expected run length to keep the tables near this
/// size however large the interval is.
pub const KANGAROO_TABLE_TARGET: u64 = 1 << 12;

/// How many hops a kangaroo run is allowed before it gives up, as a multiple of
/// the expected 2*sqrt(w). A run that has not collided after this has almost
/// certainly fallen into a cycle rather than being unlucky.
pub fn kangaroo_budget(bound: u64) -> u64 {
    let expected = 2.0 * (bound.max(1) as f64).sqrt();
    ((expected * 16.0) as u64).max(1024)
}

pub struct Kangaroo {
    pub c: Curve,
    pub base: Pt,
    pub target: Pt,
    /// The width of the interval the exponent is assumed to lie in.
    pub bound: u64,
    /// Average hop length, about sqrt(bound)/2.
    pub mean_jump: u64,
    /// (distance, distance*base) for each hop index.
    jumps: Vec<(u64, Pt)>,
    /// A point is distinguished when x & dp_mask == 0.
    dp_mask: u64,
    tame: (Pt, u64),
    wild: (Pt, u64),
    tame_dp: HashMap<(u64, u64), u64>,
    wild_dp: HashMap<(u64, u64), u64>,
    pub found: Option<u64>,
    pub ops: u64,
    pub dp_hits: u64,
    pub budget_ops: u64,
}

impl Kangaroo {
    pub fn new(c: Curve, base: Pt, target: Pt, bound: u64) -> Kangaroo {
        let bound = bound.max(1);
        // Pollard's choice: a mean hop of sqrt(w)/2 makes the two kangaroos
        // meet in about 2*sqrt(w) hops. The hop distances are powers of two, so
        // the mean of the set {1, 2, .., 2^(L-1)} is (2^L - 1)/L; pick the L
        // whose mean is closest to the target. The old code used a fixed set of
        // twelve distances with a mean near 2^11 whatever the interval was,
        // which cannot cross an interval wider than about 2^22.
        let want = (isqrt(bound) / 2).max(1);
        let mut len = 1usize;
        let mut best = u64::MAX;
        for l in 1..=48usize {
            let mean = ((1u128 << l) - 1) / l as u128;
            let d = if mean > want as u128 { mean - want as u128 } else { want as u128 - mean };
            if d < best as u128 { best = d as u64; len = l; }
        }
        let mut jumps = Vec::with_capacity(len);
        let mut mean_total: u128 = 0;
        for i in 0..len {
            let d = 1u64 << i;
            mean_total += d as u128;
            jumps.push((d % c.n.max(1), c.mul(d, &base)));
        }
        let mean_jump = (mean_total / len as u128) as u64;

        // Keep the stored tables near KANGAROO_TABLE_TARGET entries: store one
        // point in 2^dp_bits, where the run is expected to be 2*sqrt(w) long.
        let expected = 2.0 * (bound as f64).sqrt();
        let spacing = (expected / KANGAROO_TABLE_TARGET as f64).max(1.0);
        let dp_bits = (spacing.log2().ceil() as u32).min(32);
        let dp_mask = if dp_bits == 0 { 0 } else { (1u64 << dp_bits) - 1 };

        // The tame kangaroo starts in the middle of the interval and the wild
        // one at the target. Both trails are recorded at their distinguished
        // points, so a collision is seen whichever herd arrives second. Keeping
        // only the tame trail still finds the key, because the hop distances
        // are taken modulo n and the trail therefore wanders the whole group,
        // but then the detection depends on storing every point it touches.
        let tame_start = bound / 2;
        Kangaroo {
            c, base, target, bound, mean_jump, jumps, dp_mask,
            tame: (c.mul(tame_start, &base), tame_start % c.n.max(1)),
            wild: (target, 0),
            tame_dp: HashMap::new(),
            wild_dp: HashMap::new(),
            found: None, ops: 0, dp_hits: 0,
            budget_ops: kangaroo_budget(bound),
        }
    }

    fn hop(&self, pt: &Pt) -> (u64, Pt) {
        // The index must depend only on the point, so both herds follow the
        // same map and a merge is permanent.
        let idx = (pt.x % self.jumps.len() as u64) as usize;
        self.jumps[idx]
    }

    fn distinguished(&self, pt: &Pt) -> bool {
        !pt.inf && (pt.x & self.dp_mask) == 0
    }

    /// Check a point one herd just reached against the other herd's trail.
    /// `tame_dist` is the tame total distance from the origin and `wild_dist`
    /// the distance the wild herd has added to the target, so a shared point
    /// means tame_dist*P = (k + wild_dist)*P.
    fn settle(&mut self, tame_dist: u64, wild_dist: u64) -> bool {
        let k = submod(tame_dist, wild_dist, self.c.n);
        if self.c.mul(k, &self.base) == self.target {
            self.found = Some(k);
            true
        } else {
            false
        }
    }

    pub fn step(&mut self, budget: u32) -> Vec<(Pt, &'static str)> {
        let mut touched = Vec::new();
        for _ in 0..budget {
            if self.done() { break; }

            // tame hop
            let (d, dp) = self.hop(&self.tame.0);
            let np = self.c.add(&self.tame.0, &dp);
            self.tame = (np, addmod(self.tame.1, d, self.c.n));
            self.ops += 1;
            if self.distinguished(&np) {
                self.dp_hits += 1;
                if let Some(wd) = self.wild_dp.get(&(np.x, np.y)).copied() {
                    if self.settle(self.tame.1, wd) {
                        if touched.len() < TRACE_MAX { touched.push((np, "meet")); }
                        break;
                    }
                }
                self.tame_dp.entry((np.x, np.y)).or_insert(self.tame.1);
            }
            if touched.len() < TRACE_MAX { touched.push((np, "tame")); }

            // wild hop
            let (d, dp) = self.hop(&self.wild.0);
            let np = self.c.add(&self.wild.0, &dp);
            self.wild = (np, addmod(self.wild.1, d, self.c.n));
            self.ops += 1;
            if self.distinguished(&np) {
                self.dp_hits += 1;
                if let Some(td) = self.tame_dp.get(&(np.x, np.y)).copied() {
                    if self.settle(td, self.wild.1) {
                        if touched.len() < TRACE_MAX { touched.push((np, "meet")); }
                        break;
                    }
                }
                self.wild_dp.entry((np.x, np.y)).or_insert(self.wild.1);
            }
            if touched.len() < TRACE_MAX { touched.push((np, "wild")); }
        }
        touched
    }

    pub fn done(&self) -> bool { self.found.is_some() || self.ops >= self.budget_ops }

    pub fn table_len(&self) -> usize { self.tame_dp.len() + self.wild_dp.len() }

    pub fn table_bytes(&self) -> u64 { self.table_len() as u64 * TABLE_ENTRY_BYTES }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_is_exact() {
        for n in 0..1000u64 {
            let r = isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "isqrt({}) = {}", n, r);
            let c = ceil_sqrt(n);
            assert!(c * c >= n && (c == 0 || (c - 1) * (c - 1) < n), "ceil_sqrt({}) = {}", n, c);
        }
        for k in 0..63u32 {
            let n = 1u64 << k;
            let r = isqrt(n);
            assert!(r.checked_mul(r).unwrap() <= n);
            assert!((r + 1).checked_mul(r + 1).map_or(true, |s| s > n));
        }
        // Near the top of the range, where a squaring would overflow.
        assert_eq!(isqrt(u64::MAX), 4294967295);
        assert_eq!(isqrt(u64::MAX - 1), 4294967295);
        assert_eq!(isqrt((1u64 << 62) - 1), (1u64 << 31) - 1);
        assert_eq!(isqrt(1u64 << 62), 1u64 << 31);
        assert_eq!(ceil_sqrt(1u64 << 62), 1u64 << 31);
        assert_eq!(ceil_sqrt((1u64 << 62) + 1), (1u64 << 31) + 1);
    }

    #[test]
    fn sqrt_mod_handles_both_prime_shapes() {
        // 97 is 1 mod 4, so the a^((p+1)/4) shortcut does not apply: this is the
        // case that left the visualiser with three points out of ninety-nine.
        for p in [97u64, 101, 13, 17, 41, 103, 107, 2707] {
            let mut squares = 0;
            for a in 0..p {
                let sq = mulmod(a, a, p);
                match sqrt_mod(sq, p) {
                    Some(r) => { assert_eq!(mulmod(r, r, p), sq, "p={} a={}", p, a); squares += 1; }
                    None => panic!("p={} missed the square of {}", p, a),
                }
            }
            assert!(squares > 0);
            // Non-residues must come back as None, not as a wrong root.
            let non = (0..p).filter(|&v| sqrt_mod(v, p).is_none()).count() as u64;
            assert_eq!(non, (p - 1) / 2, "p={} reported {} non-residues", p, non);
        }
    }

    /// The visualiser curve must be a group a scalar can actually walk: prime
    /// order, every affine point present, and G generating all of it.
    /// The quote above the ceiling must join the quote below it: at a size the
    /// engine can run, both forms of the formula agree on a power-of-two order.
    #[test]
    fn the_projection_continues_the_measured_quote() {
        for kind in ["brute", "bsgs", "kangaroo"] {
            for bits in [8u32, 16, 24, 32] {
                let n = 1u64 << bits;
                let near = cost(kind, n);
                let proj = cost_for_bits(kind, bits);
                let d = (near.expected_ops - proj.expected_ops).abs();
                assert!(d <= near.expected_ops * 1e-9 + 1.0,
                    "{} at {} bits: {} against {}", kind, bits, near.expected_ops, proj.expected_ops);
            }
        }
    }

    /// The sizes that will never run still answer, and answer the figures this
    /// app quotes elsewhere: about 2^128 kangaroo hops for a 256-bit curve.
    #[test]
    fn a_256_bit_curve_is_quoted_and_never_runnable() {
        let k = cost_for_bits("kangaroo", 256);
        // 2*sqrt(2^256) = 2^129.
        assert!((k.expected_ops.log2() - 129.0).abs() < 1e-9, "{}", k.expected_ops);
        assert!(k.worst_ops.is_nan(), "no budget can be quoted at this size");

        let b = cost_for_bits("brute", 256);
        assert!((b.expected_ops.log2() - 255.0).abs() < 1e-9, "{}", b.expected_ops);

        // BSGS holds its table at the cap, so it is no longer sqrt(n): the
        // giant phase carries 2^256 / 2^21 of the work.
        let s = cost_for_bits("bsgs", 256);
        assert_eq!(s.table_entries, BSGS_TABLE_CAP);
        assert!((s.expected_ops.log2() - 235.0).abs() < 1e-6, "{}", s.expected_ops);
        assert!(s.expected_ops > k.expected_ops,
            "a capped table cannot beat the kangaroo at this size");

        // Every size in between answers with a finite expectation.
        for bits in 64..=256u32 {
            let c = cost_for_bits("kangaroo", bits);
            assert!(c.expected_ops.is_finite() && c.expected_ops > 0.0, "{} bits", bits);
        }
    }

    #[test]
    fn visual_curve_is_cyclic_and_complete() {
        let c = visual_curve();
        let g = Pt::new(c.gx, c.gy);
        assert!(c.on_curve(&g));
        let pts = c.points();
        // n points in the group, one of which is the identity.
        assert_eq!(pts.len() as u64, c.n - 1, "affine point count");
        for q in pts.iter() {
            assert!(c.on_curve(q), "({}, {}) is not on the curve", q.x, q.y);
        }
        // G generates: the first n multiples are distinct, and n*G is the identity.
        let mut seen = std::collections::HashSet::new();
        let mut acc = Pt::inf();
        for _ in 1..c.n {
            acc = c.add(&acc, &g);
            assert!(!acc.inf);
            assert!(seen.insert((acc.x, acc.y)), "G repeats before its order");
        }
        assert!(c.add(&acc, &g).inf, "n*G must be the identity");
        assert_eq!(seen.len() as u64, c.n - 1);
    }

    #[test]
    fn curve_table_is_sound() {
        assert_eq!(CURVES.len() as u32, MAX_BITS - MIN_BITS + 1);
        assert!(toy_curve(MIN_BITS - 1).is_none());
        assert!(toy_curve(MAX_BITS + 1).is_none());
        assert!(toy_curve(0).is_none());
        assert!(toy_curve(128).is_none(), "128 bits has no curve and must say so");
        assert!(toy_curve(256).is_none());
        for bits in MIN_BITS..=MAX_BITS {
            let c = toy_curve(bits).unwrap();
            assert_eq!(64 - c.n.leading_zeros(), bits, "{} bits: n has the wrong width", bits);
            assert!(c.n < 1u64 << 63, "{} bits: order must fit a signed 64-bit integer", bits);
            let g = Pt::new(c.gx, c.gy);
            assert!(c.on_curve(&g), "{} bits: G is off the curve", bits);
            assert!((4 * (c.a as u128).pow(3) + 27 * (c.b as u128).pow(2)) % c.p as u128 != 0,
                "{} bits: singular curve", bits);
            // n*G is the identity, and (n-1)*G is -G, so the order is exact.
            assert!(c.mul(c.n, &g).inf, "{} bits: n*G is not the identity", bits);
            assert_eq!(c.mul(c.n - 1, &g), c.neg(&g), "{} bits: (n-1)*G is not -G", bits);
            // The order is inside the Hasse interval around p.
            let two_root = 2 * isqrt(c.p);
            assert!(c.n >= c.p + 1 - two_root && c.n <= c.p + 1 + two_root,
                "{} bits: order outside the Hasse interval", bits);
        }
    }

    fn solve(kind: &str, bits: u32, k: u64) -> (Option<u64>, u64) {
        let c = toy_curve(bits).unwrap();
        let g = Pt::new(c.gx, c.gy);
        let target = c.mul(k, &g);
        match kind {
            "brute" => {
                let mut j = BruteForce::new(c, g, target);
                while !j.done() { j.step(4096); }
                (j.found, j.ops)
            }
            "kangaroo" => {
                let mut j = Kangaroo::new(c, g, target, c.n);
                while !j.done() { j.step(1024); }
                (j.found, j.ops)
            }
            _ => {
                let mut j = Bsgs::new(c, g, target);
                while !j.done() { j.step(4096); }
                (j.found, j.ops)
            }
        }
    }

    #[test]
    fn bsgs_and_brute_agree_across_sizes() {
        for bits in [8u32, 9, 12, 14, 16, 18, 20] {
            let c = toy_curve(bits).unwrap();
            for k in [1u64, 2, 3, c.n / 3, c.n / 2, c.n - 2, c.n - 1] {
                assert_eq!(solve("bsgs", bits, k).0, Some(k), "bsgs {} bits k={}", bits, k);
            }
        }
        // Brute force only on the small ones; it is linear by definition.
        for bits in [8u32, 9, 10] {
            let c = toy_curve(bits).unwrap();
            for k in [1u64, c.n / 2, c.n - 1] {
                assert_eq!(solve("brute", bits, k).0, Some(k), "brute {} bits k={}", bits, k);
            }
        }
    }

    /// With the tame kangaroo starting in the middle of the interval, an
    /// exponent above that point has the wild herd ahead of the tame one rather
    /// than behind it. Recording both trails makes the two cases symmetric, so
    /// both halves are checked here.
    #[test]
    fn kangaroo_finds_keys_in_both_halves() {
        for bits in [8u32, 10, 12, 14, 16] {
            let c = toy_curve(bits).unwrap();
            for k in [1u64, c.n / 4, c.n / 2 + 1, c.n * 3 / 4, c.n - 1] {
                let (found, ops) = solve("kangaroo", bits, k);
                assert_eq!(found, Some(k), "kangaroo {} bits k={} after {} ops", bits, k, ops);
            }
        }
    }

    #[test]
    fn bsgs_table_is_capped_and_covers_the_group() {
        // Below the cap the table is ceil(sqrt(n)) and the two phases are equal.
        let c = toy_curve(20).unwrap();
        let j = Bsgs::new(c, Pt::new(c.gx, c.gy), Pt::inf());
        assert_eq!(j.m, ceil_sqrt(c.n));
        assert!(j.m * j.giant_total >= c.n, "the giant phase must reach the end of the group");
        // Above the cap the table stops growing and the giant phase takes over.
        let big = toy_curve(63).unwrap();
        let m = bsgs_table_size(big.n);
        assert_eq!(m, BSGS_TABLE_CAP);
        let giants = big.n.div_ceil(m);
        assert!((m as u128) * (giants as u128) >= big.n as u128);
        // The whole table at the cap is a size worth knowing before starting.
        assert_eq!(cost("bsgs", big.n).table_entries, BSGS_TABLE_CAP);
    }

    #[test]
    fn cost_matches_what_the_attacks_do() {
        // Brute force: expected n/2, worst n, and it really does walk to n.
        let c = toy_curve(8).unwrap();
        let k = cost("brute", c.n);
        assert_eq!(k.worst_ops, c.n as f64);
        assert!((k.expected_ops - (c.n as f64 + 1.0) / 2.0).abs() < 1e-9);
        let mut j = BruteForce::new(c, Pt::new(c.gx, c.gy), Pt::inf());
        while !j.done() { j.step(64); }
        assert_eq!(j.ops, c.n, "brute force must end having tried every exponent");
        // BSGS: the worst case is the two phases added together.
        let c = toy_curve(16).unwrap();
        let k = cost("bsgs", c.n);
        let m = bsgs_table_size(c.n);
        assert_eq!(k.table_entries, m);
        assert!((k.worst_ops - (m as f64 + (c.n as f64 / m as f64).ceil())).abs() < 1e-9);
        assert!(k.worst_ops <= 2.0 * (c.n as f64).sqrt() + 2.0);
        // Measured BSGS work never exceeds the worst case it quotes.
        for kk in [1u64, c.n / 2, c.n - 1] {
            let (found, ops) = solve("bsgs", 16, kk);
            assert_eq!(found, Some(kk));
            assert!(ops as f64 <= k.worst_ops, "{} ops against a {} budget", ops, k.worst_ops);
        }
        // Kangaroo: about 2*sqrt(w) expected, and a budget well above it.
        let k = cost("kangaroo", c.n);
        assert!((k.expected_ops - 2.0 * (c.n as f64).sqrt()).abs() < 1e-6);
        assert!(k.worst_ops > k.expected_ops);
    }

    /// The jump distances have to scale with the interval. Fixed distances with
    /// a mean near 2^11, which is what this had, cannot cross a wide interval.
    #[test]
    fn kangaroo_jumps_scale_with_the_interval() {
        for bits in [8u32, 16, 32, 48, 63] {
            let c = toy_curve(bits).unwrap();
            let j = Kangaroo::new(c, Pt::new(c.gx, c.gy), Pt::new(c.gx, c.gy), c.n);
            let want = (isqrt(c.n) / 2).max(1) as f64;
            let got = j.mean_jump as f64;
            // Powers of two cannot hit the target exactly; within a factor of
            // two is what the jump set can do.
            assert!(got >= want / 2.0 && got <= want * 2.0,
                "{} bits: mean jump {} against a target of {}", bits, got, want);
        }
    }

    /// A long kangaroo run must not grow a table in proportion to the run: it
    /// used to record every tame point it ever touched, which is a gigabyte of
    /// heap after a few million hops and the end of the app on a phone.
    #[test]
    fn kangaroo_memory_stays_bounded() {
        let c = toy_curve(40).unwrap();
        let g = Pt::new(c.gx, c.gy);
        let target = c.mul(c.n / 3, &g);
        let mut j = Kangaroo::new(c, g, target, c.n);
        // A 40-bit interval expects about 2^21 hops, so this stops a long way
        // short of the answer: the question here is only how much it has stored.
        while j.ops < 60_000 && !j.done() { j.step(4096); }
        assert!(j.ops >= 60_000, "the run ended early at {} hops", j.ops);
        assert!(j.table_len() as u64 <= 4 * KANGAROO_TABLE_TARGET,
            "{} stored points after {} hops", j.table_len(), j.ops);
        assert!((j.table_len() as u64) * 200 < j.ops,
            "{} stored points is not sparse against {} hops", j.table_len(), j.ops);
    }

    #[test]
    fn group_law_edges() {
        let c = visual_curve();
        let g = Pt::new(c.gx, c.gy);
        assert!(c.add(&Pt::inf(), &Pt::inf()).inf);
        assert_eq!(c.add(&g, &Pt::inf()), g);
        assert_eq!(c.add(&Pt::inf(), &g), g);
        assert!(c.add(&g, &c.neg(&g)).inf);
        assert_eq!(c.mul(0, &g), Pt::inf());
        assert_eq!(c.mul(1, &g), g);
        assert!(c.mul(c.n, &g).inf);
        assert_eq!(c.mul(c.n + 1, &g), g);
        assert!(c.neg(&Pt::inf()).inf);
        // A point with a coordinate at or above p is not on the curve.
        assert!(!c.on_curve(&Pt::new(c.p, 0)));
        assert!(!c.on_curve(&Pt::new(0, c.p)));
        assert!(c.on_curve(&Pt::inf()));
        // Doubling a point with y = 0 gives the identity; this curve has none,
        // so the branch is exercised on a curve that does.
        let two_torsion = Curve { p: 11, a: 0, b: 0, n: 12, gx: 0, gy: 0 };
        assert!(two_torsion.add(&Pt::new(0, 0), &Pt::new(0, 0)).inf);
    }

    #[test]
    fn invmod_and_powmod_edges() {
        assert_eq!(invmod(0, 7), None);
        assert_eq!(invmod(7, 7), None);
        assert_eq!(invmod(3, 7), Some(5));
        // Modulo 1 everything is zero, so zero really is the inverse of one.
        assert_eq!(invmod(1, 1), Some(0));
        assert_eq!(invmod(5, 0), None);
        assert_eq!(powmod(2, 0, 7), 1);
        assert_eq!(powmod(0, 0, 7), 1);
        assert_eq!(powmod(5, 3, 1), 0);
        // A modulus near the top of the range must not overflow.
        let big = (1u64 << 62) - 57;
        assert_eq!(mulmod(big - 1, big - 1, big), 1);
        assert_eq!(addmod(big - 1, 1, big), 0);
        assert_eq!(submod(0, 1, big), big - 1);
    }

    #[test]
    fn trace_walks_the_scalar() {
        let c = visual_curve();
        let g = Pt::new(c.gx, c.gy);
        assert!(mul_trace(&c, &g, 0).is_empty());
        for k in 1..40u64 {
            let steps = mul_trace(&c, &g, k);
            assert_eq!(steps.last().unwrap().accum, c.mul(k, &g), "trace for k={}", k);
            let adds = steps.iter().filter(|s| s.op == "add").count() as u32;
            assert_eq!(adds, k.count_ones(), "one add per set bit, k={}", k);
        }
    }
}
