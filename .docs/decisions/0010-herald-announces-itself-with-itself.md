# ADR-0010: herald announces itself with itself

**Status:** Accepted; decision 2's check before announcing amended in place on 2026-12-05; decision 2's failed announcement announced again added in place on 2026-12-09; decision 5's channel, credentials and set-up amended in place on 2026-12-10
**Date:** 2026-10-31

## Context

php-mutation-gate holds itself to the gate it ships. A tool that asks its
users to trust it with their announcements should show the same: its own
releases announced by its own binary, through its own Action, from its own
config. If herald's Action broke, herald's own release would be the first to
find out, not a user's.

herald's first real user is php-mutation-gate. Its releases go into the
NightWorksIO Discord announcement channel `package-releases`:

- each post is crossposted;
- each release gets a thread of its own;
- each post has a package-first title, such as "📦 php-mutation-gate v0.1.0";
- each post pings an opt-in role for its package;
- a pre-release is marked as one.

Announcing herald's own releases in that channel, in the same form, is the
job of NightWorksIO's public herald, which is configured and deployed outside
this repository. The release's own announcement goes to a private channel.

## Decision

1. **herald's repository carries its own `herald.toml`, which is the
   documented example.**
   - **What it routes.** It routes herald's releases and pre-releases into
     the private channel `herald-test` (channel `1578866442697314354`):
     threaded, package-first, the newest pinned, with pre-releases marked.
   - **Where the example comes from.** The guide's example is this file. A
     test holds the guide's copy to it, so the documented example is always
     one that runs.
   - **Checked in CI.** CI runs `herald doctor --layer actions` on it, so the
     config, its templates and the schema are checked on every change.

2. **A release announces itself with the binary built from its tag.**
   - **How.** The release workflow builds and attests the binaries, publishes
     the release, and then runs herald's own `action.yml` at the tagged
     commit. The Action downloads the binary that release just published and
     checks its checksum (ADR-0009).
   - **What it checks first.** It runs `herald doctor --online` through the
     Action's `command: doctor`, so every secret is read and Discord says the
     bot takes its token and holds what the route needs before anything is
     posted.
   - **What it announces.** It announces the release into `herald-test`,
     marked as a pre-release where it is one.
   - **A failed announcement.** A release whose check or own announcement
     fails is a failed release workflow. Once the fault is fixed on `main`, a
     dispatch of the release workflow naming the release announces it with
     `main`'s Action (ADR-0012).

3. **CI runs herald's own Action from the pull request's commit.**
   - **How.** On every pull request, a job runs `uses: ./` in Actions-only
     mode, so the Action builds the CLI from that commit (ADR-0009). The CLI
     announces a sample release through a config whose destinations point at
     CI's recorded-fixture server (ADR-0004), on the `markers` and
     `actions-cache` stores.
   - **What it proves.** `action.yml`, the CLI, the config schema and the
     never-twice key are exercised as a user runs them, and a second run of
     the same event must send nothing.

4. **herald's own release threads are kept by herald.** A scheduled workflow
   in this repository runs `herald housekeep` with the same config, archiving
   herald's release threads after the config's `archive_after` and pinning
   the newest release.

5. **herald watches its own repository on a schedule.** Each hour
   `herald-ci.yml` runs the Action with `command: poll` on
   `.github/herald/ci.toml`, with the binary of herald's latest release.
   - **What it announces.** Failed runs on `main`, of its own workflows and
     of the check suites and statuses other services report; code scanning
     and Dependabot alerts; Dependabot's merged pull requests; new tags of
     `ghcr.io/nightworksio/herald-component` and `charts/herald`; version
     tags reaching the GitLab.com mirror (decision 6), whose project is read
     as having nothing yet while GitLab.com answers it as not found; new
     versions of `wasm-bindgen`; and each weekday morning a report of the
     bots' open pull requests. Each goes to the private channel
     `herald-test` (channel `1578866442697314354`) through a webhook of that
     channel, which posts there alone.
   - **The static signed log.** Each release of herald goes into the feed
     `releases`, which herald writes as a static signed log (ADR-0060) to the
     `herald-pages` branch of the public repository
     `nightworksio/herald-log`, served by GitHub Pages at
     `https://nightworksio.github.io/herald-log` and signed with
     `HERALD_FEDERATION_KEY`. The gallery holds this repository's own Pages
     site, so the log has a repository of its own.
   - **Where it keeps its records.** In `nightworksio/herald-log`'s
     variables (`repo-variables`), sealed with `HERALD_STORE_KEY`.
   - **Its one write credential.** The App `herald-log`, installed on
     `nightworksio/herald-log` alone and holding Variables: write and
     Contents: write there. herald mints the store's tokens as the App, each
     holding Variables: write alone (ADR-0118); the job mints the log's
     token, holding Contents: write alone. herald's own repository is given
     no write credential: the App's permissions would reach every
     repository it is installed on.
   - **Until it is set up.** A run that cannot poll names each value still
     to set: the repository variable holding the App's client id, and each
     secret the `herald-ci` environment lacks of the App's key, the store
     key, the federation key and the webhook. Such a run polls nothing and
     is no failed run.
   - **Checked in CI.** The config holds to the schema and passes
     `herald doctor --layer actions`, as `herald.toml` does.

6. **herald's repository is mirrored to GitLab.com.** On each push to `main`
   or a version tag, `mirror.yml` pushes `main` and every tag to the GitLab
   project the repository variable `HERALD_GITLAB_PROJECT` names, with a
   project access token from the `gitlab-mirror` environment, so herald's
   GitLab sources read a real project. `main` is never force-pushed there; a
   tag is, as a release line's tag moves. Until the variable and the token
   are set, a run pushes nothing and says so.

7. **php-mutation-gate consumes herald pinned by commit until herald's first
   tag.** Its workflow calls herald's Action at a commit SHA, and the Action
   builds that commit (ADR-0009). Its `herald.toml` is the first user's config
   of ADR-0006, with the package's opt-in role.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Announce herald's releases with a separate script** | The script would be tested, and the product would not. The release that matters most to herald would then go out by a path no user takes. |
| **Announce with the previous release's binary** | A broken Action or CLI in the new release would be announced by a working old one, and the breakage would reach users first. |
| **A failed announcement as a warning** | A release whose announcement fails is a release whose users were told nothing. It is also proof that the Action is broken. Failing the workflow makes it the first thing fixed. |
| **Dogfooding against the live channel on every pull request** | Every pull request would post to a real community. The fixture server exercises the same Action, CLI and config without a post. |

## Consequences

**Every change to herald is exercised by herald before it ships.** The
Action, the CLI and the config schema run on every pull request, and the
release runs them for real.

**The documented example always runs.** It is the config herald's own
releases use.

**A broken release cannot go quietly.** If herald cannot announce itself, the
release workflow is red.

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): Actions-only, the layer the dogfooding runs on
- [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md): crossposts, threads, roles and the fixture server's base URL
- [ADR-0006](0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md): the first user's config
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the Action's download and build paths
- [ADR-0012](0012-a-release-is-drafted-by-the-bot-signed-by-the-maintainer-and-published-after-the-full-gate.md): the release workflow that announces itself
- [ADR-0060](0060-a-static-host-serves-the-feeds-as-a-signed-log.md): the static signed log
