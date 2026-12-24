<p align="center">
  <img src="docs/banner.svg" alt="Curve Lab: secp256k1, addresses, discrete logs and timing, on the phone in your hand" width="880">
</p>

<p align="center">
  <a href="https://github.com/simomistralii/curvelab/actions/workflows/build.yml"><img alt="build" src="https://github.com/simomistralii/curvelab/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Android 8 and up" src="https://img.shields.io/badge/Android-8%2B-3DE0C0">
  <img alt="arm64, arm32, x86_64" src="https://img.shields.io/badge/ABIs-arm64%20%C2%B7%20arm32%20%C2%B7%20x86__64-9B8CFF">
  <img alt="84 core tests" src="https://img.shields.io/badge/core%20tests-84-3DE0C0">
  <img alt="MIT" src="https://img.shields.io/badge/licence-MIT-9FB0C3">
</p>

# Curve Lab

An Android app that puts elliptic-curve work in your hand: decode a Bitcoin
address, watch a scalar multiplication happen one doubling at a time, run the
classical attacks on curves small enough to finish, check the implementation
against published vectors, and measure timing on the device you are holding.

It is a research and verification lab. It measures, it verifies, and it says
what it cannot see. It breaks nothing and it calls nothing safe.

Everything is computed on the phone. There is no account, no analytics and no
crash reporting. One feature can use the network, it is off until you turn it
on, and it names the server it would use.

## What is in it

| Screen | What it does |
| --- | --- |
| Inspector | Decodes Base58Check, Bech32 and Bech32m addresses into type, network, payload, scriptPubKey and what can spend them. Pastes or scans. |
| Scan | Reads a QR code with an embedded decoder, no Play Services, and keeps reading: point it at another code and the answer changes. |
| Curve | Draws y² = x³ + 7 mod 97, a curve of prime order 79, and steps through every doubling and addition of k·G with the intermediate points. |
| Attacks | Brute force, baby-step giant-step and Pollard's kangaroo, stepped so the work is visible, with the engine's own cost estimate beside what it measured. Keeps running with the screen closed. Pick the curve: a small one, or secp256k1 itself, where the walk is the real 256-bit group arithmetic and the slider sets how wide an interval the key was drawn from. |
| Race | The same instance solved three ways, timed the same way, which declines to rank two runs within 5% of each other. |
| The wall | Your measured operation count and 2^128 on one log axis. |
| Watchlist | A local list of addresses: add, rename, delete, inspect as a set, export and import. An optional balance lookup, off by default, through an Esplora server you choose. |
| BIP-32 | Parses an xpub and derives children, with the P2PKH, P2WPKH and BIP-86 taproot address of each. |
| Selftest | The published vectors the implementation is judged by, each with expected, actual and source, and the gaps named as gaps. |
| Timing | Fixed versus varying scalar on secp256k1, with a negative control that must show nothing and a positive control of known size that must show something, cropped at a percentile and repeated. A detection limit rather than a pass mark, and a run that says when it is not worth reading. |
| Measurements | What this phone actually did: operation rates per effort level, kept and exportable. |
| History | Every run, with a shareable proof card that carries its own caveat, exported as JSON or as CSV. |
| Hashes | SHA-256, SHA-256d, SHA-512, RIPEMD-160 and HASH160 over text or hex, with HMAC-SHA256 and HMAC-SHA512 when you give a key. |
| Codecs | Base58, Base58Check, Bech32 and Bech32m in both directions, with the checksum shown and a refusal in the words BIP-173 and BIP-350 use. |
| Public keys | A SEC1 point decompressed, checked against y² = x³ + 7, and shown both compressed and uncompressed. |
| Schnorr | BIP-340 verification against the 19 published vectors' own rules, with the reason a well-formed signature fails. Verification only. |
| Taproot | Internal key, tweak, output key, address and scriptPubKey: the three steps BIP-341 puts between a key and a bc1p address. |
| Script decoder | A scriptPubKey read out as its type, opcodes and implied address. It reads a script and never runs one. |
| Address scan | Up to 100 addresses from one xpub, receive or change chain, three address kinds each, saved as CSV. Watch-only; an xprv is refused. |

Three languages, English, French and Arabic, with the interface in
right-to-left when Arabic is chosen. Addresses and hex stay left-to-right.

## What it cannot do

**It cannot break a real key.** A key drawn from the whole 256-bit group needs
about 2^128 group operations to find. Every search here runs; what decides
whether it ever ends is how large a space it has to cover, and the Attacks
screen prints that gap in the same units it just measured.

**The searches run on secp256k1 itself, at every size.** Choose it on the
Attacks screen and brute force, baby-step giant-step and the kangaroo walk the
same 256-bit group that holds real keys, using the arithmetic in `k1` that the
inspector, BIP-32, taproot and Schnorr use. The slider then sets how wide an
interval the key was drawn from: a key from a narrow interval is found on that
curve in seconds, and a key from the whole group is not found at all. That is
the honest shape of the thing. What protects a key is that nobody can guess
where it is, not the size of the curve it sits on.

**The toy curves stop at 63 bits, and only they do.** Their order has to fit in
a 64-bit integer, which is what makes them small enough to teach with: the
search covers the whole group and ends. The engine refuses a larger toy curve
with an error naming its range rather than handing back a smaller one.

**Nothing claims to have measured a size it did not run.** Past the size a
search can finish, the screen quotes rather than pretends: it shows the
operations the same formula gives for that size and divides them by the rate
your phone actually reached. Dividing a number by a speed is arithmetic, not a
measurement, and the screen says so where it shows it. Each extra bit doubles
brute force and multiplies the square-root methods by about 1.41. On a
phone-class core at roughly a million group operations a second, 48 bits is
seconds, 54 bits is minutes, 63 bits is an hour or two, and 128 bits is longer
than the age of the universe.

**It is not constant-time where the Timing screen points.** `k1::scalar_mul`
branches on the scalar and indexes a table. That is deliberate: the Timing screen
measures exactly that leak. Anything that handles a secret scalar, which means
signing and private BIP-32 derivation, goes through `k1::scalar_mul_ct` instead,
which processes every window and selects from the table with a mask.

**The Timing screen still is not the full dudect protocol.** It replicates a
finding across repetitions, runs a negative and a positive control beside the
question, and measures the size of difference it can find by inserting one of
known size. What it still does not do: its standard error comes from the classes'
own variance rather than from a bootstrap of the samples, it subtracts no local
median and relies on interleaving the four classes to share the drift, and it
cannot pin a core or hold the clock speed, which no ordinary Android app can ask
for. The screen says so, and `SOUNDNESS.md` records what follows from that.

**It does not know what is behind a P2SH or P2WSH address.** An address commits
to a hash. What spends it is known only to whoever holds the script.

**It cannot recover funds, sign for you, or touch a wallet.** There is no key
import, no signing interface and no network wallet.

## The optional network call

One feature can use the network: balance and history lookups for the watchlist,
through an Esplora endpoint. It is off by default, it names the server it uses,
and when it is on, the addresses you watch are sent to that server.

The server is yours to choose, and your own node works: a public endpoint is
only the default. A node on a home network usually has no certificate, so there
is a second switch for plain http, off until you turn it on, and the lookup
refuses an http server while it is off rather than failing silently.

Balance checks go through WorkManager, so they run at the system's discretion:
roughly every 15 minutes at best, later when the device is idle or low on
battery. The list is not a live feed and does not claim to be.

Nothing else in the app makes a network request.

## Build

```sh
./toolchain-setup.sh     # JDK 17, Android SDK 34, NDK r27c, Rust - no root needed
./build-native.sh        # the Rust core and the JNI shim, for all three ABIs
./gradlew assembleDebug  # or assembleRelease with keystore.properties present
```

The native core is `native/` (Rust, no dependencies). The UI is `app/` (Kotlin,
Compose, Material 3). The JNI boundary is one function in
`native/jni/jni_shim.c`; everything else crosses as a string.

`build-native.sh` builds arm64-v8a, armeabi-v7a and x86_64, links each library
for a 16 KB page, and fails the build if one comes out aligned for 4 KB, because
a 16 KB-page device refuses such a library and the app would fall back to
"native core not available" with nothing to explain it.

The compiled `libcurvelab.so` is not committed. A checkout always builds the
library from the source next to it instead of running a binary of unknown age.

## Tests

```sh
cd native && cargo test        # 112 tests, the full vector suite the Selftest screen shows
./gradlew :app:testDebugUnitTest   # renders every screen into screenshots/
```

The core suite includes BIP-32 vectors 1, 2 and 3, BIP-86's taproot addresses,
the BIP-173 and BIP-350 valid and invalid lists with their stated reasons,
Bitcoin Core's base58 pairs, FIPS 180-4 and RFC 4231 digests, SEC 2 multiples of
G, and malformed signatures, DER encodings and addresses that must be refused.
Tests that compare this code against itself rather than against a published
value say so in their name.

## Licence

MIT. See [LICENSE](LICENSE).
