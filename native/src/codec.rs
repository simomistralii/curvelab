//! Address decoding: Base58Check, Bech32, Bech32m, and script classification.
//!
//! STUB LAYER. This is the reference implementation that exercises the screens
//! until the real crates land behind `engine::Engine`. It is self-contained
//! (no external crates) and is checked against the published BIP-173, BIP-350
//! and Base58Check test vectors in `selftest.rs`.

pub use crate::hashes::{sha256, sha256d, ripemd160, hash160, to_hex as hex};

const B58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// The longest base58 string this app has any use for. An extended key is 111
/// characters; decoding is quadratic in the length, so an unbounded input from
/// the UI would be a way to hang the app rather than a way to find an address.
pub const B58_MAX_LEN: usize = 128;

/// Reverse of B58: character to digit, 0xff for anything outside the alphabet.
/// Built once instead of scanning the 58-byte alphabet for every character.
fn b58_digit(ch: u8) -> u8 {
    const TABLE: [u8; 256] = {
        let mut t = [0xffu8; 256];
        let mut i = 0;
        while i < 58 {
            t[B58[i] as usize] = i as u8;
            i += 1;
        }
        t
    };
    TABLE[ch as usize]
}

pub fn base58_decode(s: &str) -> Option<Vec<u8>> {
    if s.is_empty() || s.len() > B58_MAX_LEN { return None; }
    // Each base58 character carries log2(58) bits, so this is the exact bound.
    let mut bytes: Vec<u8> = Vec::with_capacity(s.len() * 733 / 1000 + 1);
    for ch in s.bytes() {
        let val = b58_digit(ch);
        if val == 0xff { return None; }
        let mut carry = val as u32;
        for b in bytes.iter_mut().rev() {
            let v = (*b as u32) * 58 + carry;
            *b = (v & 0xff) as u8;
            carry = v >> 8;
        }
        while carry > 0 {
            bytes.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let mut leading = 0;
    for ch in s.bytes() {
        if ch == b'1' { leading += 1; } else { break; }
    }
    let mut out = vec![0u8; leading];
    out.extend_from_slice(&bytes);
    Some(out)
}

pub fn base58check_decode(s: &str) -> Result<Vec<u8>, String> {
    let raw = base58_decode(s).ok_or_else(|| "not valid base58".to_string())?;
    if raw.len() < 5 {
        return Err("too short for base58check".into());
    }
    let (payload, sum) = raw.split_at(raw.len() - 4);
    let want = sha256d(payload);
    if &want[0..4] != sum {
        return Err("base58check checksum mismatch".into());
    }
    Ok(payload.to_vec())
}

const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

pub fn base58_encode(data: &[u8]) -> String {
    let mut digits: Vec<u8> = Vec::new(); // little-endian base58 digits
    for &b in data {
        let mut carry = b as u32;
        for d in digits.iter_mut() {
            let v = (*d as u32) * 256 + carry;
            *d = (v % 58) as u8;
            carry = v / 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let mut leading = 0;
    for &b in data { if b == 0 { leading += 1; } else { break; } }
    let mut out = String::with_capacity(leading + digits.len());
    for _ in 0..leading { out.push('1'); }
    for d in digits.iter().rev() { out.push(B58[*d as usize] as char); }
    out
}

pub fn base58check_encode(payload: &[u8]) -> String {
    let sum = sha256d(payload);
    let mut v = payload.to_vec();
    v.extend_from_slice(&sum[..4]);
    base58_encode(&v)
}

/// True for a human-readable part BIP-173 allows: 1 to 83 characters, each in
/// the printable US-ASCII range 33 to 126, no uppercase mixed in by the caller.
fn hrp_is_valid(hrp: &str) -> bool {
    !hrp.is_empty()
        && hrp.len() <= 83
        && hrp.bytes().all(|c| (33..=126).contains(&c))
}

/// Bech32 for witness version 0, Bech32m for versions 1 to 16 (BIP-350).
/// Returns an empty string for anything a segwit address cannot hold, rather
/// than indexing past the end of the alphabet.
pub fn bech32_encode(hrp: &str, witver: u8, program: &[u8]) -> String {
    if witver > 16 || program.len() < 2 || program.len() > 40 || !hrp_is_valid(hrp) {
        return String::new();
    }
    if witver == 0 && program.len() != 20 && program.len() != 32 {
        return String::new();
    }
    let mut data5: Vec<u8> = vec![witver];
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for &b in program {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            data5.push(((acc >> bits) & 31) as u8);
        }
    }
    if bits > 0 { data5.push(((acc << (5 - bits)) & 31) as u8); }

    let mut values = hrp_expand(hrp);
    values.extend_from_slice(&data5);
    values.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let constant: u32 = if witver == 0 { 1 } else { 0x2bc830a3 };
    let chk = polymod(&values) ^ constant;

    let mut out = String::from(hrp);
    out.push('1');
    for d in &data5 { out.push(BECH32[*d as usize] as char); }
    for i in 0..6 { out.push(BECH32[((chk >> (5 * (5 - i))) & 31) as usize] as char); }
    out
}

fn polymod(values: &[u8]) -> u32 {
    const GEN: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let mut chk: u32 = 1;
    for v in values {
        let b = chk >> 25;
        chk = ((chk & 0x1ffffff) << 5) ^ (*v as u32);
        for i in 0..5 {
            if (b >> i) & 1 == 1 {
                chk ^= GEN[i];
            }
        }
    }
    chk
}

fn hrp_expand(hrp: &str) -> Vec<u8> {
    let mut v: Vec<u8> = hrp.bytes().map(|c| c >> 5).collect();
    v.push(0);
    v.extend(hrp.bytes().map(|c| c & 31));
    v
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegwitAddr {
    pub hrp: String,
    pub witver: u8,
    pub program: Vec<u8>,
}

pub fn bech32_decode(s: &str) -> Result<SegwitAddr, String> {
    if s.len() < 8 || s.len() > 90 {
        return Err("bech32 length out of range".into());
    }
    if s.chars().any(|c| c.is_ascii_uppercase()) && s.chars().any(|c| c.is_ascii_lowercase()) {
        return Err("mixed case is not allowed".into());
    }
    // BIP-173 restricts every character to printable US-ASCII, so a byte
    // outside 33..=126 is rejected before the separator is even looked for.
    if s.bytes().any(|c| !(33..=126).contains(&c)) {
        return Err("bech32 contains a character outside printable ASCII".into());
    }
    let lower = s.to_ascii_lowercase();
    let pos = lower.rfind('1').ok_or_else(|| "no separator".to_string())?;
    if pos == 0 || pos + 7 > lower.len() {
        return Err("bad separator position".into());
    }
    let hrp = &lower[..pos];
    if !hrp_is_valid(hrp) {
        return Err("human-readable part is out of range".into());
    }
    let data_part = &lower[pos + 1..];
    let mut data: Vec<u8> = Vec::with_capacity(data_part.len());
    for ch in data_part.bytes() {
        let idx = BECH32.iter().position(|&c| c == ch)
            .ok_or_else(|| format!("invalid bech32 character '{}'", ch as char))?;
        data.push(idx as u8);
    }
    let mut values = hrp_expand(hrp);
    values.extend_from_slice(&data);
    let pm = polymod(&values);
    let encoding = if pm == 1 {
        "bech32"
    } else if pm == 0x2bc830a3 {
        "bech32m"
    } else {
        return Err("checksum mismatch".into());
    };
    let payload = &data[..data.len() - 6];
    if payload.is_empty() {
        return Err("no witness version".into());
    }
    let witver = payload[0];
    if witver > 16 {
        return Err("witness version above 16".into());
    }
    // 5-bit to 8-bit, with padding rules from BIP-173
    let prog5 = &payload[1..];
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    let mut program = Vec::new();
    for &v in prog5 {
        acc = (acc << 5) | v as u32;
        bits += 5;
        while bits >= 8 {
            bits -= 8;
            program.push(((acc >> bits) & 0xff) as u8);
        }
    }
    if bits >= 5 || (acc & ((1 << bits) - 1)) != 0 {
        return Err("invalid padding".into());
    }
    if program.len() < 2 || program.len() > 40 {
        return Err("witness program length out of range".into());
    }
    if witver == 0 && program.len() != 20 && program.len() != 32 {
        return Err("v0 witness program must be 20 or 32 bytes".into());
    }
    let want = if witver == 0 { "bech32" } else { "bech32m" };
    if encoding != want {
        return Err(format!("witness v{} must use {}", witver, want));
    }
    Ok(SegwitAddr { hrp: hrp.to_string(), witver, program })
}

pub struct Decoded {
    pub kind: String,
    pub network: String,
    pub payload_hex: String,
    pub script_hex: String,
    pub spend: Vec<String>,
    pub notes: Vec<String>,
}


pub fn inspect(addr: &str) -> Result<Decoded, String> {
    let a = addr.trim();
    if a.is_empty() {
        return Err("empty address".into());
    }
    let lower = a.to_ascii_lowercase();
    if lower.starts_with("bc1") || lower.starts_with("tb1") || lower.starts_with("bcrt1") {
        let d = bech32_decode(a)?;
        let network = match d.hrp.as_str() {
            "bc" => "mainnet",
            "tb" => "testnet",
            "bcrt" => "regtest",
            other => return Err(format!("unknown human-readable part '{}'", other)),
        };
        let (kind, script, spend) = match (d.witver, d.program.len()) {
            (0, 20) => ("P2WPKH".to_string(),
                format!("0014{}", hex(&d.program)),
                vec![
                    "Spendable with an ECDSA signature from the private key behind the 20-byte key hash.".to_string(),
                    "The public key is revealed in the witness of the first spend.".to_string(),
                ]),
            (0, 32) => ("P2WSH".to_string(),
                format!("0020{}", hex(&d.program)),
                vec![
                    "Spendable by whatever witness script hashes to this 32-byte SHA-256 digest.".to_string(),
                    "The address alone does not say what that script is; only the spender knows it.".to_string(),
                ]),
            (1, 32) => ("P2TR".to_string(),
                format!("5120{}", hex(&d.program)),
                vec![
                    "Key path: a single Schnorr signature against the output key.".to_string(),
                    "Script path: a tapscript leaf plus a control block proving it is in the tree.".to_string(),
                    "The output key commits to both, so the address cannot tell you which will be used.".to_string(),
                ]),
            (v, n) => (format!("witness v{}", v),
                format!("{:02x}{:02x}{}", 0x50 + v, n, hex(&d.program)),
                vec![format!("Witness version {} is not defined by current consensus rules.", v)]),
        };
        let mut notes = Vec::new();
        if d.witver == 0 {
            notes.push("Bech32 (BIP-173) checksum.".to_string());
        } else {
            notes.push("Bech32m (BIP-350) checksum.".to_string());
        }
        return Ok(Decoded {
            kind,
            network: network.to_string(),
            payload_hex: hex(&d.program),
            script_hex: script,
            spend,
            notes,
        });
    }
    // Base58Check path
    let payload = base58check_decode(a)?;
    if payload.len() != 21 {
        return Err(format!("base58check payload is {} bytes, expected 21", payload.len()));
    }
    let version = payload[0];
    let h = &payload[1..];
    let (kind, network, script, spend) = match version {
        0x00 => ("P2PKH".to_string(), "mainnet".to_string(),
            format!("76a914{}88ac", hex(h)),
            vec![
                "Spendable with an ECDSA signature plus the full public key, hashed to this 20-byte digest.".to_string(),
                "The public key is revealed on the first spend from this address.".to_string(),
            ]),
        0x05 => ("P2SH".to_string(), "mainnet".to_string(),
            format!("a914{}87", hex(h)),
            vec![
                "Spendable by a redeem script whose HASH160 equals this 20-byte digest.".to_string(),
                "The redeem script stays hidden until the first spend.".to_string(),
            ]),
        0x6f => ("P2PKH".to_string(), "testnet".to_string(),
            format!("76a914{}88ac", hex(h)),
            vec!["Testnet P2PKH: ECDSA signature plus public key.".to_string()]),
        0xc4 => ("P2SH".to_string(), "testnet".to_string(),
            format!("a914{}87", hex(h)),
            vec!["Testnet P2SH: redeem script matching this HASH160.".to_string()]),
        other => return Err(format!("unrecognised version byte 0x{:02x}", other)),
    };
    Ok(Decoded {
        kind,
        network,
        payload_hex: hex(h),
        script_hex: script,
        spend,
        notes: vec!["Base58Check checksum.".to_string()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }

    /// Base58 pairs from Bitcoin Core's base58_encode_decode vectors.
    #[test]
    fn base58_published_pairs() {
        let pairs = [
            ("61", "2g"),
            ("626262", "a3gV"),
            ("636363", "aPEr"),
            ("73696d706c792061206c6f6e6720737472696e67", "2cFupjhnEsSn59qHXstmK2ffpLv2"),
            ("516b6fcd0f", "ABnLTmg"),
            ("bf4f89001e670274dd", "3SEo3LWLoPntC"),
            ("572e4794", "3EFU7m"),
            ("ecac89cad93923c02321", "EJDM8drfXA6uyA"),
            ("10c8511e", "Rt5zm"),
            ("00000000000000000000", "1111111111"),
            ("00eb15231dfceb60925886b67d065299925915aeb172c06647",
             "1NS17iag9jJgTHD1VXjvLCEnZuQ3rJDE9L"),
        ];
        for (hex_in, b58) in pairs.iter() {
            let raw = unhex(hex_in);
            assert_eq!(&base58_encode(&raw), b58, "encoding {}", hex_in);
            assert_eq!(base58_decode(b58).as_deref(), Some(&raw[..]), "decoding {}", b58);
        }
        // Leading zero bytes become leading ones, in both directions.
        assert_eq!(base58_encode(&[]), "");
        assert_eq!(base58_encode(&[0]), "1");
        assert_eq!(base58_decode("1").as_deref(), Some(&[0u8][..]));
    }

    #[test]
    fn base58_rejects_junk() {
        assert_eq!(base58_decode(""), None);
        assert_eq!(base58_decode("0"), None);   // not in the alphabet
        assert_eq!(base58_decode("O"), None);
        assert_eq!(base58_decode("I"), None);
        assert_eq!(base58_decode("l"), None);
        assert_eq!(base58_decode("abc def"), None);
        assert_eq!(base58_decode("abc\u{00e9}"), None);
        // Longer than anything this app encodes, so it is refused rather than
        // decoded quadratically.
        assert_eq!(base58_decode(&"1".repeat(B58_MAX_LEN + 1)), None);
        assert!(base58_decode(&"1".repeat(B58_MAX_LEN)).is_some());
        // base58check needs five bytes before it can have a checksum at all.
        assert!(base58check_decode("").is_err());
        assert!(base58check_decode("1").is_err());
        assert!(base58check_decode("1111").is_err());
        // A real address with one character changed.
        assert!(base58check_decode("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb").is_err());
    }

    #[test]
    fn base58check_round_trip() {
        for len in 1..40usize {
            let payload: Vec<u8> = (0..len).map(|i| (i as u8).wrapping_mul(37)).collect();
            let s = base58check_encode(&payload);
            assert_eq!(base58check_decode(&s).unwrap(), payload, "len {}", len);
        }
    }

    /// BIP-173's own list of strings that are valid bech32 but say nothing
    /// about segwit. Checked through the checksum, not through address rules.
    #[test]
    fn bip173_valid_checksums() {
        let good = [
            "A12UEL5L",
            "a12uel5l",
            "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw",
            "split1checkupstagehandshakeupstreamerranterredcaperred2y9e3w",
            "?1ezyfcl",
        ];
        for s in good.iter() {
            // These carry no witness program, so only the checksum is asserted:
            // bech32_decode rejects them later, on the segwit rules.
            let err = bech32_decode(s).unwrap_err();
            assert!(!err.contains("checksum mismatch"), "{} -> {}", s, err);
        }
    }

    #[test]
    fn bip173_invalid_strings() {
        let bad: [(&str, &str); 8] = [
            ("\u{20}1nwldj5", "HRP character out of range"),
            ("\u{7f}1axkwrx", "HRP character out of range"),
            ("pzry9x0s0muk", "no separator"),
            ("1pzry9x0s0muk", "empty HRP"),
            ("x1b4n0q5v", "invalid data character"),
            ("li1dgmt3", "too short checksum"),
            ("A1G7SGD8", "checksum over the uppercase HRP"),
            ("10a06t8", "empty HRP"),
        ];
        for (s, why) in bad.iter() {
            assert!(bech32_decode(s).is_err(), "{} should fail: {}", s, why);
        }
        // Over the 90-character limit.
        assert!(bech32_decode(
            "an84characterslonghumanreadablepartthatcontainsthenumber1andtheexcludedcharactersbio1569pvx"
        ).is_err());
    }

    /// BIP-173 and BIP-350 addresses, each with the scriptPubKey the BIP prints.
    /// The program is checked as well as acceptance, so a mistyped string shows
    /// up as a mismatch rather than passing quietly.
    #[test]
    fn bip350_valid_addresses() {
        let cases = [
            ("BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4", "bc", 0u8,
             "751e76e8199196d454941c45d1b3a323f1433bd6"),
            ("tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7", "tb", 0,
             "1863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262"),
            ("bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7kt5nd6y", "bc", 1,
             "751e76e8199196d454941c45d1b3a323f1433bd6751e76e8199196d454941c45d1b3a323f1433bd6"),
            ("BC1SW50QGDZ25J", "bc", 16, "751e"),
            ("bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs", "bc", 2,
             "751e76e8199196d454941c45d1b3a323"),
            ("tb1qqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesrxh6hy", "tb", 0,
             "000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433"),
            ("bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0", "bc", 1,
             "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
        ];
        for (addr, hrp, ver, prog) in cases.iter() {
            let d = bech32_decode(addr).unwrap_or_else(|e| panic!("{} -> {}", addr, e));
            assert_eq!(&d.hrp, hrp, "{}", addr);
            assert_eq!(d.witver, *ver, "{}", addr);
            assert_eq!(hex(&d.program), *prog, "{}", addr);
            // Re-encoding must give the same address back, in lower case.
            assert_eq!(bech32_encode(hrp, *ver, &d.program), addr.to_ascii_lowercase());
        }
    }

    /// BIP-350's list of addresses that must be refused, with the reason.
    #[test]
    fn bip350_invalid_addresses() {
        let bad: [(&str, &str); 12] = [
            ("bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
             "v1 with a bech32 checksum"),
            ("tb1z0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqglt7rf",
             "v2 with a bech32 checksum"),
            ("BC1S0XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ54WELL",
             "v16 with a bech32 checksum"),
            ("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kemeawh",
             "v0 with a bech32m checksum"),
            ("tb1q0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq24jc47",
             "v0 with a bech32m checksum"),
            ("bc1p38j9r5y49hruaue7wxjce0updqjuyyx0kh56v8s25huc6995vvpql3jow4",
             "invalid character in the checksum"),
            ("BC130XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ7ZWS8R",
             "witness version 17"),
            ("bc1pw5dgrnzv", "program of one byte"),
            ("bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v8n0nx0muaewav253zgeav",
             "program of 41 bytes"),
            ("BC1QR508D6QEJXTDG4Y5R3ZARVARYV98GJ9P", "v0 with a 16-byte program"),
            ("tb1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq47Zagq", "mixed case"),
            ("bc1gmk9yu", "empty data section"),
        ];
        for (addr, why) in bad.iter() {
            assert!(bech32_decode(addr).is_err(), "{} should be refused: {}", addr, why);
        }
    }

    #[test]
    fn bech32_encode_refuses_what_it_cannot_say() {
        // Witness versions above 16 and programs outside 2..40 bytes have no
        // encoding; an empty string says so instead of panicking on the table.
        assert_eq!(bech32_encode("bc", 17, &[0u8; 20]), "");
        assert_eq!(bech32_encode("bc", 255, &[0u8; 20]), "");
        assert_eq!(bech32_encode("bc", 1, &[0u8; 1]), "");
        assert_eq!(bech32_encode("bc", 1, &[0u8; 41]), "");
        assert_eq!(bech32_encode("bc", 0, &[0u8; 21]), "");
        assert_eq!(bech32_encode("", 0, &[0u8; 20]), "");
        assert_eq!(bech32_encode(&"x".repeat(84), 0, &[0u8; 20]), "");
        assert!(!bech32_encode("bc", 0, &[0u8; 20]).is_empty());
        assert!(!bech32_encode("bc", 16, &[0u8; 2]).is_empty());
    }

    #[test]
    fn inspect_classifies_and_rejects() {
        assert!(inspect("").is_err());
        assert!(inspect("   ").is_err());
        assert_eq!(inspect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap().kind, "P2PKH");
        assert_eq!(inspect("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy").unwrap().kind, "P2SH");
        let w = inspect("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4").unwrap();
        assert_eq!(w.kind, "P2WPKH");
        assert_eq!(w.script_hex, "0014751e76e8199196d454941c45d1b3a323f1433bd6");
        let t = inspect("bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0").unwrap();
        assert_eq!(t.kind, "P2TR");
        assert!(t.script_hex.starts_with("5120"));
        // An unknown version byte, and a payload of the wrong length.
        assert!(inspect(&base58check_encode(&[0x99; 21])).is_err());
        assert!(inspect(&base58check_encode(&[0x00; 20])).is_err());
        // A long run of junk must come back as an error, not as a hang.
        assert!(inspect(&"1".repeat(1000)).is_err());
        assert!(inspect(&"bc1".repeat(100)).is_err());
    }

    #[test]
    fn script_hex_matches_the_address_kind() {
        // P2WSH is version 0 with 32 bytes; the script is 0020 plus the hash.
        let d = inspect("tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7").unwrap();
        assert_eq!(d.kind, "P2WSH");
        assert_eq!(d.network, "testnet");
        assert!(d.script_hex.starts_with("0020"));
        // An unknown witness version keeps the OP_n + push shape.
        let d = inspect("bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs").unwrap();
        assert_eq!(d.kind, "witness v2");
        assert_eq!(d.script_hex, "5210751e76e8199196d454941c45d1b3a323");
    }
}
