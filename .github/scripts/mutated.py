"""What a ci run mutates (ADR-0070). A pull request, a run started by hand
and the weekly run mutate the whole workspace, a pull request's narrowed to
its diff by its shards. The nightly run mutates the crates changed since the
nearest ancestor a green scheduled run on main ran at, and every crate
depending on one; a release's gate, the crates changed since the nearest
ancestor a green scheduled run or a green release ran at, and every crate
depending on one. Outside the crates, a change to Cargo.lock mutates the
members depending, directly or through others, on a package it adds or
changes in its version, source, checksum or dependencies, a package removed
changing those of the one that depended on it; a change to the root
Cargo.toml's `[workspace.dependencies]`, the members inheriting an entry
changed; each with every crate depending on one. A change to Cargo.lock,
Cargo.toml, ci's workflow, its installer, deny.toml, a file under .docs/ or deploy/,
Markdown outside the directories held unread, the dogfood configs under
.github/ or the Action's tests a crate names, mutates the members whose
code compiled into the crate leads to it by a string literal from the
source's directory, as `include_str!` does, with every crate depending on
one; and, alone, the members whose tests (a source under the crate's
tests/, or a tests.rs or a source under a tests/ directory in src/ whose
module is gated by `#[cfg(test)]`) pass it or a directory holding it, other
than the root, as the first argument of a call taking a path, such as
`PathBuf::from`, `.join` or `include_str!`, from the source's directory, the
crate's or the root, by a literal or a constant of the crate holding one,
and whose sources name it by its whole path from the root, through a
directory; cargo reads Cargo.lock with Cargo.toml. A version changed, in a
member's Cargo.lock entry alone or as `[workspace.package]`'s, reaches no
crate by itself, nor does ci's workflow changed only in what its jobs do,
or its installer but in a pin of a tool the mutants jobs install, beyond
its readers. Where no such run is found, a change outside the crates may
reach a build or a test, the root Cargo.toml changes anything else, ci's
workflow changes its top level or its jobs' names, the installer a pin of
a tool the mutants jobs install, or Cargo.lock, a manifest, the workflow or
the installer cannot be read, they mutate the whole workspace too. A push
to main mutates nothing. A run started by hand may name one shard, as K/N,
and a regular expression of the mutants it mutates, as cargo-mutants'
`--re` reads it (which keeps every mutant deleting a struct field); it then
runs only those, and no runtime job. It runs on every event, and writes the
scope to $GITHUB_OUTPUT: `shards` (the cargo-mutants arguments naming what the shards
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
import posixpath
import re
import subprocess
import sys
import tomllib
from collections import defaultdict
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
EXCLUDED = ("crates/herald-wasm/src/js/**",) + tuple(f"crates/{name}/**" for name in sorted(UNSHARDED))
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


WHOLE_CUT = Cut(seconds_per_mutant=13, minutes=90, most=96)
PULL_REQUEST_CUT = Cut(seconds_per_mutant=30, minutes=15, most=12)
UNREAD_DIRECTORIES = (".github/", "fuzz/")
FOLLOWED = (
    ".docs/",
    "deploy/",
    ".github/dogfood/",
    ".github/herald/",
    ".github/scripts/test_action.py",
    ".github/scripts/test_action_deno.py",
    ".github/scripts/test_action_deploy.py",
)
DOCUMENTATION = ".md"
UNREAD_FILES = frozenset({
    ".editorconfig", ".gitattributes", ".gitignore", ".gitleaks.toml",
    ".markdownlint.jsonc", ".sonarcloud.properties", "Containerfile", "LICENSE-APACHE",
    "LICENSE-MIT", "action.yml", "cliff.toml", "lychee.toml", "osv-scanner.toml", "typos.toml",
})
LOCK = "Cargo.lock"
MANIFEST = "Cargo.toml"
CI = f".github/workflows/{WORKFLOW}"
INSTALLER = ".github/scripts/install-tool.sh"
MUTATING = "mutants"
NAMED_FILES = frozenset({"deny.toml"})
TRACED = NAMED_FILES | {LOCK, MANIFEST, CI, INSTALLER}
DEPENDENCY_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")
PATH_CALLS = (
    "include_str!", "include_bytes!", "PathBuf::from", "Path::new", ".join", "read_to_string", "read_dir",
    "fs::read", "File::open", "canonicalize", "current_dir", "manifest_path",
)
CALLED = "|".join(re.escape(call) for call in PATH_CALLS)
PATH_CALL = re.compile(rf'(?:{CALLED})\(\s*(?:r?"([^"\s]*)"|&?\s*(?:[A-Za-z_]\w*::)*([A-Z][A-Z0-9_]*)\s*[,)])')
LITERAL = re.compile(r'(?="([^"\s]*)")')
CONSTANT = re.compile(r'\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&(?:\'static\s+)?str\s*=\s*r?"([^"\s]*)"')
JOB = re.compile(r" {2}([A-Za-z_][A-Za-z0-9_-]*):\s*(?:#.*)?")
INSTALLS = re.compile(r"install-tool\.sh\s+([A-Za-z0-9_-]+)")
PIN = re.compile(r" {2}([^\s#*][^#]*)\)")
REFERENCE = re.compile(r"(\S+)(?: (\S+))?(?: \((\S+)\))?")
TEST_MODULE = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod tests\s*;")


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
    if followed(path):
        return False
    return path in UNREAD_FILES or path.startswith(UNREAD_DIRECTORIES)


def followed(path: str) -> bool:
    """Whether the reach of `path`, outside every crate, is traced: the
    lockfile, the root manifest, ci's workflow, its installer and the named
    files; the documentation, the deployments and the Action's tests and
    configs that only the crates' sources read; and Markdown outside the
    directories held unread."""
    if path in TRACED or path.startswith(FOLLOWED) or f"{path}/" in FOLLOWED:
        return True
    return path.endswith(DOCUMENTATION) and not path.startswith(UNREAD_DIRECTORIES)


def home(path: str, crates: dict[str, str]) -> str | None:
    """The directory of the workspace member holding `path`, if one does."""
    return next((directory for directory in crates if path.startswith(directory)), None)


class Changes(NamedTuple):
    """The crates a diff changes, and the paths it changes outside them
    whose reach is traced."""
    crates: frozenset[str]
    traced: frozenset[str]


def changed(paths: list[str], crates: dict[str, str]) -> Changes | str:
    """What `paths` change, or the first path that may reach a build or a
    test outside every crate and is not traced."""
    found, traced = set(), set()
    for path in paths:
        directory = home(path, crates)
        if directory is not None:
            found.add(crates[directory])
        elif followed(path):
            traced.add(path)
        elif not unread(path):
            return path
    return Changes(frozenset(found), frozenset(traced))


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


class Tree(NamedTuple):
    """How a run reads the workspace beside the paths changed: `shown`, a
    file's text at a commit, and `sources`, each member's Rust source's text
    at the run's commit by its path from the root."""
    shown: Callable[[str, str], str]
    sources: Callable[[], dict[str, str]]


def tested(source: str, directory: str, sources: dict[str, str]) -> bool:
    """Whether `source`, a Rust source of the member at `directory`, is
    compiled for the crate's own tests alone: one under its `tests/`, or,
    under its `src/`, a `tests.rs` or one under a `tests/` directory whose
    module the file declaring it gates with `#[cfg(test)]`."""
    parts = source.removeprefix(directory).split("/")
    if parts[0] == "tests":
        return True
    if parts[0] != "src" or ("tests" not in parts[1:-1] and parts[-1] != "tests.rs"):
        return False
    above = "/".join(parts[1:parts.index("tests", 1)] if "tests" in parts[1:-1] else parts[1:-1])
    declaring = [f"{above}.rs", f"{above}/mod.rs"] if above else ["lib.rs", "main.rs"]
    return any(TEST_MODULE.search(sources.get(f"{directory}src/{name}", "")) for name in declaring)


class Readers(NamedTuple):
    """The workspace members reading a file: `compiled`, by code compiled
    into the crate, and `tested`, by its tests alone."""
    compiled: frozenset[str]
    tested: frozenset[str]


class Reads(NamedTuple):
    """What the members' sources read, by the path from the root each
    leads to: `built`, a file code compiled into a member leads to;
    `run`, a file or a directory its tests pass as a path; and `named`, a
    file its sources name by its whole path from the root, through a
    directory."""
    built: dict[str, frozenset[str]]
    run: dict[str, frozenset[str]]
    named: dict[str, frozenset[str]]


def indexed(sources: dict[str, str], crates: dict[str, str]) -> Reads:
    """What `sources`, the members' Rust sources by their paths from the
    root, read. Code compiled into a crate reads a file of the repository
    only as it is built, by a string literal leading to the file from the
    source's directory, as `include_str!` does. A crate's tests read as they
    run: a file or a directory, other than the root, a string literal names
    from the source's directory, the crate's or the root, where the
    literal, or a constant of the crate holding one, is the first argument
    of a call taking a path (`PATH_CALLS`); and a file a literal in any of
    the crate's sources names by its whole path from the root, through a
    directory, as a table of paths a test joins to the root does. A bare
    name, such as "README.md", names a file of whichever directory the code
    works in."""
    held = constants(sources, crates)
    reads = (defaultdict(set), defaultdict(set), defaultdict(set))
    for source, text in sources.items():
        directory = home(source, crates)
        if directory is None:
            continue
        for found, paths in zip(reads, read_in(source, text, directory, sources, held[directory])):
            for path in paths:
                found[path].add(crates[directory])
    return Reads(*(frozen(found) for found in reads))


class Paths(NamedTuple):
    """The paths from the root one source reads, as `Reads` holds them."""
    built: frozenset[str]
    run: frozenset[str]
    named: frozenset[str]


def read_in(source: str, text: str, directory: str, sources: dict[str, str], held: dict[str, set[str]]) -> Paths:
    """The paths from the root `text`, the source `source` of the member at
    `directory`, reads, as `indexed` tells; `held`, its crate's constants."""
    literals = [found.group(1) for found in LITERAL.finditer(text)]
    named = frozenset(posixpath.normpath(literal) for literal in literals if from_root(literal))
    if tested(source, directory, sources):
        bases = (posixpath.dirname(source), directory, ".")
        run = frozenset(posixpath.normpath(posixpath.join(base, literal)) for literal in passed(text, held) for base in bases)
        return Paths(frozenset(), run, named)
    built = frozenset(posixpath.normpath(posixpath.join(posixpath.dirname(source), literal)) for literal in literals)
    return Paths(built, frozenset(), named)


def from_root(literal: str) -> bool:
    """Whether `literal` names a path by its whole way from the root,
    through a directory."""
    return "/" in literal.strip("/") and not literal.startswith(("/", "./", "../"))


def constants(sources: dict[str, str], crates: dict[str, str]) -> defaultdict[str, defaultdict[str, set[str]]]:
    """The string literals each member's constants of type `&str` hold, by
    the member's directory and the constant's name."""
    held = defaultdict(lambda: defaultdict(set))
    for source, text in sources.items():
        directory = home(source, crates)
        for found in CONSTANT.finditer(text) if directory is not None else ():
            held[directory][found.group(1)].add(found.group(2))
    return held


def passed(text: str, held: dict[str, set[str]]) -> list[str]:
    """The literals `text` passes as the first argument of a call taking a
    path, itself or through one of `held`, its crate's constants."""
    return [
        literal
        for found in PATH_CALL.finditer(text)
        for literal in ({found.group(1)} if found.group(1) is not None else held.get(found.group(2), set()))
    ]


def frozen(reads: dict[str, set[str]]) -> dict[str, frozenset[str]]:
    return {path: frozenset(names) for path, names in reads.items()}


def read_by(reads: Reads, path: str) -> Readers:
    """The members `reads` shows reading `path`, a file from the root: by
    code compiled into them, or by their tests alone, which read a
    directory holding it too, but the root."""
    compiled = reads.built.get(path, frozenset())
    tests = set(reads.named.get(path, frozenset()))
    for place in {path, *above(path)}:
        tests |= reads.run.get(place, frozenset())
    return Readers(compiled, frozenset(tests - compiled))


def readers(sources: dict[str, str], crates: dict[str, str], path: str) -> Readers:
    """The workspace members whose sources, `sources`, read `path`, a file
    from the root, as `indexed` tells."""
    return read_by(indexed(sources, crates), path)


def above(path: str) -> set[str]:
    """The directories holding `path`, but the root."""
    holding, directory = set(), posixpath.dirname(path)
    while directory:
        holding.add(directory)
        directory = posixpath.dirname(directory)
    return holding


class Locked(NamedTuple):
    """A Cargo.lock: what it says beside its packages, and each package it
    locks by its name, version and source, empty for a path."""
    rest: dict
    packages: dict[tuple[str, str, str], dict]


def well_formed(entry: object) -> bool:
    """Whether `entry` is a Cargo.lock package naming itself, its version,
    its source if it has one, and the packages it depends on."""
    return (
        isinstance(entry, dict)
        and isinstance(entry.get("name"), str)
        and isinstance(entry.get("version"), str)
        and isinstance(entry.get("source", ""), str)
        and isinstance(entry.get("dependencies", []), list)
        and all(isinstance(reference, str) for reference in entry.get("dependencies", []))
    )


def locked(text: str) -> Locked:
    """`text`, a Cargo.lock, read; a ValueError where it does not hold one."""
    document = tomllib.loads(text)
    entries = document.pop("package", [])
    if not isinstance(entries, list) or not all(well_formed(entry) for entry in entries):
        raise ValueError(f"{LOCK} holds a package it does not name with its version")
    packages = {(entry["name"], entry["version"], entry.get("source", "")): entry for entry in entries}
    if len(packages) < len(entries):
        raise ValueError(f"{LOCK} locks a package twice")
    return Locked(document, packages)


def parents(packages: dict[tuple[str, str, str], dict]) -> dict[tuple[str, str, str], set[tuple[str, str, str]]]:
    """Each of `packages`, a Cargo.lock's, by those depending on it; a
    ValueError where a dependency names no one package of them."""
    named = defaultdict(list)
    for key in packages:
        named[key[0]].append(key)
    found = defaultdict(set)
    for key, entry in packages.items():
        for reference in entry.get("dependencies", []):
            parts = REFERENCE.fullmatch(reference)
            meant = [
                candidate for candidate in named[parts.group(1)]
                if parts.group(2) in (None, candidate[1]) and parts.group(3) in (None, candidate[2])
            ] if parts else []
            if len(meant) != 1:
                raise ValueError(f"{LOCK} names {reference!r} as a dependency, which is no one package it locks")
            found[meant[0]].add(key)
    return found


def lockfile(before: str, after: str, names: frozenset[str]) -> frozenset[str]:
    """The workspace members, `names`, that `after`, a Cargo.lock, has
    depend, directly or through others, on a package it locks otherwise than
    `before` does, added or changed in its version, source, checksum or
    dependencies, a package removed changing those of the one depending on
    it. A member's own entry changed in its version alone reaches nothing."""
    old, new = locked(before), locked(after)
    if old.rest != new.rest:
        raise ValueError(f"{LOCK} changes more than its packages")
    own = {key[0]: entry for key, entry in old.packages.items() if key[0] in names and not key[2]}
    moved = set()
    for key, entry in new.packages.items():
        if old.packages.get(key) == entry:
            continue
        previous = own.get(key[0]) if key[0] in names and not key[2] else None
        if previous is None or previous | {"version": ""} != entry | {"version": ""}:
            moved.add(key)
    above = parents(new.packages)
    reached, frontier = set(moved), list(moved)
    while frontier:
        for parent in above[frontier.pop()] - reached:
            reached.add(parent)
            frontier.append(parent)
    return frozenset(key[0] for key in reached if key[0] in names and not key[2])


def bare(manifest: dict) -> dict:
    """`manifest`, the root Cargo.toml, without `[workspace.dependencies]`
    and `[workspace.package]`'s version."""
    workspace = dict(manifest.get("workspace", {}))
    workspace.pop("dependencies", None)
    workspace["package"] = {field: value for field, value in workspace.get("package", {}).items() if field != "version"}
    return manifest | {"workspace": workspace}


def manifested(before: str, after: str) -> frozenset[str]:
    """The `[workspace.dependencies]` entries `after`, the root Cargo.toml,
    adds, removes or changes since `before`; a ValueError where it changes
    anything else but `[workspace.package]`'s version, which reaches
    nothing."""
    old, new = tomllib.loads(before), tomllib.loads(after)
    if bare(old) != bare(new):
        raise ValueError(f"{MANIFEST} changes more than its workspace's version and dependencies")
    held, holds = (document.get("workspace", {}).get("dependencies", {}) for document in (old, new))
    return frozenset(name for name in held.keys() | holds.keys() if held.get(name) != holds.get(name))


def inherited(manifest: dict) -> frozenset[str]:
    """The `[workspace.dependencies]` entries `manifest`, a member's
    Cargo.toml, inherits, as any kind of dependency, on any target."""
    tables = [manifest, *manifest.get("target", {}).values()]
    return frozenset(
        name
        for table in tables
        for kind in DEPENDENCY_TABLES
        for name, dependency in table.get(kind, {}).items()
        if isinstance(dependency, dict) and dependency.get("workspace") is True
    )


class Reach(NamedTuple):
    """What the paths outside the crates whose reach is traced reach: the
    crates mutated with their dependents, `spread`, and those mutated
    alone, `tested`, whose tests read a path changed."""
    spread: frozenset[str]
    tested: frozenset[str]


def reached(green: str, traced: frozenset[str], crates: dict[str, str], tree: Tree) -> Reach:
    """What the changes since `green` to `traced`, the paths outside the
    crates whose reach is traced, reach. Cargo reads Cargo.lock with
    Cargo.toml, so a crate reading the manifest reads the lock too."""
    steady(green, traced, tree)
    reads = indexed(tree.sources(), crates)
    read = [read_by(reads, path) for path in traced | ({MANIFEST} if LOCK in traced else set())]
    spread = {name for found in read for name in found.compiled}
    tests = {name for found in read for name in found.tested}
    if LOCK in traced:
        spread |= lockfile(tree.shown(green, LOCK), tree.shown("HEAD", LOCK), frozenset(crates.values()))
    if MANIFEST in traced:
        entries = manifested(tree.shown(green, MANIFEST), tree.shown("HEAD", MANIFEST))
        if entries:
            spread |= {
                name for directory, name in crates.items()
                if inherited(tomllib.loads(tree.shown("HEAD", directory + MANIFEST))) & entries
            }
    return Reach(frozenset(spread), frozenset(tests))


def steady(green: str, traced: frozenset[str], tree: Tree) -> None:
    """A ValueError where `traced` holds ci's workflow, changed since
    `green` beyond what its jobs do, or its installer, changed since in the
    pin of a tool the mutants jobs install."""
    if CI in traced and outside_jobs(tree.shown(green, CI)) != outside_jobs(tree.shown("HEAD", CI)):
        raise ValueError(f"{CI} changes more than what its jobs do")
    if INSTALLER in traced:
        tools = mutating_tools(tree.shown(green, CI)) | mutating_tools(tree.shown("HEAD", CI))
        before, after = pins(tree.shown(green, INSTALLER)), pins(tree.shown("HEAD", INSTALLER))
        moved = sorted(tool for tool in tools if tool not in after or before.get(tool) != after[tool])
        if moved:
            raise ValueError(f"{INSTALLER} changes the pin of {' '.join(moved)}, which the mutants jobs install")


def sections(workflow: str) -> tuple[list[str], dict[str, list[str]]]:
    """`workflow`, a GitHub Actions workflow: each line of its top level but
    its `jobs:`, and each job's lines by its name. Blank lines and comments
    say nothing. A ValueError where it holds no `jobs:`."""
    top, jobs, job, inside, held = [], {}, None, False, False
    for line in workflow.splitlines():
        content = line.rstrip()
        if not content.strip() or content.lstrip().startswith("#"):
            continue
        if not content[0].isspace():
            inside = content.split(" #", 1)[0] == "jobs:"
            held = held or inside
        if not inside:
            top.append(content)
        elif named := JOB.fullmatch(content):
            job = jobs.setdefault(named.group(1), [])
        elif job is not None:
            job.append(content)
    if not held:
        raise ValueError(f"{CI} holds no jobs")
    return top, jobs


def outside_jobs(workflow: str) -> tuple[tuple[str, ...], frozenset[str]]:
    """What `workflow` says outside what its jobs do: its top level, and the
    names of its jobs."""
    top, jobs = sections(workflow)
    return tuple(top), frozenset(jobs)


def mutating_tools(workflow: str) -> frozenset[str]:
    """The tools `workflow`'s mutants jobs install with the installer."""
    _, jobs = sections(workflow)
    return frozenset(
        found.group(1)
        for name, lines in jobs.items() if name.startswith(MUTATING)
        for line in lines for found in INSTALLS.finditer(line)
    )


def pins(installer: str) -> dict[str, tuple[str, ...]]:
    """Each tool `installer`, install-tool.sh, pins, with the lines of its
    branch of the script's `case "$tool"`."""
    pinned, tools, branch, inside = {}, (), [], False
    for line in installer.splitlines():
        if line == 'case "$tool" in':
            inside = True
        elif line == "esac":
            inside = False
        elif inside and (label := PIN.fullmatch(line)):
            tools, branch = tuple(tool.strip() for tool in label.group(1).split("|")), []
        elif inside and line == "    ;;":
            pinned |= dict.fromkeys(tools, tuple(branch))
            tools = ()
        elif inside:
            branch.append(line)
    return pinned


def nearest_green(runs: list[dict], ancestry: list[str]) -> str | None:
    """The nearest commit of `ancestry`, the run's own commit and its
    ancestors, each before its parents, that one of `runs` ran at."""
    ran = {entry["head_sha"] for entry in runs}
    return next((sha for sha in ancestry if sha in ran), None)


def since(green: str | None, paths: list[str], metadata: dict, basis: Basis, tree: Tree) -> Scope:
    """The scope of a run from `green`, the commit of the nearest of its
    `basis` runs, `paths`, the paths changed since it, the workspace, and
    `tree`, read where a path whose reach is traced changed."""
    if green is None:
        return whole(f"no {basis.named} is found at this commit or an ancestor, so the whole workspace is mutated")
    crates = members(metadata)
    found = changed(paths, crates)
    if isinstance(found, str):
        return whole(f"{found} changed since {green} and may reach a build or a test, so the whole workspace is mutated")
    reach = Reach(frozenset(), frozenset())
    if found.traced:
        try:
            reach = reached(green, found.traced, crates, tree)
        except (OSError, subprocess.CalledProcessError, ValueError, TypeError, AttributeError, KeyError) as error:
            return whole(f"{' '.join(sorted(found.traced))} changed since {green}, and what that reaches could not be told ({error}), so the whole workspace is mutated")
    spreading = dependents(metadata, found.crates | reach.spread)
    tests = reach.tested - spreading
    if not spreading | tests:
        return Scope(False, frozenset(), f"no crate changed since {green}, so nothing is mutated")
    said = [f"changed since {green}, with their dependents: {' '.join(sorted(spreading))}"] if spreading else []
    said += [f"their tests reading what changed since {green}: {' '.join(sorted(tests))}"] if tests else []
    return Scope(False, spreading | tests, "; ".join(said))


def run(*command: str) -> str:
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def shown(revision: str, path: str) -> str:
    """`path`'s text at `revision`."""
    return run("git", "show", f"{revision}:{path}")


def sources(crates: dict[str, str]) -> dict[str, str]:
    """Each Rust source of the members in `crates`, by its path from the root."""
    return {
        path.relative_to(ROOT).as_posix(): path.read_text(encoding="utf-8")
        for directory in crates
        for path in (ROOT / directory).rglob("*.rs")
    }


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
    return since(green, paths, metadata, basis, Tree(shown, lambda: sources(members(metadata))))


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
