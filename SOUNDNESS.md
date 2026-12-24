# Soundness

Each claim the app makes, what it assumes, and what you still have to trust.
Written in the shape Anthropic's crypto-notes use for the same reason: a claim
without its assumptions is a claim you cannot check.

## 1. secp256k1 field and point arithmetic are correct

**Claim.** Scalar multiplication on secp256k1 returns the point defined by
SEC 2, for any scalar.

**Assumes.** `p = 2^256 - 2^32 - 977` and the group order `n` are the standard
values; the reduction identity `2^256 ≡ 2^32 + 977 (mod p)` is used as written.
Mod-n reduction folds on `2^256 ≡ 2^256 - n` and the field inversion follows the
addition chain for `p - 2`, both of which replaced a long division and a square
of every bit; each is cross-checked against the slow form it replaced, on
random inputs and at the extremes.

**Trusted base.** The published multiples `1·G`, `2·G`, `3·G`; `(n-1)·G == -G`;
`n·G` is the identity. All four are checked on device and shown on the Selftest
screen.

**Not covered.** No test proves the absence of a wrong result for scalars the
vectors do not touch. The windowed multiplication is checked by agreement with
the identities above and with the constant-time path, not by a second
independent implementation.

**The exceptional branches are structurally unreachable, not improbable.** An
earlier version of this file called them a 2^-256 event. That is the wrong kind
of statement. With one base point of prime order `n`, an addition combines
`[u]P` and `[v]P` and fails only if `u` and `v` collide modulo `n`: zero, equal,
or opposite. With unsigned 4-bit windows the accumulator entering each addition
is `16·(partial sum)` and the digit is in `1..15`, so as integers they cannot be
equal, and they can be opposite modulo `n` only if the whole scalar is `n`,
which `scalar_mul` already excludes. So for a bad window layout an exceptional
scalar is a single value an adversary could write down, and for this one there
is none. Anthropic's crypto-notes, note 000002, chapter 6, state the general
rule and prove it for signed-odd recodings; the argument above is this layout's,
not the note's.

## 2. Signatures verify and are canonical

**Claim.** `sign` produces a signature that `verify` accepts for the same key
and message, with `s ≤ n/2` as BIP-62 requires. `verify` refuses a signature
whose `r` or `s` is zero or at least `n`, and a public key that is the point at
infinity or not on the curve.

**Assumes.** The RFC-6979 construction with HMAC-SHA256 and `qlen = 256` is
implemented as specified; the message hash is already the digest.

**Trusted base.** Sign-then-verify round-trip, low-S bound, determinism, the
strict DER parser against malformed encodings, and malformed `(r, s)` pairs that
must be refused.

**Not covered, stated precisely.** There is no deterministic-nonce secp256k1
vector in the RFCs, so a shared misreading of RFC 6979 would not be caught here.
Two further things follow and the app now says both. First, this is narrower
than "no secp256k1 vector": vectors for encoding, decoding, key validation and
ECDSA *verification* on secp256k1 do exist elsewhere, and adding them is the open
work. Second, `sign` normalises to low-S, which RFC 6979 does not prescribe and
SEC 1 leaves open — its clause names no canonical choice between `s` and `-s` —
so for about half of all key and message pairs this output is the negation of
the RFC's. Closing the gap needs both a published vector and a way to read the
pre-normalisation `s`. This remains the weakest claim in the list and the
Selftest screen labels it as a limitation rather than a pass.

**Checked and deliberately followed.** Where FIPS 186-5 and RFC 6979 diverge in
the deterministic form, this follows RFC 6979: a `k` that yields `r = 0` or
`s = 0` is replaced, as the RFC's erratum 3812 requires, rather than failing.

## 3. BIP-32 derivation matches the specification

**Claim.** Master key and child derivation produce the standard extended keys.

**Trusted base.** BIP-32 test vectors 1, 2 and 3, compared against the strings
published in the BIP, including vector 3's leading-zero master key.

**Assumes.** HMAC-SHA512 and the serialisation layout are correct, which the
matching strings establish end to end, since a wrong byte anywhere changes the
Base58Check string. The seed length is checked against the BIP's 128 to 512
bits, depth stops at 255 instead of wrapping to zero, and an index whose child
key is zero or at least `n` is reported as an index to skip.

## 4. Address encoding and decoding are correct

**Claim.** Bech32, Bech32m and Base58Check are implemented per their
specifications, an address maps to the right scriptPubKey, and a taproot address
is the BIP-86 output key.

**Trusted base.** BIP-173 valid and invalid vectors, including the
human-readable part's own length and character rules; the BIP-350 rule that a
version 1 witness program must use Bech32m; Bitcoin Core's base58 pairs;
`hash160(compressed G) = 751e76...` with the resulting `bc1qw508d6...` and
`1BgGZ9tc...`; and all three BIP-86 taproot addresses.

**Fixed, and worth saying plainly.** Up to 0.2.0 the taproot address was the
internal key used directly as the witness program. BIP-86 requires
`Q = lift_x(x(P)) + int(tagged_hash("TapTweak", x(P)))·G`. Every `bc1p...` the
app showed was therefore an address no wallet derives from that key and that
nothing can spend by the key path. A saved history from 0.2.0 will not match.

## 5. The timing screen reports a detection limit, not a verdict, and now carries its own controls

**Claim.** A timing run says how large a difference it could have seen, how many
of its repetitions saw one, and whether the measurement itself was working while
it did.

**Assumes.** Classes A and B of the same operation differ only in the scalar;
the device's noise is shared by all four classes because their samples are
interleaved.

**Trusted base.** Welch's t over two classes, with means and sample variances by
Welford, `|t| >= 4.5` as the threshold, and the detection limit as
`4.5 * sqrt(var_a/n_a + var_b/n_b)`, which is `4.5 * sigma * sqrt(2/n)` for equal
counts. Four classes are measured, one sample of each per step:

| Class | Work | What it is for |
| --- | --- | --- |
| A | `scalar_mul` of a fixed scalar | the baseline |
| B | `scalar_mul` of a varying scalar | A against B is the question |
| C | `scalar_mul` of the same fixed scalar as A | negative control: A against C must show nothing |
| D | A's work plus a measured number of field multiplications | positive control: A against D must show something |

Each pair is cropped at a percentile of its own pooled samples, the same
threshold applied to both sides, so a scheduler stall that lands in one class
cannot pass for a difference between them. Cropping each class at its own
percentile would move the two cuts apart exactly when the classes differ, which
is the case the test exists for. The whole run is repeated, and a finding is
`crossed` out of `reps`.

**Three corrections, and a protocol that now has controls.** The limit was
`4.5 * sigma / sqrt(n)`, a factor of `sqrt(2)` too small, so the screen claimed
it could see differences about 41% finer than it could. The variance was the
population form, computed as `E[x^2] - E[x]^2`, which both understates the spread
and loses most of it to float cancellation at nanosecond magnitudes; it is now
the sample variance by Welford, with a test that shows the old form failing on
such data. And the run reported one number from one measurement with no control
of any kind: of the four departures from the dudect protocol this file used to
list, three are closed. A finding is replicated across repetitions. Two control
comparisons run beside the question, so a null result can be told apart from a
measurement that was not working. The detectable effect is no longer only
computed: a difference of known size, measured on this device before the run
starts, is inserted into class D, and the run reports whether it found it.
`trustworthy` is true only when the negative control never crossed and the
positive control was found in more than half the repetitions.

**Not covered.** The standard error is still taken from the classes' own
variance rather than from a bootstrap of the samples, so it is parametric where
crypto-notes' tool takes its errors from the data. No local median is subtracted;
slow drift is handled by interleaving the four classes instead, so drift moves
them together, and the negative control is what would show it if that failed.
There is no CPU pinning and no control of frequency scaling, neither of which an
ordinary Android app can ask for. Crossing the threshold means a difference was
measured, not that the code is unsafe; staying below it means the run could not
see a difference that large, not that there is none. The implementation under
test branches on the scalar, so a difference is expected.

**What the test could not have seen anyway.** `scalar_mul_ct` scans all sixteen
table entries with a masked select to avoid a secret-indexed memory access. A
table that stays in the first-level cache usually passes a timing test whether
or not it is indexed by a secret, so that defence is not what this screen
measures.

## 6. Verification may be variable time

**Claim.** `verify` handles public data only, so it is allowed to branch, read
tables by address and run in variable time, and it does.

**Assumes.** The signature and public key are public. Nothing secret is passed
to `verify`.

**Trusted base.** Note 000002, chapter 8: "Because verification handles only
public data, it may branch, read tables by address and run in variable time."
This was already true of the code and is now stated rather than left to look
like an oversight.

## 7. The attacks find the key they claim to find

**Claim.** Brute force, baby-step giant-step and kangaroo return the discrete
logarithm on the toy curves, for every size from 8 to 63 bits, and on
secp256k1 itself for a key drawn from a narrow interval.

**Assumes.** The curve table is correct. Each of the 56 rows was generated and
then verified independently: `p` prime and `≡ 3 (mod 4)`, the curve
non-singular, `G` on it, the order `n` prime, `n·G` the identity, `n` inside the
Hasse interval, and `n`'s bit length exactly the stated size. A test re-checks
every row from the committed source on each run.

**Trusted base.** Every recovered key is verified by recomputing `k·P` and
comparing it to the target before it is reported. A wrong answer is reported as
a failure, never as an answer.

**Bounded on purpose.** The kangaroo stores distinguished points only, with the
spacing derived from the expected run length, so its tables stay near a few
thousand entries at any size instead of growing with every hop; BSGS caps its
table at 2^20 entries and lengthens its giant phase instead, which keeps the
same algorithm and the same answer at bounded memory. Both report the memory
they are using. The ceiling is 63 bits rather than 64 because the order crosses
the JNI boundary as a JSON number and is read as a signed 64-bit Java long.

**Not covered.** These attacks say nothing about 256-bit curves. The measured
operation counts are for the toy curves only. The kangaroo is randomised, so a
single run can land well either side of its expectation; the cost figures the
screens show are the engine's expectation and worst case, beside what was
actually counted.

## 8. Nothing leaves the device

**Claim.** Every screen works with the network off, except the opt-in balance
lookup.

**Assumes.** Android's own network stack is the only egress path.

**Trusted base.** The manifest declares `INTERNET` for the optional lookup only;
the single call site is `BalanceWorker`, which returns immediately when the
lookup is disabled; no other code opens a socket. The camera is used by the Scan
screen, which decodes in process with an embedded decoder and keeps nothing.

**One change to read carefully.** The app now permits cleartext at the platform
level, because a node on a home network is reachable over http and the setting
to point the lookup at your own node was otherwise decoration. Permission is not
policy: `BalanceWorker` refuses an `http://` server unless the owner has turned
on "allow http to my own node", and the Watchlist screen says what that means
before it is on. Redirects are not followed, so a server cannot move a request
elsewhere.

**Not covered.** This is a claim about this code, not about the device: a
compromised OS can observe anything the app does.

## 9. Not for real keys

This implementation is not constant-time throughout and has not been audited. Do
not use it to hold, sign with or derive keys that secure money.
