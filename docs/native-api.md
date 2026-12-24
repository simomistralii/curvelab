# The native API

One function crosses the JNI boundary:

```
nativeCall(op: Int, input: String) -> String   // JSON out, always
```

`input` is `key=value` pairs separated by `|` or newlines. Every answer is a
JSON object with `ok`. An answer with `ok: false` carries `error`. Nothing
panics across the boundary: `cl_call` wraps the dispatch in `catch_unwind` and
every op caps its input at `MAX_INPUT` bytes.

Op codes are a contract with the Kotlin side. They are never renumbered and a
key is never removed; new keys may be added.

| Op | Name | Input | Answer |
| --- | --- | --- | --- |
| 0 | inspect | an address | `kind`, `network`, `payload`, `script`, `spend[]`, `notes[]` |
| 1 | selftest | — | `passed`, `total`, `limitations`, `checks[]` |
| 2 | points | — | `points[]`, `p`, `a`, `b`, `order`, `gx`, `gy`, `equation` |
| 3 | trace | `k=` | `k`, `steps[]` |
| 4 | job_new | `kind=`, `bits=`, `k=`, `curve=toy\|k1`, `seed=` | `job`, `order`, `bits`, `expected_ops`, `worst_ops`, `table_entries`, `table_bytes`, `min_bits`, `max_bits`, `equation`. With `curve=k1`: `curve: "secp256k1"`, `curve_bits: 256`, `key`, `target_x`, `target_y` and `order` as hex, and `seed` |
| 5 | job_step | `job=`, `budget=`, `ms=` | an attack job: `done`, `ops`, `table`, `found`, `table_bytes`, `pts[]`; a secp256k1 job answers the same shape with `curve: "secp256k1"`, `found` as hex or null, and `pts` empty, because a 256-bit coordinate is not a point the visualiser can draw. A timing job: `reps_done`, `median_t`, `crossed`, `negative_crossed`, `positive_detected`, `limitNs`, `limitFrac`, `meanNs`, `positive_effect_ns`, `dropped`, `trustworthy`, `last{}`, and on the last step `rows[]` and `csv` |
| 6 | job_cancel | `job=` | `ok` |
| 7 | timing_new | `samples=` per class per repetition, `reps=`, `crop=` | `job`, `samples`, `reps`, `crop`, `threshold`, `extra_fmuls`, `fmul_ns`, `expected_effect_ns` |
| 8 | engine | — | `engine` |
| 9 | xpub_parse | an xpub | `network`, `depth`, `child`, `fingerprint`, `chain`, `pubkey`, `p2pkh`, `p2wpkh`, `p2tr` |
| 10 | xpub_derive | `xpub=`, `path=`, `count=` | `path`, `xpub`, `children[]` |
| 11 | hash | `data=`, `enc=hex\|text` | `sha256`, `sha256d`, `sha512`, `ripemd160`, `hash160`, and `hmac_sha256`/`hmac_sha512` when `key=` is given |
| 12 | codec | `op=encode\|decode`, `kind=`, `data=`, `hrp=`, `witver=`, `version=` | the converted string or payload, plus `checksum` and what was read |
| 13 | sec1 | `key=` a 33 or 65-byte point, or `x=`+`parity=` | `x`, `y`, `compressed`, `uncompressed`, `on_curve`, `parity`, and `error` for a point that is not on the curve |
| 14 | schnorr_verify | `msg=`, `pk=` x-only, `sig=` | `valid`, and `reason` when it is false |
| 15 | taproot | `key=` internal key, `merkle=` optional | `internal`, `tweak`, `output`, `parity`, `address`, `script` |
| 16 | script | `script=` scriptPubKey hex | `asm`, `type`, `pushes[]`, `address` when one is implied |
| 17 | xpub_scan | `xpub=`, `change=`, `from=`, `count=` | `rows[]` of `index`, `path`, `pubkey`, `p2pkh`, `p2wpkh`, `p2tr`, plus `csv` |
| 18 | cost | `kind=`, `bits=` 1 to 256 | `expected_ops`, `worst_ops` (null where no budget exists), `table_entries`, `table_bytes`, `runnable`, `max_runnable_bits`, `secp256k1_expected_ops`, `projection: true` |

## Searching the real curve

`curve=k1` on op 4 starts the same three searches on secp256k1 itself. The curve
is 256 bits whatever `bits` says; `bits` is the width of the interval the key was
drawn from, between 1 and 256. The core draws that key from `seed` so a run can
be repeated, and hands it back in `key`: it is a demonstration key, not a secret,
and the screen shows it from the start rather than suggesting the search knows
something it does not.

A run over a narrow interval ends in seconds, on the real curve, with the real
group arithmetic from `k1`. A run over the whole group starts, steps and never
reports `done`, which is the honest answer: nothing here pretends to have
searched a space it cannot cover. Baby-step giant-step holds its table at 2^18
entries, so above 36 bits it cannot cover the interval either, and says so by
never finishing rather than by refusing.

## The cost quote, in words

Op 4 refuses a size above `MAX_BITS`, because a curve's order has to fit in a
u64 and cross the boundary as a JSON number. Op 18 answers a different
question, and answers it at any size: not "what will this run do" but "what
would it take". It is the same formulas over `n = 2^bits` in f64, so the quote
is continuous across the ceiling, and `projection: true` says in the answer
itself that nothing was measured. The BSGS table cap applies above the ceiling
too, so the quote is `m + n/(2m)` with `m` held at the cap rather than an
honest-looking `sqrt(n)` that this engine would never achieve.

## The timing job, in words

A timing job measures four classes at once, one sample of each per step, so
frequency scaling and scheduler noise land on all four alike. A is one fixed
scalar through `k1::scalar_mul`; B is a varying scalar, and A against B is the
question. C repeats A's work exactly, so A against C is a negative control: a
`|t|` above the threshold there means the measurement is not to be trusted.
D is A's work plus a known number of field multiplications whose cost was
measured first, so A against D is a positive control: a difference that is
really there, of a size known in advance.

Each pair is cropped at a percentile of its own pooled samples, the same
threshold on both sides, before the Welch t is taken. The whole thing is
repeated, and a finding is `crossed` out of `reps` rather than one number.
`trustworthy` is true only when the negative control never crossed and the
positive control was found in more than half the repetitions.

## Rules every op keeps

- An input over `MAX_INPUT` (4096) bytes is refused before any work.
- A count or budget is clamped, never trusted: see `MAX_CHILDREN`, `MAX_BUDGET`,
  `MAX_SLICE_MS`, `MAX_SCAN`.
- Hex in, hex out, lower case, with no `0x` prefix.
- An op that decodes something refuses adversarial input with a reason rather
  than a panic, and the reason is what the specification calls it.
