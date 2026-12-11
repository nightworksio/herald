"""What a ci run mutates (ADR-0070). A pull request, a run started by hand
and the weekly run mutate the whole workspace, a pull request's narrowed to
its diff by its shards. The nightly run mutates what the paths changed since
the nearest ancestor a green scheduled run on main ran at reach, as
`reach.py` tells; a release's gate, what the paths changed since the
nearest ancestor a green scheduled run or a green release ran at reach. ci's
workflow changed only in what its jobs do, or its installer but in a pin of
a tool the mutants jobs install, reaches nothing beyond its readers. Where
no such run is found, a change may reach a build or a test outside what
`reach.py` traces, ci's workflow changes its top level or its jobs' names,
the installer a pin of a tool the mutants jobs install, or what a change
reaches cannot be told, the whole workspace is mutated. A push to main
mutates nothing. A run started by hand may name one shard, as K/N, and a
regular expression of the mutants it mutates, as cargo-mutants' `--re`
reads it (which keeps every mutant deleting a struct field); it then runs
only those, and no runtime job. It runs on every event, and writes the
scope to $GITHUB_OUTPUT: `shards` (the cargo-mutants arguments naming what
the shards mutate, empty for nothing), `excluded` (the cargo-mutants
arguments naming what they leave to the runtime jobs), `examined` (the
regular expression of the mutants the shards mutate, empty for every one),
`matrix` (the shards' indices, as JSON), `total` (how many shards the
mutants are cut into), and `wasm`, `wasi` and `fastly` (whether the runtime
jobs mutate those crates). The shards are as many as the mutants listed take
to keep each well inside its job's limit, at most a cap; where the mutants
cannot be listed, the cap."""
import json
import math
import os
import pathlib
import re
import subprocess
import sys
from typing import Callable, NamedTuple

import reach
from reach import CI, INSTALLER, Basis, Tree

ROOT = reach.ROOT
NIGHTLY = "17 2 * * 0-5"
WEEKLY = "17 2 * * 6"
WORKFLOW = "ci.yml"
RELEASE = "release.yml"
MAIN = f"refs/heads/{reach.MAIN}"
TAG = "refs/tags/v"
RUNTIMES = ("herald-wasm", "herald-wasi", "herald-fastly")
UNSHARDED = frozenset({"herald-wasi", "herald-fastly", "herald-spin"})
EXCLUDED = ("crates/herald-wasm/src/js/**",) + tuple(f"crates/{name}/**" for name in sorted(UNSHARDED))
EXCLUDING = tuple(argument for glob in EXCLUDED for argument in ("--exclude", glob))
SETUP_SECONDS = 240
MUTATING = "mutants"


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


WHOLE_CUT = Cut(seconds_per_mutant=13, minutes=90, most=96)
PULL_REQUEST_CUT = Cut(seconds_per_mutant=30, minutes=15, most=12)
SCHEDULED = reach.listing(WORKFLOW, "schedule", reach.MAIN)
RELEASED = reach.listing(RELEASE, "push")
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


def steady(green: str, traced: frozenset[str], tree: Tree) -> None:
    """A ValueError where `traced` holds ci's workflow, changed since
    `green` beyond what its jobs do, or its installer, changed since in the
    pin of a tool the mutants jobs install."""
    if CI in traced and reach.outside_jobs(tree.shown(green, CI)) != reach.outside_jobs(tree.shown("HEAD", CI)):
        raise ValueError(f"{CI} changes more than what its jobs do")
    if INSTALLER in traced:
        tools = mutating_tools(tree.shown(green, CI)) | mutating_tools(tree.shown("HEAD", CI))
        before, after = reach.pins(tree.shown(green, INSTALLER)), reach.pins(tree.shown("HEAD", INSTALLER))
        moved = sorted(tool for tool in tools if tool not in after or before.get(tool) != after[tool])
        if moved:
            raise ValueError(f"{INSTALLER} changes the pin of {' '.join(moved)}, which the mutants jobs install")


def mutating_tools(workflow: str) -> frozenset[str]:
    """The tools `workflow`'s mutants jobs install with the installer."""
    return frozenset(tool for name, tools in reach.installs(workflow).items() if name.startswith(MUTATING) for tool in tools)


def since(green: str | None, paths: list[str], metadata: dict, basis: Basis, tree: Tree) -> Scope:
    """The scope of a run from `green`, the commit of the nearest of its
    `basis` runs, `paths`, the paths changed since it, the workspace, and
    `tree`, read where a path whose reach is traced changed."""
    if green is None:
        return whole(f"no {basis.named} is found at this commit or an ancestor, so the whole workspace is mutated")
    crates = reach.members(metadata)
    found = reach.changed(reach.unstamped(green, paths, tree), crates)
    if isinstance(found, str):
        return whole(f"{found} changed since {green} and may reach a build or a test, so the whole workspace is mutated")
    traced, described = reach.Reach(frozenset(), frozenset()), frozenset()
    try:
        described = reach.described(reach.repackaged(green, paths, tree), tree, crates)
        if found.traced:
            steady(green, found.traced, tree)
            traced = reach.reached(green, found.traced, crates, tree)
    except (OSError, subprocess.CalledProcessError, ValueError, TypeError, AttributeError, KeyError) as error:
        told = sorted(found.traced | ({reach.MANIFEST} & set(paths)))
        return whole(f"{' '.join(told)} changed since {green}, and what that reaches could not be told ({error}), so the whole workspace is mutated")
    spreading = reach.dependents(metadata, found.crates | traced.spread | described)
    tests = traced.tested - spreading
    if not spreading | tests:
        return Scope(False, frozenset(), f"no crate changed since {green}, so nothing is mutated")
    said = [f"changed since {green}, with their dependents: {' '.join(sorted(spreading))}"] if spreading else []
    said += [f"their tests reading what changed since {green}: {' '.join(sorted(tests))}"] if tests else []
    return Scope(False, spreading | tests, "; ".join(said))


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
        green, paths = reach.greens(basis, os.environ["GITHUB_REPOSITORY"])
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        return whole(f"the green runs or the history since them could not be read ({error}), so the whole workspace is mutated")
    metadata = json.loads(reach.run("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"))
    return since(green, paths, metadata, basis, Tree(reach.shown, lambda: reach.sources(reach.members(metadata))))


def listed(arguments: list[str]) -> int | None:
    """How many mutants cargo-mutants lists with `arguments`, or none where
    it cannot list them. A diff that changes no Rust source, or no code
    holding a mutant, is listed as nothing at all, and exits 0."""
    try:
        out = reach.run("cargo", "mutants", "--list", "--json", *arguments)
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
    merged = reach.run("git", "merge-base", base, "HEAD").strip()
    into.write_text(reach.run("git", "diff", merged, "HEAD"), encoding="utf-8")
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
