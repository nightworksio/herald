"""Which heavy jobs a run of ci, fuzz or codeql runs (ADR-0145), by what
its change reaches as `reach.py` tells it. A pull request's change is its
diff from its merge base; a push to main's, ci's and fuzz's, the paths
changed since the nearest ancestor a green push or scheduled run of the
same workflow on main ran at. Every other run, codeql's pushes, a run with
no such green run, and a change to ci's, fuzz's or codeql's workflow, to
this script or `reach.py`, or to the toolchain run every heavy job; so does
a change whose reach cannot be told, or a path under deploy/ no job and no
place outside them claims.

A job runs where a member it builds is reached by code compiled into it,
with its dependents; where a member it tests is reached by its tests alone;
where a path it reads changed, or a `[workspace.package]` key it reads,
as `msrv` reads `rust-version`; or where the installer pins a tool it
installs otherwise, or changes beside its pins. A fuzz target runs where a
member it names is so reached, where its source or a module it takes by
`#[path]` changed, or its corpus; and every target, where the harness's
manifest, dictionary or other files changed, or its lock beyond the
crates' version. codeql analyses the workflows and the Action where one of
them changed, and the Rust code where a member is so reached or a fuzz
target runs.

`python3 heavy.py ci|fuzz|codeql` writes to $GITHUB_OUTPUT, for ci, each
job's `true` or `false` by its name; for fuzz, `targets`, the targets that
run as JSON; for codeql, `actions` and `rust`."""
import json
import os
import posixpath
import re
import subprocess
import sys
import tomllib
from typing import Callable, NamedTuple

import reach

CI, FUZZ, CODEQL = "ci", "fuzz", "codeql"
FILES = {CI: "ci.yml", FUZZ: "fuzz.yml", CODEQL: "codeql.yml"}
SCRIPTS = ".github/scripts/"
TOOLCHAIN = "rust-toolchain.toml"
EVERYTHING = frozenset({f"{reach.WORKFLOWS}{file}" for file in FILES.values()}
                       | {f"{SCRIPTS}reach.py", f"{SCRIPTS}heavy.py", TOOLCHAIN})
MAIN = f"refs/heads/{reach.MAIN}"
DEPLOY = "deploy/"
FUZZ_DIRECTORY = "fuzz/"
FUZZ_MANIFEST = f"{FUZZ_DIRECTORY}Cargo.toml"
FUZZ_CORPUS = f"{FUZZ_DIRECTORY}corpus/"
FUZZER = "herald-fuzz"
FUZZ_JOB = "fuzz"
ACTION_FILES = frozenset({"action.yml", "action.yaml"})
NAMED_CRATE = re.compile(r"\b(herald_\w+)")
MODULE_PATH = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
UNTOLD = (OSError, subprocess.CalledProcessError, ValueError, TypeError, AttributeError, KeyError)


class Every(NamedTuple):
    """Every workspace member but `but`."""
    but: frozenset[str]

    def __contains__(self, name: object) -> bool:
        return name not in self.but


class Job(NamedTuple):
    """A heavy job of ci: the members it builds, `crates`; whether it runs
    their tests, `tests`; the paths it reads beside them, `reads`, a
    directory by its trailing `/`; the ids of ci.yml's jobs it is, each
    running by its output and installing its tools, `ids`; and the root
    manifest's `[workspace.package]` keys it reads, `keys`."""
    crates: frozenset[str] | Every
    tests: bool
    reads: tuple[str, ...]
    ids: tuple[str, ...]
    keys: frozenset[str] = frozenset()


WEB_HOSTS = (
    "deploy/build.sh", "deploy/databases.mjs", "deploy/files.mjs", "deploy/host.mjs", "deploy/streams.mjs",
    "deploy/vetted.mjs", "deploy/deno/", "deploy/node/", "deploy/worker/", "deploy/tests/",
)
CI_JOBS = {
    "compute": Job(frozenset({"herald-wasi", "herald-pieces-writer", "herald-fastly"}), True,
                   ("deploy/tests/", "deploy/component/", "deploy/spin/", "deploy/fastly/",
                    "crates/herald-crypto/fixtures/rsa-2048-pkcs8.test.hex"), ("compute",)),
    "wasm": Job(frozenset({"herald-wasm"}), True, WEB_HOSTS, ("wasm",)),
    "image": Job(frozenset({"herald"}), False,
                 ("Containerfile", f"{SCRIPTS}image-smoke.sh", f"{SCRIPTS}apt.sh", "deploy/compose/",
                  "deploy/kubernetes/", "deploy/helm/", "deploy/image/"), ("image",)),
    "msrv": Job(Every(frozenset({"herald-live"})), True, (), ("msrv",), frozenset({"rust-version"})),
    "coverage": Job(Every(frozenset({"herald-fastly", "herald-live"})), True, (), ("coverage",)),
    "dogfood": Job(frozenset({"herald"}), False,
                   ("action.yml", ".github/action/", ".github/dogfood/", f"{SCRIPTS}fixture_server.py"),
                   ("dogfood-markers", "dogfood-actions-cache")),
}
UNRUN = ("deploy/README.md", "deploy/azure/", "deploy/lambda/", "deploy/tools/")


class Change(NamedTuple):
    """What a run's change reaches: the members reached by code compiled
    into them, with every member depending on one, `built`; those reached
    by their tests alone, `tested`; the paths it changes, but a version the
    release stamps alone, `paths`; the tools the installer pins otherwise,
    `tools`; whether the fuzz harness's lock changed beyond the crates'
    version, `relocked`; the workspace's members, `members`; and the
    `[workspace.package]` keys changed that change no compiled code,
    `keys`."""
    built: frozenset[str]
    tested: frozenset[str]
    paths: frozenset[str]
    tools: frozenset[str]
    relocked: bool
    members: frozenset[str]
    keys: frozenset[str] = frozenset()


def claimed(path: str, reads: tuple[str, ...]) -> bool:
    """Whether `path` is one of `reads` or under a directory of them."""
    return any(path == read or (read.endswith("/") and path.startswith(read)) for read in reads)


def unpinned(installer: str) -> tuple[str, ...]:
    """The lines of `installer`, install-tool.sh, outside its `case "$tool"`."""
    lines, inside = [], False
    for line in installer.splitlines():
        if line == 'case "$tool" in':
            inside = True
        elif line == "esac":
            inside = False
        elif not inside:
            lines.append(line)
    return tuple(lines)


def moved(before: str, after: str) -> frozenset[str]:
    """The tools `after`, install-tool.sh, pins otherwise than `before`
    does, and every tool either pins where it changes beside its pins."""
    old, new = reach.pins(before), reach.pins(after)
    if unpinned(before) != unpinned(after):
        return frozenset(old.keys() | new.keys())
    return frozenset(tool for tool in old.keys() | new.keys() if old.get(tool) != new.get(tool))


def change(base: str, paths: list[str], metadata: dict, tree: reach.Tree) -> Change | str:
    """What the change since `base` to `paths` reaches in the workspace
    `metadata` names, reading `tree` where a path whose reach is traced
    changed; or why every heavy job runs."""
    named = sorted(EVERYTHING.intersection(paths))
    if named:
        return f"{named[0]} changed since {base}"
    crates = reach.members(metadata)
    given, paths = paths, reach.unstamped(base, paths, tree)
    found = reach.changed(paths, crates)
    if isinstance(found, str):
        return f"{found} changed since {base} and may reach a build or a test"
    try:
        keys = reach.repackaged(base, given, tree)
        described = reach.described(keys, tree, crates)
        traced = reach.reached(base, found.traced, crates, tree) if found.traced else reach.Reach(frozenset(), frozenset())
        tools = moved(tree.shown(base, reach.INSTALLER), tree.shown("HEAD", reach.INSTALLER)) if reach.INSTALLER in paths else frozenset()
        relocked = reach.FUZZ_LOCK in paths and bool(
            reach.lockfile(tree.shown(base, reach.FUZZ_LOCK), tree.shown("HEAD", reach.FUZZ_LOCK), frozenset(crates.values()) | {FUZZER}))
    except UNTOLD as error:
        return f"what the change since {base} reaches could not be told ({error})"
    built = reach.dependents(metadata, found.crates | traced.spread | described)
    return Change(built, traced.tested - built, frozenset(paths), tools, relocked, frozenset(crates.values()), keys)


def unclaimed(path: str) -> bool:
    """Whether `path` is under deploy/ and neither a job nor `UNRUN` claims it."""
    return path.startswith(DEPLOY) and not claimed(path, UNRUN + tuple(read for job in CI_JOBS.values() for read in job.reads))


def runs(job: Job, found: Change, installed: frozenset[str]) -> bool:
    """Whether `job`, which installs `installed`, runs for `found`."""
    return (any(name in job.crates for name in found.built)
            or (job.tests and any(name in job.crates for name in found.tested))
            or any(claimed(path, job.reads) for path in found.paths)
            or bool(installed & found.tools) or bool(job.keys & found.keys))


def ci_jobs(found: Change | str, workflow: str) -> dict[str, bool]:
    """Whether each of ci's heavy jobs runs, ci's workflow being `workflow`."""
    if isinstance(found, str) or any(unclaimed(path) for path in found.paths):
        return dict.fromkeys(CI_JOBS, True)
    installed = reach.installs(workflow)
    return {
        name: runs(job, found, frozenset(tool for job_id in job.ids for tool in installed.get(job_id, ())))
        for name, job in CI_JOBS.items()
    }


class Target(NamedTuple):
    """A fuzz target: its `name`; its source and the modules it takes by
    `#[path]`, by their paths from the root, `files`; and the members they
    name, `crates`."""
    name: str
    files: frozenset[str]
    crates: frozenset[str]


def targets(read: Callable[[str], str], names: frozenset[str]) -> list[Target]:
    """Each target the fuzz harness's manifest declares, as `read` shows
    the files at the run's commit; `names`, the workspace's members."""
    found = []
    for binary in tomllib.loads(read(FUZZ_MANIFEST)).get("bin", []):
        source = posixpath.normpath(posixpath.join(FUZZ_DIRECTORY, binary["path"]))
        text = read(source)
        modules = [posixpath.normpath(posixpath.join(posixpath.dirname(source), module)) for module in MODULE_PATH.findall(text)]
        texts = [text, *(read(module) for module in modules)]
        crates = {name.replace("_", "-") for body in texts for name in NAMED_CRATE.findall(body)} & names
        found.append(Target(binary["name"], frozenset({source, *modules}), frozenset(crates)))
    return found


def fuzzed(found: Change | str, all_targets: list[Target], workflow: str) -> list[str]:
    """The targets of `all_targets` that run, fuzz's workflow being `workflow`."""
    if isinstance(found, str):
        return [target.name for target in all_targets]
    owned = {path for target in all_targets for path in target.files}
    harness = {path for path in found.paths if path.startswith(FUZZ_DIRECTORY) and path != reach.FUZZ_LOCK}
    shared = found.relocked or bool(reach.installs(workflow).get(FUZZ_JOB, frozenset()) & found.tools) or any(
        path not in owned and not path.startswith(FUZZ_CORPUS) for path in harness)
    return [target.name for target in all_targets if shared or aimed(target, found)]


def aimed(target: Target, found: Change) -> bool:
    """Whether `found` reaches `target` itself: a member it names, a file
    it compiles, or its corpus."""
    corpus = f"{FUZZ_CORPUS}{target.name}/"
    return bool(target.crates & found.built or target.files & found.paths) or any(path.startswith(corpus) for path in found.paths)


def analysed(found: Change | str, fuzzing: list[str]) -> dict[str, bool]:
    """Whether codeql analyses the workflows and the Action, and the Rust
    code, `fuzzing` being the fuzz targets that run."""
    if isinstance(found, str):
        return {"actions": True, "rust": True}
    actions = any(path.startswith(reach.WORKFLOWS) or posixpath.basename(path) in ACTION_FILES for path in found.paths)
    return {"actions": actions, "rust": bool(found.built or fuzzing)}


def measured(name: str, event: str, ref: str, base: str) -> Change | str:
    """What the change of a run of workflow `name` on `event` at `ref`
    reaches, `base` being a pull request's base; or why every heavy job
    runs."""
    if event == "pull_request":
        try:
            since = reach.run("git", "merge-base", base, "HEAD").strip()
            paths = reach.diff(since)
        except (OSError, subprocess.CalledProcessError) as error:
            return f"the pull request's diff could not be read ({error})"
    elif event == "push" and ref == MAIN and name == CODEQL:
        return "codeql analyses each push to main whole, the base of the pull requests after it"
    elif event == "push" and ref == MAIN:
        file = FILES[name]
        basis = reach.Basis(f"green push or scheduled run of {file} on main",
                            (reach.listing(file, "push", reach.MAIN), reach.listing(file, "schedule", reach.MAIN)))
        try:
            since, paths = reach.greens(basis, os.environ["GITHUB_REPOSITORY"])
        except (OSError, subprocess.CalledProcessError, json.JSONDecodeError, KeyError) as error:
            return f"the green runs or the history since them could not be read ({error})"
        if since is None:
            return f"no {basis.named} is found at this commit or an ancestor"
    else:
        return f"a {event or 'called'} run on {ref} is neither a pull request nor a push to main"
    try:
        metadata = json.loads(reach.run("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"))
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        return f"the workspace could not be read ({error})"
    return change(since, paths, metadata, reach.Tree(reach.shown, lambda: reach.sources(reach.members(metadata))))


def read_file(path: str) -> str:
    return (reach.ROOT / path).read_text(encoding="utf-8")


def decided(name: str, found: Change | str, read: Callable[[str], str]) -> dict[str, str]:
    """The outputs of workflow `name`'s run for `found`, as `read` shows
    the files at the run's commit."""
    if name == CI:
        return {job: str(running).lower() for job, running in ci_jobs(found, read(reach.CI)).items()}
    names = found.members if isinstance(found, Change) else frozenset()
    fuzzing = fuzzed(found, targets(read, names), read(f"{reach.WORKFLOWS}{FILES[FUZZ]}"))
    if name == FUZZ:
        return {"targets": json.dumps(fuzzing, separators=(",", ":"))}
    return {language: str(running).lower() for language, running in analysed(found, fuzzing).items()}


def said(found: Change | str, outputs: dict[str, str]) -> str:
    """What the run says of `found` and the `outputs` it decides."""
    if isinstance(found, str):
        return f"{found}, so every heavy job runs"
    reached = " ".join(sorted(found.built | found.tested)) or "no member"
    return f"the change reaches {reached}; " + "; ".join(f"{name}: {value}" for name, value in outputs.items())


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in FILES:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    workflow = sys.argv[1]
    measure = measured(workflow, os.environ.get("EVENT", ""), os.environ.get("REF", ""), os.environ.get("BASE", ""))
    decision = decided(workflow, measure, read_file)
    print(said(measure, decision))
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for key, value in decision.items():
            output.write(f"{key}={value}\n")
