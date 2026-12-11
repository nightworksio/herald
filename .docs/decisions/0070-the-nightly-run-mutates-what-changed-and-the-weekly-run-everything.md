# ADR-0070: The nightly run mutates what changed, and the weekly run everything

**Status:** Accepted; decisions 2 and 3 amended in place on 2026-12-09, under which a change to Cargo.lock, the root Cargo.toml or a file the crates read mutates the crates it reaches, and a version changed alone reaches none; decision 6's rate, its parallel shards and how a mutant builds, and decision 7's rates, amended in place on 2026-12-09; decisions 2 and 3 amended in place on 2026-12-10, under which the documentation, the deployments, the dogfood configs and the Action's tests the crates read, and `ci.yml`, mutate the crates reading them, `ci.yml` the whole workspace only where its top level or its jobs' names change, and `install-tool.sh` only where the pin of a tool the mutants jobs install changes; decision 2 amended in place on 2026-12-10 by [ADR-0145](0145-each-heavy-job-runs-where-the-change-reaches-what-it-builds-or-reads.md), under which the reach analysis is `reach.py`, which `mutated.py` mutates by, and a file the release stamps, changed in its version alone, reaches nothing, its readers included, and a `[workspace.package]` key that changes no compiled code, such as `rust-version`, only the members reading the variable it sets
**Date:** 2026-11-21

## Context

ADR-0008 mutates the whole workspace in a nightly scheduled run on `main`.
The first such run took 1,284 runner-minutes: twelve shards of 82 to 131
minutes each, all at once, on a plan whose twenty concurrent jobs every
repository of the organisation shares. Most nights, most crates have not
changed since the night before. The user decided: the nightly run mutates
only the crates changed since the last green nightly run, and every crate
depending on one; the whole workspace is mutated weekly; a scheduled
run's shards run at most four at a time; and a run's shards are as many as
its mutants take, so none runs past its limit and a small change takes
few.

A release's gate mutated the whole workspace too: 40 shards for `v0.1.0`
(run 47407446760), whose commit, `a919fad2`, differs by `CHANGELOG.md`
alone from `403614ad`, `v0.1.0-rc.1`'s, whose gate (run 47249894055)
mutated the whole workspace green. The user decided: a release's gate
mutates as the nightly run does, from the nearest ancestor of its tag where
a whole-workspace mutation passed, a green scheduled run or an earlier
green release, and the whole workspace where none is found; and every
other job of the gate runs on every release.

`release.py stamp` writes a release's version into the root `Cargo.toml`
(`[workspace.package]`'s `version`), each member's entry in `Cargo.lock`,
`deploy/helm/herald/Chart.yaml` and `deploy/spin/spin.toml`, so every
release's commit changes paths outside the crates that a build or a test
reads. `v0.2.1`'s gate (tag commit `602df2ee`, from `e42bf6ba`) mutated
the whole workspace for its `Cargo.lock`: 26,028 mutants in 86 shards. The
user decided: a release's gate, like the nightly run, mutates what a change
to `Cargo.lock` or the root `Cargo.toml` reaches, a version changed alone
nothing, and a file the stamp writes only the crates reading it, with their
dependents only where code compiled into a crate reads it, a crate's tests
reading a file only where they pass it as a path.

`v0.2.2`'s gate (tag commit `c762ad8d`, from `602df2ee`, run 48617666484)
mutated the whole workspace, 26,040 mutants in 66 shards, and was
cancelled. Its log named `.docs/first-run.md`, one line of which #287
changed, as a path that may reach a build or a test; six more such paths
had changed since `602df2ee`: `deploy/README.md`, `deploy/worker/worker.mjs`,
`deploy/tests/worker.test.mjs`, `.github/herald/ci.toml`,
`.github/scripts/test_action_deploy.py` and `ci.yml`, whose changes were
the shards' parallelism and build settings and four jobs' action pins.
The user decided: the documentation, the deployments, and the dogfood
configs and the Action's tests the crates read, mutate the crates reading
them, as the files the stamp writes do, a test reading through a constant
or a table of paths joined to the root included; and `ci.yml` mutates the
whole workspace only where its top level or its jobs' names change.
Installing `cargo-auditable` on `windows-11-arm` then failed, as its image
(windows-11-vs2026-arm64 20261207.238.1) holds no `unzip` in Git Bash
(rehearse run 48631627609), and `install-tool.sh` extracts a zip with
7-Zip where `unzip` is missing. The user decided: `install-tool.sh`
mutates the whole workspace only where the pin of a tool the mutants jobs
install changes. From
`602df2ee`, the gate at `c762ad8d` then mutates 20 crates, 13,806 mutants
of them in 35 shards (`cargo mutants --list`), with the runtime jobs.

## Decision

1. **Two schedules.** `ci` runs nightly at 02:17 UTC from Sunday to Friday,
   and weekly at 02:17 UTC on Saturday. The cron a scheduled run started by
   tells the two apart.
2. **What each run mutates.** One job, `mutants-scope`, decides it through
   `.github/scripts/mutated.py`, by the reach `.github/scripts/reach.py`
   tells, which decides ci's, fuzz's and codeql's other heavy jobs too
   (ADR-0145); every mutants job reads its outputs:
   - **A pull request** mutates its diff (ADR-0008).
   - **The weekly run and a run started by hand** mutate the whole
     workspace, a run started by hand only what it names (8).
   - **The nightly run** mutates the crates changed since the nearest
     ancestor of its commit, or the commit itself, that a green scheduled
     run on `main` ran at, nightly or weekly, and every workspace member
     depending on one of them, by any kind of dependency, directly or
     through another. A crate's own directory holds its changes. The
     dependencies are read with `cargo metadata --no-deps`, and the
     changes with `git diff --name-only`.
   - **A release's gate**, `ci.yml` called by `release.yml` on a `v` tag's
     push, mutates as the nightly run does, from the nearest ancestor of
     the tag's commit, or the commit itself, that a green scheduled run on
     `main` or a green release ran at. A release is green when its
     `release.yml` run on its tag's push succeeded, which it does only once
     its gate passed. Every other job of the gate runs on every release:
     none of them reads what `mutants-scope` names.
   - **Why such a run is a whole-workspace mutation.** A green scheduled
     run or release mutated what changed since the green run before it,
     and that run the same, back to one that mutated the whole workspace,
     so together they mutated the whole workspace at its commit.
   - **The nearest.** The runs are listed from the GitHub API with the
     run's own `GITHUB_TOKEN`, which `mutants-scope` holds with
     `actions: read`: `ci.yml`'s scheduled runs on `main` and, for a gate,
     `release.yml`'s runs on a push, the newest 30 green ones of each. The
     nearest is the first of the run's commit and its ancestors, as
     `git rev-list --topo-order HEAD` lists them, each before its parents,
     that one of them ran at.
   - **Outside the crates.** For the nightly run and a release's gate,
     a change to:
     - **`Cargo.lock`** mutates the members depending, directly or through
       others, on a package the lock at the run's commit adds or locks
       otherwise than the lock at the green run's, in its version, source,
       checksum or dependencies; a package removed changes the dependencies
       of the one that depended on it. The two locks are read with
       `git show`, and the graph from the `dependencies` of the lock at the
       run's commit, which covers every target and feature.
     - **The root `Cargo.toml`'s `[workspace.dependencies]`** mutates the
       members whose own manifest inherits an entry it adds, removes or
       changes (`workspace = true`), as any kind of dependency, on any
       target.
     - **`Cargo.lock`, the root `Cargo.toml`, `ci.yml`, `deny.toml`, a
       file under `.docs/` or `deploy/`, a Markdown file outside `.github/`
       and `fuzz/`, the configs under `.github/dogfood/` and
       `.github/herald/`, or the Action's tests `test_action.py`,
       `test_action_deno.py` and `test_action_deploy.py`** mutates the
       members reading it. Of what the mutants jobs run, only the crates'
       sources read these: no tool reads Markdown, the deployments run in
       other jobs, and the configs and the Action's tests in the crates'
       tests and other workflows. A member reading the root `Cargo.toml`
       reads `Cargo.lock` too, as cargo does.
       - **Code compiled into a crate** reaches a file of the repository
         only as the crate is built, the shipped binary having no
         repository: it reads the file where a string literal in it leads
         to the file from the source's directory, as `include_str!` and
         `include_bytes!` resolve it.
       - **A crate's tests**, a source under the crate's `tests/`, or a
         `tests.rs` or a source under a `tests/` directory in its `src/`
         whose module the declaring file gates with `#[cfg(test)]`, read as
         they run, a directory walk among them: they read the file where a
         string literal in them names it or a directory holding it, other
         than the root, from the source's directory, the crate's, or the
         root, a single segment such as `deploy` too, and is the first
         argument of a call taking a path: `include_str!`,
         `include_bytes!`, `PathBuf::from`, `Path::new`, `.join`,
         `read_to_string`, `read_dir`, `fs::read`, `File::open`,
         `canonicalize`, `current_dir` or `manifest_path`. A constant of
         the crate holding such a literal reads as the literal does:
         `herald-compose`'s gallery test joins `GALLERY`,
         `".docs/gallery"`, to the root. A literal elsewhere, such as a
         kind's name in `Kind::new("deploy")` or `"Cargo.lock"` as a
         test's data, is no read.
       - **A whole path from the root**, a string literal in any of a
         crate's sources naming the file from the root through a
         directory, is a read by the crate's tests: such a path names this
         repository's file, and a test joins it to the root, as
         `herald-compose`'s security test does with the Action's tests its
         claims name, and `herald`'s with the guides whose TOML blocks it
         checks against the schema. A bare name such as `"README.md"` names
         a file of whichever directory the code works in, a store's branch
         or the gallery, and is no read.
     - **`ci.yml`** reaches nothing but its readers where it changes only
       what its jobs do: the lines outside its `jobs:` and the names of its
       jobs, blank lines and comments aside, are the same at both commits,
       read with `git show`. A job that runs no mutant cannot change a
       mutant's outcome, and the mutants jobs' settings change how mutation
       runs, as its parallelism and incremental builds did, with the same
       caught and unviable mutants (decisions 6 and 7).
     - **`install-tool.sh`** reaches nothing but its readers where the
       branch of its `case "$tool"` pinning each tool the mutants jobs
       install is the same at both commits: the tools a mutants job
       (`mutants-*`) names on an `install-tool.sh <tool>` line of `ci.yml`
       at either commit, today `cargo-mutants`, `cargo-nextest`,
       `wasm-bindgen-test-runner`, `wasmtime` and `viceroy`. Another
       tool's pin, or the download, the checksum and the extraction every
       tool shares, can fail an install but not change a mutant's outcome.
     - **A version** changed alone reaches no crate, and no reader of the
       file it is in: the root `Cargo.toml` in `[workspace.package]`'s
       `version` alone, a `Cargo.lock` in the versions of the packages it
       builds from a path alone, the Helm chart in its top-level `version`
       and `appVersion` alone, and the Spin manifest in its
       `[application]` version alone, each read at both commits with
       `git show` (ADR-0145 decision 4).
     - **A `[workspace.package]` key that changes no compiled code**, such
       as `rust-version`, the licence or the authors, reaches only the
       members whose sources name the `CARGO_PKG_` variable it sets, with
       their dependents; the edition and any other key, the whole
       workspace (ADR-0145 decision 5).

     A package changed in `Cargo.lock`, a workspace dependency changed and
     a file read by code compiled into a crate also mutate every member
     depending on what they reach, as a changed crate does. A file read by
     a crate's tests alone mutates that crate alone, as no dependent
     compiles another crate's tests.
   - **A push to `main`** mutates nothing, as before.
   - **Every event.** `mutants-scope` runs on every pull request, push,
     scheduled run, run started by hand and release gate, so it reports a
     check on each and can be required; where it names nothing, the jobs
     it skips pass.
3. **When the nightly run and a release's gate mutate the whole
   workspace.**
   - **No green run.** When none of the green runs listed ran at the run's
     commit or an ancestor, or the runs, the commit's ancestors or the
     paths changed cannot be read.
   - **A change outside the crates.** When a path outside every crate
     changed, unless it is one that no build and no test reads: the
     workflows and scripts under `.github/` (but not what item 2 traces), the fuzz harness and its `Cargo.lock`, and the
     licences and hygiene configs; or one whose reach item 2 traces. The
     script names each of these, and its tests refuse a crate source that
     names an unread one as a path, a file `release.py stamp` writes that
     is neither, a literal of a crate naming a file under `.docs/` that is
     not seen as a read, and a read of the documentation, the dogfood
     configs, the Action's tests or `ci.yml` by a crate that no longer
     shows.
   - **`ci.yml` beyond what its jobs do.** When its top level, such as
     `on`, `env`, `defaults`, `permissions` or `concurrency`, or its jobs'
     names change, or it holds no `jobs:` or cannot be read.
   - **`install-tool.sh` beyond the shared code.** When the pin of a tool
     the mutants jobs install changes, or is gone, or either file cannot be
     read.
   - **A root manifest or a lock beyond what is traced.** When the root
     `Cargo.toml` changes anything but `[workspace.package]`'s `version`
     and `[workspace.dependencies]`, such as a profile, the lints, the
     members or a patch; when `Cargo.lock` changes anything but its
     packages; or when either, or a member's manifest, cannot be read, or
     the lock names a dependency that is no one package it locks.
4. **Nothing changed.** When the nightly run or a release's gate finds no
   changed crate, such as a release whose only change since the last is
   its `CHANGELOG.md` section, `mutants-scope` says so, the shards and the
   runtime jobs are skipped, and `mutants` passes.
5. **The runtime jobs.** `mutants-wasm`, which mutates `herald-wasm`'s
   JavaScript glue, runs where `herald-wasm` is in the scope; the shards
   mutate the rest of it. `mutants-compute` mutates `herald-wasi` and
   `herald-fastly` only where each is in the scope; the shards exclude
   both.
6. **Shards, as many as the mutants take.** `mutants-scope` lists the
   mutants the shards mutate, with `cargo mutants --list` and the shards'
   own arguments, a pull request's narrowed to its diff, and cuts as many
   shards as keep each inside its aim at the slowest rate seen, after four
   minutes of setup:
   - **Every run but a pull request's:** 13 seconds a mutant, a shard
     aiming at 90 minutes, half its 180-minute limit, and at most 96
     shards; a scheduled run's run four at a time (`max-parallel`), any
     other's eighteen, of the 20 jobs a public repository's runners take
     at once.
   - **A pull request:** 30 seconds a mutant, a shard aiming at 15
     minutes, and at most 12 shards, all run at once; a small change runs
     one.
   Where the mutants cannot be listed, the run takes the most shards;
   where none is listed, no shard runs and `mutants` passes.
   - **How a mutant builds.** The shards and `mutants-wasm` build with
     `CARGO_INCREMENTAL=1` and no debug information
     (`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`): a mutant
     changes one expression of one crate, which an incremental build
     recompiles in a fraction of a full one. `mutants-wasm`'s 144 mutants
     took 54 minutes so against 80 without (runs 48360491541 and
     48360483987), each with 100 caught and 44 unviable. ci's other jobs,
     `mutants-compute` among them, keep `CARGO_INCREMENTAL=0`.
7. **Where the rates come from.** Each shard's seconds from
   cargo-mutants' `Found` line to its summary, over its mutants, read from
   the job logs:
   - **Every run but a pull request's:** with `CARGO_INCREMENTAL=0`, a
     shard of `v0.2.0`'s gate held 651 mutants for 2 hours 48 minutes,
     15.5 seconds a mutant, which rounded up to 17. Shard 51 of 86 of the
     whole workspace at 602df2ee, 303 mutants, run after its baseline:
     with `CARGO_INCREMENTAL=0`, 10.9 and 14.6 seconds a mutant (release
     run 48030789698 and run 48331488276); incremental and without debug
     information, 6.0 and 8.0 (runs 48331510804 and 48349580787), each
     with the same 219 caught and 84 unviable. The slowest incremental
     rate over the fastest without, 0.74, times 17 rounds up to 13.
   - **A pull request:** the 101 shards with a mutant of the pull request
     runs 45530478612, 45557289174, 45800494724, 45852366772, 45859174772,
     45869363167, 45870522580, 45908553090 and 45910907079. A shard takes
     about 155 seconds of baseline and then its mutants; past 180 seconds
     of baseline a shard, the slowest run's mutants, 45800494724's, took
     30.3 seconds each, so 30.
   - **Setup:** at most 0.8 minutes from a shard's start to cargo-mutants'
     `Found` line, in every shard above, and a baseline build and test of
     153 to 179 seconds in the shards whose baseline was read (shard 0 of
     44891794888, 45910907079 and 45557289174), so four minutes.

8. **A run started by hand may name its shard and its mutants.** Its
   `shard` input, as K/N, runs shard K alone of its mutants cut into N, so
   a shard of an earlier run of the same mutants is run again on its own;
   its `mutants` input, a regular expression cargo-mutants' `--re` reads,
   mutates only the mutants it matches, and every mutant deleting a
   field from a struct expression, which cargo-mutants 27.1.0 generates
   past its `--re` and `--exclude-re` filters (`visit_expr_struct` in its
   `visit.rs`), cut as item 6 cuts them. A run
   naming either runs `mutants-scope`, its shards and `mutants`, and none
   of ci's other jobs or the runtime jobs.
9. **A shard is held and watched.** `.github/scripts/mutants-shard.sh`
   runs cargo-mutants in a cgroup holding at most 12 GiB and no swap, of
   the 16 GB a GitHub-hosted runner of a public repository has, so a
   mutant that allocates without bound has its test killed and fails it,
   where it would take the runner. A mutant's build may take five times
   the baseline's build, and its test five times the baseline's test,
   cargo-mutants' own multiplier. Each mutant is named in the job's log as
   it starts and as it ends, and each minute the cgroup's anonymous
   memory, now and the most seen, its page cache, which the kernel
   reclaims at the cap, and the disk's free space; under 1 GiB free the script stops cargo-mutants,
   naming the mutants then running. A shard that fails or is cancelled
   uploads its `mutants.out`.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The whole workspace every night** | 1,284 runner-minutes a night, most of it for crates nothing changed in, while the shards hold most of the organisation's runners. |
| **Only the crates changed, without their dependents** | A change to a crate changes what its dependents' code does, and their mutants are killed or survive by it. |
| **Every path outside the crates mutating the whole workspace** | The ADRs change nearly every day, and no build or test reads them, so nearly every nightly run would mutate everything. |
| **A release's gate mutating the whole workspace** | 40 shards for `v0.1.0`, whose only change since `v0.1.0-rc.1`'s green whole-workspace gate was `CHANGELOG.md`, which no build and no test reads. |
| **A release's gate mutating what changed since the last release alone** | The scheduled runs on `main` mutate the commits between releases every night; a gate counting only releases would mutate again what they passed. |
| **A release counted green once its gate job passed, whatever the rest of its run** | Reading a run's jobs takes a request for each release run, where the listing already filters on the run's own conclusion; a release whose run failed after its gate passed is only left uncounted, so its mutation is done again, never skipped. |
| **`Cargo.lock` and the root `Cargo.toml` held unread** | A dependency changed in either reaches the crates using it, and their mutants are killed or survive by it. |
| **Every change to `Cargo.lock` or the root `Cargo.toml` mutating the whole workspace** | 26,028 mutants in 86 shards for each release, whose version stamp changes both even where no dependency changed. |
| **The dependency graph from `cargo metadata`'s `resolve`** | It downloads every package to read its manifest; the lock's own `dependencies` are the resolved graph, over every target. |
| **A version changed mutating the crates whose code reads their own version** | herald's own version reaches its tests only through `CARGO_PKG_VERSION`, which the test of `--version` reads too, and a recorded request or the gallery shows it as `«version»`; a version changed alone changes no test's outcome. |
| **The documentation, the deployments, the dogfood configs and the Action's tests mutating the whole workspace** | `v0.2.2`'s gate mutated 26,040 mutants in 66 shards for one line of `.docs/first-run.md`, which only `herald`'s tests read, and the ADRs, the guides and the gallery change nearly every day. |
| **A file read through a constant or a table of paths mutating the whole workspace** | `.docs/gallery` changes with each renderer, and the Action's tests with each change to the Action; `herald-compose`'s tests read both, through `GALLERY` and its claims' table. |
| **A bare name counting as a read of the root's file** | `herald-compose`'s gallery names its index `"README.md"` and `herald-store-git-branch` a branch's, so each change to the root's `README.md` would mutate both. |
| **`ci.yml` mutating the whole workspace on every change** | Each action pin a bot bumps, in jobs that run no mutant, would send the next nightly run and gate to the whole workspace, as #280's `setup-node` bump and #283's shard settings each would have sent `v0.2.2`'s. |
| **`ci.yml` held unread** | Its top level, such as `on`, `env` and `defaults`, reaches every job, the mutants jobs and the tests they run among them. |
| **`install-tool.sh` mutating the whole workspace on every change** | Teaching it to extract a zip with 7-Zip for `windows-11-arm`'s release build would send the `0.2.3` gate to the whole workspace, though no mutants job installs a zip. |
| **Working around the missing `unzip` in `release-build.yml`'s Windows jobs** | The shared installer would still assume a tool a runner lacks, and each workflow installing a zip would need its own workaround. |
| **Only a change confined to the mutants jobs and `mutants-scope` reaching nothing** | A change to a job that runs no mutant, such as #280's `setup-node` bump in `audit`, `wasm` and `compute`, would mutate the whole workspace, though such a job cannot change a mutant's outcome. |
| **Only a change confined to the jobs running no mutant reaching nothing** | Tuning the shards, such as #283's parallelism and incremental builds, would mutate the whole workspace each time, though it keeps every mutant's outcome (decision 7). |
| **Every literal leading to a file counting as a read, with the reader's dependents** | A crate's tests are compiled for that crate alone, and its other code reaches no file of the repository but as it is built, through `include_str!` from its own directory; a test's literal reaching a file says nothing of the dependents. |
| **A test's read counted only where a literal names the file itself** | A test walks a directory: `herald`'s `shipped()` in `tests/cli/examples.rs` reads every `.toml` under `deploy/` from `PathBuf::from("deploy")`. |
| **Any test literal leading to a file or a directory holding it counting as a read** | Kind names such as `"deploy"` and paths a test uses as data such as `"Cargo.lock"` would count as reads of `deploy/` and the lock, so `v0.2.0`'s stamp would mutate ten crates whose tests read nothing it changes beside the three that do. |
| **One `target/` built for the whole workspace and copied to every shard** (`--copy-target`) | A shard builds only the packages its mutants are in, and cargo resolves features over the packages a build selects, so a target built for `--workspace` is rebuilt in part: shard 51 at 602df2ee took 65 minutes after a 231-second build of the workspace and an 8.4 GB target (run 48331519012), against 59 and 79 minutes without. |
| **`mutants-compute` building incrementally and without debug information** | Its 29 `herald-wasi` and 45 `herald-fastly` mutants took 19 and 5 minutes so against 14 and 4 without (runs 48360491541 and 48360483987), with the same 66 caught and 8 unviable. |
| **A shard building no examples** (`--cargo-arg=--lib --cargo-arg=--bins --cargo-arg=--tests`) | Shard 51 at 602df2ee, incremental and without debug information, took 31 minutes without examples (run 48349587990) and 34 and 46 with them, inside the spread of the same run twice. |
| **Since the last nightly run, green or not** | A red run's surviving mutants would not be mutated again until the weekly run. Comparing with the last green run mutates them again each night until they are killed. |
