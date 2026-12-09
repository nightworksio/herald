"""mutated.py's scope of a ci run: python3 -m unittest discover .github/scripts"""
import json
import os
import re
import unittest
import unittest.mock

import mutated
import release

ROOT = "/w"
WHOLE = "[" + ",".join(str(index) for index in range(mutated.WHOLE_CUT.most)) + "]"
EXCLUDING = " ".join(
    f"--exclude crates/{glob}" for glob in ("herald-wasm/src/js/**", "herald-fastly/**", "herald-spin/**", "herald-wasi/**")
)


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


def manifest(version: str = "0.1.0", serde: str = '"1"', more: str = "") -> str:
    """A root Cargo.toml giving its members `version` and `serde` as a
    workspace dependency, with `more` after."""
    return (f'[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "{version}"\n'
            f'edition = "2024"\n\n[workspace.dependencies]\nserde = {serde}\nryu = "1"\n{more}')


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
    "crates/herald-core/src/itself.rs":
        'macro_rules! version {\n    () => {\n        env!("CARGO_PKG_VERSION")\n    };\n}\n\n'
        'macro_rules! repository {\n    () => { "https://example.org" };\n}\n',
    "crates/herald-core/src/queue/areas.rs": 'const CHANGED: [&str; 4] = ["Cargo.lock", "Cargo.toml", "deploy", "deploy/x.toml"];\n',
    "crates/herald-ports/src/http.rs": 'const AGENT: &str = concat!("herald/", herald_core::version!());\n',
    "crates/herald-flows/src/lib.rs": "const HOME: &str = herald_core::repository!();\n",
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


def tree(shown: dict[tuple[str, str], str] | None = None, sources: dict[str, str] | None = None) -> mutated.Tree:
    """A tree whose files at each commit are `shown`, by the commit and the
    path, and whose Rust sources are `sources`."""
    def showing(revision: str, path: str) -> str:
        if (revision, path) not in (shown or {}):
            raise mutated.subprocess.CalledProcessError(128, ("git", "show", f"{revision}:{path}"))
        return shown[revision, path]
    return mutated.Tree(showing, lambda: dict(sources or {}))


TREE = tree()


class Members(unittest.TestCase):
    def test_each_member_is_named_by_its_directory(self):
        self.assertEqual(mutated.members(METADATA)["crates/herald-ports/"], "herald-ports")
        self.assertEqual(len(mutated.members(METADATA)), 6)


class Changed(unittest.TestCase):
    CRATES = mutated.members(METADATA)

    def test_a_path_in_a_crate_names_it_and_an_unread_one_names_nothing(self):
        found = mutated.changed(
            ["crates/herald-core/src/lib.rs", ".docs/decisions/0001-x.md", ".github/workflows/hygiene.yml",
             "crates/herald-store-sqlite/tests/a.rs", "LICENSE-MIT", "CHANGELOG.md"],
            self.CRATES,
        )
        self.assertEqual(found, mutated.Changes(frozenset({"herald-core", "herald-store-sqlite"}), frozenset()))

    def test_a_path_outside_every_crate_a_build_or_test_may_read_is_named(self):
        for path in [".docs/settings.md", "README.md", ".cargo/mutants.toml", "rust-toolchain.toml",
                     ".github/workflows/ci.yml", ".github/scripts/install-tool.sh", ".github/dogfood/herald.toml",
                     "deploy/tests/fixture.mjs", "deploy/helm/herald/values.yaml", "crates/Cargo.toml",
                     "crates/herald-gone/src/lib.rs"]:
            self.assertEqual(mutated.changed(["crates/herald-core/src/lib.rs", path], self.CRATES), path)

    def test_the_lockfile_the_root_manifest_and_the_named_files_are_traced(self):
        traced = ["Cargo.lock", "Cargo.toml", "deny.toml", "deploy/helm/herald/Chart.yaml", "deploy/spin/spin.toml"]
        found = mutated.changed(["crates/herald-ports/Cargo.toml", "fuzz/Cargo.lock", *traced], self.CRATES)
        self.assertEqual(found, mutated.Changes(frozenset({"herald-ports"}), frozenset(traced)))


class Dependents(unittest.TestCase):
    def test_every_crate_depending_on_a_changed_one_is_reached_through_another(self):
        self.assertEqual(
            mutated.dependents(METADATA, frozenset({"herald-ports"})),
            {"herald-ports", "herald-flows", "herald-wasm"},
        )
        self.assertEqual(mutated.dependents(METADATA, frozenset()), frozenset())


class NearestGreen(unittest.TestCase):
    def test_the_nearest_ancestor_a_listed_run_ran_at_is_taken(self):
        runs = [{"head_sha": "later"}, {"head_sha": "g0"}, {"head_sha": "g1"}]
        self.assertEqual(mutated.nearest_green(runs, ["head", "g1", "x", "g0"]), "g1")
        self.assertEqual(mutated.nearest_green(runs, ["g1"]), "g1")
        self.assertIsNone(mutated.nearest_green(runs, ["head", "x"]))
        self.assertIsNone(mutated.nearest_green([], ["head", "g1"]))


class Since(unittest.TestCase):
    def test_no_green_run_mutates_the_whole_workspace(self):
        found = mutated.since(None, [], METADATA, mutated.NIGHTLY_BASIS, TREE)
        self.assertTrue(found.whole)
        self.assertEqual(found.why, "no green scheduled run is found at this commit or an ancestor, so the whole workspace is mutated")
        self.assertEqual(found.outputs(), {"shards": "--workspace", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "true", "wasi": "true", "fastly": "true"})

    def test_a_read_path_outside_the_crates_mutates_the_whole_workspace(self):
        found = mutated.since("g1", ["crates/herald-core/src/lib.rs", "README.md"], METADATA, mutated.NIGHTLY_BASIS, TREE)
        self.assertTrue(found.whole)
        self.assertIn("README.md changed since g1", found.why)

    def test_the_changed_crates_and_their_dependents_are_mutated_the_runtimes_by_their_own_jobs(self):
        found = mutated.since("g1", ["crates/herald-ports/src/lib.rs"], METADATA, mutated.NIGHTLY_BASIS, TREE)
        self.assertFalse(found.whole)
        self.assertEqual(
            found.outputs(),
            {"shards": "--package herald-flows --package herald-ports --package herald-wasm", "excluded": EXCLUDING, "examined": "",
             "matrix": WHOLE, "total": "96", "wasm": "true",
             "wasi": "false", "fastly": "false"},
        )
        self.assertIn("herald-flows herald-ports herald-wasm", found.why)

    def test_a_crate_the_shards_exclude_whole_is_left_to_its_runtime_job(self):
        metadata = {"workspace_root": ROOT, "packages": [package("herald-wasi"), package("herald-spin")]}
        found = mutated.since("g1", ["crates/herald-wasi/src/lib.rs", "crates/herald-spin/src/lib.rs"], metadata, mutated.NIGHTLY_BASIS, TREE)
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "false", "wasi": "true", "fastly": "false"})

    def test_nothing_changed_mutates_nothing(self):
        found = mutated.since("g1", [".docs/decisions/0002-y.md"], METADATA, mutated.NIGHTLY_BASIS, TREE)
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "false", "wasi": "false", "fastly": "false"})
        self.assertEqual(found.why, "no crate changed since g1, so nothing is mutated")


class Traced(unittest.TestCase):
    """What a change to the lockfile, the root manifest or a named file
    reaches."""
    LOCKS = {("g1", "Cargo.lock"): workspace_lock()}
    MANIFESTS = {("g1", "Cargo.toml"): manifest()} | MEMBER_MANIFESTS
    UNTOLD = "changed since g1, and what that reaches could not be told ("

    @staticmethod
    def since(paths: list[str], shown: dict[tuple[str, str], str], sources: dict[str, str] = SOURCES) -> mutated.Scope:
        return mutated.since("g1", paths, METADATA, mutated.GATE_BASIS, tree(shown, sources))

    def test_a_version_stamp_mutates_the_crates_reading_their_own_version_alone(self):
        shown = self.LOCKS | self.MANIFESTS | {("HEAD", "Cargo.lock"): workspace_lock(version="0.2.0"),
                                               ("HEAD", "Cargo.toml"): manifest(version="0.2.0")}
        for stamped in [["Cargo.lock"], ["Cargo.toml"], ["Cargo.lock", "Cargo.toml"]]:
            found = self.since(["CHANGELOG.md", *stamped, "deploy/helm/herald/Chart.yaml", "deploy/spin/spin.toml",
                                "fuzz/Cargo.lock"], shown)
            self.assertEqual((found.whole, found.packages), (False, {"herald-core", "herald-ports"}), stamped)
            self.assertEqual(found.why, "reading their own version, changed since g1: herald-core herald-ports")

    def test_an_external_package_changed_mutates_the_members_depending_on_it_and_their_dependents(self):
        for serde in [{"version": "1.0.2"}, {"checksum": "e5"}, {"source": "git+https://example.org/serde#1"},
                      {"dependencies": ["cc"]}]:
            found = self.since(["Cargo.lock"], self.LOCKS | {("HEAD", "Cargo.lock"): workspace_lock(serde=serde)})
            self.assertEqual((found.whole, found.packages), (False, {"herald-ports", "herald-flows", "herald-wasm"}), serde)
            self.assertEqual(found.why, "changed since g1, with their dependents: herald-flows herald-ports herald-wasm")
        found = self.since(["Cargo.lock"], self.LOCKS | {("HEAD", "Cargo.lock"): workspace_lock("0.2.0", {"version": "1.0.2"})})
        self.assertEqual(found.packages, {"herald-core", "herald-ports", "herald-flows", "herald-wasm"})
        self.assertEqual(found.why, "changed since g1, with their dependents: herald-flows herald-ports herald-wasm; "
                                    "reading their own version, changed since g1: herald-core")

    def test_a_package_removed_or_added_mutates_the_members_depending_on_the_one_that_held_it(self):
        for before, after in [(True, False), (False, True)]:
            found = self.since(["Cargo.lock"], {("g1", "Cargo.lock"): workspace_lock(cc=before),
                                                ("HEAD", "Cargo.lock"): workspace_lock(cc=after)})
            self.assertEqual((found.whole, found.packages), (False, {"herald-store-sqlite"}), after)

    def test_a_workspace_dependency_changed_mutates_the_members_inheriting_it_and_their_dependents(self):
        for after, reached in [(manifest(serde='{ version = "1", features = ["derive"] }'), {"herald-testing", "herald-store-sqlite"}),
                               (manifest().replace('ryu = "1"', 'ryu = "1.1"'), {"herald-ports", "herald-flows", "herald-wasm"}),
                               (manifest().replace('serde = "1"\n', ""), {"herald-testing", "herald-store-sqlite"}),
                               (manifest(more='itoa = "1"\n'), frozenset())]:
            found = self.since(["Cargo.toml"], self.MANIFESTS | {("HEAD", "Cargo.toml"): after})
            self.assertEqual((found.whole, found.packages), (False, reached), after)

    def test_anything_else_the_root_manifest_changes_mutates_the_whole_workspace(self):
        for after in [manifest(more='\n[profile.release]\nlto = true\n'),
                      manifest().replace('edition = "2024"', 'edition = "2021"'),
                      manifest().replace('["crates/*"]', '["crates/*", "tools"]'),
                      manifest(more='\n[patch.crates-io]\nserde = { path = "serde" }\n'),
                      manifest(more='\n[workspace.lints.rust]\nunsafe_code = "forbid"\n')]:
            found = self.since(["Cargo.toml"], self.MANIFESTS | {("HEAD", "Cargo.toml"): after})
            self.assertTrue(found.whole, after)
            self.assertEqual(found.why, f"Cargo.toml {self.UNTOLD}Cargo.toml changes more than its workspace's version and "
                                        "dependencies), so the whole workspace is mutated")

    def test_a_lockfile_or_manifest_that_cannot_be_read_mutates_the_whole_workspace(self):
        good = workspace_lock()
        twice = good + '\n[[package]]\nname = "cc"\nversion = "1.2.0"\nsource = "' + REGISTRY + '"\nchecksum = "d4"\n'
        for path, after in [("Cargo.lock", "[[package]\nname ="), ("Cargo.lock", None),
                            ("Cargo.lock", good.replace("version = 4", "version = 3", 1)),
                            ("Cargo.lock", good.replace('"herald-core", "ryu"', '"herald-core", "ryu 9.9.9"')),
                            ("Cargo.lock", twice), ("Cargo.lock", 'version = 4\npackage = "x"\n'),
                            ("Cargo.lock", 'version = 4\n[[package]]\nname = "x"\n'),
                            ("Cargo.lock", 'version = 4\n[[package]]\nname = "x"\nversion = "1"\ndependencies = [1]\n'),
                            ("Cargo.toml", "[workspace\n"), ("Cargo.toml", 'workspace = 1\n')]:
            shown = self.LOCKS | {("g1", "Cargo.toml"): manifest()} | ({("HEAD", path): after} if after is not None else {})
            found = self.since([path], shown)
            self.assertTrue(found.whole, after)
            self.assertTrue(found.why.startswith(f"{path} {self.UNTOLD}"), found.why)
        found = self.since(["Cargo.toml"], {("g1", "Cargo.toml"): manifest(), ("HEAD", "Cargo.toml"): manifest(version="0.2.0")})
        self.assertTrue(found.whole)
        self.assertIn("HEAD:crates/herald-core/Cargo.toml", found.why)

    def test_a_traced_file_mutates_its_compiled_readers_with_their_dependents_and_its_test_readers_alone(self):
        sources = SOURCES | READING
        shown = self.LOCKS | self.MANIFESTS | {("HEAD", "Cargo.lock"): workspace_lock(version="0.2.0"),
                                               ("HEAD", "Cargo.toml"): manifest(version="0.2.0")}
        for paths, reached in [(["deny.toml"], frozenset()),
                               (["deploy/helm/herald/Chart.yaml"], {"herald-testing"}),
                               (["deploy/spin/spin.toml"], {"herald-ports", "herald-flows", "herald-wasm", "herald-testing"}),
                               (["Cargo.toml"], {"herald-wasm", "herald-core", "herald-ports"}),
                               (["Cargo.lock"], {"herald-store-sqlite", "herald-wasm", "herald-core", "herald-ports"})]:
            found = self.since(paths, shown, sources)
            self.assertEqual((found.whole, found.packages), (False, reached), paths)
        self.assertEqual(self.since(["deploy/spin/spin.toml"], {}, sources).why,
                         "changed since g1, with their dependents: herald-flows herald-ports herald-wasm; "
                         "their tests reading what changed since g1: herald-testing")
        self.assertEqual(self.since(["Cargo.lock"], shown, sources).why,
                         "their tests reading what changed since g1: herald-store-sqlite herald-wasm; "
                         "reading their own version, changed since g1: herald-core herald-ports")
        self.assertEqual(self.since(["deny.toml"], {}, sources).why, "no crate changed since g1, so nothing is mutated")

    def test_compiled_code_reads_a_file_by_a_literal_leading_to_it_from_its_own_directory(self):
        crates = mutated.members(METADATA)
        for literal, read in [("../../../../Cargo.lock", True), ("../../Cargo.lock", False), ("Cargo.lock", False),
                              ("/Cargo.lock", False), ("../../../../deploy", False)]:
            sources = {"crates/herald-core/src/queue/a.rs": f'include_str!("{literal}")'}
            self.assertEqual(mutated.readers(sources, crates, "Cargo.lock"),
                             mutated.Readers(frozenset({"herald-core"} if read else ()), frozenset()), literal)
        sources = {"crates/herald-core/src/kind.rs": 'Kind::new("deploy")', "crates/herald-core/src/x.rs": '"deploy/spin"'}
        self.assertEqual(mutated.readers(sources, crates, "deploy/spin/spin.toml"), mutated.Readers(frozenset(), frozenset()))

    def test_a_test_reads_a_file_by_a_literal_naming_it_or_a_directory_holding_it_from_its_directory_its_crate_s_or_the_root(self):
        crates = mutated.members(METADATA)
        for path, literal, read in [("Cargo.lock", "../../../Cargo.lock", True), ("Cargo.lock", "../../Cargo.lock", True),
                                    ("Cargo.lock", "Cargo.lock", True), ("Cargo.lock", "../Cargo.lock", False),
                                    ("Cargo.lock", "../..", False), ("deploy/spin/spin.toml", "deploy", True),
                                    ("deploy/spin/spin.toml", "deploy/spin/", True), ("deploy/spin/spin.toml", "../../deploy", True),
                                    ("deploy/spin/spin.toml", "../../../deploy/spin/spin.toml", True),
                                    ("deploy/spin/spin.toml", "spin", False), ("deploy/spin/spin.toml", "deploy/worker", False),
                                    ("deploy/spin/spin.toml", "../../../../deploy", False)]:
            sources = {"crates/herald-core/tests/a.rs": f'read("{literal}")'}
            self.assertEqual(mutated.readers(sources, crates, path),
                             mutated.Readers(frozenset(), frozenset({"herald-core"} if read else ())), (path, literal))
        both = {"crates/herald-core/tests/a.rs": '"Cargo.lock"', "crates/herald-core/src/a.rs": 'include_str!("../../../Cargo.lock")'}
        self.assertEqual(mutated.readers(both, crates, "Cargo.lock"), mutated.Readers(frozenset({"herald-core"}), frozenset()))

    def test_a_source_is_compiled_for_tests_alone_under_tests_or_in_a_module_gated_by_cfg_test(self):
        directory = "crates/herald-core/"
        for source, declaring, alone in [
            ("tests/a/b.rs", {}, True),
            ("src/queue/tests.rs", {"src/queue.rs": "#[cfg(test)]\nmod tests;\n"}, True),
            ("src/queue/tests.rs", {"src/queue/mod.rs": "#[cfg(test)]\n#[path = \"tests.rs\"]\npub(crate) mod tests;\n"}, True),
            ("src/queue/tests/view.rs", {"src/queue.rs": "#[cfg(test)]\nmod tests;\n"}, True),
            ("src/tests/lambda.rs", {"src/main.rs": "#[cfg(test)]\nmod tests;\n"}, True),
            ("src/tests.rs", {"src/lib.rs": "#[cfg(test)]\nmod tests;\n"}, True),
            ("src/queue/tests.rs", {"src/queue.rs": "mod tests;\n"}, False),
            ("src/queue/tests.rs", {}, False),
            ("src/queue/view.rs", {"src/queue.rs": "#[cfg(test)]\nmod tests;\n"}, False),
            ("src/tests_of.rs", {"src/lib.rs": "#[cfg(test)]\nmod tests;\n"}, False),
            ("benches/a.rs", {}, False),
        ]:
            sources = {directory + name: text for name, text in declaring.items()}
            self.assertEqual(mutated.tested(directory + source, directory, sources), alone, (source, declaring))

    def test_a_crate_reads_its_version_by_name_through_clap_or_through_a_macro_expanded_in_it(self):
        sources = SOURCES | {
            "crates/herald-flows/src/agent.rs": 'macro_rules! agent [\n    () => { concat!("herald/", herald_core::version![]) };\n]\n',
            "crates/herald-wasm/src/lib.rs": "const AGENT: &str = herald_flows::agent! {};\n",
            "crates/herald-testing/src/cli.rs": '#[derive(Parser)]\n#[command(\n    name = "herald",\n    version,\n    about = "x"\n)]\nstruct Cli;\n',
            "crates/herald-store-sqlite/src/cli.rs": '#[command(version = "1.0", about = "prints the version")]\nstruct Cli {\n'
                                                     '    #[arg(long)]\n    version: bool,\n}\nconst X: &str = herald_core::repository!();\n',
        }
        self.assertEqual(mutated.version_readers(sources, mutated.members(METADATA)),
                         {"herald-core", "herald-ports", "herald-flows", "herald-wasm", "herald-testing"})
        self.assertEqual(mutated.definition("macro_rules! open { () => { x ", len("macro_rules! open")), "{ () => { x ")


class FromGreen(unittest.TestCase):
    """A release's gate and the nightly run, from the runs GitHub lists and
    this clone's history."""
    TAGGED = "refs/tags/v0.2.0"

    def answering(self, scheduled: str | Exception, released: str | Exception, ancestry: str | Exception,
                  diffs: dict[str, str | Exception], shown: dict[str, str] | None = None):
        asked = []

        def run(*command: str) -> str:
            asked.append(command)
            if command[:2] == ("gh", "api"):
                self.assertIn(command[2], {f"repos/o/r/{mutated.SCHEDULED}", f"repos/o/r/{mutated.RELEASED}"})
                out = scheduled if command[2] == f"repos/o/r/{mutated.SCHEDULED}" else released
            elif command[:3] == ("git", "rev-list", "--topo-order"):
                out = ancestry
            elif command[:3] == ("git", "diff", "--name-only"):
                self.assertEqual(command[4], "HEAD")
                out = diffs[command[3]]
            elif command[:2] == ("git", "show"):
                out = (shown or {})[command[2]]
            else:
                self.assertEqual(command[:2], ("cargo", "metadata"))
                out = json.dumps(METADATA)
            if isinstance(out, Exception):
                raise out
            return out
        patched = unittest.mock.patch.object(mutated, "run", run)
        environment = unittest.mock.patch.dict(os.environ, {"GITHUB_REPOSITORY": "o/r"})
        return asked, patched, environment

    @staticmethod
    def runs(*shas: str) -> str:
        return json.dumps({"total_count": len(shas), "workflow_runs": [{"head_sha": sha} for sha in shas]})

    def gate(self, scheduled, released, ancestry, diffs=None, shown=None):
        asked, patched, environment = self.answering(scheduled, released, ancestry, diffs or {}, shown)
        sourced = unittest.mock.patch.object(mutated, "sources", lambda crates: SOURCES if crates == mutated.members(METADATA) else {})
        with patched, environment, sourced:
            return asked, mutated.scope("push", "", self.TAGGED)

    def test_a_gate_after_a_version_stamp_mutates_the_crates_reading_their_own_version(self):
        shown = {"r1:Cargo.lock": workspace_lock(), "HEAD:Cargo.lock": workspace_lock(version="0.2.0"),
                 "r1:Cargo.toml": manifest(), "HEAD:Cargo.toml": manifest(version="0.2.0")}
        shown |= {f"{revision}:{path}": text for (revision, path), text in MEMBER_MANIFESTS.items()}
        asked, found = self.gate(self.runs(), self.runs("r1"), "tag\nr1\n",
                                 {"r1": "CHANGELOG.md\nCargo.lock\nCargo.toml\ndeploy/helm/herald/Chart.yaml\ndeploy/spin/spin.toml\n"},
                                 shown)
        self.assertEqual((found.whole, found.packages), (False, {"herald-core", "herald-ports"}))
        self.assertIn(("git", "show", "r1:Cargo.lock"), asked)
        self.assertIn(("git", "show", "HEAD:Cargo.lock"), asked)

    def test_a_gate_mutates_what_changed_since_the_nearest_ancestor_a_green_release_ran_at(self):
        asked, found = self.gate(self.runs("s9", "s1"), self.runs("r1", "r0"), "tag\nr1\nm\ns1\nr0\n",
                                 {"r1": "crates/herald-ports/src/lib.rs\n"})
        self.assertFalse(found.whole)
        self.assertEqual(found.packages, {"herald-ports", "herald-flows", "herald-wasm"})
        self.assertEqual(found.why, "changed since r1, with their dependents: herald-flows herald-ports herald-wasm")
        self.assertIn(("git", "diff", "--name-only", "r1", "HEAD"), asked)

    def test_a_gate_mutates_what_changed_since_a_nearer_green_scheduled_run(self):
        _, found = self.gate(self.runs("s1"), self.runs("r1"), "tag\ns1\nr1\n", {"s1": "crates/herald-store-sqlite/src/lib.rs\n"})
        self.assertEqual((found.whole, found.packages), (False, {"herald-store-sqlite"}))

    def test_a_gate_whose_only_change_is_the_changelog_mutates_nothing(self):
        _, found = self.gate(self.runs(), self.runs("r1"), "tag\nr1\n", {"r1": "CHANGELOG.md\n"})
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "false", "wasi": "false", "fastly": "false"})
        self.assertEqual(found.why, "no crate changed since r1, so nothing is mutated")

    def test_a_gate_with_no_green_run_at_an_ancestor_mutates_the_whole_workspace(self):
        for scheduled, released, ancestry in [(self.runs("later"), self.runs("other"), "tag\nm\n"),
                                              (self.runs(), self.runs(), "tag\nm\n"),
                                              (json.dumps({}), json.dumps({}), "tag\n"),
                                              (self.runs("s1"), self.runs("r1"), "")]:
            _, found = self.gate(scheduled, released, ancestry)
            self.assertTrue(found.whole, (scheduled, released, ancestry))
            self.assertEqual(found.why, "no green scheduled run or release is found at this commit or an ancestor, so the whole workspace is mutated")

    def test_a_gate_that_cannot_read_the_runs_or_the_history_mutates_the_whole_workspace(self):
        failed = mutated.subprocess.CalledProcessError(1, "gh")
        for scheduled, released, ancestry, diffs in [(failed, self.runs("r1"), "tag\nr1\n", {}),
                                                     (self.runs("s1"), failed, "tag\ns1\n", {}),
                                                     (self.runs("s1"), "<html>", "tag\ns1\n", {}),
                                                     (self.runs("s1"), self.runs(), FileNotFoundError("git"), {}),
                                                     (self.runs("s1"), self.runs(), failed, {})]:
            _, found = self.gate(scheduled, released, ancestry, diffs)
            self.assertTrue(found.whole, (scheduled, released, ancestry))
            self.assertTrue(found.why.startswith("the green runs or the history since them could not be read ("), found.why)

    def test_a_gate_whose_diff_cannot_be_read_mutates_the_whole_workspace(self):
        _, found = self.gate(self.runs("s1"), self.runs(), "tag\ns1\n", {"s1": mutated.subprocess.CalledProcessError(128, "git")})
        self.assertTrue(found.whole)
        self.assertTrue(found.why.startswith("the green runs or the history since them could not be read ("), found.why)

    def test_the_nightly_run_reads_the_green_scheduled_runs_alone(self):
        asked, patched, environment = self.answering(self.runs("s1"), self.runs("r1"), "head\nr1\ns1\n",
                                                     {"s1": "crates/herald-core/src/lib.rs\n"})
        with patched, environment:
            found = mutated.scope("schedule", mutated.NIGHTLY, mutated.MAIN)
        self.assertEqual([command[2] for command in asked if command[0] == "gh"], [f"repos/o/r/{mutated.SCHEDULED}"])
        self.assertIn("changed since s1", found.why)


class Scope(unittest.TestCase):
    def test_every_run_but_the_nightly_and_a_release_s_gate_mutates_the_whole_workspace(self):
        for event, schedule, ref in [("schedule", mutated.WEEKLY, mutated.MAIN), ("pull_request", "", "refs/pull/1/merge"),
                                     ("workflow_dispatch", "", mutated.MAIN), ("", "", ""),
                                     ("schedule", "0 0 * * *", mutated.MAIN)]:
            self.assertTrue(mutated.scope(event, schedule, ref).whole, event)
        self.assertEqual(mutated.scope("schedule", mutated.WEEKLY, mutated.MAIN).why,
                         "the weekly run mutates the whole workspace")

    def test_a_pull_request_cuts_its_diff_into_fewer_shards_than_a_whole_run(self):
        found = mutated.scope("pull_request", "", "refs/pull/1/merge")
        self.assertEqual(found.outputs()["matrix"], "[0,1,2,3,4,5,6,7,8,9,10,11]")
        self.assertEqual(found.outputs()["shards"], "--workspace")
        self.assertEqual(mutated.scope("workflow_dispatch", "", mutated.MAIN).outputs()["matrix"], WHOLE)

    def test_a_push_to_main_mutates_nothing(self):
        found = mutated.scope("push", "", mutated.MAIN)
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE,
                                           "total": "96", "wasm": "false", "wasi": "false", "fastly": "false"})


class Cutting(unittest.TestCase):
    def test_a_shard_holds_as_many_mutants_as_end_inside_its_minutes_at_the_slowest_rate(self):
        for cut, held in [(mutated.WHOLE_CUT, 303), (mutated.PULL_REQUEST_CUT, 22)]:
            self.assertEqual(cut.shards(1), 1)
            self.assertEqual(cut.shards(held), 1)
            self.assertEqual(cut.shards(held + 1), 2)
            self.assertLessEqual(held * cut.seconds_per_mutant + mutated.SETUP_SECONDS, cut.minutes * 60)
        self.assertEqual(mutated.WHOLE_CUT.shards(10000), 34)
        self.assertEqual(mutated.PULL_REQUEST_CUT.shards(137), 7)

    def test_the_shards_are_capped_and_unknown_mutants_take_the_cap(self):
        for cut in (mutated.WHOLE_CUT, mutated.PULL_REQUEST_CUT):
            self.assertEqual(cut.shards(10**6), cut.most)
            self.assertEqual(cut.shards(None), cut.most)
        self.assertLess(mutated.PULL_REQUEST_CUT.minutes, mutated.WHOLE_CUT.minutes)

    def test_every_shard_aims_well_inside_its_job_s_limit(self):
        workflow = (mutated.ROOT / ".github" / "workflows" / mutated.WORKFLOW).read_text(encoding="utf-8")
        shard = workflow[workflow.index("  mutants-shard:"):workflow.index("  mutants-wasm:")]
        limit = int(re.search(r"timeout-minutes: (\d+)", shard).group(1))
        for cut in (mutated.WHOLE_CUT, mutated.PULL_REQUEST_CUT):
            self.assertLessEqual(cut.minutes * 2, limit)


class Counting(unittest.TestCase):
    def listing(self, mutants: int | None):
        asked = []

        def listed(arguments: list[str]) -> int | None:
            asked.append(arguments)
            return mutants
        return asked, listed

    def test_a_pull_request_lists_its_diff_s_mutants_as_its_shards_mutate_them(self):
        asked, listed = self.listing(137)
        found = mutated.counted(mutated.scope("pull_request", "", "refs/pull/1/merge"), listed, "/t/change.diff")
        self.assertEqual(asked, [["--workspace", *EXCLUDING.split(), "--in-diff", "/t/change.diff"]])
        self.assertEqual(found.outputs()["matrix"], "[0,1,2,3,4,5,6]")
        self.assertTrue(found.why.endswith("; 137 mutants listed, cut into 7 shards"), found.why)

    def test_a_nightly_run_lists_the_packages_it_mutates_whole(self):
        asked, listed = self.listing(700)
        scoped = mutated.Scope(False, frozenset({"herald-core", "herald-wasi"}), "changed")
        found = mutated.counted(scoped, listed, None)
        self.assertEqual(asked, [["--package", "herald-core", *EXCLUDING.split()]])
        self.assertEqual(found.outputs()["matrix"], "[0,1,2]")

    def test_no_mutant_listed_runs_no_shard_and_leaves_the_runtime_jobs_theirs(self):
        _, listed = self.listing(0)
        found = mutated.counted(mutated.scope("pull_request", "", "refs/pull/1/merge"), listed, "/t/change.diff")
        self.assertEqual(found.outputs()["shards"], "")
        self.assertEqual(found.outputs()["wasm"], "true")
        _, listed = self.listing(11)
        found = mutated.counted(mutated.scope("pull_request", "", "refs/pull/1/merge"), listed, "/t/change.diff")
        self.assertTrue(found.why.endswith("; 11 mutants listed, cut into 1 shard"), found.why)

    def test_mutants_that_cannot_be_listed_take_the_cap(self):
        _, listed = self.listing(None)
        found = mutated.counted(mutated.scope("workflow_dispatch", "", mutated.MAIN), listed, None)
        self.assertEqual(found.outputs()["matrix"], WHOLE)
        self.assertIn("could not be listed, so they are cut into 96 shards", found.why)

    def test_the_mutants_are_counted_from_cargo_mutants_json_listing_or_left_unknown(self):
        def answering(out: str | Exception):
            def run(*command: str) -> str:
                self.assertEqual(command[:4], ("cargo", "mutants", "--list", "--json"))
                if isinstance(out, Exception):
                    raise out
                return out
            return unittest.mock.patch.object(mutated, "run", run)
        for out, mutants in [('[{"name": "a"}, {"name": "b"}]', 2), ("[]", 0), ("", 0), ("\n", 0), ("Found 2 mutants", None),
                             (mutated.subprocess.CalledProcessError(1, "cargo"), None), (FileNotFoundError(), None)]:
            with answering(out):
                self.assertEqual(mutated.listed(["--workspace"]), mutants, out)

    def test_the_mutants_named_by_hand_are_listed_and_cut_as_the_shards_mutate_them(self):
        asked, listed = self.listing(500)
        found = mutated.counted(mutated.asked(mutated.scope("workflow_dispatch", "", mutated.MAIN), "", "herald-config/src/load"),
                                listed, None)
        self.assertEqual(asked, [["--workspace", *EXCLUDING.split(), "--re", "herald-config/src/load"]])
        self.assertEqual((found.outputs()["matrix"], found.outputs()["total"]), ("[0,1]", "2"))

    def test_a_shard_named_by_hand_is_run_as_named_and_lists_nothing(self):
        asked, listed = self.listing(500)
        found = mutated.counted(mutated.asked(mutated.scope("workflow_dispatch", "", mutated.MAIN), "16/29", ""), listed, None)
        self.assertEqual((asked, found.outputs()["matrix"], found.outputs()["total"]), ([], "[16]", "29"))

    def test_a_scope_mutating_nothing_lists_nothing(self):
        asked, listed = self.listing(5)
        found = mutated.counted(mutated.scope("push", "", mutated.MAIN), listed, None)
        self.assertEqual((asked, found.outputs()["shards"]), ([], ""))


class Asked(unittest.TestCase):
    WHOLE = mutated.scope("workflow_dispatch", "", mutated.MAIN)

    def test_nothing_named_leaves_the_scope_as_it_is(self):
        self.assertEqual(mutated.asked(self.WHOLE, "", ""), self.WHOLE)

    def test_a_named_shard_and_mutants_run_alone_and_no_runtime_job(self):
        found = mutated.asked(self.WHOLE, "3/7", "lib\\.rs:382")
        self.assertEqual(found.outputs(), {"shards": "--workspace", "excluded": EXCLUDING, "examined": "lib\\.rs:382",
                                           "matrix": "[3]", "total": "7", "wasm": "false", "wasi": "false", "fastly": "false"})
        self.assertTrue(found.why.endswith("; only the mutants matching 'lib\\\\.rs:382'; only shard 3 of 7"), found.why)
        self.assertEqual(mutated.asked(self.WHOLE, "0/1", "").outputs()["matrix"], "[0]")
        self.assertEqual(mutated.asked(self.WHOLE, "", "x").outputs()["wasm"], "false")

    def test_a_shard_not_named_as_k_below_n_is_refused(self):
        for shard in ["7/7", "8/7", "3", "-1/7", "3/7/1", " 3/7", "a/b", "3/0"]:
            with self.assertRaisesRegex(ValueError, "K/N, K below N", msg=shard):
                mutated.asked(self.WHOLE, shard, "")

    def test_mutants_named_on_more_than_one_line_are_refused(self):
        with self.assertRaisesRegex(ValueError, "one line"):
            mutated.asked(self.WHOLE, "", "a\nb")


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


class Repository(unittest.TestCase):
    def test_the_workflow_is_scheduled_on_the_nightly_and_the_weekly_cron_alone(self):
        workflow = (mutated.ROOT / ".github" / "workflows" / mutated.WORKFLOW).read_text(encoding="utf-8")
        self.assertEqual(re.findall(r'- cron: "([^"]+)"', workflow), [mutated.NIGHTLY, mutated.WEEKLY])

    def test_the_shards_exclude_every_crate_held_unsharded(self):
        workflow = (mutated.ROOT / ".github" / "workflows" / mutated.WORKFLOW).read_text(encoding="utf-8")
        for name in mutated.UNSHARDED:
            self.assertIn(f"crates/{name}/**", mutated.EXCLUDED)
        shard = workflow[workflow.index("  mutants-shard:"):workflow.index("  mutants-wasm:")]
        script = (mutated.ROOT / ".github" / "scripts" / "mutants-shard.sh").read_text(encoding="utf-8")
        self.assertIn("run: .github/scripts/mutants-shard.sh", shard)
        self.assertIn('"${excluded[@]}" "${examined[@]}" "${scope[@]}"', script)
        self.assertNotIn("--exclude", shard + script)

    def test_a_release_s_gate_is_ci_called_on_a_v_tag_with_the_runs_readable(self):
        workflow = (mutated.ROOT / ".github" / "workflows" / mutated.RELEASE).read_text(encoding="utf-8")
        gate = workflow[workflow.index("  gate:"):workflow.index("  build:")]
        self.assertIn(f"uses: ./.github/workflows/{mutated.WORKFLOW}", gate)
        self.assertIn("actions: read", gate)
        self.assertRegex(workflow, r'tags:\n(\s+- "v[^"]+"\n)+')
        called = (mutated.ROOT / ".github" / "workflows" / mutated.WORKFLOW).read_text(encoding="utf-8")
        self.assertIn(f"startsWith(github.ref, '{mutated.TAG}')", called)

    def test_every_gate_job_but_mutation_runs_whatever_the_mutants_scope_names(self):
        workflow = (mutated.ROOT / ".github" / "workflows" / mutated.WORKFLOW).read_text(encoding="utf-8")
        jobs = re.split(r"\n(?=  [a-z][a-z0-9-]*:\n)", workflow[workflow.index("\njobs:\n"):])[1:]
        others = [job for job in jobs if not job.startswith("  mutants")]
        self.assertGreater(len(others), 5)
        for job in others:
            code = [line for line in job.splitlines() if not line.lstrip().startswith("#")]
            self.assertFalse([line for line in code if "mutants-scope" in line], code[0])

    def test_every_file_a_release_stamps_is_traced_or_unread(self):
        for path in release.STAMPED:
            self.assertTrue(path in mutated.TRACED or mutated.unread(path), path)

    def test_every_source_shaped_as_a_test_module_is_gated_by_cfg_test(self):
        crates = {f"crates/{path.name}/": path.name for path in (mutated.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file()}
        sources = mutated.sources(crates)
        shaped = [source for source in sources if "/src/" in source and (source.endswith("/tests.rs") or "/tests/" in source.split("/src/", 1)[1])]
        self.assertGreater(len(shaped), 100)
        self.assertEqual([source for source in shaped if not mutated.tested(source, mutated.home(source, crates), sources)], [])

    def test_every_named_file_is_in_the_repository(self):
        for path in mutated.NAMED_FILES:
            self.assertTrue((mutated.ROOT / path).is_file(), path)

    def test_no_crate_names_a_path_held_unread(self):
        literal = re.compile(r'"(?:\.\./)*([^"\s]+)"')
        found = [
            f"{path}: {match.group(1)}"
            for path in (mutated.ROOT / "crates").rglob("*.rs")
            for match in literal.finditer(path.read_text(encoding="utf-8"))
            if mutated.unread(match.group(1)) and match.group(1) not in FORGE_PLACES
        ]
        self.assertEqual(found, [])

if __name__ == "__main__":
    unittest.main()
