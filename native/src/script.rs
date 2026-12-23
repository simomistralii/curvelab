//! A scriptPubKey decoder: opcode names, the standard output templates, and
//! the address a template implies.
//!
//! A decoder and nothing else. There is no interpreter here and there is not
//! meant to be one: Curve Lab reads what an output commits to, it does not
//! decide whether a spend satisfies it. "Unspendable" below therefore means
//! only what can be seen without running anything.

use crate::codec;
use crate::hashes::to_hex;

/// What a parsed script turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    P2pk,
    P2pkh,
    P2sh,
    P2wpkh,
    P2wsh,
    P2tr,
    OpReturn,
    Unspendable,
    Nonstandard,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::P2pk => "p2pk",
            Kind::P2pkh => "p2pkh",
            Kind::P2sh => "p2sh",
            Kind::P2wpkh => "p2wpkh",
            Kind::P2wsh => "p2wsh",
            Kind::P2tr => "p2tr",
            Kind::OpReturn => "op_return",
            Kind::Unspendable => "unspendable",
            Kind::Nonstandard => "nonstandard",
        }
    }
}

/// One element of a script: an opcode, or a push with its data.
#[derive(Debug)]
pub struct Op {
    pub opcode: u8,
    /// The bytes pushed, for a push; empty for every other opcode.
    pub data: Vec<u8>,
    /// True when this element pushes data (including OP_0 and OP_1..OP_16).
    pub push: bool,
}

#[derive(Debug)]
pub struct Script {
    pub ops: Vec<Op>,
    pub asm: String,
    pub kind: Kind,
    /// The data pushes, in order, as hex.
    pub pushes: Vec<String>,
    /// The address this output pays to, when the template names one.
    pub address: Option<String>,
}

/// The opcode names. Only the ones a scriptPubKey can hold are spelled out;
/// anything else prints as OP_UNKNOWN_<hex> rather than being guessed at.
pub fn opcode_name(op: u8) -> String {
    let fixed = match op {
        0x00 => "OP_0",
        0x4c => "OP_PUSHDATA1",
        0x4d => "OP_PUSHDATA2",
        0x4e => "OP_PUSHDATA4",
        0x4f => "OP_1NEGATE",
        0x50 => "OP_RESERVED",
        0x61 => "OP_NOP",
        0x62 => "OP_VER",
        0x63 => "OP_IF",
        0x64 => "OP_NOTIF",
        0x65 => "OP_VERIF",
        0x66 => "OP_VERNOTIF",
        0x67 => "OP_ELSE",
        0x68 => "OP_ENDIF",
        0x69 => "OP_VERIFY",
        0x6a => "OP_RETURN",
        0x6b => "OP_TOALTSTACK",
        0x6c => "OP_FROMALTSTACK",
        0x6d => "OP_2DROP",
        0x6e => "OP_2DUP",
        0x6f => "OP_3DUP",
        0x70 => "OP_2OVER",
        0x71 => "OP_2ROT",
        0x72 => "OP_2SWAP",
        0x73 => "OP_IFDUP",
        0x74 => "OP_DEPTH",
        0x75 => "OP_DROP",
        0x76 => "OP_DUP",
        0x77 => "OP_NIP",
        0x78 => "OP_OVER",
        0x79 => "OP_PICK",
        0x7a => "OP_ROLL",
        0x7b => "OP_ROT",
        0x7c => "OP_SWAP",
        0x7d => "OP_TUCK",
        0x7e => "OP_CAT",
        0x7f => "OP_SUBSTR",
        0x80 => "OP_LEFT",
        0x81 => "OP_RIGHT",
        0x82 => "OP_SIZE",
        0x83 => "OP_INVERT",
        0x84 => "OP_AND",
        0x85 => "OP_OR",
        0x86 => "OP_XOR",
        0x87 => "OP_EQUAL",
        0x88 => "OP_EQUALVERIFY",
        0x89 => "OP_RESERVED1",
        0x8a => "OP_RESERVED2",
        0x8b => "OP_1ADD",
        0x8c => "OP_1SUB",
        0x8d => "OP_2MUL",
        0x8e => "OP_2DIV",
        0x8f => "OP_NEGATE",
        0x90 => "OP_ABS",
        0x91 => "OP_NOT",
        0x92 => "OP_0NOTEQUAL",
        0x93 => "OP_ADD",
        0x94 => "OP_SUB",
        0x95 => "OP_MUL",
        0x96 => "OP_DIV",
        0x97 => "OP_MOD",
        0x98 => "OP_LSHIFT",
        0x99 => "OP_RSHIFT",
        0x9a => "OP_BOOLAND",
        0x9b => "OP_BOOLOR",
        0x9c => "OP_NUMEQUAL",
        0x9d => "OP_NUMEQUALVERIFY",
        0x9e => "OP_NUMNOTEQUAL",
        0x9f => "OP_LESSTHAN",
        0xa0 => "OP_GREATERTHAN",
        0xa1 => "OP_LESSTHANOREQUAL",
        0xa2 => "OP_GREATERTHANOREQUAL",
        0xa3 => "OP_MIN",
        0xa4 => "OP_MAX",
        0xa5 => "OP_WITHIN",
        0xa6 => "OP_RIPEMD160",
        0xa7 => "OP_SHA1",
        0xa8 => "OP_SHA256",
        0xa9 => "OP_HASH160",
        0xaa => "OP_HASH256",
        0xab => "OP_CODESEPARATOR",
        0xac => "OP_CHECKSIG",
        0xad => "OP_CHECKSIGVERIFY",
        0xae => "OP_CHECKMULTISIG",
        0xaf => "OP_CHECKMULTISIGVERIFY",
        0xb0 => "OP_NOP1",
        0xb1 => "OP_CHECKLOCKTIMEVERIFY",
        0xb2 => "OP_CHECKSEQUENCEVERIFY",
        0xb3 => "OP_NOP4",
        0xb4 => "OP_NOP5",
        0xb5 => "OP_NOP6",
        0xb6 => "OP_NOP7",
        0xb7 => "OP_NOP8",
        0xb8 => "OP_NOP9",
        0xb9 => "OP_NOP10",
        0xba => "OP_CHECKSIGADD",
        _ => "",
    };
    if !fixed.is_empty() { return fixed.to_string(); }
    if (0x01..=0x4b).contains(&op) { return format!("OP_PUSHBYTES_{}", op); }
    if (0x51..=0x60).contains(&op) { return format!("OP_{}", op - 0x50); }
    format!("OP_UNKNOWN_{:02x}", op)
}

/// Walk the script into opcodes and pushes. A push whose length runs past the
/// end is a parse error with the reason, never a slice past the end.
fn parse_ops(s: &[u8]) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    let mut i = 0usize;
    while i < s.len() {
        let op = s[i];
        i += 1;
        // The three length prefixes and the direct 1..75 push all read data
        // after the opcode; everything else stands alone.
        let (len, read_from) = match op {
            0x01..=0x4b => (op as usize, i),
            0x4c => {
                if i + 1 > s.len() {
                    return Err("OP_PUSHDATA1 has no length byte".into());
                }
                let n = s[i] as usize;
                i += 1;
                (n, i)
            }
            0x4d => {
                if i + 2 > s.len() {
                    return Err("OP_PUSHDATA2 has no 2-byte length".into());
                }
                let n = u16::from_le_bytes([s[i], s[i + 1]]) as usize;
                i += 2;
                (n, i)
            }
            0x4e => {
                if i + 4 > s.len() {
                    return Err("OP_PUSHDATA4 has no 4-byte length".into());
                }
                let n = u32::from_le_bytes([s[i], s[i + 1], s[i + 2], s[i + 3]]) as usize;
                i += 4;
                (n, i)
            }
            _ => {
                ops.push(Op {
                    opcode: op,
                    data: Vec::new(),
                    // OP_0 and OP_1..OP_16 push a value without carrying data.
                    push: op == 0x00 || (0x51..=0x60).contains(&op),
                });
                continue;
            }
        };
        if read_from + len > s.len() {
            return Err(format!(
                "{} wants {} bytes but only {} are left in the script",
                opcode_name(op), len, s.len() - read_from));
        }
        ops.push(Op { opcode: op, data: s[read_from..read_from + len].to_vec(), push: true });
        i = read_from + len;
    }
    Ok(ops)
}

/// Decode and classify a scriptPubKey. `testnet` only decides which address
/// prefixes the answer uses; it changes no classification.
pub fn decode(s: &[u8], testnet: bool) -> Result<Script, String> {
    let ops = parse_ops(s)?;
    let pushes: Vec<String> = ops.iter().filter(|o| !o.data.is_empty()).map(|o| to_hex(&o.data)).collect();

    let mut asm_parts: Vec<String> = Vec::with_capacity(ops.len());
    for o in &ops {
        if o.data.is_empty() {
            asm_parts.push(opcode_name(o.opcode));
        } else {
            // Core prints the opcode and then the bytes, so a 1-byte push and
            // a PUSHDATA1 of the same byte do not read alike.
            asm_parts.push(format!("{} {}", opcode_name(o.opcode), to_hex(&o.data)));
        }
    }
    let asm = asm_parts.join(" ");

    let hrp = if testnet { "tb" } else { "bc" };
    let (kind, address) = classify(s, &ops, testnet, hrp);
    Ok(Script { ops, asm, kind, pushes, address })
}

fn classify(s: &[u8], ops: &[Op], testnet: bool, hrp: &str) -> (Kind, Option<String>) {
    // OP_RETURN first: a script that starts with it is provably unspendable,
    // and it is the one template whose data is not a commitment to a key.
    if s.first() == Some(&0x6a) {
        return (Kind::OpReturn, None);
    }
    // P2PKH: OP_DUP OP_HASH160 <20> OP_EQUALVERIFY OP_CHECKSIG
    if s.len() == 25 && s[0] == 0x76 && s[1] == 0xa9 && s[2] == 0x14 && s[23] == 0x88 && s[24] == 0xac {
        let mut payload = vec![if testnet { 0x6f } else { 0x00 }];
        payload.extend_from_slice(&s[3..23]);
        return (Kind::P2pkh, Some(codec::base58check_encode(&payload)));
    }
    // P2SH: OP_HASH160 <20> OP_EQUAL
    if s.len() == 23 && s[0] == 0xa9 && s[1] == 0x14 && s[22] == 0x87 {
        let mut payload = vec![if testnet { 0xc4 } else { 0x05 }];
        payload.extend_from_slice(&s[2..22]);
        return (Kind::P2sh, Some(codec::base58check_encode(&payload)));
    }
    // P2WPKH and P2WSH: OP_0 <20 or 32>
    if s.len() == 22 && s[0] == 0x00 && s[1] == 0x14 {
        return (Kind::P2wpkh, Some(codec::bech32_encode(hrp, 0, &s[2..])));
    }
    if s.len() == 34 && s[0] == 0x00 && s[1] == 0x20 {
        return (Kind::P2wsh, Some(codec::bech32_encode(hrp, 0, &s[2..])));
    }
    // P2TR: OP_1 <32>
    if s.len() == 34 && s[0] == 0x51 && s[1] == 0x20 {
        return (Kind::P2tr, Some(codec::bech32_encode(hrp, 1, &s[2..])));
    }
    // P2PK: <33 or 65> OP_CHECKSIG. No address: a bare public key output is
    // not an address, and printing the key's P2PKH address would name a
    // different output than the one this script is.
    if (s.len() == 35 && s[0] == 0x21 && s[34] == 0xac)
        || (s.len() == 67 && s[0] == 0x41 && s[66] == 0xac)
    {
        return (Kind::P2pk, None);
    }
    // Unspendable without running anything: an OP_RETURN anywhere aborts the
    // script even in a branch that is not taken, and so do OP_VERIF and
    // OP_VERNOTIF; an opcode above OP_CHECKSIGADD is undefined and fails.
    for o in ops {
        if !o.push && (o.opcode == 0x6a || o.opcode == 0x65 || o.opcode == 0x66 || o.opcode > 0xba) {
            return (Kind::Unspendable, None);
        }
    }
    (Kind::Nonstandard, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hx(s: &str) -> Vec<u8> {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn standard_templates() {
        // The genesis coinbase output, a P2PK to the key in block 0.
        let p2pk = hx("4104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac");
        let d = decode(&p2pk, false).unwrap();
        assert_eq!(d.kind, Kind::P2pk);
        assert!(d.address.is_none());
        assert!(d.asm.ends_with("OP_CHECKSIG"), "{}", d.asm);
        assert_eq!(d.pushes.len(), 1);

        // P2PKH of the same key: 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa.
        let p2pkh = hx("76a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1888ac");
        let d = decode(&p2pkh, false).unwrap();
        assert_eq!(d.kind, Kind::P2pkh);
        assert_eq!(d.address.as_deref(), Some("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"));
        assert_eq!(d.asm, "OP_DUP OP_HASH160 OP_PUSHBYTES_20 62e907b15cbf27d5425399ebf6f0fb50ebb88f18 OP_EQUALVERIFY OP_CHECKSIG");

        // P2WPKH of the generator, which BIP-173 prints the address for.
        let p2wpkh = hx("0014751e76e8199196d454941c45d1b3a323f1433bd6");
        let d = decode(&p2wpkh, false).unwrap();
        assert_eq!(d.kind, Kind::P2wpkh);
        assert_eq!(d.address.as_deref(), Some("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"));
        // Testnet changes the prefix and nothing else.
        let t = decode(&p2wpkh, true).unwrap();
        assert_eq!(t.kind, Kind::P2wpkh);
        assert!(t.address.as_deref().unwrap().starts_with("tb1q"));

        let p2wsh = hx("00201863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262");
        assert_eq!(decode(&p2wsh, false).unwrap().kind, Kind::P2wsh);

        let p2sh = hx("a91474f209f6ea907e2ea48f74fae05782ae8a66525787");
        let d = decode(&p2sh, false).unwrap();
        assert_eq!(d.kind, Kind::P2sh);
        assert!(d.address.as_deref().unwrap().starts_with('3'));

        // P2TR: the BIP-86 first address.
        let p2tr = hx("5120a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c");
        let d = decode(&p2tr, false).unwrap();
        assert_eq!(d.kind, Kind::P2tr);
        assert_eq!(d.address.as_deref(),
            Some("bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"));
        assert_eq!(d.asm, "OP_1 OP_PUSHBYTES_32 a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c");
    }

    #[test]
    fn op_return_and_unspendable() {
        let d = decode(&hx("6a0b68656c6c6f20776f726c64"), false).unwrap();
        assert_eq!(d.kind, Kind::OpReturn);
        assert_eq!(d.pushes, vec!["68656c6c6f20776f726c64"]);
        assert!(d.address.is_none());
        // A bare OP_RETURN is still OP_RETURN.
        assert_eq!(decode(&hx("6a"), false).unwrap().kind, Kind::OpReturn);
        // OP_RETURN after something else cannot be satisfied either, but it is
        // not the OP_RETURN template.
        assert_eq!(decode(&hx("516a"), false).unwrap().kind, Kind::Unspendable);
        // OP_VERIF fails even inside a branch that is never taken.
        assert_eq!(decode(&hx("6365"), false).unwrap().kind, Kind::Unspendable);
        // An opcode above OP_CHECKSIGADD is undefined.
        assert_eq!(decode(&hx("51ff"), false).unwrap().kind, Kind::Unspendable);
        assert!(decode(&hx("51ff"), false).unwrap().asm.contains("OP_UNKNOWN_ff"));
    }

    #[test]
    fn nonstandard_and_empty() {
        assert_eq!(decode(&[], false).unwrap().kind, Kind::Nonstandard);
        assert_eq!(decode(&[], false).unwrap().asm, "");
        // A 2-of-3 bare multisig is a real script, just not one of the
        // templates that names an address.
        let ms = hx("5221030000000000000000000000000000000000000000000000000000000000000001210300000000000000000000000000000000000000000000000000000000000000022103000000000000000000000000000000000000000000000000000000000000000353ae");
        let d = decode(&ms, false).unwrap();
        assert_eq!(d.kind, Kind::Nonstandard);
        assert_eq!(d.pushes.len(), 3);
        assert!(d.asm.starts_with("OP_2 "), "{}", d.asm);
        assert!(d.asm.ends_with("OP_3 OP_CHECKMULTISIG"), "{}", d.asm);
        // A future witness version is a witness program, but not one of the
        // types this decoder names, so it stays nonstandard.
        let v2 = hx("5220a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c");
        assert_eq!(decode(&v2, false).unwrap().kind, Kind::Nonstandard);
    }

    /// A push that claims more bytes than the script holds is a parse error
    /// with a reason, not an index past the end.
    #[test]
    fn truncated_pushes_are_errors() {
        for bad in ["20", "4c", "4c20", "4d", "4d2000", "4e", "4effffffff", "76a914", "0014dead"] {
            let e = decode(&hx(bad), false).unwrap_err();
            assert!(!e.is_empty(), "{} gave an empty reason", bad);
        }
        // A push of exactly what is left is fine.
        assert!(decode(&hx("0101"), false).is_ok());
        // One byte short is not.
        assert!(decode(&hx("0201"), false).is_err());
        // PUSHDATA4 asking for 4 GiB must not try to allocate it.
        assert!(decode(&hx("4effffffff00"), false).is_err());
    }

    /// Every byte string up to a few bytes long, and a long pseudo-random
    /// sweep: the decoder must answer or give a reason for all of them. A
    /// script comes off the wire, so "it never panics" has to be checked
    /// against more than the templates.
    #[test]
    fn no_script_panics() {
        // Exhaustive over 0, 1 and 2 bytes: 65793 scripts, which covers every
        // opcode, every push length against an empty tail, and the boundaries.
        for a in 0u16..=255 {
            let _ = decode(&[a as u8], false);
            for b in 0u16..=255 {
                let _ = decode(&[a as u8, b as u8], false);
            }
        }
        // A cheap xorshift, so the sweep is the same on every run and a
        // failure can be reproduced from the seed alone.
        let mut x: u64 = 0x2545f4914f6cdd1d;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..4000 {
            let len = (next() % 80) as usize;
            let s: Vec<u8> = (0..len).map(|_| (next() & 0xff) as u8).collect();
            match decode(&s, next() & 1 == 0) {
                Ok(d) => {
                    // Whatever it is, the pushes come from inside the script.
                    assert!(d.pushes.len() <= s.len());
                    assert!(d.asm.is_empty() == s.is_empty());
                }
                Err(e) => assert!(!e.is_empty()),
            }
        }
    }

    #[test]
    fn opcode_names_cover_the_byte_range() {
        for op in 0u16..=255 {
            let n = opcode_name(op as u8);
            assert!(n.starts_with("OP_"), "{} gave {}", op, n);
        }
        assert_eq!(opcode_name(0x00), "OP_0");
        assert_eq!(opcode_name(0x4b), "OP_PUSHBYTES_75");
        assert_eq!(opcode_name(0x51), "OP_1");
        assert_eq!(opcode_name(0x60), "OP_16");
        assert_eq!(opcode_name(0xba), "OP_CHECKSIGADD");
    }
}
