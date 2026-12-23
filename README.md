# Curve Lab

An Android app that puts elliptic-curve work in your hand: decode a Bitcoin
address, watch a scalar multiplication happen one doubling at a time, run the
classical attacks on curves small enough to finish, check the implementation
against published vectors, and measure timing on the device you are holding.

Everything is computed on the phone. There is no account, no analytics and no
crash reporting.

## What is in it

| Screen | What it does |
| --- | --- |
| Inspector | Decodes Base58Check and Bech32/Bech32m addresses into type, network, payload, scriptPubKey and what can spend them |
| Curve | Draws y² = x³ + 2x + 3 mod 97 and steps through every doubling and addition of k·G, showing the intermediate points |
| Attacks | Brute force, baby-step giant-step and Pollard's kangaroo on 12 to 20 bit curves, stepped so the work is visible, with measured operations next to the theory |
| Watchlist | A local list of addresses: add, rename, delete, inspect as a set, export and import as a plain file |
| Selftest | The published vectors the implementation is judged by, each with expected, actual and source |
| Timing | Fixed versus varying scalar on secp256k1, Welch t, and a detection limit rather than a pass mark |

## What it cannot do

**It cannot break a real key.** A 256-bit curve needs about 2^128 group
operations. The attacks here finish because the curves are 12 to 20 bits; the
screen says so where you would try.

**It is not constant-time.** The scalar multiplication branches on the scalar
and indexes a table. That is fine for a lab and wrong for production
cryptography. The timing screen measures exactly this leak, which is the point:
it is the method working, not a bug.

**It does not know what is behind a P2SH or P2WSH address.** An address commits
to a hash. What spends it is only known to whoever holds the script.

**It cannot recover funds, sign for you, or touch a wallet.** There is no key
import, no signing UI and no network wallet.

## The optional network call

One feature can use the network: balance and history lookups for the watchlist,
through a public Esplora endpoint. It is off by default, it names the server it
uses, and it says that the server is third-party and rate-limited. When it is
on, the addresses you watch are sent to that server. Nothing else in the app
makes a network request.

Balance checks go through WorkManager, so they run at the system's discretion:
roughly every 15 minutes at best, later when the device is idle or low on
battery. The list is not a live feed and does not claim to be.

## Build

```sh
./toolchain-setup.sh     # JDK 17, Android SDK 34, NDK r27c, Rust — no root needed
./build-native.sh        # Rust core for arm64 + the JNI shim
gradle assembleDebug     # or assembleRelease with keystore.properties present
```

The native core is `native/` (Rust, no dependencies). The UI is `app/`
(Kotlin, Compose, Material 3). The JNI boundary is one function in
`native/jni/jni_shim.c`; everything else crosses as a string.

The compiled `libcurvelab.so` is not committed. It is built by `build-native.sh`
into `app/src/main/jniLibs/`, so a checkout always builds the library from the
source next to it instead of running a binary of unknown age.

## Tests

```sh
cd native && cargo test
```

17 tests, which include the full vector suite the Selftest screen shows.

## Licence

MIT, and the full text is in [LICENSE](LICENSE). Copyright (c) 2026 Simo Ka.
