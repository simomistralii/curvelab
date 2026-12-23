//! secp256k1: Jacobian point arithmetic, windowed scalar multiplication,
//! SEC1 encoding, BIP-32 derivation, and ECDSA with RFC-6979 nonces.
//!
//! Curve: y^2 = x^3 + 7 over F_p, group order n.

use crate::hashes::{hash160, hmac_sha256, hmac_sha512, sha256, sha256d};
use crate::u256::{self, U256, ONE, ZERO};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Affine {
    pub x: U256,
    pub y: U256,
    pub inf: bool,
}

impl Affine {
    pub const INF: Affine = Affine { x: ZERO, y: ZERO, inf: true };
    pub fn new(x: U256, y: U256) -> Affine { Affine { x, y, inf: false } }
}

/// The generator, as limbs. Written out rather than parsed from hex on every
/// call: `g()` is reached from signing, verifying and every BIP-32 derivation,
/// and parsing cannot fail here but still reads as something that could.
/// `known_multiples_of_g` checks the limbs against the published hex.
const GX: U256 = U256([0x59F2815B16F81798, 0x029BFCDB2DCE28D9, 0x55A06295CE870B07, 0x79BE667EF9DCBBAC]);
const GY: U256 = U256([0x9C47D08FFB10D4B8, 0xFD17B448A6855419, 0x5DA4FBFC0E1108A8, 0x483ADA7726A3C465]);

pub fn gx() -> U256 { GX }
pub fn gy() -> U256 { GY }
pub fn g() -> Affine { Affine::new(gx(), gy()) }

#[derive(Copy, Clone)]
struct Jac { x: U256, y: U256, z: U256 }

impl Jac {
    const INF: Jac = Jac { x: ONE, y: ONE, z: ZERO };

    fn is_inf(&self) -> bool { self.z.is_zero() }

    fn double(&self) -> Jac {
        if self.is_inf() || self.y.is_zero() { return Jac::INF; }
        let yy = u256::fmul(&self.y, &self.y);
        let s = u256::fmul(&U256::from_u64(4), &u256::fmul(&self.x, &yy));
        let m = u256::fmul(&U256::from_u64(3), &u256::fmul(&self.x, &self.x));
        let x3 = u256::fsub(&u256::fmul(&m, &m), &u256::fadd(&s, &s));
        let yyyy = u256::fmul(&yy, &yy);
        let eight = U256::from_u64(8);
        let y3 = u256::fsub(&u256::fmul(&m, &u256::fsub(&s, &x3)), &u256::fmul(&eight, &yyyy));
        let z3 = u256::fmul(&u256::fadd(&self.y, &self.y), &self.z);
        Jac { x: x3, y: y3, z: z3 }
    }

    /// Add an affine point to this Jacobian point.
    fn add_affine(&self, q: &Affine) -> Jac {
        if q.inf { return *self; }
        if self.is_inf() { return Jac { x: q.x, y: q.y, z: ONE }; }
        let z1z1 = u256::fmul(&self.z, &self.z);
        let u2 = u256::fmul(&q.x, &z1z1);
        let s2 = u256::fmul(&q.y, &u256::fmul(&self.z, &z1z1));
        let h = u256::fsub(&u2, &self.x);
        let r = u256::fsub(&s2, &self.y);
        if h.is_zero() {
            if r.is_zero() { return self.double(); }
            return Jac::INF;
        }
        let hh = u256::fmul(&h, &h);
        let hhh = u256::fmul(&h, &hh);
        let v = u256::fmul(&self.x, &hh);
        let x3 = u256::fsub(&u256::fsub(&u256::fmul(&r, &r), &hhh), &u256::fadd(&v, &v));
        let y3 = u256::fsub(&u256::fmul(&r, &u256::fsub(&v, &x3)), &u256::fmul(&self.y, &hhh));
        let z3 = u256::fmul(&self.z, &h);
        Jac { x: x3, y: y3, z: z3 }
    }

    fn to_affine(&self) -> Affine {
        if self.is_inf() { return Affine::INF; }
        let zi = u256::finv(&self.z);
        let zi2 = u256::fmul(&zi, &zi);
        let x = u256::fmul(&self.x, &zi2);
        let y = u256::fmul(&self.y, &u256::fmul(&zi2, &zi));
        Affine::new(x, y)
    }
}

/// All ones when `a == b`, zero otherwise, without branching on either.
fn ct_eq_u64(a: u64, b: u64) -> u64 {
    let d = a ^ b;
    ((d | d.wrapping_neg()) >> 63).wrapping_sub(1)
}

/// All ones when `a != 0`, zero otherwise.
fn ct_nonzero_u64(a: u64) -> u64 {
    0u64.wrapping_sub((a | a.wrapping_neg()) >> 63)
}

/// 1*P .. 15*P in affine form. Entry 0 is the point at infinity and is never
/// added; it exists so the window digit can index the table directly.
///
/// The fifteen points are converted with Montgomery's trick: one inversion for
/// the whole batch instead of one each. An inversion costs 255 squarings, so
/// this is the difference between about 3,800 and about 300 field
/// multiplications for the table.
fn window_table(p: &Affine) -> [Affine; 16] {
    let mut jac = [Jac::INF; 16];
    jac[1] = Jac { x: p.x, y: p.y, z: ONE };
    for i in 2..16 {
        jac[i] = jac[i - 1].add_affine(p);
    }
    let mut table = [Affine::INF; 16];
    // A zero Z would poison the running product. On a prime-order curve no
    // multiple of a non-identity point below the order is the identity, so this
    // is only a guard against a caller handing us a point off the curve.
    if jac[1..].iter().any(|j| j.z.is_zero()) {
        for i in 1..16 { table[i] = jac[i].to_affine(); }
        return table;
    }
    let mut prefix = [ONE; 16];
    let mut acc = ONE;
    for i in 1..16 {
        prefix[i] = acc;
        acc = u256::fmul(&acc, &jac[i].z);
    }
    let mut inv = u256::finv(&acc);
    for i in (1..16).rev() {
        let zi = u256::fmul(&inv, &prefix[i]);
        inv = u256::fmul(&inv, &jac[i].z);
        let zi2 = u256::fmul(&zi, &zi);
        let zi3 = u256::fmul(&zi2, &zi);
        table[i] = Affine::new(u256::fmul(&jac[i].x, &zi2), u256::fmul(&jac[i].y, &zi3));
    }
    table
}

/// k*P with a 4-bit window: 64 window steps, 4 doublings each.
///
/// Variable time on purpose: leading zero windows are skipped and a zero window
/// digit costs nothing. That is the leak the Timing screen measures, so it must
/// stay. Anything multiplying a secret scalar uses `scalar_mul_ct` instead.
pub fn scalar_mul(k: &U256, p: &Affine) -> Affine {
    if p.inf || k.is_zero() { return Affine::INF; }
    let table = window_table(p);
    let mut acc = Jac::INF;
    let mut started = false;
    for nib in (0..64).rev() {
        if started {
            for _ in 0..4 { acc = acc.double(); }
        }
        let shift = nib * 4;
        let w = ((k.0[(shift / 64) as usize] >> (shift % 64)) & 0xf) as usize;
        if w != 0 {
            acc = acc.add_affine(&table[w]);
            started = true;
        }
    }
    if !started { return Affine::INF; }
    acc.to_affine()
}

/// The same product, on a path whose shape does not depend on the scalar: all
/// 64 windows are always processed, the table is read by scanning all sixteen
/// entries, and the addition always happens and is then kept or discarded by a
/// mask. Used wherever the scalar is a private key.
///
/// Two data-dependent paths remain, both documented rather than hidden. The
/// accumulator is the identity until the first non-zero window, and `double`
/// returns early on the identity, so the count of leading zero windows still
/// shows; for a key drawn uniformly from [1, n) that is one window in sixteen.
/// And the exceptional branches inside the addition formulas (equal x, or a
/// zero Z) are reachable only with probability about 2^-256.
pub fn scalar_mul_ct(k: &U256, p: &Affine) -> Affine {
    if p.inf { return Affine::INF; }
    let table = window_table(p);
    let mut acc = Jac::INF;
    for nib in (0..64).rev() {
        for _ in 0..4 { acc = acc.double(); }
        let shift = nib * 4;
        let w = (k.0[(shift / 64) as usize] >> (shift % 64)) & 0xf;
        let mut qx = ZERO;
        let mut qy = ZERO;
        for i in 1..16u64 {
            let m = ct_eq_u64(i, w);
            qx = U256::select(m, &qx, &table[i as usize].x);
            qy = U256::select(m, &qy, &table[i as usize].y);
        }
        let added = acc.add_affine(&Affine { x: qx, y: qy, inf: false });
        let keep = ct_nonzero_u64(w);
        acc = Jac {
            x: U256::select(keep, &acc.x, &added.x),
            y: U256::select(keep, &acc.y, &added.y),
            z: U256::select(keep, &acc.z, &added.z),
        };
    }
    acc.to_affine()
}

pub fn add(p: &Affine, q: &Affine) -> Affine {
    let j = Jac { x: p.x, y: p.y, z: if p.inf { ZERO } else { ONE } };
    if p.inf { return *q; }
    j.add_affine(q).to_affine()
}

pub fn neg(p: &Affine) -> Affine {
    if p.inf { return Affine::INF; }
    // p - 0 is p, which is not a reduced field element; a point with y = 0 is
    // its own negation. secp256k1 has no such point, but `neg` is public.
    if p.y.is_zero() { return *p; }
    Affine::new(p.x, u256::fsub(&u256::p(), &p.y))
}

pub fn on_curve(p: &Affine) -> bool {
    if p.inf { return true; }
    if !p.x.lt(&u256::p()) || !p.y.lt(&u256::p()) { return false; }
    let lhs = u256::fmul(&p.y, &p.y);
    let rhs = u256::fadd(&u256::fmul(&u256::fmul(&p.x, &p.x), &p.x), &U256::from_u64(7));
    lhs == rhs
}

// ------------------------------ SEC1 encoding ------------------------------

pub fn encode_compressed(p: &Affine) -> [u8; 33] {
    let mut out = [0u8; 33];
    out[0] = if p.y.is_odd() { 0x03 } else { 0x02 };
    out[1..].copy_from_slice(&p.x.to_be_bytes());
    out
}

pub fn encode_uncompressed(p: &Affine) -> [u8; 65] {
    let mut out = [0u8; 65];
    out[0] = 0x04;
    out[1..33].copy_from_slice(&p.x.to_be_bytes());
    out[33..].copy_from_slice(&p.y.to_be_bytes());
    out
}

pub fn decode(bytes: &[u8]) -> Result<Affine, String> {
    match bytes.len() {
        33 if bytes[0] == 0x02 || bytes[0] == 0x03 => {
            let x = U256::from_be_slice(&bytes[1..]).ok_or("bad x")?;
            if !x.lt(&u256::p()) { return Err("x out of range".into()); }
            let rhs = u256::fadd(&u256::fmul(&u256::fmul(&x, &x), &x), &U256::from_u64(7));
            let mut y = match u256::fsqrt(&rhs) {
                Some(y) => y,
                None => return Err("x is not on the curve".into()),
            };
            // y = 0 would make both prefixes name the same point; secp256k1 has
            // no point with y = 0, and rejecting it keeps the encoding one to one.
            if y.is_zero() { return Err("x is not on the curve".into()); }
            let want_odd = bytes[0] == 0x03;
            if y.is_odd() != want_odd { y = u256::fsub(&u256::p(), &y); }
            Ok(Affine::new(x, y))
        }
        65 if bytes[0] == 0x04 => {
            let x = U256::from_be_slice(&bytes[1..33]).ok_or("bad x")?;
            let y = U256::from_be_slice(&bytes[33..]).ok_or("bad y")?;
            let p = Affine::new(x, y);
            if !on_curve(&p) { return Err("point is not on the curve".into()); }
            Ok(p)
        }
        _ => Err("unsupported public key encoding".into()),
    }
}

/// `decode` with the reason spelled out. `decode` answers one of a handful of
/// short strings because ops 9 and 10 only need to know that a key is bad; op
/// 13 exists to say *why*, so each refusal here names the rule it broke in the
/// words SEC 1 and BIP-340 use. The arithmetic is the same.
pub fn decode_explained(bytes: &[u8]) -> Result<Affine, String> {
    let fp = u256::p();
    match bytes.len() {
        33 => {
            if bytes[0] != 0x02 && bytes[0] != 0x03 {
                return Err(format!(
                    "prefix 0x{:02x}: a 33-byte point is compressed and starts with 02 (even y) or 03 (odd y)",
                    bytes[0]));
            }
            let x = U256::from_be_slice(&bytes[1..]).ok_or("x is not 32 bytes")?;
            if !x.lt(&fp) {
                return Err("x is not a field element: it is at or above the field prime p".into());
            }
            let rhs = u256::fadd(&u256::fmul(&u256::fmul(&x, &x), &x), &U256::from_u64(7));
            let mut y = u256::fsqrt(&rhs)
                .ok_or("no point on the curve has this x: x^3 + 7 is not a square mod p")?;
            if y.is_zero() {
                return Err("no point on the curve has this x: x^3 + 7 is not a square mod p".into());
            }
            if y.is_odd() != (bytes[0] == 0x03) { y = u256::fsub(&fp, &y); }
            Ok(Affine::new(x, y))
        }
        65 => {
            if bytes[0] != 0x04 {
                return Err(format!(
                    "prefix 0x{:02x}: a 65-byte point is uncompressed and starts with 04",
                    bytes[0]));
            }
            let x = U256::from_be_slice(&bytes[1..33]).ok_or("x is not 32 bytes")?;
            let y = U256::from_be_slice(&bytes[33..]).ok_or("y is not 32 bytes")?;
            if !x.lt(&fp) {
                return Err("x is not a field element: it is at or above the field prime p".into());
            }
            if !y.lt(&fp) {
                return Err("y is not a field element: it is at or above the field prime p".into());
            }
            let p = Affine::new(x, y);
            if !on_curve(&p) {
                return Err("the point is not on the curve: y^2 does not equal x^3 + 7 mod p".into());
            }
            Ok(p)
        }
        n => Err(format!(
            "a SEC1 point is 33 bytes compressed or 65 uncompressed, not {}", n)),
    }
}

/// The even-y point with this x, with the reason when there is none. This is
/// `lift_x` with BIP-340's own wording, for op 13's `x=`/`parity=` form.
pub fn lift_x_explained(x: &U256, odd: bool) -> Result<Affine, String> {
    if !x.lt(&u256::p()) {
        return Err("x is not a field element: it is at or above the field prime p".into());
    }
    let mut p = lift_x(x)
        .ok_or("no point on the curve has this x: x^3 + 7 is not a square mod p")?;
    if odd { p = Affine::new(p.x, u256::fsub(&u256::p(), &p.y)); }
    Ok(p)
}

pub fn hash160_compressed(p: &Affine) -> [u8; 20] { hash160(&encode_compressed(p)) }

/// Bitcoin address from a public key: Base58Check for legacy, Bech32 for segwit.
pub fn p2pkh_address(p: &Affine, testnet: bool) -> String {
    let h = hash160_compressed(p);
    let mut payload = vec![if testnet { 0x6f } else { 0x00 }];
    payload.extend_from_slice(&h);
    crate::codec::base58check_encode(&payload)
}

pub fn p2wpkh_address(p: &Affine, hrp: &str) -> String {
    let h = hash160_compressed(p);
    crate::codec::bech32_encode(hrp, 0, &h)
}

/// BIP-340 tagged hash: SHA256(SHA256(tag) || SHA256(tag) || data).
pub fn tagged_hash(tag: &[u8], data: &[u8]) -> [u8; 32] {
    let t = sha256(tag);
    let mut m = Vec::with_capacity(64 + data.len());
    m.extend_from_slice(&t);
    m.extend_from_slice(&t);
    m.extend_from_slice(data);
    sha256(&m)
}

/// The even-y point with this x coordinate (BIP-340 lift_x).
pub fn lift_x(x: &U256) -> Option<Affine> {
    if !x.lt(&u256::p()) { return None; }
    let rhs = u256::fadd(&u256::fmul(&u256::fmul(x, x), x), &U256::from_u64(7));
    let y = u256::fsqrt(&rhs)?;
    let y = if y.is_odd() { u256::fsub(&u256::p(), &y) } else { y };
    Some(Affine::new(*x, y))
}

/// The key-path-only taproot output key of an internal key, per BIP-86:
/// Q = lift_x(P) + int(tagged_hash("TapTweak", x(P)))*G, with no script tree.
///
/// Using x(P) itself as the output key, which is what this did before, is not
/// the same point: the address it produces is not the one any wallet derives
/// from that key, and nothing would be able to spend it by the key path.
pub fn taproot_output_key(p: &Affine) -> Option<[u8; 32]> {
    taproot_tweak(p, None).map(|t| t.output.x.to_be_bytes())
}

/// What tweaking an internal key produces: the scalar, the output point and
/// the parity bit a control block carries.
pub struct TapTweak {
    pub internal: Affine,
    pub tweak: U256,
    pub output: Affine,
    /// 1 when y(Q) is odd, which is the parity bit of a P2TR control block.
    pub parity: u8,
}

/// BIP-341's tweak: t = int(tagged_hash("TapTweak", x(P) || merkle_root)) and
/// Q = lift_x(P) + t*G. With no merkle root the hash is over x(P) alone, which
/// is the key-path-only case BIP-86 describes; `taproot_output_key` is that
/// case, so there is one implementation of the tweak rather than two.
pub fn taproot_tweak(p: &Affine, merkle: Option<&[u8; 32]>) -> Option<TapTweak> {
    if p.inf { return None; }
    let internal = lift_x(&p.x)?;
    let mut data = Vec::with_capacity(64);
    data.extend_from_slice(&p.x.to_be_bytes());
    if let Some(root) = merkle { data.extend_from_slice(root); }
    let t = U256::from_be_bytes(&tagged_hash(b"TapTweak", &data));
    // A tweak at or above the group order is invalid; about a 2^-128 event.
    if !t.lt(&u256::n()) { return None; }
    let output = add(&internal, &scalar_mul(&t, &g()));
    if output.inf { return None; }
    let parity = if output.y.is_odd() { 1 } else { 0 };
    Some(TapTweak { internal, tweak: t, output, parity })
}

/// The BIP-86 address for this key. Empty when the tweak is out of range, which
/// no key reachable in practice produces.
pub fn p2tr_address(p: &Affine, hrp: &str) -> String {
    match taproot_output_key(p) {
        Some(x) => crate::codec::bech32_encode(hrp, 1, &x),
        None => String::new(),
    }
}

// -------------------------------- BIP-32 -----------------------------------

pub struct ExtKey {
    pub key: U256,
    pub chain: [u8; 32],
    pub depth: u8,
    pub parent_fp: [u8; 4],
    pub child: u32,
}

pub fn master_from_seed(seed: &[u8]) -> Result<ExtKey, String> {
    // BIP-32 defines the master key for seeds of 128 to 512 bits only.
    if seed.len() < 16 || seed.len() > 64 {
        return Err(format!("seed is {} bytes; BIP-32 allows 16 to 64", seed.len()));
    }
    let i = hmac_sha512(b"Bitcoin seed", seed);
    let k = U256::from_be_slice(&i[..32]).ok_or("bad key")?;
    if k.is_zero() || !k.lt(&u256::n()) { return Err("seed produced an invalid key".into()); }
    let mut chain = [0u8; 32];
    chain.copy_from_slice(&i[32..]);
    Ok(ExtKey { key: k, chain, depth: 0, parent_fp: [0; 4], child: 0 })
}

impl ExtKey {
    /// The matching public key. Constant-time: `self.key` is a private key.
    pub fn public(&self) -> Affine { scalar_mul_ct(&self.key, &g()) }

    pub fn fingerprint(&self) -> [u8; 4] {
        let h = hash160_compressed(&self.public());
        [h[0], h[1], h[2], h[3]]
    }

    pub fn derive_child(&self, index: u32) -> Result<ExtKey, String> {
        let hardened = index >= 0x8000_0000;
        let mut data = Vec::with_capacity(37);
        if hardened {
            data.push(0x00);
            data.extend_from_slice(&self.key.to_be_bytes());
        } else {
            data.extend_from_slice(&encode_compressed(&self.public()));
        }
        data.extend_from_slice(&index.to_be_bytes());
        let i = hmac_sha512(&self.chain, &data);
        let il = U256::from_be_slice(&i[..32]).ok_or("bad tweak")?;
        if !il.lt(&u256::n()) {
            return Err("invalid child (tweak above the group order); skip this index".into());
        }
        let child_key = u256::nadd(&il, &self.key);
        if child_key.is_zero() { return Err("invalid child (zero key); skip this index".into()); }
        let mut chain = [0u8; 32];
        chain.copy_from_slice(&i[32..]);
        let depth = match self.depth.checked_add(1) {
            Some(d) => d,
            None => return Err("depth 255 is the deepest BIP-32 key".into()),
        };
        Ok(ExtKey {
            key: child_key,
            chain,
            depth,
            parent_fp: self.fingerprint(),
            child: index,
        })
    }

    pub fn derive_path(&self, path: &[u32]) -> Result<ExtKey, String> {
        let mut cur = ExtKey { key: self.key, chain: self.chain, depth: self.depth, parent_fp: self.parent_fp, child: self.child };
        for &i in path { cur = cur.derive_child(i)?; }
        Ok(cur)
    }

    pub fn serialize_private(&self) -> String {
        let mut v = Vec::with_capacity(78);
        v.extend_from_slice(&[0x04, 0x88, 0xAD, 0xE4]);
        v.push(self.depth);
        v.extend_from_slice(&self.parent_fp);
        v.extend_from_slice(&self.child.to_be_bytes());
        v.extend_from_slice(&self.chain);
        v.push(0x00);
        v.extend_from_slice(&self.key.to_be_bytes());
        crate::codec::base58check_encode(&v)
    }

    pub fn serialize_public(&self) -> String {
        let mut v = Vec::with_capacity(78);
        v.extend_from_slice(&[0x04, 0x88, 0xB2, 0x1E]);
        v.push(self.depth);
        v.extend_from_slice(&self.parent_fp);
        v.extend_from_slice(&self.child.to_be_bytes());
        v.extend_from_slice(&self.chain);
        v.extend_from_slice(&encode_compressed(&self.public()));
        crate::codec::base58check_encode(&v)
    }
}

// --------------------------------- ECDSA -----------------------------------

/// RFC-6979 deterministic nonce, HMAC-SHA256 variant (qlen = 256).
pub fn rfc6979_k(priv_key: &U256, hash: &[u8; 32], attempt: u32) -> U256 {
    let x = priv_key.to_be_bytes();
    // bits2octets: the hash reduced mod n
    // bits2octets: the hash as an integer, reduced mod n. The hash is below
    // 2^256 and n is above 2^255, so a single conditional subtraction does it.
    let h = u256::mod_n(&U256::from_be_bytes(hash)).to_be_bytes();

    let mut v = [0x01u8; 32];
    let mut k = [0x00u8; 32];
    let mut msg = Vec::new();
    msg.extend_from_slice(&v);
    msg.push(0x00);
    msg.extend_from_slice(&x);
    msg.extend_from_slice(&h);
    k = hmac_sha256(&k, &msg);
    v = hmac_sha256(&k, &v);

    msg.clear();
    msg.extend_from_slice(&v);
    msg.push(0x01);
    msg.extend_from_slice(&x);
    msg.extend_from_slice(&h);
    k = hmac_sha256(&k, &msg);
    v = hmac_sha256(&k, &v);

    let mut produced = 0u32;
    // The HMAC_DRBG output is uniform over 2^256 and n is above 2^255, so each
    // draw is in range with probability above 1/2. The bound keeps a caller
    // that asks for an absurd attempt number from spinning forever.
    for _ in 0..(64 + 256 * (attempt as u64 + 1)) {
        v = hmac_sha256(&k, &v);
        let cand = U256::from_be_bytes(&v);
        if !cand.is_zero() && cand.lt(&u256::n()) {
            if produced == attempt { return cand; }
            produced += 1;
        }
        let mut m2 = Vec::new();
        m2.extend_from_slice(&v);
        m2.push(0x00);
        k = hmac_sha256(&k, &m2);
        v = hmac_sha256(&k, &v);
    }
    // Unreachable in practice; returning 1 keeps the signer from panicking and
    // the caller rejects it through the usual checks.
    ONE
}

pub struct Signature { pub r: U256, pub s: U256 }

pub fn sign(priv_key: &U256, hash: &[u8; 32]) -> Result<Signature, String> {
    if priv_key.is_zero() || !priv_key.lt(&u256::n()) { return Err("private key out of range".into()); }
    let e = u256::mod_n(&U256::from_be_bytes(hash));

    for attempt in 0..64 {
        let k = rfc6979_k(priv_key, hash, attempt);
        // k is secret, so this one goes down the constant-time path.
        let rp = scalar_mul_ct(&k, &g());
        if rp.inf { continue; }
        let r = u256::mod_n(&rp.x);
        if r.is_zero() { continue; }
        let kinv = match u256::ninv(&k) { Some(v) => v, None => continue };
        let rd = u256::nmul(&r, priv_key);
        let s = u256::nmul(&kinv, &u256::nadd(&e, &rd));
        if s.is_zero() { continue; }
        // low-S: the canonical form Bitcoin uses
        let s = if s.gt(&u256::n().shr1()) { u256::nsub(&u256::n(), &s) } else { s };
        return Ok(Signature { r, s });
    }
    Err("could not produce a signature".into())
}

pub fn verify(pubkey: &Affine, hash: &[u8; 32], sig: &Signature) -> bool {
    // r and s must be in [1, n-1]. r = 0, s = 0 and anything at or above n are
    // all rejected here; low-S is a policy rule, not a validity rule, so a
    // high-S signature still verifies.
    if !sig.r.lt(&u256::n()) || !sig.s.lt(&u256::n()) || sig.r.is_zero() || sig.s.is_zero() { return false; }
    // A public key off the curve, or the identity, verifies nothing.
    if pubkey.inf || !on_curve(pubkey) { return false; }
    let e = u256::mod_n(&U256::from_be_bytes(hash));
    let w = match u256::ninv(&sig.s) { Some(v) => v, None => return false };
    let u1 = u256::nmul(&e, &w);
    let u2 = u256::nmul(&sig.r, &w);
    let p1 = scalar_mul(&u1, &g());
    let p2 = scalar_mul(&u2, pubkey);
    let sum = add(&p1, &p2);
    if sum.inf { return false; }
    let x = u256::mod_n(&sum.x);
    x == sig.r
}

/// Parse a strict DER signature, the shape BIP-66 requires: one SEQUENCE
/// holding two INTEGERs, every length minimal, no trailing bytes, no negative
/// integer and no needless leading zero. Range checks on r and s belong to
/// `verify`, which rejects zero and anything at or above the group order.
pub fn parse_der(b: &[u8]) -> Result<Signature, String> {
    // 8 bytes is the shortest possible: 30 06 02 01 xx 02 01 xx.
    if b.len() < 8 { return Err("DER signature is too short".into()); }
    if b.len() > 72 { return Err("DER signature is too long".into()); }
    if b[0] != 0x30 { return Err("DER: expected a SEQUENCE".into()); }
    if b[1] as usize != b.len() - 2 { return Err("DER: wrong sequence length".into()); }
    if b[2] != 0x02 { return Err("DER: expected an INTEGER for r".into()); }
    let rlen = b[3] as usize;
    if rlen == 0 { return Err("DER: r has no bytes".into()); }
    // 4 header bytes for r, then at least 2 header bytes for s.
    if rlen + 6 > b.len() { return Err("DER: r runs past the end".into()); }
    let r_bytes = &b[4..4 + rlen];
    let s_off = 4 + rlen;
    if b[s_off] != 0x02 { return Err("DER: expected an INTEGER for s".into()); }
    let slen = b[s_off + 1] as usize;
    if slen == 0 { return Err("DER: s has no bytes".into()); }
    if s_off + 2 + slen != b.len() { return Err("DER: s length does not reach the end".into()); }
    let s_bytes = &b[s_off + 2..];

    fn integer(name: &str, v: &[u8]) -> Result<U256, String> {
        if v[0] & 0x80 != 0 { return Err(format!("DER: {} is negative", name)); }
        if v.len() > 1 && v[0] == 0x00 && v[1] & 0x80 == 0 {
            return Err(format!("DER: {} has a needless leading zero", name));
        }
        // 33 bytes is the longest a 256-bit integer can be: 32 plus a sign byte.
        if v.len() > 33 || (v.len() == 33 && v[0] != 0x00) {
            return Err(format!("DER: {} does not fit in 256 bits", name));
        }
        let start = if v.len() == 33 { 1 } else { 0 };
        U256::from_be_slice(&v[start..]).ok_or_else(|| format!("DER: {} is too wide", name))
    }
    Ok(Signature { r: integer("r", r_bytes)?, s: integer("s", s_bytes)? })
}

pub fn sign_der(sig: &Signature) -> Vec<u8> {
    fn int_bytes(v: &U256) -> Vec<u8> {
        let b = v.to_be_bytes();
        let mut i = 0;
        while i < 31 && b[i] == 0 { i += 1; }
        let mut out = b[i..].to_vec();
        if out[0] & 0x80 != 0 { out.insert(0, 0x00); }
        out
    }
    let r = int_bytes(&sig.r);
    let s = int_bytes(&sig.s);
    let mut body = Vec::new();
    body.push(0x02); body.push(r.len() as u8); body.extend_from_slice(&r);
    body.push(0x02); body.push(s.len() as u8); body.extend_from_slice(&s);
    let mut out = vec![0x30, body.len() as u8];
    out.extend_from_slice(&body);
    out
}

pub fn pubkey_hash_hex(p: &Affine) -> String { crate::hashes::to_hex(&hash160_compressed(p)) }

pub fn compressed_hex(p: &Affine) -> String { crate::hashes::to_hex(&encode_compressed(p)) }

pub fn double_sha_hex(data: &[u8]) -> String { crate::hashes::to_hex(&sha256d(data)) }

pub fn single_sha_hex(data: &[u8]) -> String { crate::hashes::to_hex(&sha256(data)) }


// ---------------------------- extended public keys -------------------------

const XPUB_MAIN: [u8; 4] = [0x04, 0x88, 0xB2, 0x1E];
const XPRV_MAIN: [u8; 4] = [0x04, 0x88, 0xAD, 0xE4];
const XPUB_TEST: [u8; 4] = [0x04, 0x35, 0x87, 0xCF];
const XPRV_TEST: [u8; 4] = [0x04, 0x35, 0x83, 0x94];

pub struct ExtPub {
    pub point: Affine,
    pub chain: [u8; 32],
    pub depth: u8,
    pub parent_fp: [u8; 4],
    pub child: u32,
    pub testnet: bool,
}

pub enum ParsedKey {
    Public(ExtPub),
    /// A private extended key. Deliberately never usable by the explorer.
    Private(u8),
}

pub fn parse_extended(s: &str) -> Result<ParsedKey, String> {
    let raw = crate::codec::base58check_decode(s)?;
    if raw.len() != 78 { return Err(format!("extended key is {} bytes, expected 78", raw.len())); }
    let version: [u8; 4] = [raw[0], raw[1], raw[2], raw[3]];
    let testnet = version == XPUB_TEST || version == XPRV_TEST;
    if version == XPRV_MAIN || version == XPRV_TEST {
        return Ok(ParsedKey::Private(raw[45]));
    }
    if version != XPUB_MAIN && version != XPUB_TEST {
        return Err("not an extended key: the version bytes match neither xpub nor xprv".into());
    }
    let mut chain = [0u8; 32];
    chain.copy_from_slice(&raw[13..45]);
    let point = decode(&raw[45..78])?;
    let mut fp = [0u8; 4];
    fp.copy_from_slice(&raw[5..9]);
    let child = u32::from_be_bytes([raw[9], raw[10], raw[11], raw[12]]);
    Ok(ParsedKey::Public(ExtPub { point, chain, depth: raw[4], parent_fp: fp, child, testnet }))
}

impl ExtPub {
    pub fn fingerprint(&self) -> [u8; 4] {
        let h = hash160_compressed(&self.point);
        [h[0], h[1], h[2], h[3]]
    }

    /// Non-hardened public derivation: child = parent + IL*G.
    /// Hardened indices are impossible from a public key, which is the whole
    /// point of hardened derivation.
    pub fn derive_child(&self, index: u32) -> Result<ExtPub, String> {
        if index >= 0x8000_0000 {
            return Err("hardened derivation needs the private key, which this app will not take".into());
        }
        let mut data = Vec::with_capacity(37);
        data.extend_from_slice(&encode_compressed(&self.point));
        data.extend_from_slice(&index.to_be_bytes());
        let i = hmac_sha512(&self.chain, &data);
        let il = U256::from_be_slice(&i[..32]).ok_or("bad tweak")?;
        if !il.lt(&u256::n()) { return Err("invalid child (tweak above the group order)".into()); }
        let tweak_point = scalar_mul(&il, &g());
        let child_point = add(&self.point, &tweak_point);
        if child_point.inf { return Err("invalid child (point at infinity)".into()); }
        let mut chain = [0u8; 32];
        chain.copy_from_slice(&i[32..]);
        // An xpub can already be at depth 255; one more would wrap round to 0
        // and serialise as a master key.
        let depth = match self.depth.checked_add(1) {
            Some(d) => d,
            None => return Err("depth 255 is the deepest BIP-32 key".into()),
        };
        Ok(ExtPub {
            point: child_point,
            chain,
            depth,
            parent_fp: self.fingerprint(),
            child: index,
            testnet: self.testnet,
        })
    }

    pub fn derive_path(&self, path: &[u32]) -> Result<ExtPub, String> {
        let mut cur = ExtPub { point: self.point, chain: self.chain, depth: self.depth,
                               parent_fp: self.parent_fp, child: self.child, testnet: self.testnet };
        for &i in path { cur = cur.derive_child(i)?; }
        Ok(cur)
    }

    pub fn serialize(&self) -> String {
        let mut v = Vec::with_capacity(78);
        v.extend_from_slice(if self.testnet { &XPUB_TEST } else { &XPUB_MAIN });
        v.push(self.depth);
        v.extend_from_slice(&self.parent_fp);
        v.extend_from_slice(&self.child.to_be_bytes());
        v.extend_from_slice(&self.chain);
        v.extend_from_slice(&encode_compressed(&self.point));
        crate::codec::base58check_encode(&v)
    }

    pub fn p2wpkh(&self) -> String {
        p2wpkh_address(&self.point, if self.testnet { "tb" } else { "bc" })
    }
    pub fn p2pkh(&self) -> String { p2pkh_address(&self.point, self.testnet) }
    pub fn p2tr(&self) -> String {
        p2tr_address(&self.point, if self.testnet { "tb" } else { "bc" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(s: &str) -> U256 { U256::from_hex(s).unwrap() }

    #[test]
    fn known_multiples_of_g() {
        let g1 = scalar_mul(&ONE, &g());
        assert_eq!(g1.x.to_hex(), "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
        assert_eq!(g1.y.to_hex(), "483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8");

        let g2 = scalar_mul(&U256::from_u64(2), &g());
        assert_eq!(g2.x.to_hex(), "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5");
        assert_eq!(g2.y.to_hex(), "1ae168fea63dc339a3c58419466ceaeef7f632653266d0e1236431a950cfe52a");

        let g3 = scalar_mul(&U256::from_u64(3), &g());
        assert_eq!(g3.x.to_hex(), "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
        assert_eq!(g3.y.to_hex(), "388f7b0f632de8140fe337e62a37f3566500a99934c2231b6cb9fd7584b8e672");
    }

    #[test]
    fn order_and_negation() {
        let nm1 = u256::nsub(&u256::n(), &ONE);
        let p = scalar_mul(&nm1, &g());
        assert_eq!(p.x, gx());
        assert_eq!(p.y, u256::fsub(&u256::p(), &gy()));
        assert!(scalar_mul(&u256::n(), &g()).inf);
        assert!(on_curve(&g()));
    }

    #[test]
    fn sec1_roundtrip() {
        let p = scalar_mul(&h("deadbeef"), &g());
        let c = decode(&encode_compressed(&p)).unwrap();
        let u = decode(&encode_uncompressed(&p)).unwrap();
        assert_eq!(c, p);
        assert_eq!(u, p);
    }

    #[test]
    fn bip32_vector1_master() {
        let seed = h("000102030405060708090a0b0c0d0e0f").to_be_bytes();
        let m = master_from_seed(&seed[16..]).unwrap();
        assert_eq!(m.serialize_private(),
            "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi");
    }

    #[test]
    fn bip32_public_derivation_vector1() {
        // xpub at m/0'/1/2' from BIP-32 test vector 1
        let k = match parse_extended("xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5").unwrap() {
            ParsedKey::Public(p) => p,
            _ => panic!("expected a public key"),
        };
        let two = k.derive_child(2).unwrap();
        assert_eq!(two.serialize(),
            "xpub6FHa3pjLCk84BayeJxFW2SP4XRrFd1JYnxeLeU8EqN3vDfZmbqBqaGJAyiLjTAwm6ZLRQUMv1ZACTj37sR62cfN7fe5JnJ7dh8zL4fiyLHV");
        let last = two.derive_child(1_000_000_000).unwrap();
        assert_eq!(last.serialize(),
            "xpub6H1LXWLaKsWFhvm6RVpEL9P4KfRZSW7abD2ttkWP3SSQvnyA8FSVqNTEcYFgJS2UaFcxupHiYkro49S8yGasTvXEYBVPamhGW6cFJodrTHy");
    }

    #[test]
    fn bip32_refuses_private_keys_and_hardened() {
        let prv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
        assert!(matches!(parse_extended(prv).unwrap(), ParsedKey::Private(_)));
        let k = match parse_extended("xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5").unwrap() {
            ParsedKey::Public(p) => p,
            _ => panic!(),
        };
        assert!(k.derive_child(0x8000_0000).is_err());
    }

    #[test]
    fn ecdsa_sign_verify_low_s() {
        let d = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
        let hash = sha256(b"curve lab");
        let sig = sign(&d, &hash).unwrap();
        assert!(sig.s.lt(&u256::n().shr1()) || sig.s.eq_u(&u256::n().shr1()));
        let pubkey = scalar_mul(&d, &g());
        assert!(verify(&pubkey, &hash, &sig));
        let mut bad = hash;
        bad[0] ^= 1;
        assert!(!verify(&pubkey, &bad, &sig));
    }

    // ---------------- external published vectors ----------------

    /// BIP-86 test vectors: the three addresses the BIP prints for its own root
    /// key. The root xprv is taken apart here rather than through
    /// `parse_extended`, which refuses private keys on purpose.
    #[test]
    fn bip86_taproot_vectors() {
        let raw = crate::codec::base58check_decode(
            "xprv9s21ZrQH143K3GJpoapnV8SFfukcVBSfeCficPSGfubmSFDxo1kuHnLisriDvSnRRuL2Qrg5ggqHKNVpxR86QEC8w35uxmGoggxtQTPvfUu",
        ).unwrap();
        assert_eq!(raw.len(), 78);
        let mut chain = [0u8; 32];
        chain.copy_from_slice(&raw[13..45]);
        let root = ExtKey {
            key: U256::from_be_slice(&raw[46..78]).unwrap(),
            chain,
            depth: 0,
            parent_fp: [0; 4],
            child: 0,
        };
        let hard = 0x8000_0000u32;
        let cases: [(&[u32], &str); 3] = [
            (&[86 + hard, hard, hard, 0, 0],
             "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"),
            (&[86 + hard, hard, hard, 0, 1],
             "bc1p4qhjn9zdvkux4e44uhx8tc55attvtyu358kutcqkudyccelu0was9fqzwh"),
            (&[86 + hard, hard, hard, 1, 0],
             "bc1p3qkhfews2uk44qtvauqyr2ttdsw7svhkl9nkm9s9c3x4ax5h60wqwruhk7"),
        ];
        for (path, want) in cases.iter() {
            let k = root.derive_path(path).unwrap();
            assert_eq!(&p2tr_address(&k.public(), "bc"), want, "path {:?}", path);
        }
    }

    fn hex_bytes(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }

    /// BIP-32 test vector 2: the master key both ways, and the private key at
    /// m/0/2147483647'. Only the strings corroborated against a second,
    /// independent derivation are asserted here; a vector that cannot be
    /// confirmed is worse than no vector.
    #[test]
    fn bip32_vector2() {
        let seed = hex_bytes("fffcf9f6f3f0edeae7e4e1dedbd8d5d2cfccc9c6c3c0bdbab7b4b1aeaba8a5a29f9c999693908d8a8784817e7b7875726f6c696663605d5a5754514e4b484542");
        let m = master_from_seed(&seed).unwrap();
        assert_eq!(m.serialize_private(),
            "xprv9s21ZrQH143K31xYSDQpPDxsXRTUcvj2iNHm5NUtrGiGG5e2DtALGdso3pGz6ssrdK4PFmM8NSpSBHNqPqm55Qn3LqFtT2emdEXVYsCzC2U");
        assert_eq!(m.serialize_public(),
            "xpub661MyMwAqRbcFW31YEwpkMuc5THy2PSt5bDMsktWQcFF8syAmRUapSCGu8ED9W6oDMSgv6Zz8idoc4a6mr8BDzTJY47LJhkJ8UB7WEGuduB");
        // 0xFFFFFFFF is 2147483647', the hardened step the vector takes next.
        let k = m.derive_path(&[0, 0xFFFF_FFFF]).unwrap();
        assert_eq!(k.serialize_private(),
            "xprv9wSp6B7kry3Vj9m1zSnLvN3xH8RdsPP1Mh7fAaR7aRLcQMKTR2vidYEeEg2mUCTAwCd6vnxVrcjfy2kRgVsFawNzmjuHc2YmYRmagcEPdU9");
        assert_eq!(k.depth, 2);
        assert_eq!(k.child, 0xFFFF_FFFF);
    }

    /// BIP-32 test vector 3: a master key with a leading zero byte, the case
    /// that catches implementations which trim it before serialising.
    #[test]
    fn bip32_vector3_leading_zero() {
        let seed = hex_bytes("4b381541583be4423346c643850da4b320e46a87ae3d2a4e6da11eba819cd4acba45d239319ac14f863b8d5ab5a0d0c64d2e8a1e7d1457df2e5a3c51c73235be");
        let m = master_from_seed(&seed).unwrap();
        assert_eq!(m.serialize_private(),
            "xprv9s21ZrQH143K25QhxbucbDDuQ4naNntJRi4KUfWT7xo4EKsHt2QJDu7KXp1A3u7Bi1j8ph3EGsZ9Xvz9dGuVrtHHs7pXeTzjuxBrCmmhgC6");
        assert_eq!(m.serialize_public(),
            "xpub661MyMwAqRbcEZVB4dScxMAdx6d4nFc9nvyvH3v4gJL378CSRZiYmhRoP7mBy6gSPSCYk6SzXPTf3ND1cZAceL7SfJ1Z3GC8vBgp2epUt13");
        let k = m.derive_path(&[0x8000_0000]).unwrap();
        assert_eq!(k.serialize_private(),
            "xprv9uPDJpEQgRQfDcW7BkF7eTya6RPxXeJCqCJGHuCJ4GiRVLzkTXBAJMu2qaMWPrS7AANYqdq6vcBcBUdJCVVFceUvJFjaPdGZ2y9WACViL4L");
        assert_eq!(k.serialize_public(),
            "xpub68NZiKmJWnxxS6aaHmn81bvJeTESw724CRDs6HbuccFQN9Ku14VQrADWgqbhhTHBaohPX4CjNLf9fq9MYo6oDaPPLPxSb7gwQN3ih19Zm4Y");
    }

    // ---------------- edge cases ----------------

    #[test]
    fn scalar_mul_edges() {
        assert!(scalar_mul(&ZERO, &g()).inf);
        assert!(scalar_mul_ct(&ZERO, &g()).inf);
        assert_eq!(scalar_mul(&ONE, &g()), g());
        assert_eq!(scalar_mul_ct(&ONE, &g()), g());
        assert!(scalar_mul(&U256::from_u64(5), &Affine::INF).inf);
        assert!(scalar_mul_ct(&U256::from_u64(5), &Affine::INF).inf);
        assert!(scalar_mul(&u256::n(), &g()).inf);
        assert!(scalar_mul_ct(&u256::n(), &g()).inf);
        let (np1, _) = u256::n().add(&ONE);
        assert_eq!(scalar_mul(&np1, &g()), g());
        assert_eq!(scalar_mul_ct(&np1, &g()), g());
        // A scalar above n is taken as it stands, reduced by the group itself.
        let all_ones = U256([u64::MAX; 4]);
        assert_eq!(scalar_mul(&all_ones, &g()), scalar_mul(&u256::mod_n(&all_ones), &g()));
    }

    /// Self-consistency: the constant-time path must give the same point as the
    /// variable-time one for every scalar, including the awkward shapes.
    #[test]
    fn scalar_mul_ct_agrees_selfconsistency() {
        let mut x = 0x243F6A8885A308D3u64;
        let mut cases = vec![
            ONE,
            U256::from_u64(2),
            U256::from_u64(16),
            U256([u64::MAX, 0, 0, 0]),
            U256([0, 0, 0, 1]),
            U256([0, 0, 0, 0xF000_0000_0000_0000]),
            u256::nsub(&u256::n(), &ONE),
            u256::n().shr1(),
        ];
        for _ in 0..8 {
            let mut l = [0u64; 4];
            for limb in l.iter_mut() {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                *limb = x;
            }
            cases.push(u256::mod_n(&U256(l)));
        }
        for k in cases {
            assert_eq!(scalar_mul(&k, &g()), scalar_mul_ct(&k, &g()), "k = {}", k.to_hex());
        }
    }

    #[test]
    fn point_arithmetic_edges() {
        let gg = g();
        let two_g = scalar_mul(&U256::from_u64(2), &gg);
        assert_eq!(add(&gg, &gg), two_g);
        assert!(add(&gg, &neg(&gg)).inf);
        assert_eq!(add(&gg, &Affine::INF), gg);
        assert_eq!(add(&Affine::INF, &gg), gg);
        assert!(add(&Affine::INF, &Affine::INF).inf);
        assert!(neg(&Affine::INF).inf);
        assert!(on_curve(&Affine::INF));
        // A y of zero is its own negation and must stay a reduced element.
        let flat = Affine::new(gx(), ZERO);
        assert_eq!(neg(&flat), flat);
        // Off-curve points are rejected, coordinates at or above p included.
        assert!(!on_curve(&Affine::new(gx(), gx())));
        assert!(!on_curve(&Affine::new(u256::p(), ZERO)));
        assert!(!on_curve(&Affine::new(ZERO, u256::p())));
    }

    #[test]
    fn decode_rejects_bad_keys() {
        assert!(decode(&[]).is_err());
        assert!(decode(&[0x00]).is_err());
        assert!(decode(&[0x02]).is_err());
        let mut k = [0u8; 33];
        k[0] = 0x02;
        k[1..].copy_from_slice(&u256::p().to_be_bytes());
        assert!(decode(&k).is_err(), "x = p must be rejected");
        k[1..].copy_from_slice(&U256([u64::MAX; 4]).to_be_bytes());
        assert!(decode(&k).is_err());
        // x = 0 gives x^3 + 7 = 7, which is not a square mod p.
        k[1..].copy_from_slice(&ZERO.to_be_bytes());
        assert!(decode(&k).is_err());
        let mut u = encode_uncompressed(&g()).to_vec();
        u[0] = 0x06;
        assert!(decode(&u).is_err());
        u[0] = 0x04;
        u.push(0);
        assert!(decode(&u).is_err());
        let mut bad = encode_uncompressed(&g());
        bad[64] ^= 1;
        assert!(decode(&bad).is_err());
        // Both parities decode, to points that are each other's negation.
        let mut c = encode_compressed(&g());
        let even = decode(&c).unwrap();
        c[0] ^= 1;
        let odd = decode(&c).unwrap();
        assert_eq!(odd, neg(&even));
    }

    #[test]
    fn ecdsa_rejects_malformed_signatures() {
        let d = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
        let hash = sha256(b"curve lab");
        let pubkey = scalar_mul(&d, &g());
        let sig = sign(&d, &hash).unwrap();
        assert!(verify(&pubkey, &hash, &sig));
        let nn = u256::n();
        let bad = [
            Signature { r: ZERO, s: sig.s },
            Signature { r: sig.r, s: ZERO },
            Signature { r: ZERO, s: ZERO },
            Signature { r: nn, s: sig.s },
            Signature { r: sig.r, s: nn },
            Signature { r: U256([u64::MAX; 4]), s: sig.s },
            Signature { r: sig.r, s: U256([u64::MAX; 4]) },
        ];
        for b in bad.iter() {
            assert!(!verify(&pubkey, &hash, b), "accepted r={} s={}", b.r.to_hex(), b.s.to_hex());
        }
        // High-S is valid ECDSA, even though the signer never produces it.
        let high = Signature { r: sig.r, s: u256::nsub(&nn, &sig.s) };
        assert!(verify(&pubkey, &hash, &high));
        assert!(!verify(&Affine::INF, &hash, &sig));
        assert!(!verify(&Affine::new(gx(), gx()), &hash, &sig));
        let other = scalar_mul(&U256::from_u64(12345), &g());
        assert!(!verify(&other, &hash, &sig));
    }

    #[test]
    fn sign_rejects_keys_out_of_range() {
        let hash = sha256(b"x");
        assert!(sign(&ZERO, &hash).is_err());
        assert!(sign(&u256::n(), &hash).is_err());
        assert!(sign(&U256([u64::MAX; 4]), &hash).is_err());
        assert!(sign(&ONE, &hash).is_ok());
        let (nm1, _) = u256::n().sub(&ONE);
        assert!(sign(&nm1, &hash).is_ok());
    }

    #[test]
    fn der_round_trip_and_strictness() {
        let d = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
        let hash = sha256(b"der");
        let sig = sign(&d, &hash).unwrap();
        let der = sign_der(&sig);
        assert_eq!(der[0], 0x30);
        assert_eq!(der[1] as usize, der.len() - 2);
        let back = parse_der(&der).unwrap();
        assert_eq!((back.r, back.s), (sig.r, sig.s));
        // A leading byte above 0x7f must be padded, and the pad must be needed.
        let big = Signature { r: U256([0, 0, 0, 0xFF00_0000_0000_0000]), s: ONE };
        let d2 = sign_der(&big);
        assert_eq!(d2[4], 0x00);
        assert_eq!(parse_der(&d2).unwrap().r, big.r);
        assert_eq!(sign_der(&Signature { r: ZERO, s: ZERO }),
                   vec![0x30, 0x06, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00]);

        assert!(parse_der(&[]).is_err());
        assert!(parse_der(&[0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01]).is_err());
        assert!(parse_der(&[0x31, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x07, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x06, 0x03, 0x01, 0x01, 0x02, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x06, 0x02, 0x01, 0x01, 0x03, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x06, 0x02, 0x00, 0x02, 0x02, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x06, 0x02, 0x01, 0x81, 0x02, 0x01, 0x01]).is_err());
        assert!(parse_der(&[0x30, 0x07, 0x02, 0x02, 0x00, 0x01, 0x02, 0x01, 0x01]).is_err());
        let mut trailing = sign_der(&sig);
        trailing.push(0x00);
        assert!(parse_der(&trailing).is_err());
        for i in 1..6u64 {
            let s = sign(&U256::from_u64(i), &sha256(&[i as u8])).unwrap();
            let got = parse_der(&sign_der(&s)).unwrap();
            assert_eq!((got.r, got.s), (s.r, s.s));
        }
    }

    #[test]
    fn bip32_seed_and_depth_limits() {
        assert!(master_from_seed(&[0u8; 15]).is_err());
        assert!(master_from_seed(&[0u8; 65]).is_err());
        assert!(master_from_seed(&[]).is_err());
        assert!(master_from_seed(&[0u8; 16]).is_ok());
        assert!(master_from_seed(&[0u8; 64]).is_ok());
        let m = master_from_seed(&[7u8; 32]).unwrap();
        // 2^31 - 1 is the last normal index, 2^31 the first hardened one.
        let a = m.derive_child(0x7FFF_FFFF).unwrap();
        let b = m.derive_child(0x8000_0000).unwrap();
        assert_ne!(a.key, b.key);
        assert_eq!(a.depth, 1);
        assert_eq!(b.parent_fp, m.fingerprint());
        // Depth stops at 255 instead of wrapping round to 0.
        let mut deep = ExtKey { key: m.key, chain: m.chain, depth: 255, parent_fp: [0; 4], child: 0 };
        assert!(deep.derive_child(0).is_err());
        deep.depth = 254;
        assert_eq!(deep.derive_child(0).unwrap().depth, 255);
    }

    #[test]
    fn xpub_depth_stops_at_255() {
        let k = match parse_extended("xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5").unwrap() {
            ParsedKey::Public(p) => p,
            _ => panic!("expected a public key"),
        };
        let deep = ExtPub { point: k.point, chain: k.chain, depth: 255,
                            parent_fp: k.parent_fp, child: k.child, testnet: k.testnet };
        assert!(deep.derive_child(0).is_err());
        let near = ExtPub { point: k.point, chain: k.chain, depth: 254,
                            parent_fp: k.parent_fp, child: k.child, testnet: k.testnet };
        assert_eq!(near.derive_child(0).unwrap().depth, 255);
    }

    #[test]
    fn xpub_parse_rejects_junk() {
        assert!(parse_extended("").is_err());
        assert!(parse_extended("not an xpub").is_err());
        let short = crate::codec::base58check_encode(&[0x04, 0x88, 0xB2, 0x1E, 0x00]);
        assert!(parse_extended(&short).is_err());
        let mut body = vec![0x01, 0x02, 0x03, 0x04];
        body.extend_from_slice(&[0u8; 74]);
        assert!(parse_extended(&crate::codec::base58check_encode(&body)).is_err());
        let mut body = vec![0x04, 0x88, 0xB2, 0x1E];
        body.extend_from_slice(&[0u8; 74]);
        assert!(parse_extended(&crate::codec::base58check_encode(&body)).is_err());
        let good = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        let mut bad: Vec<char> = good.chars().collect();
        bad[50] = if bad[50] == 'a' { 'b' } else { 'a' };
        assert!(parse_extended(&bad.into_iter().collect::<String>()).is_err());
    }

    #[test]
    fn taproot_output_key_is_tweaked() {
        let out = taproot_output_key(&g()).unwrap();
        assert_ne!(out, g().x.to_be_bytes(), "the output key must be tweaked");
        // lift_x always returns the even-y point.
        let lifted = lift_x(&g().x).unwrap();
        assert!(!lifted.y.is_odd());
        assert!(on_curve(&lifted));
        assert_eq!(lift_x(&u256::p()), None);
        assert_eq!(lift_x(&ZERO), None);
        assert!(taproot_output_key(&Affine::INF).is_none());
        // Both lifts of one x give the same output key, as only x goes in.
        let odd = neg(&lifted);
        assert_eq!(taproot_output_key(&odd), taproot_output_key(&lifted));
        let a = p2tr_address(&g(), "bc");
        assert!(a.starts_with("bc1p"), "{}", a);
        let dec = crate::codec::bech32_decode(&a).unwrap();
        assert_eq!((dec.witver, dec.program.len()), (1, 32));
    }

    /// BIP-341's own wallet test vectors (`bip-0341/wallet-test-vectors.json`,
    /// the `scriptPubKey` section), the first three: the tweak, the output key
    /// and the address, with and without a merkle root. The parity is the one
    /// in the published control block, whose first byte is the leaf version
    /// 0xc0 or'd with it.
    #[test]
    fn taproot_tweak_matches_bip341_vectors() {
        let cases: [(&str, Option<&str>, &str, &str, &str, u8); 3] = [
            ("d6889cb081036e0faefa3a35157ad71086b123b2b144b649798b494c300a961d", None,
             "b86e7be8f39bab32a6f2c0443abbc210f0edac0e2c53d501b36b64437d9c6c70",
             "53a1f6e454df1aa2776a2814a721372d6258050de330b3c6d10ee8f4e0dda343",
             "bc1p2wsldez5mud2yam29q22wgfh9439spgduvct83k3pm50fcxa5dps59h4z5", 1),
            ("187791b6f712a8ea41c8ecdd0ee77fab3e85263b37e1ec18a3651926b3a6cf27",
             Some("5b75adecf53548f3ec6ad7d78383bf84cc57b55a3127c72b9a2481752dd88b21"),
             "cbd8679ba636c1110ea247542cfbd964131a6be84f873f7f3b62a777528ed001",
             "147c9c57132f6e7ecddba9800bb0c4449251c92a1e60371ee77557b6620f3ea3",
             "bc1pz37fc4cn9ah8anwm4xqqhvxygjf9rjf2resrw8h8w4tmvcs0863sa2e586", 1),
            ("93478e9488f956df2396be2ce6c5cced75f900dfa18e7dabd2428aae78451820",
             Some("c525714a7f49c28aedbbba78c005931a81c234b2f6c99a73e4d06082adc8bf2b"),
             "6af9e28dbf9d6aaf027696e2598a5b3d056f5fd2355a7fd5a37a0e5008132d30",
             "e4d810fd50586274face62b8a807eb9719cef49c04177cc6b76a9a4251d5450e",
             "bc1punvppl2stp38f7kwv2u2spltjuvuaayuqsthe34hd2dyy5w4g58qqfuag5", 0),
        ];
        for (internal, merkle, tweak, output, address, parity) in cases {
            let p = lift_x(&h(internal)).unwrap();
            let root = merkle.map(|m| h(m).to_be_bytes());
            let t = taproot_tweak(&p, root.as_ref()).unwrap();
            assert_eq!(t.tweak.to_hex(), tweak, "tweak for {}", internal);
            assert_eq!(crate::hashes::to_hex(&t.output.x.to_be_bytes()), output, "output for {}", internal);
            assert_eq!(t.parity, parity, "parity for {}", internal);
            assert_eq!(crate::codec::bech32_encode("bc", 1, &t.output.x.to_be_bytes()), address);
        }
        // With no merkle root the tweak is over x(P) alone, which is what
        // `taproot_output_key` (BIP-86) is, so the two must not disagree.
        let p = lift_x(&h(cases[0].0)).unwrap();
        assert_eq!(taproot_output_key(&p).unwrap(), taproot_tweak(&p, None).unwrap().output.x.to_be_bytes());
        // An all-zero merkle root is a root, not the absence of one.
        assert_ne!(taproot_tweak(&p, Some(&[0u8; 32])).unwrap().tweak,
                   taproot_tweak(&p, None).unwrap().tweak);
    }

    #[test]
    fn ecdsa_is_deterministic() {
        let d = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
        let hash = sha256(b"same message");
        let a = sign(&d, &hash).unwrap();
        let b = sign(&d, &hash).unwrap();
        assert_eq!(a.r, b.r);
        assert_eq!(a.s, b.s);
    }
}
