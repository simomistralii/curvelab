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
pub fn finv(a: &U256) -> U256 {
    let (e, _) = p().sub(&U256::from_u64(2));
    fpow(a, &e)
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

pub fn nmul(a: &U256, b: &U256) -> U256 { reduce_generic(&a.mul_wide(b), &n()) }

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
}
