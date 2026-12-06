"""What a ci run mutates (ADR-0070). A pull request, a run started by hand
and the weekly run mutate the whole workspace, a pull request's narrowed to
its diff by its shards. The nightly run mutates the crates changed since the
nearest ancestor a green scheduled run on main ran at, and every crate
depending on one; a release's gate, the crates changed since the nearest
ancestor a green scheduled run or a green release ran at, and every crate
depending on one. Where no such run is found, or a change outside the crates
may reach a build or a test, they mutate the whole workspace too. A push to
main mutates nothing. A run started by hand may name one shard, as K/N, and
a regular expression of the mutants it mutates, as cargo-mutants' `--re`
reads it (which keeps every mutant deleting a struct field); it then runs
only those, and no runtime job. It runs on every event, and writes the scope to
$GITHUB_OUTPUT: `shards` (the cargo-mutants arguments naming what the shards
mutate, empty for nothing), `excluded` (the cargo-mutants arguments naming
what they leave to the runtime jobs), `examined` (the regular expression of
the mutants the shards mutate, empty for every one), `matrix` (the shards'
indices, as JSON), `total` (how many shards the mutants are cut into), and
`wasm`, `wasi` and `fastly` (whether the runtime jobs mutate those crates).
The shards are as many as the mutants listed take to keep each well inside
its job's limit, at most a cap; where the mutants cannot be listed, the
cap."""
import json
import math
import os
import pathlib
import re
import subprocess
import sys
from typing import Callable, NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
NIGHTLY = "17 2 * * 0-5"
WEEKLY = "17 2 * * 6"
WORKFLOW = "ci.yml"
RELEASE = "release.yml"
MAIN = "refs/heads/main"
TAG = "refs/tags/v"
RUNS_READ = 30
RUNTIMES = ("herald-wasm", "herald-wasi", "herald-fastly")
UNSHARDED = frozenset({"herald-wasi", "herald-fastly", "herald-spin"})
EXCLUDED = (
    "crates/herald-wasm/src/js/**",
    "crates/herald-pieces-writer/src/component.rs",
    *(f"crates/{name}/**" for name in sorted(UNSHARDED)),
)
EXCLUDING = tuple(argument for glob in EXCLUDED for argument in ("--exclude", glob))
SETUP_SECONDS = 240


class Cut(NamedTuple):
    """How a run's mutants are cut into shards: the seconds a mutant takes
    at the slowest seen, the minutes a shard aims to end in, and the most
    shards."""
    seconds_per_mutant: int
    minutes: int
    most: int

    def shards(self, mutants: int | None) -> int:
        """The shards `mutants` are cut into: the most where they are not
        known, else as many as keep each inside its minutes, at least one."""
        if mutants is None:
            return self.most
        held = (self.minutes * 60 - SETUP_SECONDS) // self.seconds_per_mutant
        return max(1, min(self.most, math.ceil(mutants / held)))


WHOLE_CUT = Cut(seconds_per_mutant=12, minutes=90, most=40)
PULL_REQUEST_CUT = Cut(seconds_per_mutant=30, minutes=15, most=12)
UNREAD_DIRECTORIES = (".docs/decisions/", ".github/", "fuzz/")
READ_INSIDE = (
    ".github/workflows/ci.yml",
    ".github/scripts/install-tool.sh",
    ".github/scripts/test_action.py",
    ".github/scripts/test_action_deno.py",
    ".github/scripts/test_action_deploy.py",
    ".github/dogfood",
    ".github/herald",
)
UNREAD_FILES = frozenset({
    ".editorconfig", ".gitattributes", ".gitignore", ".gitleaks.toml",
    ".markdownlint.jsonc", ".sonarcloud.properties", "CODE_OF_CONDUCT.md",
    "CHANGELOG.md", "CONTRIBUTING.md", "Containerfile", "LICENSE-APACHE", "LICENSE-MIT",
    "SECURITY.md", "action.yml", "cliff.toml", "lychee.toml", "osv-scanner.toml",
    "typos.toml",
})


class Basis(NamedTuple):
    """The green runs a run mutates what changed since: `named`, what they
    are, and `listings`, the GitHub API paths under the repository listing
    them. Each mutated, with the green runs before it, the whole workspace
    at its commit."""
    named: str
    listings: tuple[str, ...]


SCHEDULED = f"actions/workflows/{WORKFLOW}/runs?event=schedule&status=success&branch=main&per_page={RUNS_READ}"
RELEASED = f"actions/workflows/{RELEASE}/runs?event=push&status=success&per_page={RUNS_READ}"
NIGHTLY_BASIS = Basis("green scheduled run", (SCHEDULED,))
GATE_BASIS = Basis("green scheduled run or release", (SCHEDULED, RELEASED))


class Shard(NamedTuple):
    """Shard `index` of the mutants cut into `of`."""
    index: int
    of: int


class Scope(NamedTuple):
    whole: bool
    packages: frozenset[str]
    why: str
    cut: Cut = WHOLE_CUT
    mutants: int | None = None
    shard: Shard | None = None
    examined: str = ""

    def narrowed(self) -> bool:
        """Whether a run started by hand named its shard or its mutants."""
        return self.shard is not None or self.examined != ""

    def examining(self) -> list[str]:
        """The cargo-mutants arguments naming the mutants the shards mutate."""
        return ["--re", self.examined] if self.examined else []

    def matrix(self) -> list[int]:
        """The indices of the shards this run runs."""
        if self.shard is not None:
            return [self.shard.index]
        return list(range(self.cut.shards(self.mutants)))

    def mutated(self) -> list[str]:
        """The cargo-mutants arguments naming what the shards mutate, none
        for nothing."""
        if self.whole:
            return ["--workspace"]
        return [argument for name in sorted(self.packages - UNSHARDED) for argument in ("--package", name)]

    def outputs(self) -> dict[str, str]:
        """The job outputs naming it."""
        shards = "" if self.mutants == 0 else " ".join(self.mutated())
        reached = {
            name.removeprefix("herald-"): not self.narrowed() and (self.whole or name in self.packages) for name in RUNTIMES
        }
        total = self.shard.of if self.shard is not None else self.cut.shards(self.mutants)
        matrix = json.dumps(self.matrix(), separators=(",", ":"))
        return {"shards": shards, "excluded": " ".join(EXCLUDING), "examined": self.examined, "matrix": matrix,
                "total": str(total)} | {name: str(value).lower() for name, value in reached.items()}


def whole(why: str) -> Scope:
    return Scope(True, frozenset(), why)


def members(metadata: dict) -> dict[str, str]:
    """Each workspace member's name, by its directory relative to the root."""
    root = pathlib.PurePosixPath(metadata["workspace_root"])
    return {
        pathlib.PurePosixPath(package["manifest_path"]).parent.relative_to(root).as_posix() + "/": package["name"]
        for package in metadata["packages"]
    }


def unread(path: str) -> bool:
    """Whether no build and no test reads `path`."""
    if path.startswith(READ_INSIDE):
        return False
    return path in UNREAD_FILES or path.startswith(UNREAD_DIRECTORIES)


def changed(paths: list[str], crates: dict[str, str]) -> frozenset[str] | str:
    """The crates `paths` change, or the first path that may reach a build or
    a test outside every crate."""
    found = set()
    for path in paths:
        owner = next((name for directory, name in crates.items() if path.startswith(directory)), None)
        if owner is not None:
            found.add(owner)
        elif not unread(path):
            return path
    return frozenset(found)


def dependents(metadata: dict, crates: frozenset[str]) -> frozenset[str]:
    """`crates` and every workspace member depending on one of them, by any
    kind of dependency, directly or through another."""
    named = members(metadata)
    root = pathlib.PurePosixPath(metadata["workspace_root"])
    depends = {
        package["name"]: {
            named.get(pathlib.PurePosixPath(dependency["path"]).relative_to(root).as_posix() + "/")
            for dependency in package["dependencies"]
            if dependency.get("path")
        }
        for package in metadata["packages"]
    }
    reached = set(crates)
    grown = True
    while grown:
        more = {name for name, on in depends.items() if on & reached} - reached
        reached |= more
        grown = bool(more)
    return frozenset(reached)


def nearest_green(runs: list[dict], ancestry: list[str]) -> str | None:
    """The nearest commit of `ancestry`, the run's own commit and its
    ancestors, each before its parents, that one of `runs` ran at."""
    ran = {entry["head_sha"] for entry in runs}
    return next((sha for sha in ancestry if sha in ran), None)


def since(green: str | None, paths: list[str], metadata: dict, basis: Basis) -> Scope:
    """The scope of a run from `green`, the commit of the nearest of its
    `basis` runs, `paths`, the paths changed since it, and the workspace."""
    if green is None:
        return whole(f"no {basis.named} is found at this commit or an ancestor, so the whole workspace is mutated")
    found = changed(paths, members(metadata))
    if isinstance(found, str):
        return whole(f"{found} changed since {green} and may reach a build or a test, so the whole workspace is mutated")
    reached = dependents(metadata, found)
    if not reached:
        return Scope(False, reached, f"no crate changed since {green}, so nothing is mutated")
    return Scope(False, reached, f"changed since {green}, with their dependents: {' '.join(sorted(reached))}")


def run(*command: str) -> str:
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def greens(basis: Basis, repository: str) -> tuple[str | None, list[str]]:
    """The commit of the nearest of `basis`' runs, and the paths changed since
    it."""
    runs = [
        entry
        for listing in basis.listings
        for entry in json.loads(run("gh", "api", f"repos/{repository}/{listing}")).get("workflow_runs", [])
    ]
    green = nearest_green(runs, run("git", "rev-list", "--topo-order", "HEAD").split())
    return green, run("git", "diff", "--name-only", green, "HEAD").splitlines() if green is not None else []


def scope(event: str, schedule: str, ref: str) -> Scope:
    if event == "push" and ref == MAIN:
        return Scope(False, frozenset(), "a push to main mutates nothing: its pull request mutated its diff, and the next scheduled run mutates it again")
    if event == "schedule" and schedule == WEEKLY:
        return whole("the weekly run mutates the whole workspace")
    if event == "pull_request":
        return whole("a pull_request run mutates the whole workspace narrowed to its diff")._replace(cut=PULL_REQUEST_CUT)
    if event == "push" and ref.startswith(TAG):
        basis = GATE_BASIS
    elif event == "schedule" and schedule == NIGHTLY:
        basis = NIGHTLY_BASIS
    else:
        return whole(f"a {event or 'called'} run mutates the whole workspace")
    try:
        green, paths = greens(basis, os.environ["GITHUB_REPOSITORY"])
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        return whole(f"the green runs or the history since them could not be read ({error}), so the whole workspace is mutated")
    metadata = json.loads(run("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"))
    return since(green, paths, metadata, basis)


def listed(arguments: list[str]) -> int | None:
    """How many mutants cargo-mutants lists with `arguments`, or none where
    it cannot list them. A diff that changes no Rust source, or no code
    holding a mutant, is listed as nothing at all, and exits 0."""
    try:
        out = run("cargo", "mutants", "--list", "--json", *arguments)
        return len(json.loads(out)) if out.strip() else 0
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError, TypeError):
        return None


def asked(found: Scope, shard: str, examined: str) -> Scope:
    """`found` narrowed to what a run started by hand names: `shard`, as K/N,
    shard K of its mutants cut into N, and `examined`, a regular expression
    of the mutants to mutate; either empty for none named."""
    if "\n" in examined:
        raise ValueError("the mutants are named by a regular expression on one line")
    if examined:
        found = found._replace(examined=examined, why=f"{found.why}; only the mutants matching {examined!r}")
    if not shard:
        return found
    parts = re.fullmatch(r"(\d+)/(\d+)", shard)
    if parts is None or int(parts.group(1)) >= int(parts.group(2)):
        raise ValueError(f"a shard is named as K/N, K below N, not {shard!r}")
    index, of = int(parts.group(1)), int(parts.group(2))
    return found._replace(shard=Shard(index, of), why=f"{found.why}; only shard {index} of {of}")


def counted(found: Scope, listing: Callable[[list[str]], int | None], diff: str | None) -> Scope:
    """`found` with the mutants its shards mutate counted by `listing`, a
    pull request's narrowed to the diff at the path `diff`. A shard named by
    hand is run as named, so nothing is listed."""
    mutated = found.mutated()
    if not mutated or found.shard is not None:
        return found
    narrowed = ["--in-diff", diff] if diff is not None else []
    mutants = listing([*mutated, *EXCLUDING, *found.examining(), *narrowed])
    shards = found.cut.shards(mutants)
    cut = f"{shards} shard" if shards == 1 else f"{shards} shards"
    if mutants is None:
        return found._replace(why=f"{found.why}; the mutants could not be listed, so they are cut into {cut}")
    return found._replace(mutants=mutants, why=f"{found.why}; {mutants} mutants listed, cut into {cut}")


def changes(base: str, into: pathlib.Path) -> str:
    """The path `into`, holding the diff since the merge base of `base`."""
    merged = run("git", "merge-base", base, "HEAD").strip()
    into.write_text(run("git", "diff", merged, "HEAD"), encoding="utf-8")
    return str(into)


if __name__ == "__main__":
    event = os.environ.get("EVENT", "")
    found = scope(event, os.environ.get("SCHEDULE", ""), os.environ.get("REF", ""))
    try:
        found = asked(found, os.environ.get("ASKED_SHARD", ""), os.environ.get("ASKED_MUTANTS", ""))
    except ValueError as error:
        print(f"::error::{error}")
        sys.exit(2)
    diff = changes(os.environ["BASE"], pathlib.Path(os.environ["RUNNER_TEMP"]) / "change.diff") if event == "pull_request" else None
    found = counted(found, listed, diff)
    print(found.why)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for name, value in found.outputs().items():
            output.write(f"{name}={value}\n")
