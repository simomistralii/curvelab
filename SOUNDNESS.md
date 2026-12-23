# Soundness

Each claim the app makes, what it assumes, and what you still have to trust.
Written in the shape Anthropic's crypto-notes use for the same reason: a claim
without its assumptions is a claim you cannot check.

## 1. secp256k1 field and point arithmetic are correct

**Claim.** Scalar multiplication on secp256k1 returns the point defined by
SEC 2, for any scalar.

**Assumes.** `p = 2^256 - 2^32 - 977` and the group order `n` are the standard
values; the reduction identity `2^256 ≡ 2^32 + 977 (mod p)` is used as written.

**Trusted base.** The published multiples `1·G`, `2·G`, `3·G`; `(n-1)·G == -G`;
`n·G` is the identity. All four are checked on device and shown on the Selftest
screen.

**Not covered.** No test proves the absence of a wrong result for scalars the
vectors do not touch. The windowed multiplication is checked by agreement with
the identities above, not by a second independent implementation.

## 2. Signatures verify and are canonical

**Claim.** `sign` produces a signature that `verify` accepts for the same key
and message, with `s ≤ n/2` as BIP-62 requires.

**Assumes.** The RFC-6979 construction with HMAC-SHA256 and `qlen = 256` is
implemented as specified; the message hash is already the digest.

**Trusted base.** Sign-then-verify round-trip, low-S bound, and determinism: the
same key and message produce an identical signature twice.

**Not covered.** There is no vector from another implementation in this repo
that a signature is compared against, so a shared misreading of RFC-6979 would
not be caught here. This is the weakest claim in the list and is labelled that
way on the Selftest screen.

## 3. BIP-32 derivation matches the specification

**Claim.** Master key and child derivation produce the standard extended keys.

**Trusted base.** BIP-32 test vector 1: the master `xprv` and
`m/0'/1/2'/2/1000000000` are compared against the strings published in the BIP.

**Assumes.** HMAC-SHA512 and the serialisation layout are correct, which the
matching strings establish end to end, since a wrong byte anywhere changes the
Base58Check string.

## 4. Address encoding and decoding are correct

**Claim.** Bech32, Bech32m and Base58Check are implemented per their
specifications, and an address maps to the right scriptPubKey.

**Trusted base.** BIP-173 valid and invalid vectors; the BIP-350 rule that a
version 1 witness program must use Bech32m (checked against the BIP-173 v1
example, which must now be rejected); the genesis coinbase address for
Base58Check; `hash160(compressed G) = 751e76...` and the resulting
`bc1qw508d6...` and `1BgGZ9tc...` addresses, which tie the hash and the encoder
to published values.

## 5. The timing test reports a detection limit, not a verdict

**Claim.** The measured Welch t and the detection limit describe what this run
could have seen.

**Assumes.** Two classes of the same operation differ only in the scalar; the
noise is roughly stationary over the run.

**Trusted base.** The dudect protocol as described in Anthropic's crypto-notes:
interleaved classes, per-class statistics, |t| > 4.5 as the usual threshold, and
the limit computed as `4.5 · σ · sqrt(2/n)` from the observed noise and sample
count.

**Not covered.** No CPU pinning and no frequency-scaling control on a phone, so
scheduler noise and thermal drift are inside the measurement. A large detection
limit means the run proved nothing; a small one with a large |t| means a
difference was measured, not that the code is unsafe in general. The
implementation under test branches on the scalar, so a difference is expected.

## 6. The attacks find the key they claim to find

**Claim.** Brute force, baby-step giant-step and kangaroo return the discrete
logarithm on the toy curves.

**Assumes.** The toy curve orders, computed once by point counting, are correct;
the curves are small enough for each attack to terminate.

**Trusted base.** Every recovered key is verified by recomputing `k·P` and
comparing it to the target before it is reported. A wrong answer is reported as
a failure, never as an answer.

**Not covered.** These attacks say nothing about 256-bit curves. The measured
operation counts are for the toy curves only.

## 7. Nothing leaves the device

**Claim.** Every screen works with the network off, except the opt-in balance
lookup.

**Assumes.** Android's own network stack is the only egress path.

**Trusted base.** The manifest declares `INTERNET` for the optional lookup only;
the single call site is `BalanceWorker`, which returns immediately when the
lookup is disabled; no other code opens a socket.

**Not covered.** This is a claim about this code, not about the device: a
compromised OS can observe anything the app does.

## 8. Not for real keys

This implementation is not constant-time and has not been audited. Do not use it
to hold, sign with or derive keys that secure money.
