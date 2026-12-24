//! Curve Lab native core: a C ABI that the JNI shim calls, plus the reference
//! engine behind `engine::Engine`.
//!
//! `engine` is a small trait for the three things a screen asks of the core
//! without naming an algorithm: inspecting an address, the visualiser's points
//! and a multiplication trace. It was once a stub, with the comment that said
//! so left behind for a while after the real work landed. Everything else is
//! implemented here and tested against published vectors: secp256k1 in `k1`
//! over the 256-bit arithmetic in `u256`, ECDSA and RFC-6979, Schnorr and
//! taproot in `schnorr`, SHA-256, RIPEMD-160 and HMAC in `hashes`, Base58Check
//! and Bech32 in `codec`, script classification in `script`. No answer any
//! screen shows is simulated.

pub mod bigattack;
pub mod codec;
pub mod hashes;
pub mod k1;
pub mod u256;
pub mod schnorr;
pub mod script;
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
    // The same three searches on secp256k1 itself. They step through the same
    // ops 4, 5 and 6, so a screen drives them exactly as it drives the others.
    BigBrute(bigattack::BigBrute),
    BigBsgs(bigattack::BigBsgs),
    BigKangaroo(bigattack::BigKangaroo),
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

/// The most addresses one call to op 17 will scan. Every row costs a child
/// derivation and a taproot tweak, so this is the bound on how long a single
/// scan can hold the thread that called it; the app pages through a longer
/// range by asking for the next hundred.
pub const MAX_SCAN: u32 = 100;

/// Bytes from a lower- or upper-case hex string, with the reason when it is
/// not one. Every op that takes bytes goes through this, so "not hex" and
/// "odd length" are worded the same wherever they come from.
fn hex_bytes(s: &str) -> Result<Vec<u8>, String> {
    let t = s.trim();
    if t.len() % 2 != 0 {
        return Err(format!("hex has an odd number of digits ({})", t.len()));
    }
    let b = t.as_bytes();
    let mut out = Vec::with_capacity(t.len() / 2);
    for i in (0..b.len()).step_by(2) {
        let hi = (b[i] as char).to_digit(16);
        let lo = (b[i + 1] as char).to_digit(16);
        match (hi, lo) {
            (Some(h), Some(l)) => out.push((h * 16 + l) as u8),
            // The offending pair goes out as bytes, not as a slice of the
            // string: `&t[i..i + 2]` panics when i + 2 lands inside a
            // multi-byte character, and the whole point of this function is
            // that nothing a caller pastes in can panic.
            _ => return Err(format!(
                "the pair {:02x}{:02x} at offset {} is not two hex digits",
                b[i], b[i + 1], i)),
        }
    }
    Ok(out)
}

/// Bytes of an exact length, for the places where a wrong length is the most
/// likely mistake and saying so is more use than "not hex".
fn hex_exact(s: &str, want: usize, what: &str) -> Result<Vec<u8>, String> {
    let b = hex_bytes(s)?;
    if b.len() != want {
        return Err(format!("{} is {} bytes, expected {}", what, b.len(), want));
    }
    Ok(b)
}

fn err_json(e: &str) -> String {
    format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(e))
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
            // new attack job: kind=brute|bsgs|kangaroo, bits=.., k=..,
            // curve=toy|k1. On secp256k1 the curve is always 256 bits and
            // `bits` is the width of the interval the key was drawn from, so
            // there is no size this refuses: a wide interval simply never
            // finishes, and the screen says so instead of pretending.
            let kv = parse_kv(input);
            let kind = field(&kv, "kind").unwrap_or("bsgs");
            let bits = field(&kv, "bits").and_then(|s| s.parse::<u32>().ok()).unwrap_or(16);
            if field(&kv, "curve") == Some("k1") {
                let bits = bits.clamp(bigattack::MIN_BITS, bigattack::MAX_BITS);
                let seed = field(&kv, "seed").and_then(parse_u64).unwrap_or(1);
                let key = bigattack::key_from_seed(bits, seed);
                let target = k1::scalar_mul(&key, &k1::g());
                let est = toy::cost_for_bits(kind, bits);
                let mut reg = jobs();
                let id = reg.next_id;
                reg.next_id += 1;
                let job = match kind {
                    "kangaroo" => Job::BigKangaroo(bigattack::BigKangaroo::new(target, bits)),
                    "brute" => Job::BigBrute(bigattack::BigBrute::new(target, bits)),
                    _ => Job::BigBsgs(bigattack::BigBsgs::new(target, bits)),
                };
                reg.jobs.insert(id, job);
                let worst = if est.worst_ops.is_finite() {
                    format!("{:.0}", est.worst_ops)
                } else {
                    "null".to_string()
                };
                return format!(
                    "{{\"ok\":true,\"job\":{},\"curve\":\"secp256k1\",\"curve_bits\":256,\"bits\":{},\"seed\":{},\"key\":\"{}\",\"target_x\":\"{}\",\"target_y\":\"{}\",\"order\":\"{}\",\"kind\":\"{}\",\"min_bits\":{},\"max_bits\":{},\"expected_ops\":{:.0},\"worst_ops\":{},\"table_entries\":{},\"table_bytes\":{},\"equation\":\"y^2 = x^3 + 7 mod p\"}}",
                    id, bits, seed, key.to_hex(),
                    target.x.to_hex(), target.y.to_hex(), u256::n().to_hex(),
                    json_escape(kind), bigattack::MIN_BITS, bigattack::MAX_BITS,
                    est.expected_ops, worst, est.table_entries,
                    est.table_entries * toy::TABLE_ENTRY_BYTES);
            }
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
                Some(Job::BigBrute(j)) => {
                    let mut _t = j.step(budget);
                    while slice_ms > 0 && !j.done()
                        && (started.elapsed().as_millis() as u64) < slice_ms
                    {
                        _t = j.step(budget);
                    }
                    format!("{{\"ok\":true,\"curve\":\"secp256k1\",\"done\":{},\"ops\":{},\"table\":0,\"giants\":0,\"m\":0,\"found\":{},\"tried\":\"{}\",\"table_bytes\":0,\"pts\":[]}}",
                        j.done(), j.ops,
                        j.found.map(|k| format!("\"{}\"", k.to_hex())).unwrap_or("null".into()),
                        j.k.to_hex())
                }
                Some(Job::BigBsgs(j)) => {
                    let mut _t = j.step(budget);
                    while slice_ms > 0 && !j.done()
                        && (started.elapsed().as_millis() as u64) < slice_ms
                    {
                        _t = j.step(budget);
                    }
                    format!("{{\"ok\":true,\"curve\":\"secp256k1\",\"done\":{},\"ops\":{},\"table\":{},\"giants\":{},\"m\":{},\"found\":{},\"giant_total\":{},\"table_bytes\":{},\"pts\":[]}}",
                        j.done(), j.ops, j.table_len(), j.giants, j.total_baby(),
                        j.found.map(|k| format!("\"{}\"", k.to_hex())).unwrap_or("null".into()),
                        j.giant_total, j.table_bytes())
                }
                Some(Job::BigKangaroo(j)) => {
                    let mut _t = j.step(budget);
                    while slice_ms > 0 && !j.done()
                        && (started.elapsed().as_millis() as u64) < slice_ms
                    {
                        _t = j.step(budget);
                    }
                    format!("{{\"ok\":true,\"curve\":\"secp256k1\",\"done\":{},\"ops\":{},\"table\":{},\"giants\":0,\"m\":0,\"found\":{},\"mean_jump\":{},\"dp_hits\":{},\"budget_ops\":{},\"table_bytes\":{},\"pts\":[]}}",
                        j.done(), j.ops, j.table_len(),
                        j.found.map(|k| format!("\"{}\"", k.to_hex())).unwrap_or("null".into()),
                        j.mean_jump_bits, j.dp_hits, j.budget_ops, j.table_bytes())
                }
                Some(Job::Timing(t)) => {
                    for _ in 0..budget {
                        if t.step() { break; }
                        if slice_ms > 0 && (started.elapsed().as_millis() as u64) >= slice_ms { break; }
                    }
                    let s = t.summary();
                    let done = t.done();
                    // The last repetition's numbers, so the screen has something
                    // to show before every repetition is in.
                    let last = t.reps.last();
                    let mut out = format!(
                        "{{\"ok\":true,\"done\":{},\"reps_done\":{},\"reps\":{},\"samples\":{},\"per_class\":{},\"threshold\":{},\"median_t\":{:.4},\"crossed\":{},\"negative_crossed\":{},\"positive_detected\":{},\"limitNs\":{:.3},\"limitFrac\":{:.6},\"meanNs\":{:.1},\"positive_effect_ns\":{:.1},\"expected_effect_ns\":{:.1},\"dropped\":{},\"trustworthy\":{}",
                        done, s.reps, t.reps_target, t.samples_in_rep(), t.per_class,
                        timing::THRESHOLD, s.median_t, s.crossed, s.negative_crossed,
                        s.positive_detected, s.median_limit_ns, s.median_limit_frac,
                        s.mean_ns, s.median_positive_effect_ns, t.expected_effect_ns,
                        s.dropped, t.trustworthy());
                    if let Some(r) = last {
                        out.push_str(&format!(
                            ",\"last\":{{\"t\":{:.4},\"negative_t\":{:.4},\"positive_t\":{:.4},\"meanA\":{:.1},\"meanB\":{:.1},\"dropped\":{}}}",
                            r.question.t, r.negative.t, r.positive.t,
                            r.question.mean_a, r.question.mean_b, r.question.dropped));
                    }
                    if done {
                        // The rows only travel once, at the end: they are what a
                        // reader checks the summary against.
                        let rows: Vec<String> = t.reps.iter().enumerate().map(|(i, r)| format!(
                            "{{\"rep\":{},\"t\":{:.4},\"limit_ns\":{:.3},\"negative_t\":{:.4},\"positive_t\":{:.4},\"positive_effect_ns\":{:.1},\"dropped\":{}}}",
                            i + 1, r.question.t, r.question.limit_ns(), r.negative.t,
                            r.positive.t, r.positive.effect_ns(), r.question.dropped)).collect();
                        out.push_str(&format!(",\"rows\":[{}],\"csv\":\"{}\"",
                            rows.join(","), json_escape(&t.csv())));
                    }
                    out.push('}');
                    out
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
            // new timing job. samples= is per class per repetition; reps= is how
            // many independent repetitions to run, since one run is not a
            // finding; crop= is where each pair is cut, as a fraction kept.
            let kv = parse_kv(input);
            let samples = field(&kv, "samples").and_then(|s| s.parse::<u32>().ok()).unwrap_or(2000);
            let reps = field(&kv, "reps").and_then(|s| s.parse::<u32>().ok()).unwrap_or(5);
            let crop = field(&kv, "crop").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.95);
            let job = timing::Timing::new(k1::g(), samples, reps, crop);
            let (per_class, reps, crop) = (job.per_class, job.reps_target, job.crop);
            let (fmuls, fmul_ns, effect) = (job.extra_fmuls, job.fmul_ns, job.expected_effect_ns);
            let mut reg = jobs();
            let id = reg.next_id;
            reg.next_id += 1;
            reg.jobs.insert(id, Job::Timing(job));
            format!(
                "{{\"ok\":true,\"job\":{},\"samples\":{},\"reps\":{},\"crop\":{:.3},\"threshold\":{},\"extra_fmuls\":{},\"fmul_ns\":{:.2},\"expected_effect_ns\":{:.1}}}",
                id, per_class, reps, crop, timing::THRESHOLD, fmuls, fmul_ns, effect)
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
        11 => {
            // hash: every digest the rest of the app is built on, over one
            // input, so a value printed elsewhere can be checked by hand.
            let kv = parse_kv(input);
            let enc = field(&kv, "enc").unwrap_or("hex");
            let raw = field(&kv, "data").unwrap_or("");
            let data = match enc {
                // `parse_kv` splits on '|' and newlines and trims the value, so
                // text carrying either cannot be passed; hex always can.
                "text" => raw.as_bytes().to_vec(),
                "hex" => match hex_bytes(raw) { Ok(b) => b, Err(e) => return err_json(&e) },
                other => return err_json(&format!("enc is '{}'; it must be hex or text", other)),
            };
            let mut out = format!(
                "{{\"ok\":true,\"enc\":\"{}\",\"bytes\":{},\"sha256\":\"{}\",\"sha256d\":\"{}\",\"sha512\":\"{}\",\"ripemd160\":\"{}\",\"hash160\":\"{}\"",
                json_escape(enc), data.len(),
                hashes::to_hex(&hashes::sha256(&data)),
                hashes::to_hex(&hashes::sha256d(&data)),
                hashes::to_hex(&hashes::sha512(&data)),
                hashes::to_hex(&hashes::ripemd160(&data)),
                hashes::to_hex(&hashes::hash160(&data)));
            if let Some(k) = field(&kv, "key") {
                // The key is hex whatever `enc` says: a MAC key is bytes, and
                // reading it as text would make half the test vectors
                // unreachable.
                let key = match hex_bytes(k) { Ok(b) => b, Err(e) => return err_json(&format!("key: {}", e)) };
                out.push_str(&format!(
                    ",\"hmac_sha256\":\"{}\",\"hmac_sha512\":\"{}\",\"key_bytes\":{}",
                    hashes::to_hex(&hashes::hmac_sha256(&key, &data)),
                    hashes::to_hex(&hashes::hmac_sha512(&key, &data)),
                    key.len()));
            }
            out.push('}');
            out
        }
        12 => {
            // codec: the encodings themselves, in both directions, so a
            // checksum failure can be seen rather than inferred from an
            // address that "does not work".
            let kv = parse_kv(input);
            let dir = field(&kv, "op").unwrap_or("decode");
            let kind = field(&kv, "kind").unwrap_or("hex");
            let data = field(&kv, "data").unwrap_or("");
            let head = format!("\"ok\":true,\"op\":\"{}\",\"kind\":\"{}\"", json_escape(dir), json_escape(kind));
            match (dir, kind) {
                ("encode", "hex") => match hex_bytes(data) {
                    Ok(b) => format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"checksum\":false}}",
                        head, hashes::to_hex(&b), hashes::to_hex(&b)),
                    Err(e) => err_json(&e),
                },
                ("encode", "base58") => match hex_bytes(data) {
                    Ok(b) => format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"checksum\":false}}",
                        head, json_escape(&codec::base58_encode(&b)), hashes::to_hex(&b)),
                    Err(e) => err_json(&e),
                },
                ("encode", "base58check") => {
                    let payload = match hex_bytes(data) { Ok(b) => b, Err(e) => return err_json(&e) };
                    let version = match field(&kv, "version").and_then(parse_u64) {
                        Some(v) if v <= 255 => v as u8,
                        Some(v) => return err_json(&format!("version {} does not fit in one byte", v)),
                        None => return err_json("base58check needs a version byte: version="),
                    };
                    let mut full = vec![version];
                    full.extend_from_slice(&payload);
                    format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"version\":{},\"checksum\":true}}",
                        head, json_escape(&codec::base58check_encode(&full)),
                        hashes::to_hex(&payload), version)
                }
                ("encode", "bech32") | ("encode", "bech32m") => {
                    let program = match hex_bytes(data) { Ok(b) => b, Err(e) => return err_json(&e) };
                    let hrp = field(&kv, "hrp").unwrap_or("bc");
                    let witver = match field(&kv, "witver").and_then(parse_u64) {
                        Some(v) => v,
                        None => if kind == "bech32" { 0 } else { 1 },
                    };
                    // Every refusal below is a rule of BIP-173 or BIP-350, in
                    // the words those documents use; `bech32_encode` answers an
                    // empty string for all of them, which says nothing.
                    if witver > 16 {
                        return err_json("witness version above 16");
                    }
                    if program.len() < 2 || program.len() > 40 {
                        return err_json("witness program length out of range");
                    }
                    if witver == 0 && program.len() != 20 && program.len() != 32 {
                        return err_json("v0 witness program must be 20 or 32 bytes");
                    }
                    let want = if witver == 0 { "bech32" } else { "bech32m" };
                    if want != kind {
                        return err_json(&format!("witness v{} must use {}", witver, want));
                    }
                    let s = codec::bech32_encode(hrp, witver as u8, &program);
                    if s.is_empty() {
                        return err_json("human-readable part is out of range");
                    }
                    format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"hrp\":\"{}\",\"witver\":{},\"checksum\":true}}",
                        head, json_escape(&s), hashes::to_hex(&program), json_escape(hrp), witver)
                }
                ("decode", "hex") => match hex_bytes(data) {
                    Ok(b) => format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"bytes\":{},\"checksum\":false}}",
                        head, hashes::to_hex(&b), hashes::to_hex(&b), b.len()),
                    Err(e) => err_json(&e),
                },
                ("decode", "base58") => match codec::base58_decode(data.trim()) {
                    Some(b) => format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"bytes\":{},\"checksum\":false}}",
                        head, hashes::to_hex(&b), hashes::to_hex(&b), b.len()),
                    None => err_json("not valid base58"),
                },
                ("decode", "base58check") => match codec::base58check_decode(data.trim()) {
                    Ok(b) if !b.is_empty() => format!(
                        "{{{},\"result\":\"{}\",\"payload\":\"{}\",\"version\":{},\"bytes\":{},\"checksum\":true}}",
                        head, hashes::to_hex(&b[1..]), hashes::to_hex(&b[1..]), b[0], b.len() - 1),
                    // A failed decode of a checksummed string still answers
                    // `checksum`, so the screen can read that field whatever
                    // the outcome was.
                    Ok(_) => format!("{{\"ok\":false,\"checksum\":false,\"error\":\"{}\"}}",
                        json_escape("too short for base58check")),
                    Err(e) => format!("{{\"ok\":false,\"checksum\":false,\"error\":\"{}\"}}",
                        json_escape(&e)),
                },
                ("decode", "bech32") | ("decode", "bech32m") => match codec::bech32_decode(data.trim()) {
                    Ok(a) => {
                        // `bech32_decode` already holds v0 to bech32 and v1-16
                        // to bech32m, so the encoding follows from the version.
                        let encoding = if a.witver == 0 { "bech32" } else { "bech32m" };
                        if encoding != kind {
                            return err_json(&format!("witness v{} must use {}", a.witver, encoding));
                        }
                        format!("{{{},\"result\":\"{}\",\"payload\":\"{}\",\"hrp\":\"{}\",\"witver\":{},\"encoding\":\"{}\",\"bytes\":{},\"checksum\":true}}",
                            head, hashes::to_hex(&a.program), hashes::to_hex(&a.program),
                            json_escape(&a.hrp), a.witver, encoding, a.program.len())
                    }
                    Err(e) => format!("{{\"ok\":false,\"checksum\":false,\"error\":\"{}\"}}", json_escape(&e)),
                },
                ("encode", k) | ("decode", k) =>
                    err_json(&format!("kind is '{}'; it must be base58, base58check, bech32, bech32m or hex", k)),
                (d, _) => err_json(&format!("op is '{}'; it must be encode or decode", d)),
            }
        }
        13 => {
            // sec1: a point taken apart, with the rule a bad one breaks.
            let kv = parse_kv(input);
            let point = match (field(&kv, "key"), field(&kv, "x")) {
                (Some(k), _) => match hex_bytes(k) {
                    Ok(b) => k1::decode_explained(&b),
                    Err(e) => Err(e),
                },
                (None, Some(x)) => {
                    let parity = match field(&kv, "parity").and_then(parse_u64) {
                        Some(0) | None => 0u8,
                        Some(1) => 1,
                        Some(v) => return err_json(&format!("parity is {}; it must be 0 (even y) or 1 (odd y)", v)),
                    };
                    match hex_exact(x, 32, "x") {
                        Ok(b) => {
                            let xv = u256::U256::from_be_slice(&b).unwrap_or(u256::ZERO);
                            k1::lift_x_explained(&xv, parity == 1)
                        }
                        Err(e) => Err(e),
                    }
                }
                (None, None) => Err("give key= a 33 or 65-byte SEC1 point, or x= with parity=".into()),
            };
            match point {
                Ok(p) => format!(
                    "{{\"ok\":true,\"x\":\"{}\",\"y\":\"{}\",\"compressed\":\"{}\",\"uncompressed\":\"{}\",\"on_curve\":{},\"parity\":{}}}",
                    p.x.to_hex(), p.y.to_hex(),
                    hashes::to_hex(&k1::encode_compressed(&p)),
                    hashes::to_hex(&k1::encode_uncompressed(&p)),
                    k1::on_curve(&p),
                    if p.y.is_odd() { 1 } else { 0 }),
                Err(e) => format!("{{\"ok\":false,\"on_curve\":false,\"error\":\"{}\"}}", json_escape(&e)),
            }
        }
        14 => {
            // schnorr_verify: BIP-340 verification only. Signing exists in
            // `schnorr::sign` for the published vectors and is not an op; see
            // the comment there.
            let kv = parse_kv(input);
            let enc = field(&kv, "enc").unwrap_or("hex");
            let raw = field(&kv, "msg").unwrap_or("");
            let msg = match enc {
                "text" => raw.as_bytes().to_vec(),
                "hex" => match hex_bytes(raw) { Ok(b) => b, Err(e) => return err_json(&format!("msg: {}", e)) },
                other => return err_json(&format!("enc is '{}'; it must be hex or text", other)),
            };
            let pk = match hex_exact(field(&kv, "pk").unwrap_or(""), 32, "pk") {
                Ok(b) => b, Err(e) => return err_json(&e),
            };
            let sig = match hex_exact(field(&kv, "sig").unwrap_or(""), 64, "sig") {
                Ok(b) => b, Err(e) => return err_json(&e),
            };
            let mut pk32 = [0u8; 32];
            pk32.copy_from_slice(&pk);
            let mut sig64 = [0u8; 64];
            sig64.copy_from_slice(&sig);
            // A malformed input is `ok:false`; a well-formed signature that
            // does not verify is `ok:true, valid:false` with the reason, since
            // the verification itself ran and answered.
            match schnorr::verify(&pk32, &msg, &sig64) {
                Ok(()) => format!("{{\"ok\":true,\"valid\":true,\"pk\":\"{}\",\"bytes\":{}}}",
                    hashes::to_hex(&pk32), msg.len()),
                Err(e) => format!("{{\"ok\":true,\"valid\":false,\"reason\":\"{}\",\"pk\":\"{}\",\"bytes\":{}}}",
                    json_escape(&e), hashes::to_hex(&pk32), msg.len()),
            }
        }
        15 => {
            // taproot: the tweak between an internal key and the output key,
            // which is the step an address alone hides.
            let kv = parse_kv(input);
            let key = field(&kv, "key").unwrap_or("");
            let bytes = match hex_bytes(key) { Ok(b) => b, Err(e) => return err_json(&e) };
            let internal = match bytes.len() {
                // x-only, as BIP-341 writes an internal key.
                32 => {
                    let x = u256::U256::from_be_slice(&bytes).unwrap_or(u256::ZERO);
                    k1::lift_x_explained(&x, false)
                }
                33 | 65 => k1::decode_explained(&bytes),
                n => Err(format!("an internal key is 32 bytes x-only or 33 bytes compressed, not {}", n)),
            };
            let internal = match internal { Ok(p) => p, Err(e) => return err_json(&e) };
            let merkle = match field(&kv, "merkle").filter(|m| !m.is_empty()) {
                Some(m) => match hex_exact(m, 32, "merkle") {
                    Ok(b) => { let mut r = [0u8; 32]; r.copy_from_slice(&b); Some(r) }
                    Err(e) => return err_json(&e),
                },
                None => None,
            };
            let testnet = matches!(field(&kv, "network"), Some("testnet") | Some("test"));
            let hrp = if testnet { "tb" } else { "bc" };
            match k1::taproot_tweak(&internal, merkle.as_ref()) {
                Some(t) => {
                    let out_x = t.output.x.to_be_bytes();
                    format!(
                        "{{\"ok\":true,\"internal\":\"{}\",\"tweak\":\"{}\",\"output\":\"{}\",\"parity\":{},\"address\":\"{}\",\"script\":\"{}\",\"merkle\":{},\"network\":\"{}\"}}",
                        t.internal.x.to_hex(), t.tweak.to_hex(), hashes::to_hex(&out_x), t.parity,
                        json_escape(&codec::bech32_encode(hrp, 1, &out_x)),
                        format_args!("5120{}", hashes::to_hex(&out_x)),
                        match &merkle { Some(m) => format!("\"{}\"", hashes::to_hex(m)), None => "null".into() },
                        if testnet { "testnet" } else { "mainnet" })
                }
                // Only a tweak at or above the group order reaches this, which
                // no key anyone can produce does.
                None => err_json("the tweak is at or above the group order, so this key has no output key"),
            }
        }
        16 => {
            // script: a scriptPubKey read out. A decoder, not an interpreter.
            let kv = parse_kv(input);
            let raw = field(&kv, "script").unwrap_or("");
            let bytes = match hex_bytes(raw) { Ok(b) => b, Err(e) => return err_json(&e) };
            let testnet = matches!(field(&kv, "network"), Some("testnet") | Some("test"));
            match script::decode(&bytes, testnet) {
                Ok(d) => {
                    let pushes: Vec<String> = d.pushes.iter().map(|p| format!("\"{}\"", p)).collect();
                    format!(
                        "{{\"ok\":true,\"type\":\"{}\",\"asm\":\"{}\",\"pushes\":[{}],\"address\":{},\"bytes\":{},\"ops\":{},\"network\":\"{}\"}}",
                        d.kind.name(), json_escape(&d.asm), pushes.join(","),
                        match &d.address {
                            // null rather than a missing key: the shape of the
                            // answer stays the same whatever the script is.
                            Some(a) if !a.is_empty() => format!("\"{}\"", json_escape(a)),
                            _ => "null".to_string(),
                        },
                        bytes.len(), d.ops.len(),
                        if testnet { "testnet" } else { "mainnet" })
                }
                Err(e) => err_json(&e),
            }
        }
        17 => {
            // xpub_scan: a run of addresses from one xpub, with the same rows
            // as CSV so the screen can hand them to a file without rebuilding
            // them. Watch-only by construction: an xpub cannot sign.
            let kv = parse_kv(input);
            // `xpub=` is what docs/native-api.md names; `key=` is what ops 9
            // and 10 take, so both are accepted rather than one of them being
            // a silent empty string.
            let key = field(&kv, "xpub").or_else(|| field(&kv, "key")).unwrap_or("");
            let change = match field(&kv, "change").and_then(parse_u64) {
                Some(0) | None => 0u32,
                Some(1) => 1,
                Some(v) => return err_json(&format!("change is {}; a BIP-32 account has chain 0 (receive) or 1 (change)", v)),
            };
            let from = match field(&kv, "from").and_then(parse_u64) {
                Some(v) if v < 0x8000_0000 => v as u32,
                Some(v) => return err_json(&format!("from is {}; index 2147483648 and above is a hardened step, which needs the private key", v)),
                None => 0,
            };
            let count = field(&kv, "count").and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(20).clamp(1, MAX_SCAN);
            // Never walk past the hardened boundary, whatever from and count add up to.
            let count = count.min(0x8000_0000 - from);
            let root = match k1::parse_extended(key) {
                Ok(k1::ParsedKey::Public(p)) => p,
                Ok(k1::ParsedKey::Private(_)) => return err_json(
                    "That is an extended private key (xprv). Curve Lab will not take one: a private key on a phone is the habit this app is meant to argue against. Use the matching xpub."),
                Err(e) => return err_json(&e),
            };
            let chain = match root.derive_child(change) {
                Ok(c) => c,
                Err(e) => return err_json(&e),
            };
            let mut rows: Vec<String> = Vec::with_capacity(count as usize);
            let mut csv = String::from("index,path,pubkey,p2pkh,p2wpkh,p2tr\n");
            for i in from..from.saturating_add(count) {
                let path = format!("{}/{}", change, i);
                match chain.derive_child(i) {
                    Ok(c) => {
                        let pubkey = k1::compressed_hex(&c.point);
                        let (p2pkh, p2wpkh, p2tr) = (c.p2pkh(), c.p2wpkh(), c.p2tr());
                        rows.push(format!(
                            "{{\"index\":{},\"path\":\"{}\",\"pubkey\":\"{}\",\"p2pkh\":\"{}\",\"p2wpkh\":\"{}\",\"p2tr\":\"{}\"}}",
                            i, path, pubkey, p2pkh, p2wpkh, p2tr));
                        csv.push_str(&format!("{},{},{},{},{},{}\n", i, path, pubkey, p2pkh, p2wpkh, p2tr));
                    }
                    Err(e) => {
                        // About one index in 2^127 has no child; the row says so
                        // rather than the whole scan failing.
                        rows.push(format!("{{\"index\":{},\"path\":\"{}\",\"error\":\"{}\"}}",
                            i, path, json_escape(&e)));
                        csv.push_str(&format!("{},{},,,,\n", i, path));
                    }
                }
            }
            format!(
                "{{\"ok\":true,\"xpub\":\"{}\",\"network\":\"{}\",\"change\":{},\"from\":{},\"count\":{},\"max_scan\":{},\"rows\":[{}],\"csv\":\"{}\"}}",
                json_escape(&root.serialize()),
                if root.testnet { "testnet" } else { "mainnet" },
                change, from, count, MAX_SCAN, rows.join(","), json_escape(&csv))
        }
        18 => {
            // cost: what a size would take, including a size that will never
            // run. The attack screen quotes this as the slider moves, so the
            // numbers below the ceiling and the numbers above it come from one
            // place and cannot drift apart.
            let kv = parse_kv(input);
            let kind = field(&kv, "kind").unwrap_or("bsgs");
            if !matches!(kind, "brute" | "bsgs" | "kangaroo") {
                return err_json(&format!("kind is '{}'; it must be brute, bsgs or kangaroo", kind));
            }
            let bits = match field(&kv, "bits").and_then(|s| s.parse::<u32>().ok()) {
                Some(b) if (1..=256).contains(&b) => b,
                Some(b) => return err_json(&format!("bits is {}; this quote covers 1 to 256", b)),
                None => return err_json("give bits="),
            };
            let c = toy::cost_for_bits(kind, bits);
            let worst = if c.worst_ops.is_finite() {
                format!("{:.0}", c.worst_ops)
            } else {
                "null".to_string()
            };
            // A 256-bit curve is the one every screen in this app is really
            // about, so its own figure travels with the quote rather than
            // being written out again on the other side of the boundary.
            format!(
                "{{\"ok\":true,\"kind\":\"{}\",\"bits\":{},\"expected_ops\":{:.0},\"worst_ops\":{},\"table_entries\":{},\"table_bytes\":{},\"runnable\":{},\"max_runnable_bits\":{},\"secp256k1_expected_ops\":{:.0},\"projection\":true}}",
                json_escape(kind), bits, c.expected_ops, worst, c.table_entries,
                c.table_entries.saturating_mul(toy::TABLE_ENTRY_BYTES),
                bits <= toy::MAX_BITS, toy::MAX_BITS,
                toy::cost_for_bits("kangaroo", 256).expected_ops)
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
    fn the_real_curve_runs_through_the_same_ops() {
        // A key drawn from a one-byte interval, found by walking secp256k1
        // itself. The answer op 5 reports has to be the key op 4 drew.
        let started = dispatch(4, "kind=brute|curve=k1|bits=8|seed=3");
        assert!(started.contains("\"curve\":\"secp256k1\""), "{started}");
        assert!(started.contains("\"curve_bits\":256"), "{started}");
        let key = field_of(&started, "key");
        let job = field_of(&started, "job");
        let mut last = String::new();
        for _ in 0..300 {
            last = dispatch(5, &format!("job={job}|budget=64"));
            if last.contains("\"done\":true") { break; }
        }
        assert!(last.contains("\"done\":true"), "{last}");
        assert_eq!(field_of(&last, "found"), key, "{last}");

        // The whole group is accepted and does not finish.
        let wide = dispatch(4, "kind=kangaroo|curve=k1|bits=256|seed=3");
        assert!(wide.contains("\"ok\":true"), "{wide}");
        let job = field_of(&wide, "job");
        let step = dispatch(5, &format!("job={job}|budget=32"));
        assert!(step.contains("\"done\":false"), "{step}");
        assert!(step.contains("\"found\":null"), "{step}");
    }

    /// The value of `name` in a flat JSON object, quotes stripped.
    fn field_of(json: &str, name: &str) -> String {
        let pat = format!("\"{name}\":");
        let at = json.find(&pat).unwrap_or_else(|| panic!("no {name} in {json}")) + pat.len();
        let rest = &json[at..];
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        rest[..end].trim_matches('"').to_string()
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
        let timing = dispatch(7, "samples=2|reps=1|crop=0.95");
        keys_present(&timing, &["ok", "job", "samples", "reps", "crop", "threshold",
            "extra_fmuls", "fmul_ns", "expected_effect_ns"]);
        let tid = timing.split("\"job\":").nth(1).unwrap().split(',').next().unwrap();
        // One repetition of two samples finishes inside this budget, so the
        // answer carries the rows and the CSV as well as the summary.
        let stepped = dispatch(5, &format!("job={}|budget=8", tid));
        keys_present(&stepped, &["ok", "done", "reps_done", "reps", "samples", "per_class",
            "threshold", "median_t", "crossed", "negative_crossed", "positive_detected",
            "limitNs", "limitFrac", "meanNs", "positive_effect_ns", "expected_effect_ns",
            "dropped", "trustworthy", "last", "rows", "csv"]);
        assert!(stepped.contains("\"done\":true"), "{}", stepped);
        assert!(stepped.contains("rep,t_question,"), "the CSV header is missing: {}", stepped);
        assert!(dispatch(8, "").contains("\"engine\""));
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        keys_present(&dispatch(9, &format!("key={}", xpub)),
            &["ok", "network", "depth", "child", "fingerprint", "chain", "pubkey", "p2wpkh", "p2pkh", "p2tr"]);
        keys_present(&dispatch(10, &format!("key={}|path=2|count=2", xpub)),
            &["ok", "path", "xpub", "depth", "pubkey", "p2wpkh", "p2pkh", "p2tr", "children"]);
        assert!(dispatch(99, "").contains("unknown op"));
        assert!(dispatch(-1, "").contains("unknown op"));
    }


    /// Op 18 answers at any size, says plainly that it is a projection, and
    /// marks the sizes that will never run.
    #[test]
    fn the_cost_quote_covers_sizes_that_never_run() {
        let small = dispatch(18, "kind=bsgs|bits=24");
        keys_present(&small, &["ok", "kind", "bits", "expected_ops", "worst_ops",
            "table_entries", "table_bytes", "runnable", "max_runnable_bits",
            "secp256k1_expected_ops", "projection"]);
        assert!(small.contains("\"runnable\":true"), "{}", small);

        let huge = dispatch(18, "kind=kangaroo|bits=256");
        assert!(huge.contains("\"runnable\":false"), "{}", huge);
        assert!(huge.contains("\"projection\":true"), "{}", huge);
        // No budget exists at this size, and a JSON number cannot be NaN.
        assert!(huge.contains("\"worst_ops\":null"), "{}", huge);

        // The ceiling is the engine's own, not a number this op invented.
        assert!(dispatch(18, &format!("kind=bsgs|bits={}", toy::MAX_BITS)).contains("\"runnable\":true"));
        assert!(dispatch(18, &format!("kind=bsgs|bits={}", toy::MAX_BITS + 1)).contains("\"runnable\":false"));

        assert!(dispatch(18, "kind=bsgs|bits=0").contains("\"ok\":false"));
        assert!(dispatch(18, "kind=bsgs|bits=257").contains("\"ok\":false"));
        assert!(dispatch(18, "kind=nope|bits=24").contains("\"ok\":false"));
        assert!(dispatch(18, "kind=bsgs").contains("\"ok\":false"));
    }

    /// The JSON surface of ops 11 to 17, against docs/native-api.md.
    #[test]
    fn new_op_shapes_match_the_contract() {
        keys_present(&dispatch(11, "data=616263"),
            &["ok", "enc", "bytes", "sha256", "sha256d", "sha512", "ripemd160", "hash160"]);
        keys_present(&dispatch(11, "data=616263|key=4a656665"),
            &["hmac_sha256", "hmac_sha512"]);
        keys_present(&dispatch(12, "op=decode|kind=bech32|data=bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            &["ok", "op", "kind", "payload", "hrp", "witver", "checksum"]);
        keys_present(&dispatch(12, "op=decode|kind=base58check|data=1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
            &["ok", "payload", "version", "checksum"]);
        keys_present(&dispatch(13, "key=0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
            &["ok", "x", "y", "compressed", "uncompressed", "on_curve", "parity"]);
        keys_present(&dispatch(14, "pk=dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659|msg=243f6a8885a308d313198a2e03707344a4093822299f31d0082efa98ec4e6c89|sig=6896bd60eeae296db48a229ff71dfe071bde413e6d43f917dc8dcf8c78de33418906d11ac976abccb20b091292bff4ea897efcb639ea871cfa95f6de339e4b0a"),
            &["ok", "valid"]);
        keys_present(&dispatch(15, "key=0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
            &["ok", "internal", "tweak", "output", "parity", "address", "script"]);
        keys_present(&dispatch(16, "script=76a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1888ac"),
            &["ok", "asm", "type", "pushes", "address"]);
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        keys_present(&dispatch(17, &format!("xpub={}|change=0|from=0|count=2", xpub)),
            &["ok", "rows", "csv", "index", "path", "pubkey", "p2pkh", "p2wpkh", "p2tr"]);
    }

    /// Op 11 against the vectors the hash module is itself judged by, through
    /// the JSON rather than through the Rust API.
    #[test]
    fn op_hash_matches_published_digests() {
        let text = dispatch(11, "enc=text|data=abc");
        let hexed = dispatch(11, "enc=hex|data=616263");
        for out in [&text, &hexed] {
            assert!(out.contains("\"sha256\":\"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\""), "{}", out);
            assert!(out.contains("\"ripemd160\":\"8eb208f7e05d987a9b044a8e98c6b087f15a0bfc\""), "{}", out);
        }
        assert!(text.contains("\"bytes\":3"), "{}", text);
        // RFC 4231 case 2, with the key as hex and the message as text.
        let mac = dispatch(11, "enc=text|data=what do ya want for nothing?|key=4a656665");
        assert!(mac.contains("\"hmac_sha256\":\"5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843\""), "{}", mac);
        // Without a key there is no MAC at all, rather than a MAC under an
        // empty key the caller did not ask for.
        assert!(!hexed.contains("hmac_"), "{}", hexed);
        // Malformed input comes back as an error, not as a digest of nothing.
        for bad in ["data=xyz", "data=abc", "data=0x61", "enc=rot13|data=61", "data=61|key=zz"] {
            assert!(dispatch(11, bad).contains("\"ok\":false"), "{} was accepted", bad);
        }
    }

    #[test]
    fn op_codec_round_trips_and_refuses() {
        // Encode and decode are inverses for every kind that has a payload.
        let payload = "751e76e8199196d454941c45d1b3a323f1433bd6";
        for (kind, extra) in [("base58", ""), ("base58check", "|version=0"), ("bech32", "|witver=0|hrp=bc")] {
            let enc = dispatch(12, &format!("op=encode|kind={}|data={}{}", kind, payload, extra));
            assert!(enc.contains("\"ok\":true"), "{} encode: {}", kind, enc);
            let s = enc.split("\"result\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
            let dec = dispatch(12, &format!("op=decode|kind={}|data={}", kind, s));
            assert!(dec.contains(&format!("\"payload\":\"{}\"", payload)),
                "{} did not round-trip: {} -> {}", kind, s, dec);
        }
        // BIP-173's own address, and BIP-350's rule that v1 is bech32m.
        let a = dispatch(12, "op=encode|kind=bech32|witver=0|hrp=bc|data=751e76e8199196d454941c45d1b3a323f1433bd6");
        assert!(a.contains("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"), "{}", a);
        assert!(dispatch(12, "op=encode|kind=bech32|witver=1|data=751e76e8199196d454941c45d1b3a323f1433bd6")
            .contains("must use bech32m"));
        assert!(dispatch(12, "op=encode|kind=bech32m|witver=0|data=751e76e8199196d454941c45d1b3a323f1433bd6")
            .contains("must use bech32"));
        // A one-character change to a checksummed string is caught, and the
        // reason is the specification's.
        let bad = dispatch(12, "op=decode|kind=bech32|data=bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5");
        assert!(bad.contains("checksum mismatch"), "{}", bad);
        assert!(bad.contains("\"ok\":false"), "{}", bad);
        let bad58 = dispatch(12, "op=decode|kind=base58check|data=1A1zP1eP5QGefi2DMPTfTL5SLmv7Divfna");
        assert!(bad58.contains("checksum"), "{}", bad58);
        // Every refusal the encoder owes a reason for.
        for (input, expect) in [
            ("op=encode|kind=base58check|data=00", "version"),
            ("op=encode|kind=base58check|data=00|version=256", "one byte"),
            ("op=encode|kind=bech32|witver=17|data=0000", "above 16"),
            ("op=encode|kind=bech32|witver=0|data=00", "length out of range"),
            ("op=encode|kind=bech32|witver=0|data=000102", "20 or 32 bytes"),
            ("op=sideways|kind=hex|data=00", "encode or decode"),
            ("op=decode|kind=rot13|data=00", "base58, base58check"),
        ] {
            let out = dispatch(12, input);
            assert!(out.contains("\"ok\":false") && out.contains(expect),
                "{} gave {}", input, out);
        }
    }

    #[test]
    fn op_sec1_names_the_rule_a_bad_point_breaks() {
        let g = dispatch(13, "key=0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
        assert!(g.contains("\"y\":\"483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8\""), "{}", g);
        assert!(g.contains("\"on_curve\":true") && g.contains("\"parity\":0"), "{}", g);
        // The same point uncompressed, and from x with a parity.
        let u = dispatch(13, "key=0479be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8");
        assert!(u.contains("\"compressed\":\"0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798\""), "{}", u);
        let x = dispatch(13, "x=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798|parity=0");
        assert!(x.contains("\"y\":\"483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8\""), "{}", x);
        let odd = dispatch(13, "x=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798|parity=1");
        assert!(odd.contains("\"parity\":1"), "{}", odd);
        // Each refusal has its own reason, not one shared "bad key".
        let cases: [(&str, &str); 6] = [
            // x = p exactly: a field element it is not.
            ("key=02fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffc2f", "field prime"),
            // x = 7, which has no square root of x^3 + 7 on this curve.
            ("key=020000000000000000000000000000000000000000000000000000000000000007", "no point on the curve"),
            // A y that does not satisfy the equation.
            ("key=0479be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b9", "not on the curve"),
            ("key=0579be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798", "02"),
            ("key=0379be667e", "33 bytes"),
            ("x=79be667e|parity=0", "32"),
        ];
        for (input, expect) in cases {
            let out = dispatch(13, input);
            assert!(out.contains("\"ok\":false"), "{} was accepted: {}", input, out);
            assert!(out.contains(expect), "{} gave {}", input, out);
        }
        // Two refusals must not share a reason where the rules differ.
        let a = dispatch(13, "key=02fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffc2f");
        let b = dispatch(13, "key=020000000000000000000000000000000000000000000000000000000000000007");
        assert_ne!(a, b);
        assert!(dispatch(13, "").contains("\"ok\":false"));
        assert!(dispatch(13, "x=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798|parity=2")
            .contains("\"ok\":false"));
    }

    /// Op 14 through the JSON, including the shape the screen depends on: a
    /// signature that does not verify is `ok:true, valid:false` with a reason,
    /// not an error.
    #[test]
    fn op_schnorr_verifies_and_explains() {
        let pk = "dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659";
        let msg = "243f6a8885a308d313198a2e03707344a4093822299f31d0082efa98ec4e6c89";
        let sig = "6896bd60eeae296db48a229ff71dfe071bde413e6d43f917dc8dcf8c78de33418906d11ac976abccb20b091292bff4ea897efcb639ea871cfa95f6de339e4b0a";
        let good = dispatch(14, &format!("pk={}|msg={}|sig={}", pk, msg, sig));
        assert!(good.contains("\"valid\":true"), "{}", good);
        assert!(!good.contains("reason"), "{}", good);

        // BIP-340 vector 6, whose signature has an odd-y R.
        let bad = dispatch(14, &format!("pk={}|msg={}|sig=fff97bd5755eeea420453a14355235d382f6472f8568a18b2f057a14602975563cc27944640ac607cd107ae10923d9ef7a73c643e166be5ebeafa34b1ac553e2", pk, msg));
        assert!(bad.contains("\"ok\":true") && bad.contains("\"valid\":false"), "{}", bad);
        assert!(bad.contains("has_even_y(R) is false"), "{}", bad);

        // A message given as text hashes as those bytes.
        let text = dispatch(14, "enc=text|msg=hello|pk=dff1d77f2a671c5f36183726db2341be58feae1da2deced843240f7b502ba659|sig=00");
        assert!(text.contains("\"ok\":false"), "{}", text);

        // Wrong lengths are input errors, not invalid signatures: the app
        // should say "that is not a signature", not "that signature is bad".
        for bad in ["", "pk=00|msg=00|sig=00", &format!("pk={}|msg={}|sig=", pk, msg),
                    &format!("pk=00|msg={}|sig={}", msg, sig),
                    &format!("pk={}|msg=0|sig={}", pk, sig)] {
            let out = dispatch(14, bad);
            assert!(out.contains("\"ok\":false"), "{:?} gave {}", bad, out);
        }
        // An empty message is a message: BIP-340 allows it.
        let v15 = dispatch(14, "pk=778caa53b4393ac467774d09497a87224bf9fab6f6e68b23086497324d6fd117|msg=|sig=71535db165ecd9fbbc046e5ffaea61186bb6ad436732fccc25291a55895464cf6069ce26bf03466228f19a3a62db8a649f2d560fac652827d1af0574e427ab63");
        assert!(v15.contains("\"valid\":true"), "{}", v15);
    }

    #[test]
    fn op_taproot_tweaks_the_internal_key() {
        // BIP-341's first scriptPubKey vector, by x-only key and by compressed.
        let x = "d6889cb081036e0faefa3a35157ad71086b123b2b144b649798b494c300a961d";
        let out = dispatch(15, &format!("key={}", x));
        assert!(out.contains("\"tweak\":\"b86e7be8f39bab32a6f2c0443abbc210f0edac0e2c53d501b36b64437d9c6c70\""), "{}", out);
        assert!(out.contains("\"output\":\"53a1f6e454df1aa2776a2814a721372d6258050de330b3c6d10ee8f4e0dda343\""), "{}", out);
        assert!(out.contains("\"parity\":1"), "{}", out);
        assert!(out.contains("bc1p2wsldez5mud2yam29q22wgfh9439spgduvct83k3pm50fcxa5dps59h4z5"), "{}", out);
        assert!(out.contains("\"script\":\"512053a1f6e454df1aa2776a2814a721372d6258050de330b3c6d10ee8f4e0dda343\""), "{}", out);
        // A compressed key with the same x gives the same output key, since
        // only x goes into the tweak.
        let c = dispatch(15, &format!("key=02{}", x));
        assert!(c.contains("\"output\":\"53a1f6e454df1aa2776a2814a721372d6258050de330b3c6d10ee8f4e0dda343\""), "{}", c);
        let c3 = dispatch(15, &format!("key=03{}", x));
        assert!(c3.contains("\"output\":\"53a1f6e454df1aa2776a2814a721372d6258050de330b3c6d10ee8f4e0dda343\""), "{}", c3);
        // The second vector, which has a merkle root.
        let m = dispatch(15, "key=187791b6f712a8ea41c8ecdd0ee77fab3e85263b37e1ec18a3651926b3a6cf27|merkle=5b75adecf53548f3ec6ad7d78383bf84cc57b55a3127c72b9a2481752dd88b21");
        assert!(m.contains("\"output\":\"147c9c57132f6e7ecddba9800bb0c4449251c92a1e60371ee77557b6620f3ea3\""), "{}", m);
        assert!(m.contains("bc1pz37fc4cn9ah8anwm4xqqhvxygjf9rjf2resrw8h8w4tmvcs0863sa2e586"), "{}", m);
        // A merkle root changes the output key, which is the whole point of it.
        assert!(!m.contains("\"output\":\"53a1f6e454df"));
        // Testnet changes the address and nothing else.
        let t = dispatch(15, &format!("key={}|network=testnet", x));
        assert!(t.contains("\"address\":\"tb1p") && t.contains("\"output\":\"53a1f6e454df"), "{}", t);
        for bad in ["", "key=", "key=zz", "key=0279be667e", &format!("key={}|merkle=00", x)] {
            assert!(dispatch(15, bad).contains("\"ok\":false"), "{:?} was accepted", bad);
        }
    }

    #[test]
    fn op_script_classifies_and_refuses_truncation() {
        let cases: [(&str, &str, &str); 6] = [
            ("76a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1888ac", "p2pkh", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
            ("a91474f209f6ea907e2ea48f74fae05782ae8a66525787", "p2sh", "3C"),
            ("0014751e76e8199196d454941c45d1b3a323f1433bd6", "p2wpkh", "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            ("00201863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262", "p2wsh", "bc1q"),
            ("5120a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c", "p2tr", "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"),
            ("6a0b68656c6c6f20776f726c64", "op_return", "null"),
        ];
        for (hexs, kind, addr) in cases {
            let out = dispatch(16, &format!("script={}", hexs));
            assert!(out.contains(&format!("\"type\":\"{}\"", kind)), "{} -> {}", hexs, out);
            assert!(out.contains(addr), "{} -> {}", hexs, out);
        }
        // P2PK is a type without an address: a bare key output is not one.
        let p2pk = dispatch(16, "script=4104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac");
        assert!(p2pk.contains("\"type\":\"p2pk\"") && p2pk.contains("\"address\":null"), "{}", p2pk);
        // A truncated push is a parse error with a reason, never a panic.
        for bad in ["script=76a914", "script=4c", "script=4effffffff", "script=0014dead", "script=zz"] {
            let out = dispatch(16, bad);
            assert!(out.contains("\"ok\":false"), "{} gave {}", bad, out);
        }
        // The asm names opcodes rather than printing bytes.
        let asm = dispatch(16, "script=76a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1888ac");
        assert!(asm.contains("OP_DUP OP_HASH160") && asm.contains("OP_EQUALVERIFY OP_CHECKSIG"), "{}", asm);
    }

    #[test]
    fn op_xpub_scan_is_bounded_and_matches_op_10() {
        let xpub = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
        let out = dispatch(17, &format!("xpub={}|change=0|from=0|count=3", xpub));
        assert!(out.contains("\"ok\":true"), "{}", out);
        assert_eq!(out.matches("\"index\":").count(), 3, "{}", out);
        assert!(out.contains("\"path\":\"0/0\"") && out.contains("\"path\":\"0/2\""), "{}", out);
        // The CSV carries the same rows, with a header, ready to be exported.
        let csv = out.split("\"csv\":\"").nth(1).unwrap().split('"').next().unwrap();
        assert!(csv.starts_with("index,path,pubkey,p2pkh,p2wpkh,p2tr"), "{}", csv);
        assert_eq!(csv.matches("\\n").count(), 4, "header plus three rows: {}", csv);

        // Row n of the scan is child n of the chain, which op 10 derives the
        // long way round: the two must not disagree.
        let ten = dispatch(10, &format!("key={}|path=0|count=3", xpub));
        for i in 0..3 {
            let want = ten.split(&format!("\"index\":{},\"pubkey\":\"", i)).nth(1)
                .unwrap().split('"').next().unwrap();
            assert!(out.contains(want), "index {}: op 17 lacks op 10's key {}", i, want);
        }

        // count is clamped to MAX_SCAN, whatever is asked for.
        let big = dispatch(17, &format!("xpub={}|count=100000", xpub));
        assert_eq!(big.matches("\"index\":").count(), MAX_SCAN as usize, "{}", big);
        // The chain is 0 or 1; anything else is a refusal with a reason.
        assert!(dispatch(17, &format!("xpub={}|change=2", xpub)).contains("\"ok\":false"));
        // Hardened indices need the private key, so the scan stops at the
        // boundary rather than wrapping into one.
        assert!(dispatch(17, &format!("xpub={}|from=2147483648", xpub)).contains("\"ok\":false"));
        let edge = dispatch(17, &format!("xpub={}|from=2147483645|count=100", xpub));
        assert!(edge.contains("\"ok\":true"), "{}", edge);
        assert_eq!(edge.matches("\"index\":").count(), 3, "{}", edge);
        // An xprv is refused here as it is everywhere else.
        let xprv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
        assert!(dispatch(17, &format!("xpub={}", xprv)).contains("\"ok\":false"));
        // `key=` is accepted as well, since ops 9 and 10 take it.
        assert!(dispatch(17, &format!("key={}|count=1", xpub)).contains("\"ok\":true"));
        assert!(dispatch(17, "").contains("\"ok\":false"));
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
            // Multi-byte characters where hex is expected. A reason that
            // quoted the offending pair by slicing the string would land
            // inside one of these and panic.
            "data=a\u{20ac}", "data=\u{20ac}\u{20ac}", "script=\u{4e2d}\u{6587}",
            "key=\u{20ac}0", "x=\u{20ac}0|parity=0", "sig=\u{1f600}",
            "msg=\u{20ac}|pk=\u{20ac}|sig=\u{20ac}", "merkle=\u{20ac}\u{20ac}",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "bc1qqqqqq", "0x", "-",
        ];
        for op in -2..19i32 {
            for input in junk.iter() {
                let out = dispatch(op, input);
                assert!(out.starts_with('{') && out.ends_with('}'),
                    "op {} on {:?} gave {}", op, input, out);
            }
        }
        // Long inputs are refused by length rather than processed.
        for op in 0..19i32 {
            let long = "1".repeat(MAX_INPUT + 1);
            assert!(dispatch(op, &long).contains("the limit is"), "op {}", op);
        }
        // And a long-but-allowed input still comes back.
        let path = (0..200).map(|i| (i % 7).to_string()).collect::<Vec<_>>().join("/");
        let out = dispatch(10, &format!("path={}", path));
        assert!(out.starts_with('{'), "{}", out);
    }

    /// The same question asked of the decoding ops with pseudo-random input
    /// rather than a hand-written list: the fixed list only covers the junk
    /// someone thought of. The seed is fixed, so a failure reproduces.
    #[test]
    fn decoding_ops_answer_whatever_they_are_handed() {
        let mut x: u64 = 0x9e3779b97f4a7c15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let keys = ["data", "key", "x", "parity", "enc", "op", "kind", "hrp", "witver",
                    "version", "msg", "pk", "sig", "merkle", "script", "xpub", "change",
                    "from", "count", "network", ""];
        // Multi-byte characters are in the alphabet on purpose: a decoder that
        // reports an error by slicing the input string panics on them, and
        // nothing above this layer can tell that apart from a real crash.
        let alphabet: Vec<char> = "0123456789abcdefABCDEFxzq+/=-' \u{20ac}\u{00e9}\u{4e2d}\u{1f600}".chars().collect();
        for _ in 0..3000 {
            let fields = (next() % 4) + 1;
            let mut input = String::new();
            for f in 0..fields {
                if f > 0 { input.push('|'); }
                input.push_str(keys[(next() as usize) % keys.len()]);
                input.push('=');
                let len = (next() % 70) as usize;
                for _ in 0..len {
                    input.push(alphabet[(next() as usize) % alphabet.len()]);
                }
            }
            // Ops 11 to 17 only: 4, 5 and 7 create jobs, and a sweep over them
            // would be a memory test rather than a parser test.
            for op in 11..=17i32 {
                let out = dispatch(op, &input);
                assert!(out.starts_with('{') && out.ends_with('}'),
                    "op {} on {:?} gave {}", op, input, out);
                // An answer is either ok or carries a reason; never neither.
                assert!(out.contains("\"ok\":true") || out.contains("\"error\":"),
                    "op {} on {:?} gave {}", op, input, out);
            }
        }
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
