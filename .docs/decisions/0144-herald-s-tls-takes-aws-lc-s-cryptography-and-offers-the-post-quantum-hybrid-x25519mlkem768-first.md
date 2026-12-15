# ADR-0144: herald's TLS takes AWS-LC's cryptography and offers the post-quantum hybrid X25519MLKEM768 first

**Status:** Accepted
**Date:** 2026-12-10

## Context

Every TLS connection the native binary makes goes through rustls:
`herald-native`'s HTTP client (`reqwest`), its SMTP streams
(`tokio-rustls`) and its PostgreSQL store (`tokio-postgres-rustls`), each
with a `ClientConfig` built from a `CryptoProvider` herald names itself
([ADR-0001](0001-a-sans-io-core-behind-ports.md)), and Lunarlight's
reqwest egress, which reaches the hosts herald reaches on others' behalf,
and its tokio egress, which opens herald's WebSockets, each with one
`lunarlight-native` builds from AWS-LC's provider
([ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md)). `herald-live`'s client,
which reads each live check's outcome back, builds one the same way.

rustls 0.23.48 deprecates `rustls::crypto::ring::default_provider`, saying
the ring provider has "no support for post-quantum algorithms": ring offers
no ML-KEM. Its own default provider, `rustls::crypto::aws_lc_rs`, offers
X25519MLKEM768, secp384r1, X25519 and secp256r1, in that order.
X25519MLKEM768 is a hybrid of X25519 and ML-KEM-768 (FIPS 203): a session
recorded today stays secret while either of the two holds, against a
quantum computer able to break X25519 later.

The native binary already compiles AWS-LC: `herald-crypto`'s `keygen`
feature makes RSA keys through `aws-lc-rs` with its `aws-lc-sys` and
`prebuilt-nasm` features alone
([ADR-0102](0102-herald-activitypub-keygen-writes-a-new-rsa-key-to-a-file-its-owner-alone-reads.md)).
rustls' `aws_lc_rs` feature turns on those same two features, and
`rustls-webpki`'s `aws-lc-rs` feature does too. `aws-lc-sys` 0.47 builds
each of the six release targets with its `cc` builder and the bindings it
ships, so no target needs CMake or bindgen:

| Target | What `aws-lc-sys` builds with |
|--------|-------------------------------|
| `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | the C compiler `musl-tools` installs |
| `x86_64-apple-darwin`, `aarch64-apple-darwin` | Xcode's clang |
| `x86_64-pc-windows-msvc` | MSVC, and NASM where installed; where not, the NASM objects `prebuilt-nasm` ships |
| `aarch64-pc-windows-msvc` | clang-cl, which `aws-lc-sys` requires there |

The release rehearsal built all six with `aws-lc-sys` 0.47.0 (run
48636747783), as the v0.2.1 release did (run 48319276795).

## Decision

1. **AWS-LC is TLS's cryptography.** rustls takes its `aws_lc_rs`
   feature, with `std` and `tls12`, and not its `ring` feature.
   `herald-native` builds every TLS client config of its own from one
   function, `http::provider()`, which is
   `rustls::crypto::aws_lc_rs::default_provider()`; `herald-live` takes
   the same provider, and so does `lunarlight-native`'s `client`, which
   builds the TLS of Lunarlight's native adapters.
2. **The post-quantum hybrid is offered first.** herald takes the
   provider's key-exchange groups as rustls orders them, X25519MLKEM768
   first, and keeps the classical groups after it for a server that offers
   no ML-KEM. A test holds that X25519MLKEM768 leads the groups of the
   config herald builds, and a TLS handshake with a local server on the
   same provider agrees X25519MLKEM768.
3. **ring keeps herald's own signing.** `herald-crypto` signs, verifies,
   encrypts and derives keys with ring, on every target, the wasm builds
   included; this decision moves no part of it.
4. **No wasm build links AWS-LC.** The wasi:http component, its Spin
   builds, the pieces writer, the Fastly Compute service and the wasm
   module hold neither rustls nor AWS-LC, as before.
5. **The rehearsal may be dispatched.** Besides each pull request that
   changes how a release is built and its weekly run, the rehearsal runs
   when dispatched on a branch, for a change that reaches what a release
   compiles by another path, as a dependency's feature does. This extends
   [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md)
   decision 4.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Stay on ring's provider** | rustls deprecates it, and it offers no post-quantum key exchange. |
| **ring's provider with the deprecation allowed** | The lint would stay silenced over a provider rustls is moving away from, and sessions would stay open to later decryption. |
| **`CryptoProvider::install_default` with AWS-LC's provider** | A process-wide default reaches every library that reads it, and a second install fails; herald names its provider at each config it builds. |
| **AWS-LC for herald's signing too** | The wasm builds cannot link AWS-LC's C, and ring signs there; one signer everywhere is kept. |
| **rustls' `prefer-post-quantum` feature** | rustls 0.23.48 marks it obsolete, with no effect: X25519MLKEM768 leads the aws-lc-rs provider's groups without it. |

## Consequences

- Each TLS handshake the native binary opens offers X25519MLKEM768 first; a
  server that takes it agrees a hybrid key, and one that does not agrees a
  classical group, as before.
- The ClientHello carries an ML-KEM-768 key share, about 1.2 KB larger.
- The native binary links AWS-LC for TLS and for keygen, and ring for its
  signing; no licence or crate joins `cargo deny`'s lists, since
  `aws-lc-sys` was already linked.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): `herald-native` implements the ports with `reqwest` and rustls
- [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md): the release's build and its rehearsal
- [ADR-0102](0102-herald-activitypub-keygen-writes-a-new-rsa-key-to-a-file-its-owner-alone-reads.md): AWS-LC makes the ActivityPub key
