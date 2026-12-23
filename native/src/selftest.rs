//! The known-answer checks shown on the Selftest screen.
//!
//! Every vector here is published somewhere specific, named in `source`, and
//! the code is judged by it: if a vector disagrees, the code is wrong.
//! The one check that is not an external vector is the RFC-6979 construction,
//! which is checked by re-signing the same message (see its label).

use crate::codec;
use crate::hashes;
use crate::k1;
use crate::schnorr;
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

    // ---- published vector suites, read from native/vectors/ ----
    bip340_suite(&mut v);
    sec1_ecdsa_suite(&mut v);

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

// ---------------------------------------------------------------------------
// Published vector suites read from the copies in `native/vectors/`
// ---------------------------------------------------------------------------

/// BIP-340's own `test-vectors.csv`, copied into the repository. Reading the
/// file rather than retyping the values is the point: a transcription error
/// would be a vector that agrees with the bug it was meant to catch.
const BIP340_CSV: &str = include_str!("../vectors/bip340.csv");

/// A sample of the SEC 1 corpus, likewise copied. Only the secp256k1
/// signature-verification lines are read; see `vectors/README.md` for the line
/// format and where it was established from.
const SEC1_VEC: &str = include_str!("../vectors/sec1-long.vec");

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 { return None; }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..b.len()).step_by(2) {
        let hi = (b[i] as char).to_digit(16)?;
        let lo = (b[i + 1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

fn hex32(s: &str) -> Option<[u8; 32]> {
    let b = hex_bytes(s)?;
    if b.len() != 32 { return None; }
    let mut o = [0u8; 32];
    o.copy_from_slice(&b);
    Some(o)
}

fn hex64(s: &str) -> Option<[u8; 64]> {
    let b = hex_bytes(s)?;
    if b.len() != 64 { return None; }
    let mut o = [0u8; 64];
    o.copy_from_slice(&b);
    Some(o)
}

/// a*10, or None on overflow: 8a + 2a, built from shifts so the limb layout of
/// `mul_wide` does not have to be assumed.
fn mul10(a: &U256) -> Option<U256> {
    let (a2, c1) = a.shl1();
    if c1 { return None; }
    let (a4, c2) = a2.shl1();
    if c2 { return None; }
    let (a8, c3) = a4.shl1();
    if c3 { return None; }
    let (r, c4) = a8.add(&a2);
    if c4 { return None; }
    Some(r)
}

/// A decimal integer, as the SEC 1 vector files write x, y, r and s. None for
/// anything that is not one, or that does not fit in 256 bits.
fn dec_u256(s: &str) -> Option<U256> {
    if s.is_empty() { return None; }
    let mut acc = u256::ZERO;
    for ch in s.bytes() {
        let d = (ch as char).to_digit(10)?;
        acc = mul10(&acc)?;
        let (sum, carry) = acc.add(&U256::from_u64(d as u64));
        if carry { return None; }
        acc = sum;
    }
    Some(acc)
}

// ---- BIP-340 ----

/// Every row of BIP-340's test vectors: verification for all of them, and
/// signing as well wherever the row carries a secret key. A verifier checked
/// only against signatures it made itself is checked against nothing, which is
/// why `schnorr::sign` exists at all.
fn bip340_suite(v: &mut Vec<Check>) {
    const SRC: &str = "BIP-340 test-vectors.csv";
    let mut rows = 0usize;
    for line in BIP340_CSV.lines().skip(1) {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.trim().is_empty() { continue; }
        // The comment is last and may hold commas, so it takes the remainder.
        let f: Vec<&str> = line.splitn(8, ',').collect();
        if f.len() < 7 {
            v.push(ck("BIP-340 vectors: the file parses", "8 columns a row",
                format!("a row with {} columns", f.len()), false, SRC));
            return;
        }
        rows += 1;
        let (idx, sk, pk, aux, msg, sig) = (f[0], f[1], f[2], f[3], f[4], f[5]);
        let want_valid = f[6].eq_ignore_ascii_case("TRUE");
        let comment = f.get(7).map(|c| c.trim()).unwrap_or("");

        let name = if comment.is_empty() {
            format!("BIP-340 vector {}", idx)
        } else {
            format!("BIP-340 vector {}: {}", idx, comment)
        };

        // ---- verification ----
        let parsed = (hex32(pk), hex_bytes(msg), hex64(sig));
        let readable = matches!(parsed, (Some(_), Some(_), Some(_)));
        let outcome = match &parsed {
            (Some(p), Some(m), Some(s)) => schnorr::verify(p, m, s),
            // A row this app cannot even read is a failure of this suite, not
            // a refusal to be counted as the expected one.
            _ => Err("the row's public key, message or signature is not hex of the right length".into()),
        };
        let got_valid = outcome.is_ok();
        let actual = match &outcome {
            Ok(()) => "verifies".to_string(),
            Err(e) => format!("refused: {}", e),
        };
        let expected = if want_valid {
            "verifies".to_string()
        } else if comment.is_empty() {
            "refused".to_string()
        } else {
            format!("refused: {}", comment)
        };
        v.push(ck(&name, &expected, actual, readable && got_valid == want_valid, SRC));

        // ---- signing, where the row has a secret key ----
        if sk.is_empty() { continue; }
        let name = format!("BIP-340 vector {}: signing reproduces the published signature", idx);
        let parts = (U256::from_hex(sk), hex32(aux), hex_bytes(msg));
        match parts {
            (Some(d), Some(a), Some(m)) => {
                let derived = schnorr::x_only_pubkey(&d).map(|p| hashes::to_hex(&p)).unwrap_or_default();
                if !derived.eq_ignore_ascii_case(pk) {
                    v.push(ck(&name, &pk.to_lowercase(), derived, false, SRC));
                    continue;
                }
                match schnorr::sign(&d, &m, &a) {
                    Ok(s) => {
                        let got = hashes::to_hex(&s);
                        v.push(ck(&name, &sig.to_lowercase(), got.clone(),
                            got.eq_ignore_ascii_case(sig), SRC));
                    }
                    Err(e) => v.push(ck(&name, &sig.to_lowercase(), format!("no signature: {}", e), false, SRC)),
                }
            }
            _ => v.push(ck(&name, &sig.to_lowercase(),
                "the row's secret key, aux_rand or message is not hex".into(), false, SRC)),
        }
    }
    // The file is read at build time, so an empty or truncated copy would
    // otherwise show up as a suite that silently checks nothing.
    v.push(ck(
        "BIP-340: every published row was read",
        "19 rows",
        format!("{} rows", rows),
        rows == 19,
        SRC,
    ));
}

// ---- SEC 1 / secp256k1 ECDSA verification ----

/// The digest an index in the vector harness's hash list names, cut to the 32
/// bytes secp256k1's 256-bit order takes (SEC 1 4.1.4 step 3: the leftmost
/// min(ceil(log2 n), 8*hashlen) bits). None for a function this core does not
/// carry.
fn sec1_digest(hash_id: u32, msg: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    match hash_id {
        2 => out.copy_from_slice(&hashes::sha256(msg)),
        3 => out.copy_from_slice(&hashes::sha384(msg)[..32]),
        4 => out.copy_from_slice(&hashes::sha512(msg)[..32]),
        // 0 SHA-1, 1 SHA-224, 5 SHA-512/224, 6 SHA-512/256, 7-10 SHA3,
        // 11-12 SHAKE, 13 a toy hash: none of them is in this app.
        _ => return None,
    }
    Some(out)
}

fn hash_name(hash_id: u32) -> &'static str {
    match hash_id {
        0 => "SHA-1", 1 => "SHA-224", 2 => "SHA-256", 3 => "SHA-384", 4 => "SHA-512",
        5 => "SHA-512/224", 6 => "SHA-512/256", 7 => "SHA3-224", 8 => "SHA3-256",
        9 => "SHA3-384", 10 => "SHA3-512", 11 => "SHAKE128", 12 => "SHAKE256",
        13 => "the harness's toy hash",
        _ => "an unknown hash",
    }
}

/// r and s both in [1, n-1], which SEC 1 4.1.4 step 1 checks before the digest
/// is computed. A signature that fails it is refused whatever the message
/// hashes to, which is what lets a row be run when its hash is one this app
/// does not have.
fn rs_in_range(r: &U256, s: &U256) -> bool {
    !r.is_zero() && !s.is_zero() && r.lt(&u256::n()) && s.lt(&u256::n())
}

/// SEC 1 3.2.3.1, partial public key validation: not the identity, both
/// coordinates in the field, and on the curve. `verify-key` rows exist to
/// check that this happens before the signature is looked at.
fn partially_valid(x: &U256, y: &U256) -> bool {
    x.lt(&u256::p()) && y.lt(&u256::p()) && k1::on_curve(&k1::Affine::new(*x, *y))
}

/// The `verify-secp256k1`, `verify-der-secp256k1` and `verify-key-secp256k1`
/// lines of the SEC 1 sample. Most are negative cases, which is what makes
/// them worth having: a verifier that accepts a zero r, a DER SEQUENCE of two
/// SEQUENCEs or an unvalidated key passes no suite of its own making.
fn sec1_ecdsa_suite(v: &mut Vec<Check>) {
    const SRC: &str = "SEC 1 sample vectors (crypto-notes vectors/Sec1/sample/long.vec)";
    let mut rows = 0usize;
    let mut skipped: Vec<String> = Vec::new();

    for line in SEC1_VEC.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let kind = match f.first() {
            Some(&k) if k == "verify-secp256k1" || k == "verify-der-secp256k1"
                || k == "verify-key-secp256k1" => k,
            _ => continue,
        };
        rows += 1;
        // <kind> <hash> <x> <y> <msg> <r> <s> => <0|1>   (two values for DER:
        // <der> alone in place of r and s)
        let der = kind == "verify-der-secp256k1";
        let want_fields = if der { 8 } else { 9 };
        if f.len() != want_fields || f[want_fields - 2] != "=>" {
            v.push(ck(&format!("{} row {}", kind, rows), "a row this suite can read",
                format!("{} fields", f.len()), false, SRC));
            continue;
        }
        let hash_id = match f[1].parse::<u32>() { Ok(h) => h, Err(_) => continue };
        let want_valid = f[want_fields - 1] == "1";
        let name = format!("SEC 1 {} over {} (row {})", kind, hash_name(hash_id), rows);

        let (x, y) = match (dec_u256(f[2]), dec_u256(f[3])) {
            (Some(x), Some(y)) => (x, y),
            // `fail` stands for the point at infinity, and a coordinate too
            // wide for 256 bits cannot be a secp256k1 one either way.
            _ => {
                v.push(ck(&name, if want_valid { "verifies" } else { "refused" },
                    "the row's public key is not a pair of 256-bit integers".into(),
                    !want_valid, SRC));
                continue;
            }
        };
        let msg = match f[4].strip_prefix('x').and_then(hex_bytes) {
            Some(m) => m,
            None => {
                v.push(ck(&name, "a row this suite can read", format!("message {}", f[4]), false, SRC));
                continue;
            }
        };

        // The signature: two decimal integers, or a DER encoding.
        let (sig, parse_note) = if der {
            match f[5].strip_prefix('x').and_then(hex_bytes) {
                Some(b) => match k1::parse_der(&b) {
                    Ok(s) => (Some(s), String::new()),
                    Err(e) => (None, e),
                },
                None => (None, "the row's signature is not hex".to_string()),
            }
        } else {
            match (dec_u256(f[5]), dec_u256(f[6])) {
                (Some(r), Some(s)) => (Some(k1::Signature { r, s }), String::new()),
                _ => (None, "r or s is not a 256-bit integer".to_string()),
            }
        };

        // Everything that is decided before the message is hashed: a DER
        // encoding the strict parser refuses, r or s outside [1, n-1], or a key
        // that fails partial validation on a `verify-key` row.
        let pre_digest_refusal = match &sig {
            None => true,
            Some(s) => !rs_in_range(&s.r, &s.s)
                || (kind == "verify-key-secp256k1" && !partially_valid(&x, &y)),
        };

        let digest = sec1_digest(hash_id, &msg);
        if digest.is_none() && !(pre_digest_refusal && !want_valid) {
            // The row needs a hash this app does not have and its outcome is
            // not settled before the hash is used, so it cannot be run. It is
            // named in a declared limitation below rather than quietly dropped.
            skipped.push(format!("row {} ({})", rows, hash_name(hash_id)));
            continue;
        }

        let (got_valid, actual) = match (&sig, digest) {
            (None, _) => (false, format!("refused: {}", parse_note)),
            (Some(s), _) if !rs_in_range(&s.r, &s.s) =>
                (false, "refused: r or s is not in [1, n-1]".to_string()),
            (Some(_), _) if kind == "verify-key-secp256k1" && !partially_valid(&x, &y) =>
                (false, "refused: the public key fails SEC 1 partial validation".to_string()),
            // The key validation a `verify-key` row asks for is the arm above;
            // for the other two kinds `verify` refuses a key off the curve on
            // its own, so by here only the signature is left to judge.
            (Some(s), Some(d)) => {
                if k1::verify(&k1::Affine::new(x, y), &d, s) {
                    (true, "verifies".to_string())
                } else {
                    (false, "refused: sG + eP does not have x = r".to_string())
                }
            }
            // Unreachable: a missing digest with an in-range signature was
            // skipped above.
            (Some(_), None) => (false, "no digest for this hash".to_string()),
        };

        let expected = if want_valid { "verifies".to_string() } else { "refused".to_string() };
        let actual = if digest.is_none() {
            format!("{} (refused before the {} digest is needed)", actual, hash_name(hash_id))
        } else {
            actual
        };
        v.push(ck(&name, &expected, actual, got_valid == want_valid, SRC));
    }

    if !skipped.is_empty() {
        v.push(limitation(
            "SEC 1 rows this core has no hash for",
            "every secp256k1 row run against its own digest",
            format!("{} of {} rows need SHAKE128 or SHAKE256, which this app does not carry: {}",
                skipped.len(), rows, skipped.join(", ")),
            "gap: closing it needs Keccak, which nothing else in this app uses",
        ));
    }
    v.push(ck(
        "SEC 1: every secp256k1 verification row was read",
        "31 rows",
        format!("{} rows", rows),
        rows == 31,
        SRC,
    ));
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
