# Published test vectors

Two files, copied byte for byte from the places named below. The selftest reads
them with `include_str!`, so the copies in this directory are what the app
checks itself against: if a vector here disagrees with the core, the core is
wrong.

| File | Upstream | Terms |
| --- | --- | --- |
| `bip340.csv` | `notes/000011-bitcoin-upgrade/scripts/bips/bip340.csv` in [anthropics/crypto-notes](https://github.com/anthropics/crypto-notes), which records it as a copy of [BIP-340's own `test-vectors.csv`](https://github.com/bitcoin/bips/blob/master/bip-0340/test-vectors.csv) | BIP-340's own terms (BIP 340 is published under the BSD-2-Clause licence) |
| `sec1-long.vec` | `notes/000014-standards/vectors/Sec1/sample/long.vec` in the same repository | see below |

crypto-notes is dual MIT / CC0 (`LICENSE-MIT`, `LICENSE-CC0` there), and it
records that third-party vectors keep the terms of wherever they came from.
For the SEC 1 corpus its own `vectors/Sec1/README.md` names the sources:
NIST's ACVP-Server and CAVP files, `cryptography_vectors` (Apache-2.0 OR
BSD-3-Clause), Wycheproof (Apache-2.0), BoringSSL (Apache-2.0) and Botan
(BSD-2-Clause), plus values computed with OpenSSL, Bouncy Castle and PARI. The
`sample/long.vec` file is a sample drawn from that corpus. The `verify-*`
lines this app uses are signature-verification cases composed by that
repository's own vector harness rather than taken from one named upstream
file, so they carry crypto-notes' own terms; which generator wrote which line
is not recorded in the file.

## What the app reads

`selftest.rs` uses:

- every row of `bip340.csv` (BIP-340 Schnorr: verification, and signing where
  the row carries a secret key);
- the `verify-secp256k1`, `verify-der-secp256k1` and `verify-key-secp256k1`
  lines of `sec1-long.vec`. The rest of that file is other curves and other
  schemes (ECDH, X9.63 KDF, ASN.1), which this app does not implement; the
  whole file is kept rather than a filtered extract so the copy stays
  comparable with upstream.

The line format of `sec1-long.vec` is not documented in the file itself. It
was read off the harness that writes it (`lean/Run/Sec1.lean` and
`vectors/Sec1/outside/openssl.py` in crypto-notes):

```
verify-<curve>      <hash> <x> <y> <message> <r> <s>   => 0|1
verify-der-<curve>  <hash> <x> <y> <message> <der-sig> => 0|1
verify-key-<curve>  <hash> <x> <y> <message> <r> <s>   => 0|1
```

`<hash>` is an index into that harness's list of hash functions
(0 SHA-1, 1 SHA-224, 2 SHA-256, 3 SHA-384, 4 SHA-512, 5 SHA-512/224,
6 SHA-512/256, 7..10 SHA3-224..512, 11 SHAKE128, 12 SHAKE256, 13 a toy hash).
A value beginning `x` is hex; a bare value is a decimal integer. `verify-key`
differs from `verify` in that the key is validated first (SEC 1 3.2.3.1,
partial validation), so a key outside the field or off the curve is refused
before the signature is looked at.
