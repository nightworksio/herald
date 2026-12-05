# ADR-0113: A release's pull request writes its version into the tree, and a release refuses a file that names another

**Status:** Accepted; extends [ADR-0012](0012-a-release-is-drafted-by-the-bot-signed-by-the-maintainer-and-published-after-the-full-gate.md), [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md), [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) and [ADR-0095](0095-preview-renders-every-kind-as-its-destination-sends-it-reading-nothing-and-a-gallery-is-generated-from-it.md)
**Date:** 2026-12-05

## Context

Every crate takes its version from `[workspace.package]` in `Cargo.toml`.
`herald --version`, the `User-Agent` of every request (ADR-0003), the
federation discovery document, the doctor's feeds, the `herald` value
templates read, and the crate entries of every SBOM (ADR-0101) all read it
when herald is built. The release workflow names the tag's version only in
what it writes itself: the server image's `org.opencontainers.image.version`
label, the Helm chart it packages with `--version` and `--app-version`, and
the OCI tags. Nothing ties the tag to the tree's version: the files of
`v0.1.0` say `herald 0.0.0`, and their SBOMs list every herald crate at
`0.0.0`.

## Decision

1. **The release pull request writes the version.** `release.py stamp`,
   run by the drafting job after the version is computed, writes it into
   `Cargo.toml`'s `[workspace.package]`, the entry of each crate that takes
   the workspace's version in `Cargo.lock` and in `fuzz/Cargo.lock`, the
   Helm chart's `version` and `appVersion`, and the Spin application's
   `version`, and refuses where a file lacks the place the version goes. The
   commit the maintainer tags therefore builds a herald that names its
   tag's version, and `cargo --locked` builds it unchanged. Between
   releases, `main` holds the last release's version.
2. **A release refuses a file that names another version.** With
   `publish`, the build workflow runs each binary its runner can run (the
   two Linux targets and `aarch64-apple-darwin`) with `--version`, which
   must print `herald X.Y.Z`, and checks that both SBOMs of every release
   file list its crate at `X.Y.Z`. Both read the tag's version with
   `release.py`'s own parsing. The OCI job waits for the SBOM checks, so
   nothing is attested, pushed or published from a commit whose version
   is not its tag's.
3. **Recorded requests and the gallery show the version as `«version»`.**
   `herald-testing` records herald's version in a `User-Agent` as
   `«version»`, as it records a secret by its name; the gallery shows its
   wire lines' `User-Agent` the same way; and a test comparing a request's
   text compares it through `herald_core::itself::unversioned`. A release
   pull request therefore changes only the files of decision 1.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The build reads the version from the tag** | The tree, `Cargo.lock` and a build of the tagged commit without the variable would still name another version, and the SBOMs read the crates' versions from the manifests. |
| **The release workflow sets the version before it builds, uncommitted** | What is built would differ from the commit the maintainer signed. |
| **The release pull request rewrites every fixture and gallery page as well** | Each release would change some seventy test and documentation files, and `release.py` would have to know every place a test writes the version. |
| **A `cargo set-version` step in the drafting job** | It needs a Rust toolchain and a third-party tool in a job that holds the App's key; the four fields are plain text that `release.py` writes and its tests cover. |

## Consequences

- `herald --version`, the `User-Agent`, the discovery document and the
  SBOMs of a release name its tag's version.
- A tag pushed on a commit whose version is not its own fails the release
  before anything leaves the build.
- A release pull request's diff holds its changelog section and the four
  version files.

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): the `User-Agent` naming herald's version
- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): recorded fixtures
- [ADR-0012](0012-a-release-is-drafted-by-the-bot-signed-by-the-maintainer-and-published-after-the-full-gate.md): how a release is drafted and published
- [ADR-0095](0095-preview-renders-every-kind-as-its-destination-sends-it-reading-nothing-and-a-gallery-is-generated-from-it.md): the gallery
- [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md): the SBOMs and the reusable build workflow
