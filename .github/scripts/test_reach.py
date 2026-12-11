"""reach.py's reach of a change: python3 -m unittest discover .github/scripts"""
import json
import re
import tomllib
import unittest

import reach
import release

ROOT = "/w"


def package(name: str, *on: str) -> dict:
    return {
        "name": name,
        "manifest_path": f"{ROOT}/crates/{name}/Cargo.toml",
        "dependencies": [{"name": dependency, "path": f"{ROOT}/crates/{dependency}"} for dependency in on]
        + [{"name": "serde"}],
    }


METADATA = {
    "workspace_root": ROOT,
    "packages": [
        package("herald-core"),
        package("herald-ports", "herald-core"),
        package("herald-flows", "herald-ports"),
        package("herald-testing", "herald-core"),
        package("herald-wasm", "herald-flows"),
        package("herald-store-sqlite"),
    ],
}


REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def lock(*packages: dict, version: int = 4) -> str:
    """A Cargo.lock of `version` locking `packages`."""
    return f"version = {version}\n" + "".join(
        "\n[[package]]\n" + "".join(f"{field} = {json.dumps(value)}\n" for field, value in entry.items()) for entry in packages
    )


def workspace_lock(version: str = "0.1.0", serde: dict | None = None, cc: bool = True) -> str:
    """METADATA's members at `version`, locked with serde as `serde` says,
    and with cc, which libsqlite depends on, or without it."""
    def own(name: str, *on: str) -> dict:
        return {"name": name, "version": version, "dependencies": list(on)}
    return lock(
        own("herald-core"),
        own("herald-ports", "herald-core", "ryu"),
        own("herald-flows", "herald-ports"),
        own("herald-testing", "herald-core"),
        own("herald-wasm", "herald-flows"),
        own("herald-store-sqlite", "libsqlite"),
        {"name": "ryu", "version": "1.0.0", "source": REGISTRY, "checksum": "a1", "dependencies": ["serde"]},
        {"name": "serde", "version": "1.0.1", "source": REGISTRY, "checksum": "b2"} | (serde or {}),
        {"name": "libsqlite", "version": "0.3.0", "source": REGISTRY, "checksum": "c3", "dependencies": ["cc"] if cc else []},
        *([{"name": "cc", "version": "1.2.0", "source": REGISTRY, "checksum": "d4"}] if cc else []),
    )


def chart(version: str = "0.1.0", more: str = "") -> str:
    """A Helm chart's Chart.yaml at `version`, with `more` after."""
    return f'apiVersion: v2\nname: herald\nversion: {version}\nappVersion: "{version}"\n{more}'


def spin(version: str = "0.1.0", more: str = "") -> str:
    """A Spin manifest whose application is at `version`, with `more` after."""
    return f'spin_manifest_version = 2\n\n[application]\nname = "herald"\nversion = "{version}"\n{more}'


PACKAGE = 'rust-version = "1.95"\nlicense = "MIT OR Apache-2.0"\nauthors = ["NightWorksIO"]\npublish = false\n'


def manifest(version: str = "0.1.0", serde: str = '"1"', more: str = "", package: str = PACKAGE) -> str:
    """A root Cargo.toml giving its members `version`, the package keys
    `package` and `serde` as a workspace dependency, with `more` after."""
    return (f'[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "{version}"\n'
            f'edition = "2024"\n{package}\n[workspace.dependencies]\nserde = {serde}\nryu = "1"\n{more}')


MEMBER_MANIFESTS = {
    ("HEAD", f"crates/{entry['name']}/Cargo.toml"): f'[package]\nname = "{entry["name"]}"\nversion.workspace = true\n' + {
        "herald-testing": "\n[dev-dependencies]\nserde.workspace = true\n",
        "herald-store-sqlite": "\n[target.'cfg(unix)'.dependencies]\nserde = { workspace = true }\n",
        "herald-ports": '\n[dependencies]\nserde = { version = "1" }\nryu.workspace = true\n',
        "herald-wasm": '\n[dependencies]\nserde = "1"\n',
    }.get(entry["name"], "")
    for entry in METADATA["packages"]
}
SOURCES = {
    "crates/herald-core/src/itself.rs": 'pub const VERSION: &str = env!("CARGO_PKG_VERSION");\n',
    "crates/herald-core/src/queue/areas.rs": 'const CHANGED: [&str; 4] = ["Cargo.lock", "Cargo.toml", "deploy", "deploy/x.toml"];\n',
    "crates/herald-core/tests/kinds.rs":
        'let deploy = Kind::new("deploy");\nassert_eq!(changed, ["Cargo.lock", "Cargo.toml", "deny.toml"]);\n'
        'let kinds = vec!["deploy", "spin"];\nlet readme = read("Cargo.toml");\n',
    "crates/herald-ports/src/http.rs": 'const AGENT: &str = concat!("herald/", herald_core::version!());\n',
}
READING = {
    "crates/herald-ports/src/shipped.rs": 'const SPIN: &str = include_str!("../../../deploy/spin/spin.toml");\n',
    "crates/herald-testing/tests/examples.rs": 'let pending = vec![PathBuf::from("deploy")];\n',
    "crates/herald-store-sqlite/src/lock.rs": "#[cfg(test)]\nmod tests;\n",
    "crates/herald-store-sqlite/src/lock/tests.rs": 'const LOCK: &str = include_str!("../../../../Cargo.lock");\n',
    "crates/herald-flows/src/open.rs": "mod tests;\n",
    "crates/herald-flows/src/open/tests.rs": 'let deploy = Path::new("deploy");\n',
    "crates/herald-wasm/tests/layers.rs": 'let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");\n',
}


def tree(shown: dict[tuple[str, str], str] | None = None, sources: dict[str, str] | None = None) -> reach.Tree:
    """A tree whose files at each commit are `shown`, by the commit and the
    path, and whose Rust sources are `sources`."""
    def showing(revision: str, path: str) -> str:
        if (revision, path) not in (shown or {}):
            raise reach.subprocess.CalledProcessError(128, ("git", "show", f"{revision}:{path}"))
        return shown[revision, path]
    return reach.Tree(showing, lambda: dict(sources or {}))


TREE = tree()


class Members(unittest.TestCase):
    def test_each_member_is_named_by_its_directory(self):
        self.assertEqual(reach.members(METADATA)["crates/herald-ports/"], "herald-ports")
        self.assertEqual(len(reach.members(METADATA)), 6)


class Changed(unittest.TestCase):
    CRATES = reach.members(METADATA)

    def test_a_path_in_a_crate_names_it_and_an_unread_one_names_nothing(self):
        found = reach.changed(
            ["crates/herald-core/src/lib.rs", ".github/workflows/hygiene.yml", ".github/workflows/README.md",
             "crates/herald-store-sqlite/tests/a.rs", "LICENSE-MIT", "fuzz/README.md", "action.yml"],
            self.CRATES,
        )
        self.assertEqual(found, reach.Changes(frozenset({"herald-core", "herald-store-sqlite"}), frozenset()))

    def test_a_path_outside_every_crate_a_build_or_test_may_read_is_named(self):
        for path in [".cargo/mutants.toml", "rust-toolchain.toml", ".config/nextest.toml", "clippy.toml",
                     "herald.schema.json", "crates/Cargo.toml",
                     "crates/herald-gone/src/lib.rs"]:
            self.assertEqual(reach.changed(["crates/herald-core/src/lib.rs", path], self.CRATES), path)

    def test_the_lockfile_the_root_manifest_ci_s_workflow_its_installer_and_the_named_files_are_traced(self):
        traced = ["Cargo.lock", "Cargo.toml", "deny.toml", ".github/workflows/ci.yml", ".github/scripts/install-tool.sh"]
        found = reach.changed(["crates/herald-ports/Cargo.toml", "fuzz/Cargo.lock", *traced], self.CRATES)
        self.assertEqual(found, reach.Changes(frozenset({"herald-ports"}), frozenset(traced)))

    def test_the_documentation_the_deployments_and_what_only_the_crates_read_of_github_are_traced(self):
        traced = [".docs/settings.md", ".docs/decisions/0001-x.md", ".docs/gallery/slack/a.svg", ".docs/brand/gen.py",
                  "README.md", "CHANGELOG.md", "SECURITY.md", "crates/README.md", "deploy/README.md",
                  "deploy/tests/fixture.mjs", "deploy/helm/herald/Chart.yaml", "deploy/spin/spin.toml",
                  ".github/dogfood/herald.toml", ".github/herald/ci.toml", ".github/scripts/test_action_deploy.py"]
        found = reach.changed(["crates/herald-ports/src/lib.rs", ".github/scripts/test_action_download.py", *traced],
                                self.CRATES)
        self.assertEqual(found, reach.Changes(frozenset({"herald-ports"}), frozenset(traced)))


class Dependents(unittest.TestCase):
    def test_every_crate_depending_on_a_changed_one_is_reached_through_another(self):
        self.assertEqual(
            reach.dependents(METADATA, frozenset({"herald-ports"})),
            {"herald-ports", "herald-flows", "herald-wasm"},
        )
        self.assertEqual(reach.dependents(METADATA, frozenset()), frozenset())


class NearestGreen(unittest.TestCase):
    def test_the_nearest_ancestor_a_listed_run_ran_at_is_taken(self):
        runs = [{"head_sha": "later"}, {"head_sha": "g0"}, {"head_sha": "g1"}]
        self.assertEqual(reach.nearest_green(runs, ["head", "g1", "x", "g0"]), "g1")
        self.assertEqual(reach.nearest_green(runs, ["g1"]), "g1")
        self.assertIsNone(reach.nearest_green(runs, ["head", "x"]))
        self.assertIsNone(reach.nearest_green([], ["head", "g1"]))


FORGE_PLACES = frozenset({
    ".github/CODEOWNERS",
    ".github/workflows",
    ".github/workflows/README.md",
    ".github/workflows/bump.yml",
    ".github/workflows/herald.yml",
    ".github/workflows/shared",
    ".github/workflows/test.yml",
    ".github/workflows/unset.yaml",
})



class Restamped(unittest.TestCase):
    """A file the release stamps with the crates' version, changed in that
    version alone, changes nothing."""

    @staticmethod
    def restamped(path: str, before: str, after: str | None) -> bool:
        shown = {("g1", path): before} | ({("HEAD", path): after} if after is not None else {})
        return reach.restamped("g1", path, tree(shown))

    def test_each_file_the_release_stamps_changed_in_its_version_alone_changes_nothing(self):
        for path, before, after in [(reach.MANIFEST, manifest(), manifest("0.2.0")),
                                    (reach.LOCK, workspace_lock(), workspace_lock("0.2.0")),
                                    (reach.FUZZ_LOCK, workspace_lock(), workspace_lock("0.2.0")),
                                    (reach.CHART, chart(), chart("0.2.0")),
                                    (reach.SPIN, spin(), spin("0.2.0"))]:
            self.assertTrue(self.restamped(path, before, after), path)
            self.assertEqual(reach.unstamped("g1", [path, "crates/herald-core/src/lib.rs"], tree({("g1", path): before, ("HEAD", path): after})),
                             ["crates/herald-core/src/lib.rs"])

    def test_a_stamped_file_changed_beside_its_version_or_unreadable_changes(self):
        for path, before, after in [(reach.MANIFEST, manifest(), manifest("0.2.0", serde='"1.1"')),
                                    (reach.MANIFEST, manifest(), manifest(more='\n[profile.release]\nlto = true\n')),
                                    (reach.MANIFEST, manifest(), manifest().replace('version = "0.1.0"\n', "")),
                                    (reach.LOCK, workspace_lock(), workspace_lock("0.2.0", {"version": "1.0.2"})),
                                    (reach.LOCK, workspace_lock(), workspace_lock(cc=False)),
                                    (reach.LOCK, workspace_lock(), "[[package]\n"),
                                    (reach.CHART, chart(), chart("0.2.0", more="description: herald\n")),
                                    (reach.CHART, chart(), chart().replace('appVersion: "0.1.0"\n', "")),
                                    (reach.CHART, chart(), chart().replace("version: 0.1.0", "  version: 0.1.0")),
                                    (reach.SPIN, spin(), spin("0.2.0", more='description = "herald"\n')),
                                    (reach.SPIN, spin(), spin().replace('version = "0.1.0"\n', "")),
                                    (reach.SPIN, spin(), "[application\n"),
                                    (reach.SPIN, spin(), None)]:
            self.assertFalse(self.restamped(path, before, after), (path, after))

    def test_a_file_the_release_does_not_stamp_is_never_restamped(self):
        self.assertFalse(self.restamped("deploy/spin/spin-postgres.toml", spin(), spin("0.2.0")))
        self.assertFalse(self.restamped("crates/herald-core/Cargo.toml", manifest(), manifest("0.2.0")))


class Repackaged(unittest.TestCase):
    """A `[workspace.package]` key that changes no compiled code reaches
    only the members reading the variable it sets."""
    READING = {"crates/herald-ports/src/agent.rs": 'const LICENSE: &str = env!("CARGO_PKG_LICENSE");\n',
               "crates/herald-core/src/msrv.rs": 'const MSRV: &str = env!("CARGO_PKG_RUST_VERSION");\n'}

    @staticmethod
    def shown(after: str) -> dict[tuple[str, str], str]:
        return {("g1", reach.MANIFEST): manifest(), ("HEAD", reach.MANIFEST): after}

    def test_each_key_that_changes_no_compiled_code_is_told_and_the_manifest_is_otherwise_unchanged(self):
        for key in reach.PACKAGE_KEYS:
            kept = [line for line in PACKAGE.splitlines() if not line.startswith(f"{key} =")]
            after = manifest(package="\n".join([*kept, f'{key} = "changed"']) + "\n")
            self.assertEqual(reach.repackaged("g1", [reach.MANIFEST], tree(self.shown(after))), {key}, key)
            self.assertTrue(reach.restamped("g1", reach.MANIFEST, tree(self.shown(after))), key)

    def test_the_edition_and_any_other_key_change_compiled_code(self):
        for after in [manifest().replace('edition = "2024"', 'edition = "2021"'), manifest(package=PACKAGE + 'resolver = "2"\n')]:
            self.assertEqual(reach.repackaged("g1", [reach.MANIFEST], tree(self.shown(after))), frozenset(), after)
            self.assertFalse(reach.restamped("g1", reach.MANIFEST, tree(self.shown(after))), after)
            before = manifest()
            with self.assertRaises(ValueError):
                reach.manifested(before, after)

    def test_the_members_reading_the_variable_a_key_sets_are_told(self):
        crates = reach.members(METADATA)
        sourced = tree({}, SOURCES | self.READING)
        self.assertEqual(reach.described(frozenset({"license"}), sourced, crates), {"herald-ports"})
        self.assertEqual(reach.described(frozenset({"rust-version"}), sourced, crates), {"herald-core"})
        self.assertEqual(reach.described(frozenset({"keywords", "publish"}), tree(), crates), frozenset())

    def test_a_manifest_not_changed_or_unreadable_tells_no_key_or_refuses(self):
        self.assertEqual(reach.repackaged("g1", ["README.md"], tree()), frozenset())
        unreadable = tree({("g1", reach.MANIFEST): manifest()})
        with self.assertRaises(reach.subprocess.CalledProcessError):
            reach.repackaged("g1", [reach.MANIFEST], unreadable)


class Repository(unittest.TestCase):
    def test_the_workspace_s_package_keys_are_each_told_compiled_or_not(self):
        package = tomllib.loads((reach.ROOT / reach.MANIFEST).read_text(encoding="utf-8"))["workspace"]["package"]
        self.assertLessEqual(set(package), reach.UNCOMPILED | {"edition"})
        self.assertNotIn("edition", reach.UNCOMPILED)

    def test_no_member_reads_a_variable_a_key_that_changes_no_compiled_code_sets(self):
        crates = {f"crates/{path.name}/": path.name for path in (reach.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file()}
        real = reach.Tree(reach.shown, lambda: reach.sources(crates))
        self.assertEqual(reach.described(frozenset(reach.PACKAGE_KEYS), real, crates), frozenset())

    def test_every_file_a_release_stamps_is_traced_or_unread(self):
        for path in release.STAMPED:
            self.assertTrue(reach.followed(path) or reach.unread(path), path)

    def test_every_file_a_release_stamps_changes_nothing_in_its_version_alone(self):
        self.assertEqual(set(reach.UNVERSIONED), set(release.STAMPED))

    def test_every_source_shaped_as_a_test_module_is_gated_by_cfg_test(self):
        crates = {f"crates/{path.name}/": path.name for path in (reach.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file()}
        sources = reach.sources(crates)
        shaped = [source for source in sources if "/src/" in source and (source.endswith("/tests.rs") or "/tests/" in source.split("/src/", 1)[1])]
        self.assertGreater(len(shaped), 100)
        self.assertEqual([source for source in shaped if not reach.tested(source, reach.home(source, crates), sources)], [])

    def test_every_named_file_and_followed_place_is_in_the_repository(self):
        for path in reach.NAMED_FILES | {reach.CI, reach.INSTALLER}:
            self.assertTrue((reach.ROOT / path).is_file(), path)
        for place in reach.FOLLOWED:
            self.assertTrue((reach.ROOT / place).exists(), place)

    def test_each_way_a_crate_reads_a_document_or_a_followed_file_is_seen(self):
        crates = {f"crates/{path.name}/": path.name for path in (reach.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file()}
        reads = reach.indexed(reach.sources(crates), crates)
        for path, reader in [(".docs/settings.md", "herald-records"), (".docs/settings.md", "herald-config"),
                             (".docs/security.md", "herald-compose"), (".docs/first-run.md", "herald"),
                             (".docs/gallery/README.md", "herald-compose"), ("deploy/README.md", "herald-compose"),
                             (".github/herald/ci.toml", "herald"), (".github/dogfood/herald.toml", "herald"),
                             (".github/scripts/test_action_deploy.py", "herald-compose"), (reach.CI, "herald")]:
            found = reach.read_by(reads, path)
            self.assertIn(reader, found.compiled | found.tested, path)

    def test_every_literal_a_crate_holds_naming_the_documentation_is_seen_as_a_read(self):
        crates = {f"crates/{path.name}/": path.name for path in (reach.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file()}
        sources = reach.sources(crates)
        reads = reach.indexed(sources, crates)
        files = [path.relative_to(reach.ROOT).as_posix() for path in (reach.ROOT / ".docs").rglob("*") if path.is_file()]
        unseen = []
        for source, text in sources.items():
            crate = crates[reach.home(source, crates)]
            for found in reach.LITERAL.finditer(text):
                literal = found.group(1)
                named = literal[literal.find(".docs"):].rstrip("/") if ".docs" in literal and "://" not in literal else None
                if named is None:
                    continue
                held = [path for path in files if path == named or path.startswith(f"{named}/")]
                read = [path for path in held if crate in reach.read_by(reads, path).compiled | reach.read_by(reads, path).tested]
                if not read:
                    unseen.append(f"{source}: {literal}")
        self.assertEqual(unseen, [])

    def test_no_crate_names_a_path_held_unread(self):
        literal = re.compile(r'"(?:\.\./)*([^"\s]+)"')
        found = [
            f"{path}: {match.group(1)}"
            for path in (reach.ROOT / "crates").rglob("*.rs")
            for match in literal.finditer(path.read_text(encoding="utf-8"))
            if reach.unread(match.group(1)) and match.group(1) not in FORGE_PLACES
        ]
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
