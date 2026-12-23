//! Address decoding: Base58Check, Bech32, Bech32m, and script classification.
//!
//! STUB LAYER. This is the reference implementation that exercises the screens
//! until the real crates land behind `engine::Engine`. It is self-contained
//! (no external crates) and is checked against the published BIP-173, BIP-350
//! and Base58Check test vectors in `selftest.rs`.

pub use crate::hashes::{sha256, sha256d, ripemd160, hash160, to_hex as hex};

const B58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

pub fn base58_decode(s: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new(); // big-endian accumulator
    for ch in s.bytes() {
        let val = B58.iter().position(|&c| c == ch)? as u32;
        let mut carry = val;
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

/// Bech32 for witness version 0, Bech32m for versions 1 to 16 (BIP-350).
pub fn bech32_encode(hrp: &str, witver: u8, program: &[u8]) -> String {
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

    let mut values: Vec<u8> = hrp.bytes().map(|c| c >> 5).collect();
    values.push(0);
    values.extend(hrp.bytes().map(|c| c & 31));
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
    let lower = s.to_ascii_lowercase();
    let pos = lower.rfind('1').ok_or_else(|| "no separator".to_string())?;
    if pos == 0 || pos + 7 > lower.len() {
        return Err("bad separator position".into());
    }
    let hrp = &lower[..pos];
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
