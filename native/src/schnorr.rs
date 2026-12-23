//! BIP-340: Schnorr signatures over secp256k1, with x-only public keys.
//!
//! Verification is what op 14 exposes. Signing is here as well, but only as
//! `pub(crate)`: see `sign` for why it is deliberately not an op.
//!
//! Every refusal carries the reason in the words BIP-340 uses for it, so the
//! Selftest screen can print the BIP's own test-vector comment beside it.

use crate::hashes::sha256;
use crate::k1::{self, Affine};
use crate::u256::{self, U256};

/// BIP-340's tag strings. The BIP spells them with the four-digit BIP number,
/// "BIP0340/challenge" and not "BIP340/challenge"; the published vectors only
/// reproduce with these exact bytes, which is the check that they are right.
const TAG_AUX: &[u8] = b"BIP0340/aux";
const TAG_NONCE: &[u8] = b"BIP0340/nonce";
const TAG_CHALLENGE: &[u8] = b"BIP0340/challenge";

/// SHA256(SHA256(tag) || SHA256(tag) || data), as `k1::tagged_hash` does it.
/// Named here so the three BIP-340 tags are visible in one place.
pub fn tagged(tag: &[u8], data: &[u8]) -> [u8; 32] { k1::tagged_hash(tag, data) }

/// The challenge e = int(hash_BIP0340/challenge(r || P || m)) mod n.
fn challenge(r: &[u8; 32], pk: &[u8; 32], msg: &[u8]) -> U256 {
    let mut data = Vec::with_capacity(64 + msg.len());
    data.extend_from_slice(r);
    data.extend_from_slice(pk);
    data.extend_from_slice(msg);
    u256::mod_n(&U256::from_be_bytes(&tagged(TAG_CHALLENGE, &data)))
}

/// Verify a 64-byte signature against a 32-byte x-only public key.
///
/// `Ok(())` means the signature verifies. `Err` carries why it does not, in
/// BIP-340's terms; a caller must not treat the distinction between reasons as
/// anything but a label, since all of them mean "invalid".
pub fn verify(pk: &[u8; 32], msg: &[u8], sig: &[u8; 64]) -> Result<(), String> {
    // "Let P = lift_x(int(pk)); fail if that fails."
    let px = U256::from_be_bytes(pk);
    if !px.lt(&u256::p()) {
        return Err("public key is not a valid x coordinate: it is at or above the field prime p".into());
    }
    let p = k1::lift_x(&px)
        .ok_or("public key is not a valid x coordinate: no point on the curve has it")?;

    // "Let r = int(sig[0:32]); fail if r >= p."
    let mut r_bytes = [0u8; 32];
    r_bytes.copy_from_slice(&sig[..32]);
    let r = U256::from_be_bytes(&r_bytes);
    if !r.lt(&u256::p()) {
        return Err("sig[0:32] is at or above the field prime p".into());
    }
    // "Let s = int(sig[32:64]); fail if s >= n."
    let mut s_bytes = [0u8; 32];
    s_bytes.copy_from_slice(&sig[32..]);
    let s = U256::from_be_bytes(&s_bytes);
    if !s.lt(&u256::n()) {
        return Err("sig[32:64] is at or above the curve order n".into());
    }

    // "Let R = s*G - e*P."
    let e = challenge(&r_bytes, pk, msg);
    let neg_e = if e.is_zero() { e } else { u256::nsub(&u256::n(), &e) };
    let rp = k1::add(&k1::scalar_mul(&s, &k1::g()), &k1::scalar_mul(&neg_e, &p));
    // "Fail if is_infinite(R)." The infinite point has no x and no parity, so
    // this check comes before the other two rather than being folded into them:
    // treating x(infinity) as 0 is exactly what BIP-340's vectors 9 and 10 are
    // there to catch.
    if rp.inf {
        return Err("sG - eP is the point at infinity".into());
    }
    if rp.y.is_odd() {
        return Err("has_even_y(R) is false".into());
    }
    if rp.x != r {
        return Err("x(R) does not equal sig[0:32]".into());
    }
    Ok(())
}

/// Sign per BIP-340. **Not an op, and not reachable from the JNI boundary.**
///
/// Curve Lab takes no private key: op 9 refuses an xprv on purpose, and giving
/// the app a signing entry point would make it one more place a key gets typed
/// into a phone, which is the habit this app argues against. The function is
/// here because the BIP's published vectors carry a secret key and the
/// signature it must produce, and a verifier checked only against its own
/// output is checked against nothing. `pub(crate)` keeps it available to
/// `selftest` and the tests, and nowhere else.
pub(crate) fn sign(sk: &U256, msg: &[u8], aux: &[u8; 32]) -> Result<[u8; 64], String> {
    if sk.is_zero() || !sk.lt(&u256::n()) {
        return Err("secret key is not in [1, n-1]".into());
    }
    let p = k1::scalar_mul_ct(sk, &k1::g());
    if p.inf { return Err("d*G is the point at infinity".into()); }
    let pk = p.x.to_be_bytes();
    // "Let d = d' if has_even_y(P), otherwise n - d'."
    let d = if p.y.is_odd() { u256::nsub(&u256::n(), sk) } else { *sk };

    // "Let t be the byte-wise xor of bytes(d) and hash_BIP0340/aux(a)."
    let mut t = d.to_be_bytes();
    let ah = tagged(TAG_AUX, aux);
    for i in 0..32 { t[i] ^= ah[i]; }

    let mut nonce_in = Vec::with_capacity(64 + msg.len());
    nonce_in.extend_from_slice(&t);
    nonce_in.extend_from_slice(&pk);
    nonce_in.extend_from_slice(msg);
    let k0 = u256::mod_n(&U256::from_be_bytes(&tagged(TAG_NONCE, &nonce_in)));
    if k0.is_zero() { return Err("the nonce reduced to zero".into()); }

    let rp = k1::scalar_mul_ct(&k0, &k1::g());
    if rp.inf { return Err("k*G is the point at infinity".into()); }
    // "Let k = k0 if has_even_y(R), otherwise n - k0."
    let k = if rp.y.is_odd() { u256::nsub(&u256::n(), &k0) } else { k0 };
    let r_bytes = rp.x.to_be_bytes();
    let e = challenge(&r_bytes, &pk, msg);
    let s = u256::nadd(&k, &u256::nmul(&e, &d));

    let mut sig = [0u8; 64];
    sig[..32].copy_from_slice(&r_bytes);
    sig[32..].copy_from_slice(&s.to_be_bytes());
    // BIP-340 ends by verifying what it just produced; a signer that emits an
    // invalid signature is worse than one that fails.
    verify(&pk, msg, &sig).map_err(|e| format!("the signature did not verify: {}", e))?;
    Ok(sig)
}

/// The x-only public key of a secret key, as BIP-340 writes it.
pub(crate) fn x_only_pubkey(sk: &U256) -> Option<[u8; 32]> {
    let p: Affine = k1::scalar_mul_ct(sk, &k1::g());
    if p.inf { None } else { Some(p.x.to_be_bytes()) }
}

/// `tagged_hash` over an empty message, for the tag-digest check in selftest.
pub fn tag_digest(tag: &[u8]) -> [u8; 32] { sha256(tag) }

#[cfg(test)]
mod tests {
    use super::*;

    fn hx(s: &str) -> Vec<u8> {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    /// BIP-340 vector 1, the one with a non-zero aux_rand, end to end.
    #[test]
    fn sign_and_verify_vector_one() {
        let sk = U256::from_hex("b7e151628aed2a6abf7158809cf4f3c762e7160f38b4da56a784d9045190cfef").unwrap();
        let msg = hx("243f6a8885a308d313198a2e03707344a4093822299f31d0082efa98ec4e6c89");
        let mut aux = [0u8; 32];
        aux[31] = 1;
        let sig = sign(&sk, &msg, &aux).unwrap();
        assert_eq!(crate::hashes::to_hex(&sig),
            "6896bd60eeae296db48a229ff71dfe071bde413e6d43f917dc8dcf8c78de33418906d11ac976abccb20b091292bff4ea897efcb639ea871cfa95f6de339e4b0a");
        let pk = x_only_pubkey(&sk).unwrap();
        assert_eq!(crate::hashes::to_hex(&pk),
            "dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659");
        assert!(verify(&pk, &msg, &sig).is_ok());
        // One bit anywhere in the message and it must stop verifying.
        let mut bad = msg.clone();
        bad[0] ^= 1;
        assert!(verify(&pk, &bad, &sig).is_err());
    }

    /// The tagged hash is SHA256(SHA256(tag) || SHA256(tag) || m), which is
    /// not SHA256(tag || m): getting that wrong still produces 32 bytes.
    #[test]
    fn tagged_hash_is_not_a_plain_hash() {
        let plain = sha256(&[TAG_CHALLENGE, &[0u8; 3][..]].concat());
        assert_ne!(tagged(TAG_CHALLENGE, &[0u8; 3]), plain);
        let t = sha256(TAG_CHALLENGE);
        let mut m = Vec::new();
        m.extend_from_slice(&t);
        m.extend_from_slice(&t);
        m.extend_from_slice(&[0u8; 3]);
        assert_eq!(tagged(TAG_CHALLENGE, &[0u8; 3]), sha256(&m));
        assert_eq!(tag_digest(TAG_CHALLENGE), t);
    }

    /// Messages of any length, which BIP-340 allows since 2022.
    #[test]
    fn any_message_length_signs_and_verifies() {
        let sk = U256::from_hex("0340034003400340034003400340034003400340034003400340034003400340").unwrap();
        let pk = x_only_pubkey(&sk).unwrap();
        for len in [0usize, 1, 17, 32, 100, 1000] {
            let msg = vec![0x99u8; len];
            let sig = sign(&sk, &msg, &[0u8; 32]).unwrap();
            assert!(verify(&pk, &msg, &sig).is_ok(), "length {}", len);
        }
    }

    #[test]
    fn range_rules_are_enforced() {
        let sk = U256::from_hex("0340034003400340034003400340034003400340034003400340034003400340").unwrap();
        let pk = x_only_pubkey(&sk).unwrap();
        let msg = [7u8; 32];
        let good = sign(&sk, &msg, &[0u8; 32]).unwrap();

        // s = n is out of range, s = n-1 is in it.
        let mut s_eq_n = good;
        s_eq_n[32..].copy_from_slice(&u256::n().to_be_bytes());
        assert!(verify(&pk, &msg, &s_eq_n).unwrap_err().contains("curve order"));

        // r = p is out of range.
        let mut r_eq_p = good;
        r_eq_p[..32].copy_from_slice(&u256::p().to_be_bytes());
        assert!(verify(&pk, &msg, &r_eq_p).unwrap_err().contains("field prime"));

        // A public key at the field prime is not a coordinate at all.
        assert!(verify(&u256::p().to_be_bytes(), &msg, &good).unwrap_err().contains("field prime"));

        // Zero is a valid field element but not an x coordinate of the curve.
        assert!(verify(&[0u8; 32], &msg, &good).unwrap_err().contains("no point on the curve"));

        // The signer refuses keys outside [1, n-1].
        assert!(sign(&u256::ZERO, &msg, &[0u8; 32]).is_err());
        assert!(sign(&u256::n(), &msg, &[0u8; 32]).is_err());
    }
}
