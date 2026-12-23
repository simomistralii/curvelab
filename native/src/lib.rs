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

/// Take the registry lock, ignoring poisoning. A panic while a job was being
/// stepped would otherwise poison the mutex for good, and every later call
/// would panic on the unwrap: one bad step would take the whole screen down
/// until the app was restarted.
fn jobs() -> std::sync::MutexGuard<'static, Registry> {
    registry().lock().unwrap_or_else(|e| e.into_inner())
}

/// The longest input string any op accepts. The decoders are bounded in their
/// own right, but a cap here means a long paste cannot become work at all.
pub const MAX_INPUT: usize = 4096;

/// The most children op 10 will derive in one call, and the longest derivation
/// path it will walk. Each child costs a scalar multiplication, so an
/// unbounded count is a way to freeze the UI thread rather than a feature.
pub const MAX_CHILDREN: u32 = 64;
pub const MAX_PATH: usize = 255;

/// The most steps one call to op 5 will take, and the longest wall-clock slice
/// it will spend. The UI calls op 5 in a loop, so a call has to come back
/// promptly however large a budget it is handed.
pub const MAX_BUDGET: u32 = 1 << 20;
pub const MAX_SLICE_MS: u64 = 250;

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

/// The curve equation as the screens should print it, built from the curve
/// rather than written out again beside it.
fn curve_equation(c: &toy::Curve) -> String {
    let mut s = String::from("y^2 = x^3");
    if c.a != 0 { s.push_str(&format!(" + {}x", c.a)); }
    if c.b != 0 { s.push_str(&format!(" + {}", c.b)); }
    s.push_str(&format!(" mod {}", c.p));
    s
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
    if input.len() > MAX_INPUT {
        return format!("{{\"ok\":false,\"error\":\"input is {} bytes; the limit is {}\"}}",
            input.len(), MAX_INPUT);
    }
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
            let c = toy::visual_curve();
            let body: Vec<String> = pts.iter().map(|p| format!("[{},{}]", p.x, p.y)).collect();
            // The curve parameters go out alongside the points so the screen can
            // label itself from the core instead of repeating the equation.
            format!("{{\"ok\":true,\"points\":[{}],\"p\":{},\"a\":{},\"b\":{},\"order\":{},\"gx\":{},\"gy\":{},\"equation\":\"{}\"}}",
                body.join(","), c.p, c.a, c.b, c.n, c.gx, c.gy, curve_equation(&c))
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
            // new attack job: kind=brute|bsgs|kangaroo, bits=.., k=..
            let kv = parse_kv(input);
            let kind = field(&kv, "kind").unwrap_or("bsgs");
            let bits = field(&kv, "bits").and_then(|s| s.parse::<u32>().ok()).unwrap_or(16);
            let c = match toy::toy_curve(bits) {
                Some(c) => c,
                // Saying no is the honest answer. Handing back the largest
                // curve there is, which is what this did, makes a 128-bit
                // request look as though it had been honoured.
                None => return format!(
                    "{{\"ok\":false,\"error\":\"no curve of {} bits: this engine carries {} to {}\",\"min_bits\":{},\"max_bits\":{}}}",
                    bits, toy::MIN_BITS, toy::MAX_BITS, toy::MIN_BITS, toy::MAX_BITS),
            };
            // The exponent is taken modulo the order so that a k the UI picked
            // for a different size is still a real exponent on this curve, and
            // so the answer the attack reports is the one it can actually find.
            let k_in = field(&kv, "k").and_then(parse_u64).unwrap_or(1);
            let k = k_in % c.n;
            let g = toy::Pt::new(c.gx, c.gy);
            let target = c.mul(k, &g);
            let est = toy::cost(kind, c.n);
            let mut reg = jobs();
            let id = reg.next_id;
            reg.next_id += 1;
            let job = match kind {
                "kangaroo" => Job::Kangaroo(toy::Kangaroo::new(c, g, target, c.n)),
                "brute" => Job::Brute(toy::BruteForce::new(c, g, target)),
                _ => Job::Bsgs(toy::Bsgs::new(c, g, target)),
            };
            reg.jobs.insert(id, job);
            format!(
                "{{\"ok\":true,\"job\":{},\"order\":{},\"bits\":{},\"k\":{},\"target\":{},\"kind\":\"{}\",\"min_bits\":{},\"max_bits\":{},\"expected_ops\":{:.0},\"worst_ops\":{:.0},\"table_entries\":{},\"table_bytes\":{},\"p\":{},\"equation\":\"{}\"}}",
                id, c.n, (64 - c.n.leading_zeros()), k, pt_json(&target),
                json_escape(kind), toy::MIN_BITS, toy::MAX_BITS,
                est.expected_ops, est.worst_ops, est.table_entries,
                est.table_entries * toy::TABLE_ENTRY_BYTES, c.p, curve_equation(&c))
        }
        5 => {
            // step a job: job=..|budget=..|ms=..
            let kv = parse_kv(input);
            let id = field(&kv, "job").and_then(parse_u64).unwrap_or(0);
            let budget = field(&kv, "budget").and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(64).clamp(1, MAX_BUDGET);
            // ms, when given, lets one call keep stepping for that many
            // milliseconds instead of a fixed number of operations. A search is
            // then limited by how fast the phone is rather than by how often the
            // UI loop happens to come round.
            let slice_ms = field(&kv, "ms").and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0).min(MAX_SLICE_MS);
            let started = std::time::Instant::now();
            macro_rules! run {
                ($j:expr) => {{
                    let mut touched = $j.step(budget);
                    while slice_ms > 0 && !$j.done()
                        && (started.elapsed().as_millis() as u64) < slice_ms
                    {
                        let more = $j.step(budget);
                        if touched.len() < toy::TRACE_MAX {
                            let room = toy::TRACE_MAX - touched.len();
                            touched.extend(more.into_iter().take(room));
                        }
                    }
                    touched
                }};
            }
            let mut reg = jobs();
            match reg.jobs.get_mut(&id) {
                Some(Job::Brute(j)) => {
                    let touched = run!(j);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":0,\"giants\":0,\"m\":{},\"found\":{},\"tried\":{},\"table_bytes\":0,\"pts\":[{}]}}",
                        j.done(), j.ops, j.c.n,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()),
                        j.k, pts.join(","))
                }
                Some(Job::Bsgs(j)) => {
                    let touched = run!(j);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":{},\"giants\":{},\"m\":{},\"found\":{},\"giant_total\":{},\"table_bytes\":{},\"pts\":[{}]}}",
                        j.done(), j.ops, j.table.len(), j.giants, j.m,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()),
                        j.giant_total, j.table_bytes(), pts.join(","))
                }
                Some(Job::Kangaroo(j)) => {
                    let touched = run!(j);
                    let pts: Vec<String> = touched.iter().take(64)
                        .map(|(p, kind)| format!("{{\"p\":{},\"t\":\"{}\"}}", pt_json(p), kind)).collect();
                    format!("{{\"ok\":true,\"done\":{},\"ops\":{},\"table\":{},\"giants\":{},\"m\":0,\"found\":{},\"mean_jump\":{},\"dp_hits\":{},\"budget_ops\":{},\"table_bytes\":{},\"pts\":[{}]}}",
                        j.done(), j.ops, j.table_len(), 0,
                        j.found.map(|k| k.to_string()).unwrap_or("null".into()),
                        j.mean_jump, j.dp_hits, j.budget_ops, j.table_bytes(), pts.join(","))
                }
                Some(Job::Timing(t)) => {
                    for _ in 0..budget {
                        if t.step() { break; }
                        if slice_ms > 0 && (started.elapsed().as_millis() as u64) >= slice_ms { break; }
                    }
                    format!("{{\"ok\":true,\"done\":{},\"samples\":{},\"t\":{:.4},\"meanA\":{:.1},\"meanB\":{:.1},\"limitNs\":{:.3},\"limitFrac\":{:.5},\"sdA\":{:.1},\"sdB\":{:.1},\"stdErr\":{:.3}}}",
                        t.done(), t.class_a, t.t_value(), t.mean_a(), t.mean_b(),
                        t.detection_limit_ns(), t.detection_limit_frac(),
                        t.var_a().sqrt(), t.var_b().sqrt(), t.std_error())
                }
                None => "{\"ok\":false,\"error\":\"no such job\"}".into(),
            }
        }
        6 => {
            let kv = parse_kv(input);
            let id = field(&kv, "job").and_then(parse_u64).unwrap_or(0);
            let mut reg = jobs();
            let removed = reg.jobs.remove(&id).is_some();
            format!("{{\"ok\":{}}}", removed)
        }
        7 => {
            // new timing job
            let kv = parse_kv(input);
            let samples = field(&kv, "samples").and_then(|s| s.parse::<u32>().ok()).unwrap_or(2000);
            let mut reg = jobs();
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
            let count = field(&kv, "count").and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(6).min(MAX_CHILDREN);
            let root = match k1::parse_extended(key) {
                Ok(k1::ParsedKey::Public(p)) => p,
                Ok(k1::ParsedKey::Private(_)) => return "{\"ok\":false,\"error\":\"extended private keys are refused\"}".into(),
                Err(e) => return format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            };
            let mut path: Vec<u32> = Vec::new();
            if !path_str.is_empty() {
                for part in path_str.split('/') {
                    // Trim first, so a trailing space does not hide the
                    // apostrophe that marks a hardened step.
                    let part = part.trim();
                    let t = part.trim_end_matches(['h', 'H', '\'']);
                    if t == "m" || t == "M" { continue; }
                    if t.is_empty() {
                        if part.is_empty() { continue; }
                        return "{\"ok\":false,\"error\":\"bad path\"}".into();
                    }
                    if part.ends_with('h') || part.ends_with('H') || part.ends_with('\'') {
                        return "{\"ok\":false,\"error\":\"Hardened steps need the private key, which this app will not take.\"}".into();
                    }
                    let idx: u32 = match t.parse() { Ok(v) => v, Err(_) => return "{\"ok\":false,\"error\":\"bad path\"}".into() };
                    if idx >= 0x8000_0000 {
                        return "{\"ok\":false,\"error\":\"Index 2147483648 and above is a hardened step, which needs the private key.\"}".into();
                    }
                    if path.len() >= MAX_PATH {
                        return "{\"ok\":false,\"error\":\"path is deeper than BIP-32 allows\"}".into();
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

    // ---- the JSON surface the Kotlin side depends on ----

    fn keys_present(json: &str, keys: &[&str]) {
        for k in keys {
            let pat = format!("\"{}\":", k);
            assert!(json.contains(&pat), "missing key {} in {}", k, json);
        }
    }

    #[test]
    fn op_shapes_are_unchanged() {
        keys_present(&dispatch(0, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
            &["ok", "kind", "network", "payload", "script", "spend", "notes"]);
        keys_present(&dispatch(1, ""), &["passed", "total", "limitations", "checks"]);
        keys_present(&dispatch(2, ""), &["ok", "points"]);
        keys_present(&dispatch(3, "k=7"), &["ok", "k", "steps"]);
        let new_job = dispatch(4, "kind=bsgs|bits=12|k=5");
        keys_present(&new_job, &["ok", "job", "order", "bits", "k", "target"]);
        let id = new_job.split("\"job\":").nth(1).unwrap().split(',').next().unwrap();
        keys_present(&dispatch(5, &format!("job={}|budget=8", id)),
            &["ok", "done", "ops", "table", "giants", "m", "found", "pts"]);
        assert_eq!(dispatch(6, &format!("job={}", id)), "{\"ok\":true}");
        let timing = dispatch(7, "samples=2");
        keys_present(&timing, &["ok", "job", "samples"]);
        let tid = timing.split("\"job\":").nth(1).unwrap().split(',').next().unwrap();
        keys_present(&dispatch(5, &format!("job={}|budget=2", tid)),
            &["ok", "done", "samples", "t", "meanA", "meanB", "limitNs", "limitFrac"]);
        assert!(dispatch(8, "").contains("\"engine\""));
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        keys_present(&dispatch(9, &format!("key={}", xpub)),
            &["ok", "network", "depth", "child", "fingerprint", "chain", "pubkey", "p2wpkh", "p2pkh", "p2tr"]);
        keys_present(&dispatch(10, &format!("key={}|path=2|count=2", xpub)),
            &["ok", "path", "xpub", "depth", "pubkey", "p2wpkh", "p2pkh", "p2tr", "children"]);
        assert!(dispatch(99, "").contains("unknown op"));
        assert!(dispatch(-1, "").contains("unknown op"));
    }

    /// Every op must answer, never panic and never run away, whatever it is
    /// handed. `cl_call` catches a panic, but only an error string reaches the
    /// screen when it does, so the dispatch itself has to stay total.
    #[test]
    fn no_op_panics_on_junk() {
        let junk = [
            "", " ", "|", "=", "||||", "k=", "k=x", "job=", "job=abc",
            "key=", "key=xpub", "path=", "path=/", "path=//", "path=m",
            "bits=0", "bits=1", "bits=64", "bits=128", "bits=256", "bits=4294967295",
            "bits=-1", "kind=nonsense|bits=12", "k=18446744073709551615",
            "job=0|budget=0", "job=1|budget=4294967295", "samples=0",
            "count=4294967295", "key=\u{00e9}\u{00e9}\u{00e9}", "\u{0000}",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "bc1qqqqqq", "0x", "-",
        ];
        for op in -2..12i32 {
            for input in junk.iter() {
                let out = dispatch(op, input);
                assert!(out.starts_with('{') && out.ends_with('}'),
                    "op {} on {:?} gave {}", op, input, out);
            }
        }
        // Long inputs are refused by length rather than processed.
        for op in 0..12i32 {
            let long = "1".repeat(MAX_INPUT + 1);
            assert!(dispatch(op, &long).contains("the limit is"), "op {}", op);
        }
        // And a long-but-allowed input still comes back.
        let path = (0..200).map(|i| (i % 7).to_string()).collect::<Vec<_>>().join("/");
        let out = dispatch(10, &format!("path={}", path));
        assert!(out.starts_with('{'), "{}", out);
    }

    #[test]
    fn attack_sizes_above_the_range_are_refused() {
        for bits in [0u32, 1, 7, 64, 100, 128, 256, 4096] {
            let out = dispatch(4, &format!("kind=bsgs|bits={}|k=3", bits));
            assert!(out.contains("\"ok\":false"), "{} bits was accepted: {}", bits, out);
            assert!(out.contains("max_bits"), "{} bits: {}", bits, out);
        }
        for bits in [toy::MIN_BITS, 12, 20, 32, toy::MAX_BITS] {
            let out = dispatch(4, &format!("kind=kangaroo|bits={}|k=3", bits));
            assert!(out.contains("\"ok\":true"), "{} bits was refused: {}", bits, out);
            assert!(out.contains("\"expected_ops\""), "{}", out);
        }
    }

    /// The cost the engine quotes before a run has to match what the run does.
    #[test]
    fn quoted_cost_bounds_the_measured_work() {
        for (kind, bits) in [("bsgs", 16u32), ("kangaroo", 16), ("brute", 10)] {
            let new_job = dispatch(4, &format!("kind={}|bits={}|k=777", kind, bits));
            let worst: f64 = new_job.split("\"worst_ops\":").nth(1).unwrap()
                .split(|c| c == ',' || c == '}').next().unwrap().parse().unwrap();
            let id = new_job.split("\"job\":").nth(1).unwrap().split(',').next().unwrap();
            let mut last = String::new();
            for _ in 0..10_000 {
                last = dispatch(5, &format!("job={}|budget=256", id));
                if last.contains("\"done\":true") { break; }
            }
            assert!(last.contains("\"found\":777"), "{} did not find the key: {}", kind, last);
            let ops: f64 = last.split("\"ops\":").nth(1).unwrap()
                .split(|c| c == ',' || c == '}').next().unwrap().parse().unwrap();
            assert!(ops <= worst, "{}: {} ops against a quoted worst case of {}", kind, ops, worst);
            dispatch(6, &format!("job={}", id));
        }
    }

    #[test]
    fn a_time_sliced_step_does_more_than_a_counted_one() {
        let a = dispatch(4, "kind=bsgs|bits=24|k=99");
        let ida = a.split("\"job\":").nth(1).unwrap().split(',').next().unwrap().to_string();
        let counted = dispatch(5, &format!("job={}|budget=16", ida));
        let ops_counted: u64 = counted.split("\"ops\":").nth(1).unwrap()
            .split(',').next().unwrap().parse().unwrap();
        assert_eq!(ops_counted, 16);
        let sliced = dispatch(5, &format!("job={}|budget=16|ms=20", ida));
        let ops_sliced: u64 = sliced.split("\"ops\":").nth(1).unwrap()
            .split(',').next().unwrap().parse().unwrap();
        assert!(ops_sliced > ops_counted + 16,
            "a 20 ms slice managed only {} operations against {}", ops_sliced, ops_counted);
        dispatch(6, &format!("job={}", ida));
    }

    #[test]
    fn hardened_paths_and_child_counts_are_bounded() {
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        for path in ["0'", "0h", "0H", " 0' ", "2147483648", "4294967295"] {
            let out = dispatch(10, &format!("key={}|path={}", xpub, path));
            assert!(out.contains("\"ok\":false"), "path {:?} was accepted: {}", path, out);
        }
        // count is clamped, so the reply cannot be made arbitrarily expensive.
        let out = dispatch(10, &format!("key={}|count=100000", xpub));
        let children = out.matches("\"index\":").count();
        assert!(children as u32 <= MAX_CHILDREN, "{} children returned", children);
        assert!(children > 0);
    }

    #[test]
    fn xprv_is_refused_and_xpub_addresses_are_bech32() {
        let xprv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
        assert!(dispatch(9, &format!("key={}", xprv)).contains("\"ok\":false"));
        assert!(dispatch(10, &format!("key={}", xprv)).contains("\"ok\":false"));
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        let out = dispatch(9, &format!("key={}", xpub));
        assert!(out.contains("\"p2wpkh\":\"bc1q"), "{}", out);
        assert!(out.contains("\"p2tr\":\"bc1p"), "{}", out);
    }

    /// The visualiser gets a drawable curve: the points come back and they are
    /// the whole group, not the three the broken square root used to find.
    #[test]
    fn visualiser_points_are_complete() {
        let out = dispatch(2, "");
        let n = out.matches('[').count() - 1; // one bracket for the array itself
        assert_eq!(n, 78, "{}", out);
        assert!(out.contains("\"equation\""));
        let trace = dispatch(3, "k=19");
        assert!(trace.contains("\"op\":\"add\""), "{}", trace);
        assert!(trace.contains("\"op\":\"double\""), "{}", trace);
    }

    #[test]
    fn attacks_find_the_key() {
        let out = dispatch(4, "kind=bsgs|bits=14|k=1234");
        assert!(out.contains("\"job\""), "{}", out);
        // Job ids are handed out across the whole registry, so the id has to
        // come from the reply rather than being assumed to be the first one.
        let id = out.split("\"job\":").nth(1).unwrap().split(',').next().unwrap().to_string();
        let mut last = String::new();
        for _ in 0..2000 {
            last = dispatch(5, &format!("job={}|budget=64", id));
            if last.contains("\"done\":true") { break; }
        }
        assert!(last.contains("\"found\":1234"), "{}", last);
        dispatch(6, &format!("job={}", id));
    }
}
