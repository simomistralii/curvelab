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
| 4 | job_new | `kind=`, `bits=`, `k=` | `job`, `order`, `bits`, `expected_ops`, `worst_ops`, `table_entries`, `table_bytes`, `min_bits`, `max_bits`, `equation` |
| 5 | job_step | `job=`, `budget=`, `ms=` | `done`, `ops`, `table`, `found`, `table_bytes`, `pts[]` |
| 6 | job_cancel | `job=` | `ok` |
| 7 | timing_new | `samples=` | `job` |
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

## Rules every op keeps

- An input over `MAX_INPUT` (4096) bytes is refused before any work.
- A count or budget is clamped, never trusted: see `MAX_CHILDREN`, `MAX_BUDGET`,
  `MAX_SLICE_MS`, `MAX_SCAN`.
- Hex in, hex out, lower case, with no `0x` prefix.
- An op that decodes something refuses adversarial input with a reason rather
  than a panic, and the reason is what the specification calls it.
