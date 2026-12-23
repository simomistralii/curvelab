//! Curve Lab native core: a C ABI that the JNI shim calls, plus the reference
//! engine behind `engine::Engine`.
//!
//! STUB LAYER. `engine` defines the interface the screens depend on. The
//! implementations in `toy`, `codec`, `timing` and `selftest` are a reference
//! stub so the screens can be exercised end to end. The real crates swap in by
//! implementing the same trait; nothing above the trait should need to change.

pub mod codec;
pub mod hashes;
pub mod k1;
pub mod u256;
pub mod selftest;
pub mod timing;
pub mod toy;

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;

pub trait Engine: Send {
    fn inspect_address(&self, addr: &str) -> Result<codec::Decoded, String>;
    fn curve_points(&self) -> Vec<toy::Pt>;
    fn mul_trace(&self, k: u64) -> Vec<toy::TraceStep>;
}

pub struct ReferenceEngine;

impl Engine for ReferenceEngine {
    fn inspect_address(&self, addr: &str) -> Result<codec::Decoded, String> {
        codec::inspect(addr)
    }
    fn curve_points(&self) -> Vec<toy::Pt> {
        toy::visual_curve().points()
    }
    fn mul_trace(&self, k: u64) -> Vec<toy::TraceStep> {
        let c = toy::visual_curve();
        toy::mul_trace(&c, &toy::Pt::new(c.gx, c.gy), k)
    }
}

pub fn engine() -> &'static dyn Engine {
    static E: ReferenceEngine = ReferenceEngine;
    &E
}

// ---------------------------------------------------------------------------
// Jobs: attacks and timing runs that the UI steps in short bursts
// ---------------------------------------------------------------------------

pub enum Job {
    Brute(toy::BruteForce),
    Bsgs(toy::Bsgs),
    Kangaroo(toy::Kangaroo),
    Timing(timing::Timing),
}

struct Registry {
    next_id: u64,
    jobs: HashMap<u64, Job>,
}

fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry { next_id: 1, jobs: HashMap::new() }))
}

fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn pt_json(p: &toy::Pt) -> String {
    if p.inf { "null".to_string() } else { format!("[{},{}]", p.x, p.y) }
}

fn parse_u64(s: &str) -> Option<u64> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x") { u64::from_str_radix(h, 16).ok() } else { t.parse::<u64>().ok() }
}

fn field<'a>(kv: &'a [(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    kv.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn parse_kv(input: &str) -> Vec<(&str, &str)> {
    input
        .split(|c| c == '|' || c == '\n')
        .filter(|s| !s.is_empty())
        .filter_map(|pair| {
            let mut it = pair.splitn(2, '=');
            let k = it.next()?;
            let v = it.next()?;
            Some((k.trim(), v.trim()))
        })
        .collect()
}

pub fn bech32_encode_for_test(hrp: &str, witver: u8, program: &[u8]) -> String {
    codec::bech32_encode(hrp, witver, program)
}

pub fn dispatch(op: i32, input: &str) -> String {
    match op {
        0 => {
            // inspect
            match engine().inspect_address(input) {
                Ok(d) => {
                    let spend: Vec<String> = d.spend.iter().map(|s| format!("\"{}\"", json_escape(s))).collect();
                    let notes: Vec<String> = d.notes.iter().map(|s| format!("\"{}\"", json_escape(s))).collect();
                    format!(
                        "{{\"ok\":true,\"kind\":\"{}\",\"network\":\"{}\",\"payload\":\"{}\",\"script\":\"{}\",\"spend\":[{}],\"notes\":[{}]}}",
                        d.kind, d.network, d.payload_hex, d.script_hex, spend.join(","), notes.join(",")
                    )
                }
                Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            }
        }
        1 => {
            // selftest
            let checks = selftest::run();
            let passed = checks.iter().filter(|c| c.pass).count();
            let limits = checks.iter().filter(|c| c.limitation).count();
            let items: Vec<String> = checks
                .iter()
                .map(|c| {
                    let status = if c.pass { "pass" } else if c.limitation { "limitation" } else { "fail" };
                    format!(
                        "{{\"name\":\"{}\",\"expected\":\"{}\",\"actual\":\"{}\",\"pass\":{},\"status\":\"{}\",\"source\":\"{}\"}}",
                        json_escape(&c.name), json_escape(&c.expected), json_escape(&c.actual),
                        c.pass, status, json_escape(&c.source)
                    )
                })
                .collect();
            format!("{{\"passed\":{},\"total\":{},\"limitations\":{},\"checks\":[{}]}}",
                passed, checks.len(), limits, items.join(","))
        }
        2 => {
            // curve points for the visualiser
            let pts = engine().curve_points();
            let body: Vec<String> = pts.iter().map(|p| format!("[{},{}]", p.x, p.y)).collect();
            format!("{{\"ok\":true,\"points\":[{}]}}", body.join(","))
        }
        3 => {
            // scalar multiplication trace
            let kv = parse_kv(input);
            let k = field(&kv, "k").and_then(parse_u64).unwrap_or(7);
            let steps = engine().mul_trace(k);
            let body: Vec<String> = steps
                .iter()
                .map(|s| {
                    format!(
                        "{{\"op\":\"{}\",\"bit\":{},\"from\":{},\"to\":{},\"accum\":{}}}",
                        s.op, s.bit, pt_json(&s.from), pt_json(&s.to), pt_json(&s.accum)
                    )
                })
                .collect();
            format!("{{\"ok\":true,\"k\":{},\"steps\":[{}]}}", k, body.join(","))
        }
        4 => {
            // new attack job: kind=bsgs|kangaroo, bits=.., k=..
            let kv = parse_kv(input);
            let kind = field(&kv, "kind").unwrap_or("bsgs");
            let bits = field(&kv, "bits").and_then(|s| s.parse::<u32>().ok()).unwrap_or(16);
            let k = field(&kv, "k").and_then(parse_u64).unwrap_or(1);
            let c = match toy::toy_curve(bits) { Some(c) => c, None => return "{\"ok\":false,\"error\":\"no curve for those bits\"}".into() };
            let g = toy::Pt::new(c.gx, c.gy);
            let target = c.mul(k, &g);
            let mut reg = registry().lock().unwrap();
            let id = reg.next_id;
            reg.next_id += 1;
            let job = match kind {
                "kangaroo" => Job::Kangaroo(toy::Kangaroo::new(c, g, target, c.n)),
                "brute" => Job::Brute(toy::BruteForce::new(c, g, target)),
                _ => Job::Bsgs(toy::Bsgs::new(c, g, target)),
            };
            reg.jobs.insert(id, job);
            format!("{{\"ok\":true,\"job\":{},\"order\":{},\"bits\":{},\"k\":{},\"target\":{}}}",
                id, c.n, (64 - c.n.leading_zeros()), k, pt_json(&target))
        }
        5 => {
            // step a job
            let kv = parse_kv(input);
            let id = field(&kv, "job").and_then(parse_u64).unwrap_or(0);
            let budget = field(&kv, "budget").and_then(|s| s.parse::<u32>().ok()).unwrap_or(64);
            let mut reg = registry().lock().unwrap();
            match reg.jobs.get_mut(&id) {
                Some(Job::Brute(j)) => {
                    let touched = j.step(budget);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":0,\"giants\":0,\"m\":{},\"found\":{},\"pts\":[{}]}}",
                        j.done(), j.ops, j.c.n,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()), pts.join(","))
                }
                Some(Job::Bsgs(j)) => {
                    let touched = j.step(budget);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":{},\"giants\":{},\"m\":{},\"found\":{},\"pts\":[{}]}}",
                        j.done(), j.ops, j.table.len(), j.giants, j.m,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()), pts.join(","))
                }
                Some(Job::Kangaroo(j)) => {
                    let touched = j.step(budget);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":{},\"giants\":{},\"m\":0,\"found\":{},\"pts\":[{}]}}",
                        j.done(), j.ops, 0, 0,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()), pts.join(","))
                }
                Some(Job::Timing(t)) => {
                    for _ in 0..budget { if t.step() { break; } }
                    format!("{{\"ok\":true,\"done\":{},\"samples\":{},\"t\":{:.4},\"meanA\":{:.1},\"meanB\":{:.1},\"limitNs\":{:.3},\"limitFrac\":{:.5}}}",
                        t.done(), t.class_a, t.t_value(), t.mean_a(), t.mean_b(), t.detection_limit_ns(), t.detection_limit_frac())
                }
                None => "{\"ok\":false,\"error\":\"no such job\"}".into(),
            }
        }
        6 => {
            let kv = parse_kv(input);
            let id = field(&kv, "job").and_then(parse_u64).unwrap_or(0);
            let mut reg = registry().lock().unwrap();
            let removed = reg.jobs.remove(&id).is_some();
            format!("{{\"ok\":{}}}", removed)
        }
        7 => {
            // new timing job
            let kv = parse_kv(input);
            let samples = field(&kv, "samples").and_then(|s| s.parse::<u32>().ok()).unwrap_or(2000);
            let mut reg = registry().lock().unwrap();
            let id = reg.next_id;
            reg.next_id += 1;
            reg.jobs.insert(id, Job::Timing(timing::Timing::new(k1::g(), samples)));
            format!("{{\"ok\":true,\"job\":{},\"samples\":{}}}", id, samples)
        }
        8 => "{\"ok\":true,\"engine\":\"secp256k1-rust\"}".to_string(),
        9 => {
            // parse an extended key: public only, private refused with a reason
            let kv = parse_kv(input);
            let key = field(&kv, "key").unwrap_or("");
            match k1::parse_extended(key) {
                Ok(k1::ParsedKey::Public(p)) => format!(
                    "{{\"ok\":true,\"network\":\"{}\",\"depth\":{},\"child\":{},\"fingerprint\":\"{}\",\"chain\":\"{}\",\"pubkey\":\"{}\",\"p2wpkh\":\"{}\",\"p2pkh\":\"{}\",\"p2tr\":\"{}\"}}",
                    if p.testnet { "testnet" } else { "mainnet" },
                    p.depth, p.child,
                    crate::hashes::to_hex(&p.fingerprint()),
                    crate::hashes::to_hex(&p.chain),
                    k1::compressed_hex(&p.point),
                    p.p2wpkh(), p.p2pkh(), p.p2tr()
                ),
                Ok(k1::ParsedKey::Private(_)) => "{\"ok\":false,\"error\":\"That is an extended private key (xprv). Curve Lab will not take one: a private key on a phone is the habit this app is meant to argue against. Use the matching xpub.\"}".to_string(),
                Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            }
        }
        10 => {
            // derive a path and list children: key=...|path=0/1/2|count=6
            let kv = parse_kv(input);
            let key = field(&kv, "key").unwrap_or("");
            let path_str = field(&kv, "path").unwrap_or("");
            let count = field(&kv, "count").and_then(|s| s.parse::<u32>().ok()).unwrap_or(6);
            let root = match k1::parse_extended(key) {
                Ok(k1::ParsedKey::Public(p)) => p,
                Ok(k1::ParsedKey::Private(_)) => return "{\"ok\":false,\"error\":\"extended private keys are refused\"}".into(),
                Err(e) => return format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            };
            let mut path: Vec<u32> = Vec::new();
            if !path_str.is_empty() {
                for part in path_str.split('/') {
                    let t = part.trim().trim_end_matches(['h', 'H', '\'']);
                    if t.is_empty() || t == "m" { continue; }
                    let idx: u32 = match t.parse() { Ok(v) => v, Err(_) => return "{\"ok\":false,\"error\":\"bad path\"}".into() };
                    if part.ends_with('h') || part.ends_with('H') || part.ends_with('\'') {
                        return "{\"ok\":false,\"error\":\"Hardened steps need the private key, which this app will not take.\"}".into();
                    }
                    path.push(idx);
                }
            }
            let leaf = match root.derive_path(&path) {
                Ok(l) => l,
                Err(e) => return format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            };
            let mut children = Vec::new();
            for i in 0..count {
                match leaf.derive_child(i) {
                    Ok(c) => children.push(format!(
                        "{{\"index\":{},\"pubkey\":\"{}\",\"p2wpkh\":\"{}\",\"p2pkh\":\"{}\"}}",
                        i, k1::compressed_hex(&c.point), c.p2wpkh(), c.p2pkh())),
                    Err(e) => children.push(format!(
                        "{{\"index\":{},\"error\":\"{}\"}}", i, json_escape(&e))),
                }
            }
            format!(
                "{{\"ok\":true,\"path\":\"{}\",\"xpub\":\"{}\",\"depth\":{},\"pubkey\":\"{}\",\"p2wpkh\":\"{}\",\"p2pkh\":\"{}\",\"p2tr\":\"{}\",\"children\":[{}]}}",
                json_escape(if path_str.is_empty() { "root" } else { path_str }),
                leaf.serialize(), leaf.depth, k1::compressed_hex(&leaf.point),
                leaf.p2wpkh(), leaf.p2pkh(), leaf.p2tr(), children.join(",")
            )
        }
        _ => "{\"ok\":false,\"error\":\"unknown op\"}".to_string(),
    }
}

// ---------------------------------------------------------------------------
// C ABI used by the JNI shim
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn cl_call(
    op: i32,
    in_ptr: *const u8,
    in_len: usize,
    out_ptr: *mut u8,
    out_cap: usize,
) -> isize {
    let input = if in_ptr.is_null() || in_len == 0 {
        String::new()
    } else {
        match std::str::from_utf8(unsafe { std::slice::from_raw_parts(in_ptr, in_len) }) {
            Ok(s) => s.to_string(),
            Err(_) => return -1,
        }
    };
    let result = std::panic::catch_unwind(|| dispatch(op, &input)).unwrap_or_else(|_| {
        "{\"ok\":false,\"error\":\"internal error\"}".to_string()
    });
    let bytes = result.as_bytes();
    if bytes.len() > out_cap {
        return -(bytes.len() as isize);
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_ptr, bytes.len());
    }
    bytes.len() as isize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_mainnet_p2pkh() {
        let out = dispatch(0, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa");
        assert!(out.contains("\"ok\":true"), "{}", out);
        assert!(out.contains("P2PKH"), "{}", out);
        assert!(out.contains("mainnet"), "{}", out);
    }

    #[test]
    fn inspect_taproot_roundtrip() {
        let addr = bech32_encode_for_test("bc", 1, &[7u8; 32]);
        let out = dispatch(0, &addr);
        assert!(out.contains("P2TR"), "{}", out);
    }

    #[test]
    fn selftest_all_pass() {
        let checks = selftest::run();
        let failed: Vec<String> = checks.iter().filter(|c| !c.pass && !c.limitation).map(|c| c.name.clone()).collect();
        assert!(failed.is_empty(), "failed: {:?}", failed);
        assert!(checks.len() >= 20, "expected a full vector suite, got {}", checks.len());
    }

    #[test]
    fn attacks_find_the_key() {
        let out = dispatch(4, "kind=bsgs|bits=14|k=1234");
        assert!(out.contains("\"job\""), "{}", out);
        let mut last = String::new();
        for _ in 0..2000 {
            last = dispatch(5, "job=1|budget=64");
            if last.contains("\"done\":true") { break; }
        }
        assert!(last.contains("\"found\":1234"), "{}", last);
    }
}
