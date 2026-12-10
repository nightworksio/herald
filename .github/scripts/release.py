#!/usr/bin/env python3
"""What the release workflow decides: the next version, its changelog section and its tag.

Usage:
  release.py next       the version the commits since the last tag make, or
                        VERSION where given; writes version=, line=,
                        prerelease=, since= (the nearest tag published as a
                        release), unpublished= (the tags after it never
                        published) and ignored= (git-cliff's pattern for
                        them) lines to $GITHUB_OUTPUT
  release.py prepend    puts the section on stdin at the top of CHANGELOG.md,
                        in place of the sections of the UNPUBLISHED tags,
                        which it names
  release.py notes      prints TAG's section of CHANGELOG.md
  release.py stamp      sets VERSION as the version of the workspace, its
                        crates in each Cargo.lock, the Helm chart and the
                        Spin application
  release.py check-tag  refuses TAG where it is not a version, and writes
                        line= and prerelease= to $GITHUB_OUTPUT
  release.py check-version
                        refuses the binary HERALD where its --version does
                        not name TAG's version
  release.py wasm-archives
                        writes herald-wasm-<name>.tar.gz into DIST for Deno
                        and Cloudflare Workers: the bindings as pkg/, the
                        platform's entry point and every module it imports
                        (ADR-0009), and herald-wasm-worker-models
                        with deploy/pkg-models as its bindings (ADR-0131)
  release.py verify     runs each command SECURITY.md documents for verifying
                        a release against TAG's files in DIST (ADR-0101)

Each refuses with exit code 2 and says why (ADR-0012).

Two halves: the functions below `main` read git, the environment and files,
and the ones above decide from what they read. The deciding half is what
test_release.py tests.
"""
import io
import itertools
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib

VERSION = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?$")

# `type(scope)!: subject`, where the `!` says the change breaks.
SUBJECT = re.compile(r"^(?P<type>[a-z]+)(\([^)]*\))?(?P<breaking>!)?: ")

BREAKING_FOOTER = re.compile(r"^BREAKING[ -]CHANGE: ", re.MULTILINE)

CHANGELOG = "CHANGELOG.md"
HEADER = """# Changelog

Every release of nightworksio/herald. The layout is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions are
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).
"""

LEVELS = ("patch", "minor", "major")
DEPLOY = "deploy"
BINDINGS = "pkg"
MODEL_BINDINGS = "pkg-models"
ARCHIVES = {
    "deno": ("deno", BINDINGS),
    "worker": ("worker", BINDINGS),
    "worker-models": ("worker", MODEL_BINDINGS),
}
CONFIG = "herald.toml"
IMPORTED = re.compile(r"""\b(?:from|import)[\s(]*["'](\.\.?/[^"']+)["']""")
SECURITY = "SECURITY.md"
VERIFYING = "## Verifying a release"
BLOCK = re.compile(r"```sh\n(.*?)```", re.S)
PLACEHOLDER = re.compile(r"<([a-z]+)>")
PACKAGES = (
    "herald",
    "herald-component",
    "herald-component-spin",
    "herald-component-spin-postgres",
    "herald-pieces-writer",
    "charts/herald",
)
SCRIPTS = (".mjs", ".js", ".ts")
SUMS = "SHA256SUMS"
UNSHIPPED = (".sigstore.json", ".spdx.json", ".cdx.json")
FILE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
MANIFEST = "Cargo.toml"
MEMBERS = "crates/*/Cargo.toml"
LOCKS = ("Cargo.lock", "fuzz/Cargo.lock")
CHART = "deploy/helm/herald/Chart.yaml"
SPIN = "deploy/spin/spin.toml"
STAMPED = (MANIFEST, *LOCKS, CHART, SPIN)
BINARY = "herald"
TOML_VERSION = ('version = "', '"')
LOCKED = "[[package]]"


class Refused(Exception):
    """Why the release cannot go ahead, said to the maintainer reading the log."""


def parse(version: str) -> tuple[int, int, int, str]:
    """A version's numbers and its pre-release suffix, empty for a release."""
    matched = VERSION.match(version)
    if matched is None:
        raise Refused(f"{version!r} is not a version; it is X.Y.Z, or X.Y.Z-pre for a pre-release.")
    return int(matched[1]), int(matched[2]), int(matched[3]), matched[4] or ""


def spelled(version: str) -> str:
    major, minor, patch, pre = parse(version)
    return f"{major}.{minor}.{patch}{pre}"


def precedes(earlier: str, later: str) -> bool:
    """Whether `earlier` comes before `later`: a pre-release comes before its release."""
    first, second = parse(earlier), parse(later)
    if first[:3] != second[:3]:
        return first[:3] < second[:3]
    return bool(first[3]) and (not second[3] or first[3] < second[3])


def level(message: str) -> str | None:
    """What one commit asks of the version: a major, a minor, a patch or nothing."""
    subject = SUBJECT.match(message)
    if subject is None:
        return None
    if subject["breaking"] or BREAKING_FOOTER.search(message):
        return "major"
    return {"feat": "minor", "fix": "patch", "perf": "patch"}.get(subject["type"])


def next_version(last: str | None, messages: list[str], given: str) -> str:
    """The version to release: the one given, or the last one moved by the commits since.

    Below 1.0.0 a breaking change is a minor: 1.0.0 is given by hand, as is
    every pre-release.
    """
    if given:
        if last is not None and not precedes(last, given):
            raise Refused(f"{given} is not after {last}.")
        return spelled(given)
    if last is None:
        raise Refused("No release is tagged yet: give the first version by hand.")
    asked = [found for found in map(level, messages) if found is not None]
    if not asked:
        raise Refused(f"Nothing to release: no feat, fix or perf since {last}.")
    major, minor, patch, pre = parse(last)
    if pre:
        return f"{major}.{minor}.{patch}"
    highest = max(asked, key=LEVELS.index)
    if highest == "major" and major > 0:
        return f"{major + 1}.0.0"
    if highest == "patch":
        return f"{major}.{minor}.{patch + 1}"
    return f"{major}.{minor + 1}.0"


def published_since(tags: list[str], published: set[str]) -> tuple[str | None, list[str]]:
    """The nearest of `tags`, the version tags the release is drafted after,
    that is published as a release, and the tags after it, oldest first,
    that never were. A tag stays once pushed, so a release whose tag was
    pushed but never published leaves its version taken and its changes
    to the next release. With none published, none is folded."""
    newest = sorted(tags, key=ordered, reverse=True)
    since = next((tag for tag in newest if tag in published), None)
    return since, newest[: newest.index(since)][::-1] if since is not None else []


def ordered(version: str) -> tuple[int, int, int, bool, str]:
    """`version`'s place among versions: a pre-release before its release."""
    major, minor, patch, pre = parse(version)
    return major, minor, patch, not pre, pre


def ignored(unpublished: list[str]) -> str:
    """The regular expression git-cliff's `--ignore-tags` reads, folding
    `unpublished` into the next version's section; empty for none."""
    return f"^({'|'.join(re.escape(tag) for tag in unpublished)})$" if unpublished else ""


def prepend(changelog: str, section: str, unpublished: tuple[str, ...] = ()) -> str:
    """The changelog with a version's section above every earlier one, below
    the header, in place of the sections of `unpublished`, the tags pushed
    but never published, whose changes it holds, which it names.

    A changelog with no text takes the header first.
    """
    for tag in unpublished:
        changelog = without(changelog, tag)
    if unpublished:
        versions = [spelled(tag) for tag in unpublished]
        named = versions[0] if len(versions) == 1 else f"{', '.join(versions[:-1])} and {versions[-1]}"
        was, its = ("was", "its") if len(versions) == 1 else ("were", "their")
        heading, _, rest = section.strip("\n").partition("\n")
        section = f"{heading}\n\n{named} {was} tagged but not published; this release holds {its} changes.\n{rest}"
    lines = (changelog if changelog.strip() else HEADER).splitlines(keepends=True)
    first = next((index for index, line in enumerate(lines) if line.startswith("## ")), len(lines))
    head = "".join(lines[:first]).rstrip("\n") + "\n\n"
    rest = "".join(lines[first:])
    return head + section.strip("\n") + "\n" + ("\n" + rest if rest else "")


def without(changelog: str, version: str) -> str:
    """The changelog without `version`'s section, where it holds one."""
    heading = re.compile(rf"^## \[{re.escape(spelled(version))}\].*\n", re.MULTILINE).search(changelog)
    if heading is None:
        return changelog
    following = re.compile(r"^## ", re.MULTILINE).search(changelog, heading.end())
    return changelog[: heading.start()] + (changelog[following.start() :] if following else "")


def notes(changelog: str, version: str) -> str:
    """A version's section of the changelog, without its heading: the release's notes."""
    wanted = spelled(version)
    heading = re.compile(rf"^## \[{re.escape(wanted)}\].*$", re.MULTILINE)
    found = heading.search(changelog)
    if found is None:
        raise Refused(f"{CHANGELOG} has no section for {wanted}: merge the release pull request first.")
    following = re.compile(r"^## ", re.MULTILINE).search(changelog, found.end())
    body = changelog[found.end() : following.start() if following else len(changelog)].strip()
    if not body:
        raise Refused(f"{CHANGELOG}'s section for {wanted} is empty.")
    return body + "\n"


def line(version: str) -> str:
    """A release's line, whose tag (`v0.1`) each release of the line moves; none for a pre-release."""
    major, minor, _, pre = parse(version)
    if pre:
        return ""
    return f"{major}.{minor}" if major == 0 else f"{major}"


def outputs(values: dict[str, str]) -> str:
    """Lines for $GITHUB_OUTPUT, refusing a value that would start another line."""
    for name, value in values.items():
        if "\n" in value or "\r" in value:
            raise Refused(f"{name} holds a line break.")
    return "".join(f"{name}={value}\n" for name, value in values.items())


def archived(platform: str, files: dict[str, str]) -> list[str]:
    """What a platform's wasm archive holds, as paths under deploy/: the
    platform's directory, the bindings, and every module they import but the
    operator's own herald.toml."""
    wanted = sorted(path for path in files if path.startswith((f"{platform}/", f"{BINDINGS}/")))
    if not any(path.startswith(f"{platform}/") for path in wanted):
        raise Refused(f"{DEPLOY}/{platform} holds no file.")
    if not any(path.startswith(f"{BINDINGS}/") for path in wanted):
        raise Refused(f"{DEPLOY}/{BINDINGS} holds no file: run deploy/build.sh first.")
    queue = list(wanted)
    while queue:
        path = queue.pop()
        for specifier in IMPORTED.findall(files[path]):
            if os.path.basename(specifier) == CONFIG:
                continue
            target = os.path.normpath(os.path.join(os.path.dirname(path), specifier))
            if target not in files:
                raise Refused(f"{DEPLOY}/{path} imports {specifier}, which {DEPLOY} does not hold.")
            if target not in wanted:
                wanted.append(target)
                queue.append(target)
    return sorted(wanted)


def sources(archive: str, files: dict[str, str]) -> dict[str, str]:
    """What the archive `archive` holds, each path under deploy/ it holds
    mapped to the file under deploy/ it is read from: its bindings
    directory is held as pkg/, where its platform's modules import it."""
    if archive not in ARCHIVES:
        raise Refused(f"no wasm archive is named {archive}.")
    platform, bindings = ARCHIVES[archive]
    built = (f"{BINDINGS}/", f"{MODEL_BINDINGS}/")
    read = {path: path for path in files if not path.startswith(built)}
    read.update({BINDINGS + path[len(bindings) :]: path for path in files if path.startswith(f"{bindings}/")})
    if not any(path.startswith(f"{bindings}/") for path in files):
        raise Refused(f"{DEPLOY}/{bindings} holds no file: run deploy/build.sh first.")
    return {path: read[path] for path in archived(platform, {path: files[source] for path, source in read.items()})}


def documented(security: str) -> list[str]:
    """The sh blocks of SECURITY.md's section on verifying a release, in order."""
    if VERIFYING not in security:
        raise Refused(f"{SECURITY} has no section {VERIFYING!r}.")
    section = security.split(VERIFYING, 1)[1].split("\n## ", 1)[0]
    blocks = BLOCK.findall(section)
    if not blocks:
        raise Refused(f"{SECURITY} documents no command for verifying a release.")
    return blocks


def expanded(block: str, values: dict[str, list[str]]) -> list[str]:
    """The block once for each combination of the values its placeholders take."""
    names = sorted(set(PLACEHOLDER.findall(block)))
    unknown = [name for name in names if name not in values]
    if unknown:
        raise Refused(f"{SECURITY} names <{unknown[0]}>, which a release has no value for.")
    commands = []
    for combination in itertools.product(*(values[name] for name in names)):
        command = block
        for name, value in zip(names, combination):
            command = command.replace(f"<{name}>", value)
        commands.append(command)
    return commands


def verifications(security: str, version: str, files: list[str]) -> list[str]:
    """Every command SECURITY.md documents, for this release's files."""
    unnamed = [name for name in files if not FILE_NAME.match(name)]
    if unnamed:
        raise Refused(f"the release holds a file named {unnamed[0]!r}, which no command may take.")
    shipped = sorted(name for name in files if not name.endswith(UNSHIPPED))
    if SUMS not in shipped:
        raise Refused(f"the release holds no {SUMS}.")
    values = {
        "version": [version],
        "file": shipped,
        "archive": [name for name in shipped if name != SUMS],
        "package": list(PACKAGES),
    }
    return [command for block in documented(security) for command in expanded(block, values)]


def members(manifests: list[str]) -> set[str]:
    """The names of the crates among `manifests` that take the workspace's version."""
    found = set()
    for manifest in manifests:
        package = tomllib.loads(manifest).get("package", {})
        if package.get("version") == {"workspace": True}:
            found.add(package["name"])
    return found


def workspace_version(manifest: str) -> str:
    """The version the workspace's manifest gives its crates."""
    return tomllib.loads(manifest)["workspace"]["package"]["version"]


def _set(text: str, table: str, field: tuple[str, str], version: str, where: str) -> str:
    """`text` with `version` as the one value of `field`, its text before and
    after the value, in `table`, or above every table where `table` is empty."""
    before, after = field
    lines = text.splitlines(keepends=True)
    current = ""
    found = []
    for index, line in enumerate(lines):
        content = line.rstrip("\n")
        if content.startswith("["):
            current = content
        elif current == table and content.startswith(before) and content.endswith(after):
            found.append(index)
    if len(found) != 1:
        raise Refused(f"{where} holds {len(found)} places for the version, not one.")
    line = lines[found[0]]
    lines[found[0]] = before + version + after + line[len(line.rstrip("\n")) :]
    return "".join(lines)


def stamped_lock(lock: str, crates: set[str], version: str, where: str) -> str:
    """`lock` with `version` for each of `crates` it builds from their path."""
    blocks = lock.split("\n\n")
    count = 0
    for index, block in enumerate(blocks):
        lines = block.split("\n")
        if lines[0] != LOCKED or len(lines) < 3 or any(line.startswith("source = ") for line in lines):
            continue
        before, after = TOML_VERSION
        name = lines[1].removeprefix('name = "').removesuffix('"')
        if name in crates and lines[2].startswith(before):
            lines[2] = before + version + after
            blocks[index] = "\n".join(lines)
            count += 1
    if not count:
        raise Refused(f"{where} holds none of the workspace's crates.")
    return "\n\n".join(blocks)


def stamped(files: dict[str, str], crates: set[str], version: str) -> dict[str, str]:
    """`files`, each file the version is written in, with `version` written there."""
    wanted = spelled(version)
    absent = [path for path in STAMPED if path not in files]
    if absent:
        raise Refused(f"{absent[0]} is missing.")
    chart = _set(files[CHART], "", ("version: ", ""), wanted, CHART)
    return {
        MANIFEST: _set(files[MANIFEST], "[workspace.package]", TOML_VERSION, wanted, MANIFEST),
        **{lock: stamped_lock(files[lock], crates, wanted, lock) for lock in LOCKS},
        CHART: _set(chart, "", ('appVersion: "', '"'), wanted, CHART),
        SPIN: _set(files[SPIN], "[application]", TOML_VERSION, wanted, SPIN),
    }


def check_printed(printed: str, tag: str) -> None:
    """Refuses `printed`, what a binary's --version says, where it does not name the tag's version."""
    wanted = f"{BINARY} {spelled(tag)}"
    said = printed.strip()
    if said != wanted:
        raise Refused(f"the binary's --version says {said!r}, not {wanted!r}: tag the commit whose {MANIFEST} holds {spelled(tag)}.")


def main(argv: list[str]) -> int:
    commands = {
        "next": _next,
        "prepend": _prepend,
        "notes": _notes,
        "stamp": _stamp,
        "check-tag": _check_tag,
        "check-version": _check_version,
        "wasm-archives": _wasm_archives,
        "verify": _verify,
    }
    if len(argv) != 2 or argv[1] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        commands[argv[1]]()
    except Refused as refused:
        print(f"::error::{refused}", file=sys.stderr)
        return 2
    return 0


def _released(version: str) -> dict[str, str]:
    return {"line": line(version), "prerelease": "true" if parse(version)[3] else "false"}


def _next() -> None:
    last = _last_tag()
    version = next_version(last, _messages(last), os.environ.get("VERSION", ""))
    since, unpublished = published_since(_tags(), _published())
    _write_outputs({"version": version, **_released(version), "since": since or "", "unpublished": " ".join(unpublished),
                    "ignored": ignored(unpublished)})


def _prepend() -> None:
    unpublished = tuple(os.environ.get("UNPUBLISHED", "").split())
    _write_file(CHANGELOG, prepend(_read_file(CHANGELOG), sys.stdin.read(), unpublished))


def _notes() -> None:
    sys.stdout.write(notes(_read_file(CHANGELOG), os.environ["TAG"]))


def _stamp() -> None:
    crates = members([path.read_text(encoding="utf-8") for path in sorted(pathlib.Path().glob(MEMBERS))])
    files = {path: _read_file(path) for path in STAMPED if pathlib.Path(path).is_file()}
    for path, text in stamped(files, crates, os.environ["VERSION"]).items():
        if text != files[path]:
            _write_file(path, text)


def _check_version() -> None:
    printed = subprocess.run([os.environ["HERALD"], "--version"], capture_output=True, text=True, check=True)
    check_printed(printed.stdout, os.environ["TAG"])
    print(printed.stdout.strip())


def _check_tag() -> None:
    tag = os.environ["TAG"]
    if not tag.startswith("v"):
        raise Refused(f"{tag} is not a release tag; it is vX.Y.Z, or vX.Y.Z-pre for a pre-release.")
    _write_outputs(_released(tag))


def _wasm_archives() -> None:
    root = pathlib.Path(DEPLOY)
    files = {
        path.relative_to(root).as_posix(): path.read_text(encoding="utf-8") if path.suffix in SCRIPTS else ""
        for path in root.rglob("*")
        if path.is_file() and "node_modules" not in path.parts
    }
    dist = pathlib.Path(os.environ["DIST"])
    dist.mkdir(parents=True, exist_ok=True)
    for suffix in ARCHIVES:
        name = f"herald-wasm-{suffix}"
        with tarfile.open(dist / f"{name}.tar.gz", "w:gz", format=tarfile.PAX_FORMAT) as archive:
            for path, source in sources(suffix, files).items():
                data = (root / source).read_bytes()
                member = tarfile.TarInfo(f"{name}/{path}")
                member.size, member.mode = len(data), 0o644
                archive.addfile(member, io.BytesIO(data))
        print(f"{name}.tar.gz")


def _verify() -> None:
    dist = pathlib.Path(os.environ["DIST"]).resolve()
    version = spelled(os.environ["TAG"])
    files = sorted(path.name for path in dist.iterdir() if path.is_file())
    commands = verifications(_read_file(SECURITY), version, files)
    with tempfile.TemporaryDirectory() as where:
        for name in files:
            os.symlink(dist / name, os.path.join(where, name))
        for command in commands:
            print(f"$ {command.strip()}", flush=True)
            if subprocess.run(["bash", "-euo", "pipefail", "-c", command], cwd=where, check=False).returncode:
                raise Refused(f"a documented verification failed: {command.splitlines()[0]}")
    print(f"Each of the {len(commands)} documented verifications passed.")


def _write_outputs(values: dict[str, str]) -> None:
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
        file.write(outputs(values))


def _last_tag() -> str | None:
    found = subprocess.run(
        ["git", "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*.[0-9]*.[0-9]*"],
        capture_output=True,
        text=True,
        check=False,
    )
    return found.stdout.strip() if found.returncode == 0 else None


def _tags() -> list[str]:
    """The version tags HEAD holds."""
    listed = subprocess.run(["git", "tag", "--merged", "HEAD", "--list", "v*"], capture_output=True, text=True, check=True)
    return [tag for tag in listed.stdout.split() if VERSION.match(tag)]


def _published() -> set[str]:
    """The tags of the repository's published releases."""
    listed = subprocess.run(
        ["gh", "api", "--paginate", f"repos/{os.environ['GITHUB_REPOSITORY']}/releases", "--jq", ".[] | select(.draft | not) | .tag_name"],
        capture_output=True,
        text=True,
        check=True,
    )
    return set(listed.stdout.split())


def _messages(last: str | None) -> list[str]:
    since = [f"{last}..HEAD"] if last else ["HEAD"]
    log = subprocess.run(
        ["git", "log", "--first-parent", "--format=%B%x00", *since],
        capture_output=True,
        text=True,
        check=True,
    )
    return [message.strip() for message in log.stdout.split("\0") if message.strip()]


def _read_file(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as file:
            return file.read()
    except FileNotFoundError:
        return ""


def _write_file(path: str, text: str) -> None:
    with open(path, "w", encoding="utf-8") as file:
        file.write(text)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
