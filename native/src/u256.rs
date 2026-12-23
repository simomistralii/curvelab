//! 256-bit integers, the secp256k1 prime field, and arithmetic modulo the
//! group order. Four u64 limbs, little-endian, no external dependencies.

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct U256(pub [u64; 4]);

pub const ZERO: U256 = U256([0, 0, 0, 0]);
pub const ONE: U256 = U256([1, 0, 0, 0]);

impl U256 {
    pub const fn from_u64(v: u64) -> U256 { U256([v, 0, 0, 0]) }
    pub fn is_zero(&self) -> bool { self.0.iter().all(|&l| l == 0) }
    pub fn is_odd(&self) -> bool { self.0[0] & 1 == 1 }

    /// Pick `b` when `mask` is all ones and `a` when it is zero, with no branch
    /// on the mask. Used where the selector comes from a secret scalar.
    pub fn select(mask: u64, a: &U256, b: &U256) -> U256 {
        let mut r = [0u64; 4];
        for i in 0..4 { r[i] = (a.0[i] & !mask) | (b.0[i] & mask); }
        U256(r)
    }

    /// All ones when the two values are equal, zero otherwise, without
    /// short-circuiting on the first differing limb.
    pub fn ct_eq_mask(&self, o: &U256) -> u64 {
        let mut diff = 0u64;
        for i in 0..4 { diff |= self.0[i] ^ o.0[i]; }
        // diff == 0  =>  0u64.wrapping_sub(1) is skipped; build the mask instead
        let nz = (diff | diff.wrapping_neg()) >> 63; // 1 when diff != 0
        nz.wrapping_sub(1)
    }

    pub fn cmp_u(&self, o: &U256) -> core::cmp::Ordering {
        for i in (0..4).rev() {
            if self.0[i] != o.0[i] { return self.0[i].cmp(&o.0[i]); }
        }
        core::cmp::Ordering::Equal
    }
    pub fn lt(&self, o: &U256) -> bool { self.cmp_u(o) == core::cmp::Ordering::Less }
    pub fn gt(&self, o: &U256) -> bool { self.cmp_u(o) == core::cmp::Ordering::Greater }
    pub fn eq_u(&self, o: &U256) -> bool { self.cmp_u(o) == core::cmp::Ordering::Equal }

    pub fn add(&self, o: &U256) -> (U256, bool) {
        let mut r = [0u64; 4];
        let mut carry = 0u128;
        for i in 0..4 {
            let s = self.0[i] as u128 + o.0[i] as u128 + carry;
            r[i] = s as u64;
            carry = s >> 64;
        }
        (U256(r), carry != 0)
    }

    pub fn sub(&self, o: &U256) -> (U256, bool) {
        let mut r = [0u64; 4];
        let mut borrow = 0i128;
        for i in 0..4 {
            let d = self.0[i] as i128 - o.0[i] as i128 - borrow;
            if d < 0 { r[i] = (d + (1i128 << 64)) as u64; borrow = 1; }
            else { r[i] = d as u64; borrow = 0; }
        }
        (U256(r), borrow != 0)
    }

    pub fn shl1(&self) -> (U256, bool) {
        let mut r = [0u64; 4];
        let mut carry = 0u64;
        for i in 0..4 {
            r[i] = (self.0[i] << 1) | carry;
            carry = self.0[i] >> 63;
        }
        (U256(r), carry != 0)
    }

    pub fn shr1(&self) -> U256 {
        let mut r = [0u64; 4];
        for i in 0..4 {
            r[i] = self.0[i] >> 1;
            if i + 1 < 4 { r[i] |= self.0[i + 1] << 63; }
        }
        U256(r)
    }

    pub fn bits(&self) -> u32 {
        for i in (0..4).rev() {
            if self.0[i] != 0 { return i as u32 * 64 + (64 - self.0[i].leading_zeros()); }
        }
        0
    }

    pub fn bit(&self, i: u32) -> bool {
        if i >= 256 { return false; }
        (self.0[(i / 64) as usize] >> (i % 64)) & 1 == 1
    }

    /// 512-bit product, eight limbs.
    pub fn mul_wide(&self, o: &U256) -> [u64; 8] {
        let mut r = [0u64; 8];
        for i in 0..4 {
            let mut carry: u128 = 0;
            for j in 0..4 {
                let cur = r[i + j] as u128 + (self.0[i] as u128) * (o.0[j] as u128) + carry;
                r[i + j] = cur as u64;
                carry = cur >> 64;
            }
            r[i + 4] = carry as u64;
        }
        r
    }

    pub fn from_be_bytes(b: &[u8; 32]) -> U256 {
        let mut l = [0u64; 4];
        for i in 0..4 {
            let mut v = 0u64;
            for j in 0..8 { v = (v << 8) | b[i * 8 + j] as u64; }
            l[3 - i] = v;
        }
        U256(l)
    }

    pub fn to_be_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for i in 0..4 {
            let mut v = self.0[3 - i];
            for j in (0..8).rev() {
                out[i * 8 + j] = (v & 0xff) as u8;
                v >>= 8;
            }
        }
        out
    }

    pub fn from_be_slice(b: &[u8]) -> Option<U256> {
        if b.len() > 32 { return None; }
        let mut buf = [0u8; 32];
        buf[32 - b.len()..].copy_from_slice(b);
        Some(U256::from_be_bytes(&buf))
    }

    pub fn from_hex(s: &str) -> Option<U256> {
        let s = s.trim().trim_start_matches("0x");
        if s.is_empty() || s.len() > 64 || !s.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
        let padded = format!("{:0>64}", s);
        let mut out = [0u8; 32];
        for i in 0..32 {
            out[i] = u8::from_str_radix(&padded[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(U256::from_be_bytes(&out))
    }

    pub fn to_hex(&self) -> String {
        let b = self.to_be_bytes();
        let mut s = String::with_capacity(64);
        for x in b.iter() { s.push_str(&format!("{:02x}", x)); }
        s
    }

    pub fn to_hex_short(&self) -> String {
        let s = self.to_hex();
        let t = s.trim_start_matches('0').to_string();
        if t.is_empty() { "0".into() } else { t }
    }
}

// ---------------------------------------------------------------------------
// secp256k1 prime field: p = 2^256 - 2^32 - 977
// ---------------------------------------------------------------------------

pub fn p() -> U256 {
    U256([0xFFFFFFFEFFFFFC2F, 0xFFFFFFFFFFFFFFFF, 0xFFFFFFFFFFFFFFFF, 0xFFFFFFFFFFFFFFFF])
}

pub fn n() -> U256 {
    U256([0xBFD25E8CD0364141, 0xBAAEDCE6AF48A03B, 0xFFFFFFFFFFFFFFFE, 0xFFFFFFFFFFFFFFFF])
}

const C: u128 = 0x1000003D1; // 2^32 + 977, so 2^256 = C (mod p)

/// Reduce a 512-bit value modulo p using 2^256 = C (mod p).
pub fn reduce_p(w: &[u64; 8]) -> U256 {
    let mut acc = [0u64; 5];
    acc[..4].copy_from_slice(&w[..4]);
    let mut carry: u128 = 0;
    for i in 0..4 {
        let cur = acc[i] as u128 + (w[i + 4] as u128) * C + carry;
        acc[i] = cur as u64;
        carry = cur >> 64;
    }
    acc[4] = carry as u64;

    // Fold the overflow above 2^256 back in, twice is enough for any input.
    for _ in 0..2 {
        let hi = acc[4];
        if hi == 0 { break; }
        acc[4] = 0;
        let mut c2: u128 = (hi as u128) * C;
        for k in 0..5 {
            let cur = acc[k] as u128 + (c2 & 0xFFFF_FFFF_FFFF_FFFF);
            acc[k] = cur as u64;
            c2 = (c2 >> 64) + (cur >> 64);
            if c2 == 0 && k > 0 { break; }
        }
    }
    let mut r = U256([acc[0], acc[1], acc[2], acc[3]]);
    // Final conditional subtractions.
    while !r.lt(&p()) {
        let (d, _) = r.sub(&p());
        r = d;
    }
    r
}

pub fn fadd(a: &U256, b: &U256) -> U256 {
    let (s, of) = a.add(b);
    if of {
        // s + 2^256 = s + C (mod p); folding C can itself overflow, so loop.
        let mut r = s;
        loop {
            let (t, over) = r.add(&U256::from_u64(C as u64));
            r = t;
            if !over { break; }
        }
        while !r.lt(&p()) {
            let (d, _) = r.sub(&p());
            r = d;
        }
        r
    } else if !s.lt(&p()) {
        let (d, _) = s.sub(&p());
        d
    } else {
        s
    }
}

pub fn fsub(a: &U256, b: &U256) -> U256 {
    if a.lt(b) {
        let (d, _) = a.add(&p());
        let (r, _) = d.sub(b);
        r
    } else {
        let (r, _) = a.sub(b);
        r
    }
}

pub fn fmul(a: &U256, b: &U256) -> U256 { reduce_p(&a.mul_wide(b)) }

pub fn fpow(a: &U256, e: &U256) -> U256 {
    let mut r = ONE;
    for i in (0..e.bits()).rev() {
        r = fmul(&r, &r);
        if e.bit(i) { r = fmul(&r, a); }
    }
    r
}

/// Inverse modulo p, by Fermat's little theorem.
///
/// The exponent p-2 is public, so the shape of the chain leaks nothing. Using
/// the addition chain libsecp256k1 uses (the blocks of set bits in p-2 have
/// lengths 1, 2, 22 and 223) costs 255 squarings and 15 multiplications, where
/// plain square-and-multiply over p-2 costs 255 squarings and 253
/// multiplications. `finv(0)` returns 0; zero has no inverse and callers must
/// not ask for one.
pub fn finv(a: &U256) -> U256 {
    let x1 = *a;
    let x2 = fmul(&fsqn(&x1, 1), &x1);
    let x3 = fmul(&fsqn(&x2, 1), &x1);
    let x6 = fmul(&fsqn(&x3, 3), &x3);
    let x9 = fmul(&fsqn(&x6, 3), &x3);
    let x11 = fmul(&fsqn(&x9, 2), &x2);
    let x22 = fmul(&fsqn(&x11, 11), &x11);
    let x44 = fmul(&fsqn(&x22, 22), &x22);
    let x88 = fmul(&fsqn(&x44, 44), &x44);
    let x176 = fmul(&fsqn(&x88, 88), &x88);
    let x220 = fmul(&fsqn(&x176, 44), &x44);
    let x223 = fmul(&fsqn(&x220, 3), &x3);
    let t = fmul(&fsqn(&x223, 23), &x22);
    let t = fmul(&fsqn(&t, 5), &x1);
    let t = fmul(&fsqn(&t, 3), &x2);
    fmul(&fsqn(&t, 2), &x1)
}

/// `a` squared `k` times.
pub fn fsqn(a: &U256, k: u32) -> U256 {
    let mut r = *a;
    for _ in 0..k { r = fmul(&r, &r); }
    r
}

/// Square root modulo p, or None when the input is not a quadratic residue.
/// p = 3 (mod 4), so the candidate root is a^((p+1)/4) and one squaring says
/// whether it really is one.
pub fn fsqrt(a: &U256) -> Option<U256> {
    // (p+1)/4 = 2^254 - 2^30 - 244, with blocks of ones of length 1, 22 and 223.
    let x1 = *a;
    let x2 = fmul(&fsqn(&x1, 1), &x1);
    let x3 = fmul(&fsqn(&x2, 1), &x1);
    let x6 = fmul(&fsqn(&x3, 3), &x3);
    let x9 = fmul(&fsqn(&x6, 3), &x3);
    let x11 = fmul(&fsqn(&x9, 2), &x2);
    let x22 = fmul(&fsqn(&x11, 11), &x11);
    let x44 = fmul(&fsqn(&x22, 22), &x22);
    let x88 = fmul(&fsqn(&x44, 44), &x44);
    let x176 = fmul(&fsqn(&x88, 88), &x88);
    let x220 = fmul(&fsqn(&x176, 44), &x44);
    let x223 = fmul(&fsqn(&x220, 3), &x3);
    let t = fmul(&fsqn(&x223, 23), &x22);
    let t = fmul(&fsqn(&t, 6), &x2);
    let r = fsqn(&t, 2);
    if fmul(&r, &r) == *a { Some(r) } else { None }
}

// ---------------------------------------------------------------------------
// Arithmetic modulo the group order n
// ---------------------------------------------------------------------------

/// Generic 512-bit modulo 256-bit reduction by shift-and-subtract long division.
/// Slower than reduce_p, but correct for any modulus and only used in ECDSA.
pub fn reduce_generic(w: &[u64; 8], m: &U256) -> U256 {
    // Five limbs so a doubled remainder never loses its top bit.
    let mut rem = [0u64; 5];
    for i in (0..512).rev() {
        let mut carry = 0u64;
        for k in 0..5 {
            let nc = rem[k] >> 63;
            rem[k] = (rem[k] << 1) | carry;
            carry = nc;
        }
        if (w[(i / 64) as usize] >> (i % 64)) & 1 == 1 { rem[0] |= 1; }
        while rem[4] != 0 || !U256([rem[0], rem[1], rem[2], rem[3]]).lt(m) {
            let mut borrow = 0i128;
            for k in 0..4 {
                let d = rem[k] as i128 - m.0[k] as i128 - borrow;
                if d < 0 { rem[k] = (d + (1i128 << 64)) as u64; borrow = 1; }
                else { rem[k] = d as u64; borrow = 0; }
            }
            rem[4] = (rem[4] as i128 - borrow) as u64;
        }
    }
    U256([rem[0], rem[1], rem[2], rem[3]])
}

/// 2^256 - n, the amount by which 2^256 overshoots the group order. Three
/// limbs: 129 bits, so folding the high half of a product down is cheap.
const N_DELTA: [u64; 3] = [0x402DA1732FC9BEBF, 0x4551231950B75FC4, 0x0000000000000001];

/// Reduce a 512-bit value modulo n by folding on 2^256 = N_DELTA (mod n),
/// instead of the 512-step long division `reduce_generic` performs.
///
/// Each pass replaces the limbs above 2^256 by their product with the 3-limb
/// N_DELTA, so a high part of h limbs becomes one of at most h/2 + 1 limbs:
/// 4 -> 3 -> 2 -> 1 -> 1, and once the high part is a single limb the next
/// pass leaves the value below 2^193 + 2^129, which has none. Five passes
/// therefore always suffice; the loop still checks rather than trusting it.
pub fn reduce_n(w: &[u64; 8]) -> U256 {
    let mut acc = *w;
    for _ in 0..8 {
        let mut top = 8;
        while top > 4 && acc[top - 1] == 0 { top -= 1; }
        if top <= 4 { break; }
        let hi_len = top - 4;
        let mut hi = [0u64; 4];
        hi[..hi_len].copy_from_slice(&acc[4..top]);
        for limb in acc[4..].iter_mut() { *limb = 0; }
        // acc += hi * N_DELTA. hi is at most 4 limbs and N_DELTA is 3, so the
        // product is at most 7 limbs and cannot run off the end of acc.
        for i in 0..hi_len {
            let mut carry: u128 = 0;
            for j in 0..3 {
                let cur = acc[i + j] as u128 + (hi[i] as u128) * (N_DELTA[j] as u128) + carry;
                acc[i + j] = cur as u64;
                carry = cur >> 64;
            }
            let mut k = i + 3;
            while carry != 0 && k < 8 {
                let cur = acc[k] as u128 + carry;
                acc[k] = cur as u64;
                carry = cur >> 64;
                k += 1;
            }
        }
    }
    debug_assert!(acc[4] == 0 && acc[5] == 0 && acc[6] == 0 && acc[7] == 0);
    let mut r = U256([acc[0], acc[1], acc[2], acc[3]]);
    // At most two subtractions are needed; do both unconditionally and keep the
    // right one, so the number of iterations does not depend on the value.
    for _ in 0..2 {
        let (d, borrow) = r.sub(&n());
        let mask = (borrow as u64).wrapping_sub(1); // all ones when no borrow
        r = U256::select(mask, &r, &d);
    }
    r
}

/// A 256-bit value modulo n. Since 2^256 < 2n, one subtraction is enough.
pub fn mod_n(x: &U256) -> U256 {
    let (d, borrow) = x.sub(&n());
    let mask = (borrow as u64).wrapping_sub(1);
    U256::select(mask, x, &d)
}

pub fn nmul(a: &U256, b: &U256) -> U256 { reduce_n(&a.mul_wide(b)) }

pub fn nadd(a: &U256, b: &U256) -> U256 {
    let (s, of) = a.add(b);
    if of || !s.lt(&n()) { let (d, _) = s.sub(&n()); d } else { s }
}

pub fn nsub(a: &U256, b: &U256) -> U256 {
    if a.lt(b) { let (d, _) = a.add(&n()); let (r, _) = d.sub(b); r }
    else { let (r, _) = a.sub(b); r }
}

/// Inverse modulo n, by Fermat's little theorem: a^(n-2) mod n.
pub fn ninv(a: &U256) -> Option<U256> {
    if a.is_zero() { return None; }
    let (e, _) = n().sub(&U256::from_u64(2));
    let mut r = ONE;
    for i in (0..e.bits()).rev() {
        r = nmul(&r, &r);
        if e.bit(i) { r = nmul(&r, a); }
    }
    if nmul(&r, a) == ONE { Some(r) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let x = U256::from_hex("deadbeef").unwrap();
        assert_eq!(x.to_hex_short(), "deadbeef");
        assert_eq!(U256::from_be_bytes(&x.to_be_bytes()), x);
        assert_eq!(U256::from_hex(&"f".repeat(64)).unwrap().to_hex(), "f".repeat(64));
    }

    #[test]
    fn add_carries() {
        let a = U256::from_hex(&"f".repeat(64)).unwrap();
        let (s, of) = a.add(&ONE);
        assert!(of);
        assert!(s.is_zero());
    }

    #[test]
    fn field_inverse_and_distributivity() {
        let a = U256::from_hex("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798").unwrap();
        let b = U256::from_hex("483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8").unwrap();
        let c = U256::from_hex("deadbeefcafebabe0123456789abcdef").unwrap();
        assert_eq!(fmul(&a, &finv(&a)), ONE);
        assert_eq!(fmul(&a, &fadd(&b, &c)), fadd(&fmul(&a, &b), &fmul(&a, &c)));
        assert_eq!(fsub(&fadd(&a, &b), &b), a);
        assert_eq!(fmul(&a, &ONE), a);
    }

    #[test]
    fn order_arithmetic() {
        let a = U256::from_hex("c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5").unwrap();
        assert_eq!(nmul(&a, &ninv(&a).unwrap()), ONE);
        assert_eq!(nsub(&nadd(&a, &a), &a), a);
    }

    /// A deterministic 256-bit stream, so the edge-case sweeps below are the
    /// same on every run.
    fn stream(seed: u64) -> impl FnMut() -> U256 {
        let mut x = seed | 1;
        move || {
            let mut l = [0u64; 4];
            for limb in l.iter_mut() {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                *limb = x.wrapping_mul(0x2545F4914F6CDD1D);
            }
            U256(l)
        }
    }

    /// Self-consistency: the fast inversion chain must agree with plain
    /// square-and-multiply over p-2, which is the definition.
    #[test]
    fn finv_chain_matches_fermat_selfconsistency() {
        let (e, _) = p().sub(&U256::from_u64(2));
        let mut next = stream(7);
        for _ in 0..24 {
            let a = reduce_p(&next().mul_wide(&ONE));
            if a.is_zero() { continue; }
            assert_eq!(finv(&a), fpow(&a, &e), "a = {}", a.to_hex());
            assert_eq!(fmul(&a, &finv(&a)), ONE);
        }
        // Edge values.
        assert_eq!(fmul(&ONE, &finv(&ONE)), ONE);
        let (pm1, _) = p().sub(&ONE);
        assert_eq!(fmul(&pm1, &finv(&pm1)), ONE);
        // There is no inverse of zero; the documented answer is zero.
        assert!(finv(&ZERO).is_zero());
    }

    #[test]
    fn fsqrt_round_trip_and_non_residues() {
        let mut next = stream(11);
        let mut residues = 0;
        let mut non = 0;
        for _ in 0..40 {
            let a = reduce_p(&next().mul_wide(&ONE));
            match fsqrt(&a) {
                Some(r) => { assert_eq!(fmul(&r, &r), a); residues += 1; }
                None => non += 1,
            }
        }
        // About half of all field elements are squares, so both arms must run.
        assert!(residues > 5 && non > 5, "residues {} non {}", residues, non);
        assert_eq!(fsqrt(&ZERO), Some(ZERO));
        assert_eq!(fsqrt(&ONE), Some(ONE));
    }

    /// Self-consistency: the folding reduction must agree with the long-division
    /// reduction it replaces, on random and on extreme inputs.
    #[test]
    fn reduce_n_matches_long_division_selfconsistency() {
        let mut next = stream(13);
        for _ in 0..32 {
            let a = next();
            let b = next();
            let w = a.mul_wide(&b);
            assert_eq!(reduce_n(&w), reduce_generic(&w, &n()));
        }
        let extremes = [
            [0u64; 8],
            [u64::MAX; 8],
            [0, 0, 0, 0, u64::MAX, u64::MAX, u64::MAX, u64::MAX],
            [u64::MAX, u64::MAX, u64::MAX, u64::MAX, 0, 0, 0, 0],
            [0, 0, 0, 0, 1, 0, 0, 0],
        ];
        for w in extremes.iter() {
            assert_eq!(reduce_n(w), reduce_generic(w, &n()), "w = {:?}", w);
        }
        // n*n reduces to zero, and (n-1)^2 to 1.
        let nn = n().mul_wide(&n());
        assert!(reduce_n(&nn).is_zero());
        let (nm1, _) = n().sub(&ONE);
        assert_eq!(reduce_n(&nm1.mul_wide(&nm1)), ONE);
    }

    #[test]
    fn mod_n_edges() {
        assert!(mod_n(&n()).is_zero());
        let (nm1, _) = n().sub(&ONE);
        assert_eq!(mod_n(&nm1), nm1);
        let (np1, _) = n().add(&ONE);
        assert_eq!(mod_n(&np1), ONE);
        let all_ones = U256([u64::MAX; 4]);
        assert_eq!(mod_n(&all_ones), reduce_generic(&all_ones.mul_wide(&ONE), &n()));
        assert_eq!(mod_n(&ZERO), ZERO);
    }

    /// p-1 + 1 must be 0, and 0 - 1 must be p-1: the two ends of the field.
    #[test]
    fn field_edges_wrap() {
        let (pm1, _) = p().sub(&ONE);
        assert!(fadd(&pm1, &ONE).is_zero());
        assert_eq!(fsub(&ZERO, &ONE), pm1);
        assert_eq!(fadd(&pm1, &pm1), fsub(&p(), &U256::from_u64(2)));
        assert_eq!(fmul(&pm1, &pm1), ONE);
        assert!(fmul(&p(), &p()).is_zero());
        assert_eq!(fsub(&p(), &p()), ZERO);
    }

    #[test]
    fn order_edges() {
        assert!(nadd(&n(), &ZERO).is_zero() || nadd(&n(), &ZERO) == ZERO);
        let (nm1, _) = n().sub(&ONE);
        assert!(nadd(&nm1, &ONE).is_zero());
        assert_eq!(nsub(&ZERO, &ONE), nm1);
        assert_eq!(ninv(&ZERO), None);
        assert_eq!(ninv(&n()), None);
        assert_eq!(ninv(&ONE), Some(ONE));
        assert_eq!(nmul(&nm1, &nm1), ONE);
    }

    #[test]
    fn hex_rejects_junk() {
        assert_eq!(U256::from_hex(""), None);
        assert_eq!(U256::from_hex("0x"), None);
        assert_eq!(U256::from_hex(&"f".repeat(65)), None);
        assert_eq!(U256::from_hex("12g4"), None);
        assert_eq!(U256::from_hex("  0x0A  "), Some(U256::from_u64(10)));
        assert_eq!(U256::from_be_slice(&[0u8; 33]), None);
        assert_eq!(U256::from_be_slice(&[]), Some(ZERO));
        assert_eq!(U256::from_u64(0).to_hex_short(), "0");
    }

    #[test]
    fn shifts_and_bits() {
        let top = U256([0, 0, 0, 1 << 63]);
        let (s, of) = top.shl1();
        assert!(of && s.is_zero());
        assert_eq!(top.shr1(), U256([0, 0, 0, 1 << 62]));
        assert_eq!(top.bits(), 256);
        assert!(top.bit(255));
        assert!(!top.bit(256));
        assert_eq!(ZERO.bits(), 0);
        assert_eq!(ONE.bits(), 1);
        // n is odd, so n >> 1 is (n-1)/2, the low-S boundary.
        let half = n().shr1();
        assert_eq!(nadd(&half, &half), nsub(&n(), &ONE));
    }

    #[test]
    fn select_is_a_select() {
        let a = U256::from_u64(5);
        let b = U256::from_u64(9);
        assert_eq!(U256::select(0, &a, &b), a);
        assert_eq!(U256::select(u64::MAX, &a, &b), b);
        assert_eq!(a.ct_eq_mask(&a), u64::MAX);
        assert_eq!(a.ct_eq_mask(&b), 0);
        assert_eq!(ZERO.ct_eq_mask(&ZERO), u64::MAX);
    }
}
