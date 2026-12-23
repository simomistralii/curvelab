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

pub fn gx() -> U256 {
    U256::from_hex("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798").unwrap()
}
pub fn gy() -> U256 {
    U256::from_hex("483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8").unwrap()
}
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

/// k*P with a 4-bit window: 64 window steps, 4 doublings each.
pub fn scalar_mul(k: &U256, p: &Affine) -> Affine {
    if p.inf || k.is_zero() { return Affine::INF; }
    let mut table = [Affine::INF; 16];
    table[1] = *p;
    let mut j = Jac { x: p.x, y: p.y, z: ONE };
    for i in 2..16 {
        j = j.add_affine(p);
        table[i] = j.to_affine();
    }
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
        } else if !started {
            // still leading zeros
        }
    }
    if !started { return Affine::INF; }
    acc.to_affine()
}

pub fn add(p: &Affine, q: &Affine) -> Affine {
    let j = Jac { x: p.x, y: p.y, z: if p.inf { ZERO } else { ONE } };
    if p.inf { return *q; }
    j.add_affine(q).to_affine()
}

pub fn neg(p: &Affine) -> Affine {
    if p.inf { return Affine::INF; }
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
            // p = 3 mod 4, so sqrt is rhs^((p+1)/4)
            let (e, _) = u256::p().add(&ONE);
            let e = e.shr1().shr1();
            let mut y = u256::fpow(&rhs, &e);
            if u256::fmul(&y, &y) != rhs { return Err("x is not on the curve".into()); }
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

pub fn p2tr_address(p: &Affine, hrp: &str) -> String {
    // Key-path-only taproot: the internal key is used as the output key.
    let x = p.x.to_be_bytes();
    crate::codec::bech32_encode(hrp, 1, &x)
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
    let i = hmac_sha512(b"Bitcoin seed", seed);
    let k = U256::from_be_slice(&i[..32]).ok_or("bad key")?;
    if k.is_zero() || !k.lt(&u256::n()) { return Err("seed produced an invalid key".into()); }
    let mut chain = [0u8; 32];
    chain.copy_from_slice(&i[32..]);
    Ok(ExtKey { key: k, chain, depth: 0, parent_fp: [0; 4], child: 0 })
}

impl ExtKey {
    pub fn public(&self) -> Affine { scalar_mul(&self.key, &g()) }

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
        Ok(ExtKey {
            key: child_key,
            chain,
            depth: self.depth.wrapping_add(1),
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
    let h_int = U256::from_be_bytes(hash);
    let h_mod = if h_int.lt(&u256::n()) { h_int } else { u256::reduce_generic(&h_int.mul_wide(&ONE), &u256::n()) };
    let h = h_mod.to_be_bytes();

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
    loop {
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
}

pub struct Signature { pub r: U256, pub s: U256 }

pub fn sign(priv_key: &U256, hash: &[u8; 32]) -> Result<Signature, String> {
    if priv_key.is_zero() || !priv_key.lt(&u256::n()) { return Err("private key out of range".into()); }
    let h_int = U256::from_be_bytes(hash);
    let e = if h_int.lt(&u256::n()) { h_int } else { u256::reduce_generic(&h_int.mul_wide(&ONE), &u256::n()) };

    for attempt in 0..64 {
        let k = rfc6979_k(priv_key, hash, attempt);
        let rp = scalar_mul(&k, &g());
        if rp.inf { continue; }
        let r = u256::reduce_generic(&rp.x.mul_wide(&ONE), &u256::n());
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
    if !sig.r.lt(&u256::n()) || !sig.s.lt(&u256::n()) || sig.r.is_zero() || sig.s.is_zero() { return false; }
    let h_int = U256::from_be_bytes(hash);
    let e = if h_int.lt(&u256::n()) { h_int } else { u256::reduce_generic(&h_int.mul_wide(&ONE), &u256::n()) };
    let w = match u256::ninv(&sig.s) { Some(v) => v, None => return false };
    let u1 = u256::nmul(&e, &w);
    let u2 = u256::nmul(&sig.r, &w);
    let p1 = scalar_mul(&u1, &g());
    let p2 = scalar_mul(&u2, pubkey);
    let sum = add(&p1, &p2);
    if sum.inf { return false; }
    let x = u256::reduce_generic(&sum.x.mul_wide(&ONE), &u256::n());
    x == sig.r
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
        Ok(ExtPub {
            point: child_point,
            chain,
            depth: self.depth.wrapping_add(1),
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
