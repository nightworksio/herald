# ADR-0145: Each heavy job runs where the change reaches what it builds or reads

**Status:** Accepted; narrows [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md) decision 6's CodeQL and [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decision 5's fuzzing on a pull request and a push to `main` to what the change reaches; extends [ADR-0012](0012-a-release-is-drafted-by-the-bot-signed-by-the-maintainer-and-published-after-the-full-gate.md) decision 3's gate with every fuzz target; amends [ADR-0070](0070-the-nightly-run-mutates-what-changed-and-the-weekly-run-everything.md) decision 2, whose reach it takes
**Date:** 2026-12-10

## Context

ADR-0070's reach analysis scoped mutation testing alone. Every other heavy
job ran on every pull request and push to `main`: `ci`'s `compute`, `wasm`,
`image`, `msrv`, `coverage` and both dogfood jobs, `fuzz`'s eighteen
targets, and `codeql`'s two analyses. #304, `chore(release): v0.2.3`,
changed the workspace's version in `Cargo.toml`, both `Cargo.lock` files,
the Helm chart and the Spin manifest, and `CHANGELOG.md`; of the 280
runner-minutes its checks took, 268 were those jobs, at a head whose code
`main` had already passed, and the tag's gate ran `ci` whole again. The
user decided: the same reach analysis decides every heavy job, on pull
requests and pushes to `main`; the fast checks always run; the tag's gate,
schedules and runs started by hand run everything; a version-only change
reaches nothing.

Branch protection requires `fmt`, `clippy`, `test`, `coverage`, `deny`,
`audit`, `msrv`, `wasm`, `compute`, `mutants`, `mutants-scope`,
`dogfood markers`, `dogfood actions-cache`, `fuzzed`,
`analyze (actions)`, `analyze (rust)`, `sonar` and the hygiene checks. A
workflow skipped by a path filter reports nothing, so a check it requires
never arrives and the pull request cannot merge. A job skipped by its
`if:` reports `skipped`, which satisfies the requirement; but a matrix job
skipped so reports under its unexpanded name, as `dogfood
${{ matrix.store }}` did on every push to `main` (check runs at
`90711861`), so `dogfood markers` and `dogfood actions-cache` would never
arrive.

Code scanning compares a pull request's analysis with its base commit's,
matching analyses by workflow, job and category; a base commit with no
analysis leaves its pull requests' alerts unmatched ("missing analysis for
base commit"). The repository holds four open alerts, each from the
`.github/workflows/codeql.yml:analyze` configuration of its language.

## Decision

1. **One analysis decides.** `.github/scripts/reach.py` holds the reach
   analysis ADR-0070 describes: the members a change reaches by code
   compiled into them, with their dependents, and those reached by their
   tests alone. `mutated.py` mutates by it, and `heavy.py` decides each
   heavy job by it, with its tests beside both. Each of `ci`, `fuzz` and
   `codeql` has a `reach` job running `heavy.py`, whose outputs the heavy
   jobs read.
2. **What a change is.** On a pull request, its diff from its merge base.
   On a push to `main`, for `ci` and `fuzz`, the paths changed since the
   nearest ancestor of the commit, or the commit itself, that a green push
   or scheduled run of the same workflow on `main` ran at, read as ADR-0070
   reads the green runs; none found, everything runs. A green run ran each
   heavy job or found its change reached none, back to one that ran it, so
   the job passed at every commit since.
3. **Everything runs** on a scheduled run, a run started by hand, the
   release's gate (`release.yml` calls `ci.yml` and `fuzz.yml` on a tag's
   push), and `codeql` on a push to `main`; and where the change touches
   `ci.yml`, `fuzz.yml`, `codeql.yml`, `reach.py`, `heavy.py` or
   `rust-toolchain.toml`, may reach a build or a test outside what the
   analysis traces, or its reach cannot be told.
4. **A version alone reaches nothing.** The root `Cargo.toml` changed in
   `[workspace.package]`'s version alone, a `Cargo.lock` in the versions of
   the packages it builds from a path alone, the Helm chart in its
   top-level `version` and `appVersion` alone, and the Spin manifest in its
   `[application]` version alone, each read at both commits with `git show`,
   change nothing: no build, test, job or mutant reads them otherwise
   (ADR-0070's alternatives). Any other change to them, or a file that
   cannot be read, is a change.
5. **A package key that changes no compiled code reaches only its
   readers.** Cargo hands `[workspace.package]`'s `rust-version`,
   `authors`, `description`, `homepage`, `repository`, `license`,
   `license-file` and `readme` to rustc only as the `CARGO_PKG_` variable
   each sets, and `documentation`, `keywords`, `categories`, `publish`,
   `include` and `exclude` not at all; `rust-version` otherwise refuses an
   older toolchain, steers the resolver only as it writes `Cargo.lock`,
   which is traced on its own and which every job reads `--locked`, and
   sets clippy's `incompatible_msrv`, which the `clippy` job always runs
   (the Cargo reference's `rust-version`, resolver and environment
   variable pages). Such a key, changed, reaches the members whose sources
   name the variable it sets, with their dependents, and `msrv`, which
   reads `rust-version`; none does today, which a test holds. The
   `edition` changes how every member compiles, so it and any other key
   reach everything, as before.
6. **Each ci job's reach.** A job runs where a member it builds is reached
   by code compiled into it, with its dependents; where a member it tests
   is reached by its tests alone; where a path it reads changed; or where
   `install-tool.sh` pins a tool it installs otherwise, or changes beside
   its pins. `heavy.py`'s `CI_JOBS` names them:
   - `compute`: `herald-wasi`, `herald-pieces-writer` and `herald-fastly`,
     tested; `deploy/tests/`, `deploy/component/`, `deploy/spin/`,
     `deploy/fastly/` and the RSA fixture its Spin test reads.
   - `wasm`: `herald-wasm`, tested; `deploy/build.sh`, the JavaScript hosts
     under `deploy/` and `deploy/tests/`.
   - `image`: `herald`, built; `Containerfile`, `image-smoke.sh`, `apt.sh`,
     and `deploy/compose/`, `deploy/kubernetes/`, `deploy/helm/` and
     `deploy/image/`.
   - `msrv`: every member but `herald-live`, tested; and `[workspace.package]`'s
     `rust-version`.
   - `coverage`: every member but `herald-fastly` and `herald-live`,
     tested.
   - `dogfood markers` and `dogfood actions-cache`: `herald`, built;
     `action.yml`, `.github/action/`, `.github/dogfood/` and
     `fixture_server.py`.

   A path under `deploy/` that no job reads and `UNRUN` does not name
   (`deploy/README.md`, `deploy/azure/`, `deploy/lambda/`, `deploy/tools/`)
   runs every `ci` job. The tests hold each job's members to its cargo
   lines, each path its lines or the scripts they run name to its reads,
   and every file under `deploy/` to a job or `UNRUN`.
7. **Coverage runs whole or not at all.** A member's lines are covered by
   its dependents' tests as well as its own, so the 100% line rule cannot
   be proven on a subset. Where no member `coverage` tests is reached, no
   line it measures and no test running one changed since a commit where
   it passed, so the rule holds there unrun.
8. **Each fuzz target's reach.** `heavy.py` reads the targets from
   `fuzz/Cargo.toml`'s `[[bin]]` entries; `fuzz`'s matrix is its
   `targets` output. A target runs where a member its source or a module
   it takes by `#[path]` names (`herald_core` for `herald-core`) is reached
   by code compiled into it, with its dependents; where its source, such a
   module or its corpus under `fuzz/corpus/<target>/` changed; and every
   target where `fuzz/Cargo.toml`, `fuzz/herald.dict` or another file
   under `fuzz/` changed, `fuzz/Cargo.lock` changed beyond the crates'
   version, or `cargo-fuzz`'s pin moved. `fuzzed` fails where `reach` did
   not succeed, and passes where every target ran green or was skipped.
9. **codeql's reach.** On a pull request, `actions` is analysed where a
   file under `.github/workflows/` or an `action.yml` changed, and `rust`
   where a member is reached by code compiled into it or a fuzz target
   runs. A push to `main` and the weekly run analyse both, so every pull
   request's base has its analysis. `analyze` stays one matrix job, so
   each language keeps its configuration and its alerts; a language not
   reached runs no step but one saying so, and passes under its own name.
10. **Required checks report.** `dogfood` is two jobs, `dogfood-markers`
   and `dogfood-actions-cache`, named `dogfood markers` and `dogfood
   actions-cache`, sharing their steps by a YAML anchor, so each skipped
   reports `skipped` under its own name. `fuzz ${{ matrix.target }}` is
   required by none; `fuzzed` is. Each heavy job runs with
   `!cancelled()`, so where `reach` fails its outputs are empty and every
   job runs.
11. **The release gate fuzzes.** `fuzz.yml` takes `workflow_call`, and
    `release.yml`'s `fuzz` job calls it on the verified commit beside the
    gate; `build` and `publish` need both. Its concurrency group starts
    with `fuzz-`, so a called run never shares `ci`'s group.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Workflow-level path filters** | A skipped workflow reports no check, so a required one never arrives and the pull request cannot merge. |
| **A second scope inside `mutants-scope`** | Every heavy job would wait for `cargo mutants --list`; `reach` reads only `git` and `cargo metadata`. |
| **A push to `main` measured from the commit before it** | A push whose run was cancelled by the next, or failed, would leave its change unrun on `main`. |
| **Skipping a job where `reach` fails** | A failed `reach` would pass every required job it skipped; running them is safe. |
| **The dogfood jobs kept as a matrix** | Skipped, the matrix reports `dogfood ${{ matrix.store }}`, and the required `dogfood markers` and `dogfood actions-cache` never arrive. |
| **`analyze` split into a job per language** | A new job is a new code scanning configuration, and the four open alerts stay with the old one until it is deleted; the matrix keeps both configurations. |
| **codeql skipped on a push to `main`** | The next pull request's base commit would hold no analysis, and its alerts could not be told new or old. |
| **Coverage over the reached members alone** | A member's lines are covered by its dependents' tests too, so a subset's 100% proves nothing about the members left out. |
| **Every fuzz target where any member it builds changes** | `herald-fuzz` builds nineteen members, so a change to one would fuzz all eighteen targets; a target runs only the code its source and its modules name. |
| **`rust-version` mutating the whole workspace, as any other package key did** | `v0.2.3`'s gate (run 48666595404) mutated 26,052 mutants in 66 shards because #291 raised it from 1.95 to 1.98, which changes no compiled code. |
| **Readers of a version-stamped file still reached** | `herald-arch`'s tests read the root manifest, `herald-compose`'s the lock and the Spin manifest, and `herald`'s the chart and the Spin manifest; a release's version stamp would run `msrv` and `coverage` and mutate the three, though a version changes no test's outcome (ADR-0070). |
