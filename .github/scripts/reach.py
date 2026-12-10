"""What a change reaches (ADR-0070, ADR-0145): the workspace members a diff
changes, with every member depending on one, and the members whose tests
alone read a path it changes outside them. `mutated.py` mutates by it, and
`heavy.py` runs ci's, fuzz's and codeql's heavy jobs by it.

A file the release stamps with the crates' version, changed in that version
alone, is no change: the root Cargo.toml in `[workspace.package]`'s
version, a Cargo.lock in the versions of the packages it builds from a
path, the Helm chart in its `version` and `appVersion`, and the Spin
manifest in its `[application]` version. A `[workspace.package]` key that
changes no compiled code, `PACKAGE_KEYS`, such as `rust-version`, the
licence or the authors, reaches only the members whose sources name the
`CARGO_PKG_` variable it sets; the edition and any other key reach
everything. A path in a member's directory changes the member. Outside the
members, a change to Cargo.lock reaches the members depending, directly or
through others, on a package it adds or changes in its version, source,
checksum or dependencies; a change to the root Cargo.toml's
`[workspace.dependencies]`, the members inheriting an entry changed.
Cargo.lock, Cargo.toml, ci's workflow, its installer, deny.toml, a file
under .docs/ or deploy/, Markdown outside .github/ and fuzz/, the dogfood
configs and the Action's tests a crate names reach the members whose code
compiled into the crate leads to it by a string literal from the source's
directory, as `include_str!` does, with every member depending on one; and,
alone, the members whose tests pass it or a directory holding it, other
than the root, as the first argument of a call taking a path, from the
source's directory, the crate's or the root, by a literal or a constant of
the crate holding one, or whose sources name it by its whole path from the
root, through a directory; cargo reads Cargo.lock with Cargo.toml. No build
and no test reads the other files under .github/ and fuzz/, nor the
licences and hygiene configs; any other path may reach a build or a test,
and reaches everything. Where a run is measured since a green run, the
green runs are read from the GitHub API and the nearest is the first of the
commit and its ancestors one ran at."""
import json
import pathlib
import posixpath
import re
import subprocess
import tomllib
from collections import defaultdict
from typing import Callable, NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUNS_READ = 30
MAIN = "main"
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
WORKFLOWS = ".github/workflows/"
CI = f"{WORKFLOWS}ci.yml"
INSTALLER = ".github/scripts/install-tool.sh"
NAMED_FILES = frozenset({"deny.toml"})
TRACED = NAMED_FILES | {LOCK, MANIFEST, CI, INSTALLER}
FUZZ_LOCK = f"fuzz/{LOCK}"
CHART = "deploy/helm/herald/Chart.yaml"
CHART_VERSIONS = frozenset({"version", "appVersion"})
SPIN = "deploy/spin/spin.toml"
SPIN_APPLICATION = "application"
VERSION = "version"
PACKAGE_KEYS = {
    "rust-version": "CARGO_PKG_RUST_VERSION", "authors": "CARGO_PKG_AUTHORS", "description": "CARGO_PKG_DESCRIPTION",
    "homepage": "CARGO_PKG_HOMEPAGE", "repository": "CARGO_PKG_REPOSITORY", "license": "CARGO_PKG_LICENSE",
    "license-file": "CARGO_PKG_LICENSE_FILE", "readme": "CARGO_PKG_README", "documentation": None, "keywords": None,
    "categories": None, "publish": None, "include": None, "exclude": None,
}
UNCOMPILED = frozenset(PACKAGE_KEYS) | {VERSION}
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
    """The green runs a run takes what changed since: `named`, what they
    are, and `listings`, the GitHub API paths under the repository listing
    them."""
    named: str
    listings: tuple[str, ...]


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
    and the `[workspace.package]` keys that change no compiled code."""
    workspace = dict(manifest.get("workspace", {}))
    workspace.pop("dependencies", None)
    workspace["package"] = {field: value for field, value in workspace.get("package", {}).items() if field not in UNCOMPILED}
    return manifest | {"workspace": workspace}


def manifested(before: str, after: str) -> frozenset[str]:
    """The `[workspace.dependencies]` entries `after`, the root Cargo.toml,
    adds, removes or changes since `before`; a ValueError where it changes
    anything else but the `[workspace.package]` keys that change no
    compiled code, which `repackaged` tells."""
    old, new = tomllib.loads(before), tomllib.loads(after)
    if bare(old) != bare(new):
        raise ValueError(f"{MANIFEST} changes more than its workspace's dependencies and the package keys that change no compiled code")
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


def manifest_unversioned(text: str) -> tuple[dict, bool]:
    """`text`, the root Cargo.toml, without `[workspace.package]`'s version
    and the keys that change no compiled code, which `repackaged` tells
    apart, and whether it holds a version."""
    document = tomllib.loads(text)
    workspace = document.get("workspace", {})
    package = workspace.get("package", {})
    rest = {field: value for field, value in package.items() if field not in UNCOMPILED}
    return document | {"workspace": workspace | {"package": rest}}, VERSION in package


def repackaged(green: str, paths: list[str], tree: Tree) -> frozenset[str]:
    """The `[workspace.package]` keys of `PACKAGE_KEYS`, which change no
    compiled code, that the root Cargo.toml changes since `green`, where
    `paths` holds it; a ValueError where it cannot be read."""
    if MANIFEST not in paths:
        return frozenset()
    old, new = (tomllib.loads(tree.shown(revision, MANIFEST)).get("workspace", {}).get("package", {}) for revision in (green, "HEAD"))
    return frozenset(key for key in PACKAGE_KEYS if old.get(key) != new.get(key))


def described(keys: frozenset[str], tree: Tree, crates: dict[str, str]) -> frozenset[str]:
    """The members whose sources name a `CARGO_PKG_` variable one of
    `keys` sets, which code compiled into them reads as `env!` does."""
    variables = {PACKAGE_KEYS[key] for key in keys} - {None}
    if not variables:
        return frozenset()
    named = re.compile(r"\b(?:" + "|".join(sorted(variables)) + r")\b")
    return frozenset(
        crates[directory] for source, text in tree.sources().items()
        if (directory := home(source, crates)) is not None and named.search(text)
    )


def lock_unversioned(text: str) -> tuple[dict, dict]:
    """`text`, a Cargo.lock, without the version of each package it builds
    from a path."""
    lock = locked(text)
    return lock.rest, {
        (name, version if source else "", source): entry | ({} if source else {VERSION: ""})
        for (name, version, source), entry in lock.packages.items()
    }


def chart_unversioned(text: str) -> tuple[tuple[str, ...], tuple[str, ...]]:
    """`text`, the Helm chart's Chart.yaml, without its top-level `version`
    and `appVersion` lines, and which of the two it holds."""
    lines = text.splitlines()
    rest = tuple(line for line in lines if line.split(":", 1)[0] not in CHART_VERSIONS)
    return rest, tuple(sorted(key for line in lines if (key := line.split(":", 1)[0]) in CHART_VERSIONS))


def spin_unversioned(text: str) -> tuple[dict, bool]:
    """`text`, the Spin manifest, without its `[application]` version, and
    whether it holds one."""
    document = tomllib.loads(text)
    application = document.get(SPIN_APPLICATION, {})
    rest = {key: value for key, value in application.items() if key != VERSION}
    return document | {SPIN_APPLICATION: rest}, VERSION in application


UNVERSIONED: dict[str, Callable[[str], tuple]] = {
    MANIFEST: manifest_unversioned, LOCK: lock_unversioned, FUZZ_LOCK: lock_unversioned,
    CHART: chart_unversioned, SPIN: spin_unversioned,
}


def restamped(green: str, path: str, tree: Tree) -> bool:
    """Whether `path` is a file the release stamps with the crates' version,
    the root Cargo.toml, a Cargo.lock, the Helm chart or the Spin manifest,
    changed since `green` in that version alone; a file that cannot be read
    changed otherwise."""
    unversioned = UNVERSIONED.get(path)
    if unversioned is None:
        return False
    try:
        return unversioned(tree.shown(green, path)) == unversioned(tree.shown("HEAD", path))
    except (OSError, subprocess.CalledProcessError, ValueError, AttributeError):
        return False


def unstamped(green: str, paths: list[str], tree: Tree) -> list[str]:
    """`paths`, changed since `green`, but the files the release stamps
    where their version alone changed."""
    return [path for path in paths if not restamped(green, path, tree)]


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
        raise ValueError("the workflow holds no jobs")
    return top, jobs


def outside_jobs(workflow: str) -> tuple[tuple[str, ...], frozenset[str]]:
    """What `workflow` says outside what its jobs do: its top level, and the
    names of its jobs."""
    top, jobs = sections(workflow)
    return tuple(top), frozenset(jobs)


def installs(workflow: str) -> dict[str, frozenset[str]]:
    """The tools each of `workflow`'s jobs installs with the installer, by
    the job's name."""
    _, jobs = sections(workflow)
    return {name: frozenset(found.group(1) for line in lines for found in INSTALLS.finditer(line)) for name, lines in jobs.items()}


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


def listing(workflow: str, event: str, branch: str | None = None) -> str:
    """The GitHub API path, under the repository, listing the newest green
    runs of `workflow` on `event`, on `branch` alone where one is named."""
    on = f"&branch={branch}" if branch is not None else ""
    return f"actions/workflows/{workflow}/runs?event={event}&status=success{on}&per_page={RUNS_READ}"


def diff(base: str) -> list[str]:
    """The paths changed from `base` to the run's commit."""
    return run("git", "diff", "--name-only", base, "HEAD").splitlines()


def greens(basis: Basis, repository: str) -> tuple[str | None, list[str]]:
    """The commit of the nearest of `basis`' runs, and the paths changed since
    it."""
    runs = [
        entry
        for found in basis.listings
        for entry in json.loads(run("gh", "api", f"repos/{repository}/{found}")).get("workflow_runs", [])
    ]
    green = nearest_green(runs, run("git", "rev-list", "--topo-order", "HEAD").split())
    return green, diff(green) if green is not None else []
