//! The known-answer checks shown on the Selftest screen.
//!
//! Every vector here is published somewhere specific, named in `source`, and
//! the code is judged by it: if a vector disagrees, the code is wrong.
//! The one check that is not an external vector is the RFC-6979 construction,
//! which is checked by re-signing the same message (see its label).

use crate::codec;
use crate::hashes;
use crate::k1;
use crate::toy::{self, Curve, Pt};
use crate::u256::{self, U256};

pub struct Check {
    pub name: String,
    pub expected: String,
    pub actual: String,
    pub pass: bool,
    pub source: String,
    /// True when the check is a known, declared limitation rather than a failure.
    pub limitation: bool,
}

fn ck(name: &str, expected: &str, actual: String, pass: bool, source: &str) -> Check {
    Check {
        name: name.to_string(),
        expected: expected.to_string(),
        actual,
        pass,
        source: source.to_string(),
        limitation: false,
    }
}

fn limitation(name: &str, expected: &str, actual: String, source: &str) -> Check {
    Check {
        name: name.to_string(),
        expected: expected.to_string(),
        actual,
        pass: false,
        source: source.to_string(),
        limitation: true,
    }
}

/// Hex to U256 for the constants in this file. A bad literal would be a bug
/// here, not bad input, but op 1 reaches this code: zero is a wrong answer that
/// shows up as a failed check rather than as a crash.
fn h(s: &str) -> U256 { U256::from_hex(s).unwrap_or(u256::ZERO) }

pub fn run() -> Vec<Check> {
    let mut v = Vec::new();

    // ---- hashes: FIPS 180-4 and the RIPEMD-160 specification ----
    v.push(ck(
        "SHA-256 of \"abc\"",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        hashes::to_hex(&hashes::sha256(b"abc")),
        hashes::to_hex(&hashes::sha256(b"abc")) == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "FIPS 180-4",
    ));
    v.push(ck(
        "SHA-512 of \"abc\"",
        "ddaf35a193617abacc417349ae204131...",
        hashes::to_hex(&hashes::sha512(b"abc")),
        hashes::to_hex(&hashes::sha512(b"abc"))
            == "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        "FIPS 180-4",
    ));
    v.push(ck(
        "RIPEMD-160 of empty input",
        "9c1185a5c5e9fc54612808977ee8f548b2258d31",
        hashes::to_hex(&hashes::ripemd160(b"")),
        hashes::to_hex(&hashes::ripemd160(b"")) == "9c1185a5c5e9fc54612808977ee8f548b2258d31",
        "RIPEMD-160 spec",
    ));
    v.push(ck(
        "RIPEMD-160 of \"abc\"",
        "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc",
        hashes::to_hex(&hashes::ripemd160(b"abc")),
        hashes::to_hex(&hashes::ripemd160(b"abc")) == "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc",
        "RIPEMD-160 spec",
    ));
    let mut hmac_key = vec![0x0bu8; 20];
    hmac_key.truncate(20);
    let hmac = hashes::to_hex(&hashes::hmac_sha256(&hmac_key, b"Hi There"));
    v.push(ck(
        "HMAC-SHA256, RFC 4231 case 1",
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        hmac.clone(),
        hmac == "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        "RFC 4231",
    ));

    // ---- secp256k1: published multiples of G ----
    let g = k1::g();
    let g1 = k1::scalar_mul(&u256::ONE, &g);
    v.push(ck(
        "secp256k1: 1*G",
        "79be667e...16f81798 / 483ada77...ffb10d4b8",
        k1::compressed_hex(&g1),
        g1.x == k1::gx() && g1.y == k1::gy(),
        "SEC 2",
    ));
    let g2 = k1::scalar_mul(&U256::from_u64(2), &g);
    v.push(ck(
        "secp256k1: 2*G",
        "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
        g2.x.to_hex(),
        g2.x.to_hex() == "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
        "SEC 2",
    ));
    let g3 = k1::scalar_mul(&U256::from_u64(3), &g);
    v.push(ck(
        "secp256k1: 3*G",
        "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9",
        g3.x.to_hex(),
        g3.x.to_hex() == "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9",
        "SEC 2",
    ));
    let nm1 = u256::nsub(&u256::n(), &u256::ONE);
    let p_nm1 = k1::scalar_mul(&nm1, &g);
    let neg_g = k1::neg(&g);
    v.push(ck(
        "secp256k1: (n-1)*G == -G",
        "-G = (Gx, p-Gy)",
        format!("({}, {})", p_nm1.x.to_hex_short(), p_nm1.y.to_hex_short()),
        p_nm1 == neg_g,
        "identity",
    ));
    v.push(ck(
        "secp256k1: n*G is the identity",
        "point at infinity",
        if k1::scalar_mul(&u256::n(), &g).inf { "infinity".into() } else { "not infinity (wrong)".into() },
        k1::scalar_mul(&u256::n(), &g).inf,
        "identity",
    ));

    // ---- SEC1 encoding ----
    let d = h("deadbeefcafebabe0123456789abcdef");
    let p = k1::scalar_mul(&d, &g);
    let round_c = k1::decode(&k1::encode_compressed(&p)).map(|q| q == p).unwrap_or(false);
    let round_u = k1::decode(&k1::encode_uncompressed(&p)).map(|q| q == p).unwrap_or(false);
    v.push(ck(
        "SEC1: compressed round-trip",
        "same point",
        if round_c { "same point".into() } else { "different (wrong)".into() },
        round_c,
        "round-trip",
    ));
    v.push(ck(
        "SEC1: uncompressed round-trip",
        "same point",
        if round_u { "same point".into() } else { "different (wrong)".into() },
        round_u,
        "round-trip",
    ));

    // ---- the two scalar-multiplication paths must agree ----
    let probe = h("f0f0f0f00f0f0f0f1000000000000001deadbeef00000000cafebabe00000000");
    let var_time = k1::scalar_mul(&probe, &g);
    let const_time = k1::scalar_mul_ct(&probe, &g);
    v.push(ck(
        "secp256k1: constant-time path gives the same point",
        "the same point from both paths",
        if var_time == const_time { "same point".into() } else { "different (wrong)".into() },
        var_time == const_time,
        "self-consistency, not an external vector",
    ));

    // ---- hash160 of G, which BIP-173 also prints ----
    let h160 = hashes::to_hex(&k1::hash160_compressed(&g));
    v.push(ck(
        "hash160 of the compressed generator",
        "751e76e8199196d454941c45d1b3a323f1433bd6",
        h160.clone(),
        h160 == "751e76e8199196d454941c45d1b3a323f1433bd6",
        "BIP-173 example key",
    ));

    // ---- addresses ----
    let addr = k1::p2pkh_address(&g, false);
    v.push(ck(
        "P2PKH address of the key 1",
        "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH",
        addr.clone(),
        addr == "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH",
        "known address",
    ));
    let w = k1::p2wpkh_address(&g, "bc");
    v.push(ck(
        "P2WPKH address of the key 1",
        "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
        w.clone(),
        w == "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
        "BIP-173",
    ));
    let dec = codec::inspect("BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4");
    v.push(ck(
        "BIP-173: P2WPKH to scriptPubKey",
        "0014751e76e8199196d454941c45d1b3a323f1433bd6",
        match &dec { Ok(x) => x.script_hex.clone(), Err(e) => format!("error: {}", e) },
        matches!(&dec, Ok(x) if x.script_hex == "0014751e76e8199196d454941c45d1b3a323f1433bd6"),
        "BIP-173",
    ));
    let bad = codec::inspect("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5");
    v.push(ck(
        "BIP-173: bad checksum is rejected",
        "checksum mismatch",
        match &bad { Ok(_) => "accepted (wrong)".into(), Err(e) => e.clone() },
        bad.is_err(),
        "BIP-173 invalid list",
    ));
    let v1bad = codec::inspect("bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7k7grplx");
    v.push(ck(
        "BIP-350: v1 with a bech32 checksum is rejected",
        "must use bech32m",
        match &v1bad { Ok(_) => "accepted (wrong)".into(), Err(e) => e.clone() },
        v1bad.is_err(),
        "BIP-350",
    ));

    // ---- BIP-86: taproot output keys ----
    // The internal key has to be tweaked before it becomes an output key.
    // Taking x(P) as the output key, which this did until it was corrected,
    // gives an address no wallet derives from that key.
    let bip86 = bip86_first_address();
    v.push(ck(
        "BIP-86 vector: m/86'/0'/0'/0/0",
        "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr",
        bip86.clone(),
        bip86 == "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr",
        "BIP-86",
    ));
    let tweaked = k1::taproot_output_key(&g).map(|x| hashes::to_hex(&x)).unwrap_or_default();
    v.push(ck(
        "Taproot: the output key is not the internal key",
        "a tweaked x coordinate, not Gx",
        tweaked.clone(),
        !tweaked.is_empty() && tweaked != k1::gx().to_hex(),
        "BIP-341",
    ));

    // ---- DER ----
    let strict = [
        vec![0x30u8, 0x06, 0x02, 0x01, 0x81, 0x02, 0x01, 0x01],       // negative r
        vec![0x30, 0x07, 0x02, 0x02, 0x00, 0x01, 0x02, 0x01, 0x01],   // padded r
        vec![0x30, 0x07, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01],         // wrong length
        vec![0x31, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01],         // not a SEQUENCE
    ];
    let refused = strict.iter().filter(|d| k1::parse_der(d).is_err()).count();
    v.push(ck(
        "DER: malformed signatures are refused",
        &format!("{} of {} refused", strict.len(), strict.len()),
        format!("{} of {} refused", refused, strict.len()),
        refused == strict.len(),
        "BIP-66 strict DER",
    ));

    // ---- BIP-32 ----
    let seed = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    match k1::master_from_seed(&seed) {
        Ok(m) => {
            let s = m.serialize_private();
            v.push(ck(
                "BIP-32 vector 1: master key",
                "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi",
                s.clone(),
                s == "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi",
                "BIP-32",
            ));
            let path = [0x8000_0000u32, 1, 0x8000_0002, 2, 1_000_000_000];
            match m.derive_path(&path) {
                Ok(k) => {
                    let s2 = k.serialize_private();
                    v.push(ck(
                        "BIP-32 vector 1: m/0'/1/2'/2/1000000000",
                        "xprvA41z7zogVVwxVSgdKUHDy1SKmdb533PjDz7J6N6mV6uS3ze1ai8FHa8kmHScGpWmj4WggLyQjgPie1rFSruoUihUZREPSL39UNdE3BBDu76",
                        s2.clone(),
                        s2 == "xprvA41z7zogVVwxVSgdKUHDy1SKmdb533PjDz7J6N6mV6uS3ze1ai8FHa8kmHScGpWmj4WggLyQjgPie1rFSruoUihUZREPSL39UNdE3BBDu76",
                        "BIP-32",
                    ));
                }
                Err(e) => v.push(ck("BIP-32 vector 1: m/0'/1/2'/2/1000000000", "a key", e, false, "BIP-32")),
            }
        }
        Err(e) => v.push(ck("BIP-32 vector 1: master key", "a key", e, false, "BIP-32")),
    }

    // ---- ECDSA ----
    let key = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
    let msg = hashes::sha256(b"curve lab selftest");
    let sig = k1::sign(&key, &msg);
    let pubk = k1::scalar_mul(&key, &g);
    let ok = sig.as_ref().map(|s| k1::verify(&pubk, &msg, s)).unwrap_or(false);
    v.push(ck(
        "ECDSA: sign then verify",
        "signature verifies",
        match &sig { Ok(_) if ok => "verifies".into(), Ok(_) => "does not verify (wrong)".into(), Err(e) => e.clone() },
        ok,
        "identity",
    ));
    let low_s = sig.as_ref().map(|s| s.s.lt(&u256::n().shr1())).unwrap_or(false);
    v.push(ck(
        "ECDSA: signature is low-S",
        "s <= n/2",
        match &sig { Ok(s) => format!("s = {}", s.s.to_hex_short()), Err(e) => e.clone() },
        low_s,
        "BIP-62 policy",
    ));
    let sig2 = k1::sign(&key, &msg);
    let same = match (&sig, &sig2) { (Ok(a), Ok(b)) => a.r == b.r && a.s == b.s, _ => false };
    if same {
        v.push(ck(
            "ECDSA: nonce is deterministic (RFC-6979 construction)",
            "same signature twice",
            "identical".into(),
            true,
            "re-sign; RFC-6979 has no secp256k1 vector",
        ));
    } else {
        v.push(ck(
            "ECDSA: nonce is deterministic (RFC-6979 construction)",
            "same signature twice",
            "differ (wrong)".into(),
            false,
            "re-sign; RFC-6979 has no secp256k1 vector",
        ));
    }

    // The one thing this suite cannot check, kept visible rather than hidden.
    v.push(limitation(
        "ECDSA nonce against an external vector",
        "a published secp256k1 signature to compare against",
        "none in the RFCs; RFC-6979 has no secp256k1 vector".into(),
        "gap: closing it needs a signature from another implementation",
    ));

    // ---- the attack engine ----
    let c: Curve = match toy::toy_curve(12) {
        Some(c) => c,
        None => { v.push(ck("Attack engine: a 12-bit curve", "a curve", "none".into(), false, "engine range")); return v; }
    };
    let gt = Pt::new(c.gx, c.gy);
    // Any exponent in [1, n) will do; taking it modulo the order keeps the
    // check correct whatever curve the table carries at this size.
    let k = 2711u64 % c.n;
    let target = c.mul(k, &gt);

    let mut bf = toy::BruteForce::new(c, gt, target);
    while !bf.done() { bf.step(256); }
    v.push(ck(
        "Brute force recovers a 12-bit key",
        &format!("k = {}, {} ops", k, k),
        format!("k = {:?}, {} ops", bf.found, bf.ops),
        bf.found == Some(k),
        "attack",
    ));

    let mut bsgs = toy::Bsgs::new(c, gt, target);
    while !bsgs.done() { bsgs.step(64); }
    v.push(ck(
        "Baby-step giant-step recovers the same key",
        &format!("k = {}, about 2*sqrt(n) ops", k),
        format!("k = {:?}, {} ops", bsgs.found, bsgs.ops),
        bsgs.found == Some(k),
        "attack",
    ));

    // The interval is the whole group, which is what the Attacks screen asks
    // for; the old check searched an interval of 200 for an exponent of 2711.
    let mut kan = toy::Kangaroo::new(c, gt, target, c.n);
    while !kan.done() { kan.step(64); }
    v.push(ck(
        "Kangaroo recovers the same key",
        &format!("k = {}, about 2*sqrt(n) = {:.0} ops", k, 2.0 * (c.n as f64).sqrt()),
        format!("k = {:?}, {} ops", kan.found, kan.ops),
        kan.found == Some(k),
        "attack",
    ));

    // The visualiser's curve has to be a group a scalar can walk all of.
    let vis = toy::visual_curve();
    let vg = Pt::new(vis.gx, vis.gy);
    let pts = vis.points();
    v.push(ck(
        "Visualiser curve: every point is listed",
        &format!("{} affine points", vis.n - 1),
        format!("{} affine points", pts.len()),
        pts.len() as u64 == vis.n - 1 && pts.iter().all(|q| vis.on_curve(q)),
        "point count from the order",
    ));
    let generates = (1..vis.n).all(|i| !vis.mul(i, &vg).inf) && vis.mul(vis.n, &vg).inf;
    v.push(ck(
        "Visualiser curve: the generator generates it",
        &format!("order of G = {}", vis.n),
        if generates { format!("order of G = {}", vis.n) } else { "a smaller subgroup (wrong)".into() },
        generates,
        "group order",
    ));

    // The engine must refuse a size it has no curve for rather than quietly
    // handing back a small one.
    let refuses = toy::toy_curve(128).is_none() && toy::toy_curve(256).is_none()
        && toy::toy_curve(toy::MAX_BITS).is_some();
    v.push(ck(
        "Attack engine: sizes above its range are refused",
        &format!("curves from {} to {} bits, nothing above", toy::MIN_BITS, toy::MAX_BITS),
        if refuses { format!("{} to {} bits", toy::MIN_BITS, toy::MAX_BITS) }
        else { "a 128-bit request was answered (wrong)".into() },
        refuses,
        "engine range",
    ));

    v
}

/// The first BIP-86 address, derived from the root key the BIP prints. The
/// xprv is taken apart here because `parse_extended` refuses private keys.
fn bip86_first_address() -> String {
    let raw = match codec::base58check_decode(
        "xprv9s21ZrQH143K3GJpoapnV8SFfukcVBSfeCficPSGfubmSFDxo1kuHnLisriDvSnRRuL2Qrg5ggqHKNVpxR86QEC8w35uxmGoggxtQTPvfUu",
    ) {
        Ok(r) if r.len() == 78 => r,
        _ => return "could not decode the root key".into(),
    };
    let mut chain = [0u8; 32];
    chain.copy_from_slice(&raw[13..45]);
    let key = match U256::from_be_slice(&raw[46..78]) {
        Some(k) => k,
        None => return "could not read the root key".into(),
    };
    let root = k1::ExtKey { key, chain, depth: 0, parent_fp: [0; 4], child: 0 };
    let hard = 0x8000_0000u32;
    match root.derive_path(&[86 + hard, hard, hard, 0, 0]) {
        Ok(leaf) => k1::p2tr_address(&leaf.public(), "bc"),
        Err(e) => e,
    }
}
