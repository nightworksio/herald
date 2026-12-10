# ADR-0012: A release is drafted by the bot, signed by the maintainer, and published after the full gate

**Status:** Accepted; what its gate mutates amended by [ADR-0070](0070-the-nightly-run-mutates-what-changed-and-the-weekly-run-everything.md); the version written into the tree and checked in every release file extended by [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md); decision 3's check before announcing and decision 4's `release` input and commit pins amended in place on 2026-12-05; decision 4's components extended with the build for a Spin host with neither SQLite nor models and the pieces writer in place on 2026-12-06; decision 3's announcing a published release again added in place on 2026-12-09; decision 1's notes of a release after a tag never published added in place on 2026-12-10; decision 3's gate extended with every fuzz target by [ADR-0145](0145-each-heavy-job-runs-where-the-change-reaches-what-it-builds-or-reads.md)
**Date:** 2026-11-01

## Context

ADR-0009 says what a release holds: a binary for each of six targets, one
`SHA256SUMS`, an attestation per binary, the Action, the image and the wasm
build. ADR-0010 says a release announces itself. Neither says who cuts a
release, how the version is chosen, where its notes come from, or what is
checked before anything is published.

A release is the one act that reaches every consumer at once. The version
should follow the commits, the notes should be written once and edited by a
person, and nothing should be published that the maintainer did not sign or
that the gate did not pass. NightWorksIO's other package, php-mutation-gate,
releases this way, and herald follows it.

## Decision

1. **A release is drafted by the bot.**
   - **What starts it.** The maintainer runs `release.yml` by
     `workflow_dispatch`, with a version or without.
   - **The version.** Without one, it is the last tag moved by the commits
     since: `feat` is a minor, `fix` and `perf` a patch, and `!` or a
     `BREAKING CHANGE:` footer a major, or a minor while the major is 0. The
     first version, `1.0.0` and any pre-release such as `0.1.0-rc.1` are
     given by hand.
   - **The notes.** git-cliff, pinned by version and checksum, writes the
     version's section of `CHANGELOG.md` from `main`'s squash commits.
   - **A tag never published.** A pushed tag stays, as the tag ruleset
     forbids deleting one, so a version whose tag was pushed but whose
     release never published, such as `v0.2.2` (its release run
     48617666484 was cancelled), keeps its version taken: the version is
     still the last tag's moved. Its changes go to the next release. The
     drafting job lists the version tags `HEAD` holds and the repository's
     published releases (`GET /releases`, drafts left out, with the run's
     own `GITHUB_TOKEN`), and git-cliff writes the section from the nearest
     published release's tag, ignoring (`--ignore-tags`) each tag after it
     never published. That section takes the place of theirs in
     `CHANGELOG.md`, and its first line names them: "0.2.2 was tagged but not
     published; this release holds its changes." With no release published,
     the section holds the commits since the last tag, as before.
   - **The pull request.** The App opens `release/vX.Y.Z` with that section,
     through `createCommitOnBranch` with no custom author, so GitHub signs the
     commit and CI runs on it. A version whose branch exists is refused, so
     edits made there are never discarded.
   - **The App.** It holds Contents and Pull requests, read and write, on
     this repository. Its private key is the secret `HERALD_BOT_PRIVATE_KEY`
     of the environment `bot`, whose deployment-branch policy allows `main`
     only, and its client id is the repository variable
     `HERALD_BOT_CLIENT_ID`. Until both are set, the drafting job says so and
     skips.

2. **The maintainer signs it.** The maintainer edits the section in the pull
   request, merges it, runs `git tag -s vX.Y.Z` on the squash commit and
   pushes the tag. A tag ruleset lets only the maintainer create `v*` tags.

3. **A tag is published only after the full gate.** On the tag's push,
   `release.yml`:
   - **verifies the tag.** Its signature is checked against
     `.github/allowed_signers` as `main` holds it, never as the tag holds it,
     and a repository without the file publishes nothing. A lightweight tag,
     or one on a commit that is not on `main`, is refused. The signed tag
     must point at the run's own commit, `GITHUB_SHA`, which no later push
     can change. Every later job checks out that commit by its SHA and
     checks the tag still points at it, so nothing builds, judges, publishes
     or announces a tag read again by name, and no job is handed a commit
     to check out.
   - **runs the full gate.** Every job of `ci.yml`, and every fuzz target
     of `fuzz.yml`, runs on the tagged commit (ADR-0008, ADR-0145). Its mutation covers the crates changed since the
     nearest ancestor of the commit, or the commit itself, that a green
     scheduled run on `main` or a green release ran at, and their
     dependents, and the whole workspace where none is found (ADR-0070).
   - **builds and attests.** Each of the six targets builds with
     `cargo build --locked --release`, into `herald-<target>.tar.gz`, or
     `.zip` on Windows. The wasi:http component, its Spin build, its
     build for a Spin host with neither SQLite nor models and the pieces
     writer join them as `herald-component.wasm`,
     `herald-component-spin.wasm`, `herald-component-spin-postgres.wasm` and
     `herald-pieces-writer.wasm`. One
     `SHA256SUMS` lists every asset, and each asset and `SHA256SUMS` carry
     their build provenance attestation (ADR-0009).
   - **publishes.** In the environment `release`, whose deployment policy
     allows `v*` tags only, and only while the tag still points at the commit
     the gate passed, the release takes the version's section as its notes
     and the archives, the four components and `SHA256SUMS` as its assets. A pre-release is marked
     as one.
   - **moves the release line.** The tag of the version's line moves to it:
     `vMAJOR.MINOR` while the major is 0 (`v0.1`), and `vMAJOR` from 1.0.0. A
     pre-release moves no line.
   - **announces itself.** In the environment `announce`, which alone holds
     `HERALD_DISCORD_TOKEN` and `HERALD_MARKER_SECRET` and whose deployment
     policy allows `main` and `v*.*.*` tags, so the daily housekeeping of
     ADR-0010 reads them too, it runs `uses: ./` at the tag, with the Action's
     `release` input naming the release, so the Action downloads the binary
     just published and checks it. It runs `herald doctor --online` first,
     by the Action's `command: doctor`, and then, with its `tag` input
     naming the release, `herald announce --from github --release vX.Y.Z`
     announces it (ADR-0010). A failed check or announcement fails the
     workflow.
   - **announces again.** A published release whose own run did not
     announce it is announced by a dispatch of the workflow with
     `announce: vX.Y.Z`, once the fault is fixed on `main`. The tag is
     checked as on its push, on whatever commit it is, and the release must
     be published. `main`'s Action downloads the release's binary only where
     its attestation names `release-build.yml` at that tag, which runs only
     after the gate passed, so no release whose gate did not pass is
     announced.

4. **The Action runs a release line's newest release.** Called at a line's
   tag, such as `@v0.1`, the Action resolves it to the newest release on that
   line, leaving out drafts and pre-releases, and downloads and checks that
   release as it does at a version's tag. Its `release` input takes a line
   too, resolved the same way, or `latest`, the release GitHub marks latest;
   either is downloaded and checked as a version is. Called at a commit with
   no `release` input, it runs the release whose tag is on that commit, the
   newest where several are, so a pin a bot moves to a newer release's
   commit runs that release, and the binary's attestation must name that
   commit as well as the tag; a commit no published release is on builds
   from source. This supersedes in part ADR-0009, decision 2, under which
   every ref other than a version's tag built from source.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **release-please** | The bot would create the tag, unsigned, and a release must be the maintainer's signed act. |
| **release-drafter** | It needs labels, its autolabeler runs under `pull_request_target`, and it ignores conventional commits. |
| **Any pushed `vX.Y.Z` tag publishes** | Anyone who can push a tag could publish, and nothing ties the release to the maintainer. |
| **A signed tag with no drafting** | The version and the notes would be chosen and written by hand for every release, and drift from the commits. |
| **`GITHUB_TOKEN` opens the release pull request** | CI does not run on its commits, so every release pull request would wait for a maintainer to start it. |
| **A personal access token** | The bot would act as the maintainer, with a long-lived credential and the maintainer's reach. |
| **A tag never published keeping its own section, and the next release's section only its own commits** | The next release's notes would leave out changes its users never received in a release, and `CHANGELOG.md` would list a version no one can download. |
| **The tags never published listed by hand in `cliff.toml`** | Each such tag would need a commit to the config before the next draft, and a forgotten one would drop its changes from the notes; the published releases say it already. |
| **Announcing from a `release: published` workflow** | A release published with `GITHUB_TOKEN` starts no workflow, and a second workflow could announce a release whose gate it never saw. |

## Consequences

**A release is the maintainer's signed act**, verified before anything is
published, and published only from a commit the full gate passed.

**The version and the notes follow the commits**, written once by the bot and
edited by a person in a pull request.

**`@v0.1` downloads a checked binary.** A consumer pinned to a line gets its
fixes without rebuilding from source.

**Three settings are made once, by the maintainer:** the App with its key and
client id, the environments `bot`, `release` and `announce` with their
secrets, and the tag ruleset.

## Related

- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the gate a release passes
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): what a release holds; decision 2 is superseded in part
- [ADR-0010](0010-herald-announces-itself-with-itself.md): the release announcing itself
- [ADR-0070](0070-the-nightly-run-mutates-what-changed-and-the-weekly-run-everything.md): what the gate mutates
- [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md): the version in the tree and in every release file
