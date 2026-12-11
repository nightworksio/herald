"""heavy.py's heavy jobs of a run: python3 -m unittest discover .github/scripts"""
import json
import os
import posixpath
import re
import subprocess
import tomllib
import unittest
import unittest.mock

import heavy
import reach
from test_reach import PACKAGE, ROOT, chart, manifest, spin, tree, workspace_lock


def package(name: str, *on: str) -> dict:
    return {
        "name": name,
        "manifest_path": f"{ROOT}/crates/{name}/Cargo.toml",
        "dependencies": [{"name": dependency, "path": f"{ROOT}/crates/{dependency}"} for dependency in on],
    }


METADATA = {
    "workspace_root": ROOT,
    "packages": [
        package("herald-core"),
        package("herald-config", "herald-core"),
        package("herald-dest-email", "herald-core"),
        package("herald", "herald-config"),
        package("herald-wasm", "herald-config"),
        package("herald-wasi", "herald-config"),
        package("herald-fastly", "herald-wasi"),
        package("herald-pieces-writer"),
        package("herald-live", "herald"),
    ],
}
NAMES = frozenset(entry["name"] for entry in METADATA["packages"])
FUZZ_MANIFEST = """[package]
name = "herald-fuzz"

[[bin]]
name = "config"
path = "fuzz_targets/config.rs"

[[bin]]
name = "email"
path = "fuzz_targets/email.rs"
"""
FILES = {
    "fuzz/Cargo.toml": FUZZ_MANIFEST,
    "fuzz/fuzz_targets/config.rs": "use herald_config::load;\nfuzz_target!(|text: &str| { let _ = herald_config::load(text); });\n",
    "fuzz/fuzz_targets/email.rs": '#[path = "../../crates/herald-dest-email/tests/email/read.rs"]\nmod read;\n',
    "crates/herald-dest-email/tests/email/read.rs": "use herald_dest_email::Message;\n",
    ".github/workflows/fuzz.yml": "name: fuzz\njobs:\n  fuzz:\n    steps:\n      - run: .github/scripts/install-tool.sh cargo-fuzz\n",
    ".github/workflows/ci.yml": (
        "name: ci\njobs:\n"
        "  compute:\n    steps:\n      - run: .github/scripts/install-tool.sh wasmtime\n"
        "  wasm:\n    steps:\n      - run: .github/scripts/install-tool.sh deno\n"
        "  image:\n    steps:\n      - run: .github/scripts/install-tool.sh kind\n"
        "  coverage:\n    steps:\n      - run: .github/scripts/install-tool.sh cargo-llvm-cov\n"
    ),
}
INSTALLER = """#!/usr/bin/env bash
tool="$1"
case "$tool" in
  wasmtime)
    version=1
    ;;
  deno)
    version=2
    ;;
  cargo-fuzz)
    version=3
    ;;
esac
download "$version"
"""
SOURCES = {"crates/herald/tests/cli/examples.rs": 'let pending = vec![PathBuf::from("deploy")];\n'}
NOTHING = {"compute": "false", "wasm": "false", "image": "false", "msrv": "false", "coverage": "false", "dogfood": "false"}
EVERY = dict.fromkeys(NOTHING, "true")


def read(path: str) -> str:
    return FILES[path]


def outputs(paths: list[str], shown: dict[tuple[str, str], str] | None = None,
            sources: dict[str, str] | None = None) -> dict[str, dict[str, str]]:
    """Each workflow's outputs for `paths`, changed since g1, the members'
    sources being `sources`."""
    found = heavy.change("g1", paths, METADATA, tree(shown or {}, SOURCES if sources is None else sources))
    return {name: heavy.decided(name, found, read) for name in heavy.FILES}


class Decided(unittest.TestCase):
    def test_a_version_stamp_runs_no_heavy_job(self):
        shown = {("g1", reach.LOCK): workspace_lock(), ("HEAD", reach.LOCK): workspace_lock("0.2.0"),
                 ("g1", reach.FUZZ_LOCK): workspace_lock(), ("HEAD", reach.FUZZ_LOCK): workspace_lock("0.2.0"),
                 ("g1", reach.MANIFEST): manifest(), ("HEAD", reach.MANIFEST): manifest("0.2.0"),
                 ("g1", reach.CHART): chart(), ("HEAD", reach.CHART): chart("0.2.0"),
                 ("g1", reach.SPIN): spin(), ("HEAD", reach.SPIN): spin("0.2.0")}
        found = outputs(["CHANGELOG.md", reach.LOCK, reach.FUZZ_LOCK, reach.MANIFEST, reach.CHART, reach.SPIN], shown)
        self.assertEqual(found, {"ci": NOTHING, "fuzz": {"targets": "[]"}, "codeql": {"actions": "false", "rust": "false"}})

    def test_an_msrv_raise_runs_msrv_alone_and_the_edition_everything(self):
        raised = {("g1", reach.MANIFEST): manifest(), ("HEAD", reach.MANIFEST): manifest(package=PACKAGE.replace('"1.95"', '"1.98"'))}
        found = outputs([reach.MANIFEST], raised, {})
        self.assertEqual(found, {"ci": NOTHING | {"msrv": "true"}, "fuzz": {"targets": "[]"}, "codeql": {"actions": "false", "rust": "false"}})
        relicensed = {("g1", reach.MANIFEST): manifest(), ("HEAD", reach.MANIFEST): manifest(package=PACKAGE.replace("MIT OR Apache-2.0", "MIT"))}
        self.assertEqual(outputs([reach.MANIFEST], relicensed, {})["ci"], NOTHING)
        edition = {("g1", reach.MANIFEST): manifest(), ("HEAD", reach.MANIFEST): manifest().replace('"2024"', '"2021"')}
        self.assertTrue(heavy.change("g1", [reach.MANIFEST], METADATA, tree(edition)).startswith("what the change since g1 reaches could not be told ("))

    def test_documentation_no_crate_reads_runs_no_heavy_job(self):
        found = outputs([".docs/decisions/0001-x.md", "README.md", ".github/scripts/release.py"])
        self.assertEqual(found, {"ci": NOTHING, "fuzz": {"targets": "[]"}, "codeql": {"actions": "false", "rust": "false"}})

    def test_a_crate_runs_the_jobs_building_it_or_a_dependent_and_the_targets_naming_one(self):
        found = outputs(["crates/herald-config/src/load.rs"])
        self.assertEqual(found["ci"], EVERY)
        self.assertEqual(found["fuzz"], {"targets": '["config"]'})
        self.assertEqual(found["codeql"], {"actions": "false", "rust": "true"})
        found = outputs(["crates/herald-pieces-writer/src/lib.rs"])
        self.assertEqual(found["ci"], NOTHING | {"compute": "true", "msrv": "true", "coverage": "true"})
        self.assertEqual(found["fuzz"], {"targets": "[]"})
        found = outputs(["crates/herald-live/src/lib.rs"])
        self.assertEqual(found["ci"], NOTHING)
        self.assertEqual(found["codeql"], {"actions": "false", "rust": "true"})

    def test_a_crate_the_fuzz_targets_take_a_module_of_runs_them(self):
        found = outputs(["crates/herald-dest-email/tests/email/read.rs"])
        self.assertEqual(found["fuzz"], {"targets": '["email"]'})
        self.assertEqual(found["ci"], NOTHING | {"msrv": "true", "coverage": "true"})

    def test_a_fuzz_target_alone_runs_it_and_the_rust_analysis(self):
        for paths, targets in [(["fuzz/fuzz_targets/email.rs"], '["email"]'), (["fuzz/corpus/config/seed"], '["config"]'),
                               (["fuzz/herald.dict"], '["config","email"]'), (["fuzz/Cargo.toml"], '["config","email"]')]:
            found = outputs(paths)
            self.assertEqual(found["fuzz"], {"targets": targets}, paths)
            self.assertEqual(found["ci"], NOTHING, paths)
            self.assertEqual(found["codeql"], {"actions": "false", "rust": "true"}, paths)

    def test_the_fuzz_lock_beyond_the_crates_version_runs_every_target(self):
        shown = {("g1", reach.FUZZ_LOCK): workspace_lock(), ("HEAD", reach.FUZZ_LOCK): workspace_lock(serde={"version": "1.0.2"})}
        self.assertEqual(outputs([reach.FUZZ_LOCK], shown)["fuzz"], {"targets": '["config","email"]'})

    def test_a_file_a_job_reads_runs_it(self):
        for path, job in [("Containerfile", "image"), (".github/scripts/image-smoke.sh", "image"),
                          ("deploy/kubernetes/deployment.yaml", "image"), ("deploy/fastly/fastly.toml", "compute"),
                          ("deploy/deno/main.ts", "wasm"), (".github/action/run.sh", "dogfood"),
                          (".github/dogfood/markers.json", "dogfood"), ("action.yml", "dogfood")]:
            self.assertEqual(outputs([path], sources={})["ci"], NOTHING | {job: "true"}, path)

    def test_a_crate_s_tests_reading_a_file_run_the_jobs_testing_it(self):
        found = outputs(["deploy/compose/herald.toml"])
        self.assertEqual(found["ci"], NOTHING | {"image": "true", "msrv": "true", "coverage": "true"})
        self.assertEqual(found["codeql"], {"actions": "false", "rust": "false"})

    def test_the_chart_and_the_spin_manifest_beyond_their_version_run_their_jobs(self):
        shown = {("g1", reach.CHART): chart(), ("HEAD", reach.CHART): chart(more="description: herald\n"),
                 ("g1", reach.SPIN): spin(), ("HEAD", reach.SPIN): spin(more='description = "herald"\n')}
        self.assertEqual(outputs([reach.CHART], shown, {})["ci"], NOTHING | {"image": "true"})
        self.assertEqual(outputs([reach.SPIN], shown, {})["ci"], NOTHING | {"compute": "true"})
        self.assertEqual(outputs([reach.SPIN], shown)["ci"], NOTHING | {"compute": "true", "msrv": "true", "coverage": "true"})

    def test_the_workflows_and_the_action_run_the_actions_analysis(self):
        for path in [".github/workflows/live.yml", "action.yml"]:
            self.assertEqual(outputs([path])["codeql"]["actions"], "true", path)

    def test_a_tool_pinned_otherwise_runs_the_jobs_installing_it(self):
        moved = INSTALLER.replace("version=1", "version=9")
        found = outputs([reach.INSTALLER], {("g1", reach.INSTALLER): INSTALLER, ("HEAD", reach.INSTALLER): moved})
        self.assertEqual(found["ci"], NOTHING | {"compute": "true"})
        self.assertEqual(found["fuzz"], {"targets": "[]"})
        shared = INSTALLER.replace('download "$version"', 'fetch "$version"')
        found = outputs([reach.INSTALLER], {("g1", reach.INSTALLER): INSTALLER, ("HEAD", reach.INSTALLER): shared})
        self.assertEqual(found["ci"], NOTHING | {"compute": "true", "wasm": "true"})
        self.assertEqual(found["fuzz"], {"targets": '["config","email"]'})

    def test_a_path_under_deploy_nothing_claims_runs_every_ci_job(self):
        self.assertEqual(outputs(["deploy/fly/fly.toml"])["ci"], EVERY)
        self.assertEqual(outputs(["deploy/lambda/template.yaml"])["ci"], NOTHING | {"msrv": "true", "coverage": "true"})

    def test_the_workflows_the_reach_and_the_toolchain_run_everything(self):
        for path in sorted(heavy.EVERYTHING):
            found = heavy.change("g1", [path, "README.md"], METADATA, tree())
            self.assertEqual(found, f"{path} changed since g1")
            self.assertEqual(heavy.decided("ci", found, read), EVERY)
            self.assertEqual(heavy.decided("fuzz", found, read), {"targets": '["config","email"]'})
            self.assertEqual(heavy.decided("codeql", found, read), {"actions": "true", "rust": "true"})

    def test_a_path_that_may_reach_a_build_or_whose_reach_cannot_be_told_runs_everything(self):
        self.assertEqual(heavy.change("g1", ["herald.schema.json"], METADATA, tree()),
                         "herald.schema.json changed since g1 and may reach a build or a test")
        found = heavy.change("g1", [reach.MANIFEST], METADATA, tree({("g1", reach.MANIFEST): manifest()}))
        self.assertTrue(found.startswith("what the change since g1 reaches could not be told ("), found)
        found = heavy.change("g1", [reach.INSTALLER], METADATA, tree({("g1", reach.INSTALLER): INSTALLER}))
        self.assertTrue(found.startswith("what the change since g1 reaches could not be told ("), found)

    def test_what_a_run_says_names_the_reach_and_each_decision(self):
        found = heavy.change("g1", ["crates/herald-pieces-writer/src/lib.rs"], METADATA, tree())
        self.assertEqual(heavy.said(found, {"targets": "[]"}), "the change reaches herald-pieces-writer; targets: []")
        self.assertEqual(heavy.said("rust-toolchain.toml changed since g1", {}), "rust-toolchain.toml changed since g1, so every heavy job runs")


class Measured(unittest.TestCase):
    """What a run measures its change from, by its event."""

    def measured(self, name: str, event: str, ref: str, answers: dict[tuple[str, ...], str | Exception]):
        asked = []

        def run(*command: str) -> str:
            asked.append(command)
            out = answers[command[:3]] if command[:3] in answers else answers[command[:2]]
            if isinstance(out, Exception):
                raise out
            return out
        with unittest.mock.patch.object(reach, "run", run), unittest.mock.patch.dict(os.environ, {"GITHUB_REPOSITORY": "o/r"}):
            return asked, heavy.measured(name, event, ref, "b1")

    def test_every_run_but_a_pull_request_s_and_a_push_to_main_runs_everything(self):
        for name, event, ref in [("ci", "schedule", heavy.MAIN), ("ci", "workflow_dispatch", heavy.MAIN),
                                 ("ci", "push", "refs/tags/v0.2.2"), ("fuzz", "push", "refs/tags/v0.2.2"),
                                 ("codeql", "schedule", heavy.MAIN), ("ci", "", "")]:
            asked, found = self.measured(name, event, ref, {})
            self.assertEqual(asked, [])
            self.assertEqual(found, f"a {event or 'called'} run on {ref} is neither a pull request nor a push to main")
        asked, found = self.measured("codeql", "push", heavy.MAIN, {})
        self.assertEqual(asked, [])
        self.assertEqual(found, "codeql analyses each push to main whole, the base of the pull requests after it")

    def test_a_pull_request_measures_its_diff_from_its_merge_base(self):
        asked, found = self.measured("codeql", "pull_request", "refs/pull/1/merge", {
            ("git", "merge-base"): "m1\n", ("git", "diff", "--name-only"): "README.md\n",
            ("cargo", "metadata"): json.dumps(METADATA)})
        self.assertIn(("git", "merge-base", "b1", "HEAD"), asked)
        self.assertIn(("git", "diff", "--name-only", "m1", "HEAD"), asked)
        self.assertEqual(found.paths, {"README.md"})
        asked, found = self.measured("ci", "pull_request", "refs/pull/1/merge", {
            ("git", "merge-base"): subprocess.CalledProcessError(128, "git")})
        self.assertTrue(found.startswith("the pull request's diff could not be read ("), found)

    def test_a_push_to_main_measures_from_the_nearest_green_push_or_scheduled_run(self):
        listed = json.dumps({"workflow_runs": [{"head_sha": "g1"}]})
        for name in ["ci", "fuzz"]:
            asked, found = self.measured(name, "push", heavy.MAIN, {
                ("gh", "api"): listed, ("git", "rev-list", "--topo-order"): "h\ng1\n",
                ("git", "diff", "--name-only"): "crates/herald/src/main.rs\n", ("cargo", "metadata"): json.dumps(METADATA)})
            file = heavy.FILES[name]
            self.assertIn(("gh", "api", f"repos/o/r/actions/workflows/{file}/runs?event=push&status=success&branch=main&per_page=30"), asked)
            self.assertIn(("gh", "api", f"repos/o/r/actions/workflows/{file}/runs?event=schedule&status=success&branch=main&per_page=30"), asked)
            self.assertEqual(found.built, {"herald", "herald-live"})

    def test_a_push_to_main_with_no_green_run_or_none_readable_runs_everything(self):
        asked, found = self.measured("ci", "push", heavy.MAIN, {
            ("gh", "api"): json.dumps({"workflow_runs": []}), ("git", "rev-list", "--topo-order"): "h\n"})
        self.assertEqual(found, "no green push or scheduled run of ci.yml on main is found at this commit or an ancestor")
        asked, found = self.measured("fuzz", "push", heavy.MAIN, {("gh", "api"): "not json"})
        self.assertTrue(found.startswith("the green runs or the history since them could not be read ("), found)

    def test_a_workspace_that_cannot_be_read_runs_everything(self):
        asked, found = self.measured("ci", "pull_request", "refs/pull/1/merge", {
            ("git", "merge-base"): "m1\n", ("git", "diff", "--name-only"): "README.md\n",
            ("cargo", "metadata"): subprocess.CalledProcessError(101, "cargo")})
        self.assertTrue(found.startswith("the workspace could not be read ("), found)


TOKEN = re.compile(r"(?<![\w.-])((?:\.github|deploy|crates|fuzz)/[\w./-]*\w|Containerfile|action\.yml)")
QUOTED = re.compile(r"""["'`]([\w.][\w./-]*)["'`]""")
SCRIPTS = (".sh", ".mjs", ".ts", ".js")


def text(path: str) -> str:
    return (reach.ROOT / path).read_text(encoding="utf-8")


class Repository(unittest.TestCase):
    def setUp(self):
        self.top, self.jobs = reach.sections(text(reach.CI))

    def covered(self, job: heavy.Job, path: str) -> bool:
        """Whether `job` reads `path`, a file or a directory, or builds the member holding it."""
        if heavy.claimed(path, job.reads) or any(read.startswith(f"{path}/") for read in job.reads) or path == reach.INSTALLER:
            return True
        built = {} if isinstance(job.crates, heavy.Every) else {f"crates/{name}/": name for name in job.crates}
        return reach.home(path, built) is not None

    def test_each_heavy_job_of_ci_runs_by_its_own_output_of_the_reach(self):
        outputs = {line.strip().split(":", 1)[0] for line in self.jobs["reach"] if "steps.reach.outputs." in line}
        self.assertEqual(outputs, set(heavy.CI_JOBS))
        for name, job in heavy.CI_JOBS.items():
            first = next(line for line in self.jobs[job.ids[0]] if line.startswith("    if: "))
            self.assertIn(f"needs.reach.outputs.{name} != 'false'", first, name)
            anchor = re.fullmatch(r"    if: &(\S+) .*", first)
            for named in job.ids:
                self.assertIn("    needs: reach", self.jobs[named], named)
                self.assertIn(f"    if: *{anchor.group(1)}" if named != job.ids[0] else first, self.jobs[named], named)
        reaching = {named for job in heavy.CI_JOBS.values() for named in job.ids}
        others = [name for name, lines in self.jobs.items() if "needs.reach.outputs." in "\n".join(lines) and name not in reaching]
        self.assertEqual(others, [])
        for fast in ["fmt", "clippy", "test", "deny", "audit"]:
            self.assertNotIn("reach", "\n".join(self.jobs[fast]), fast)

    def test_each_heavy_job_builds_the_members_its_cargo_lines_name(self):
        for name, job in heavy.CI_JOBS.items():
            lines = "\n".join(line for named in job.ids for line in self.jobs[named] if re.search(r"\bcargo (?:build|test|clippy|llvm-cov)", line))
            if isinstance(job.crates, heavy.Every):
                self.assertIn("--workspace", lines, name)
                self.assertEqual(set(re.findall(r"--exclude (\S+)", lines)), set(job.crates.but), name)
            elif lines:
                self.assertEqual(set(re.findall(r"(?:-p|--package) (\S+)", lines)), set(job.crates), name)
            else:
                self.assertIn("uses: ./", "\n".join(self.jobs[job.ids[0]]), name)

    def test_each_path_a_heavy_job_or_a_script_it_runs_names_is_one_it_reads(self):
        unseen = []
        for name, job in heavy.CI_JOBS.items():
            named = {path for jid in job.ids for line in self.jobs[jid] for path in TOKEN.findall(line) if (reach.ROOT / path).exists()}
            unseen += [f"{name}: {path}" for path in sorted(named) if not self.covered(job, path)]
            for script in sorted(path for path in named if path.endswith(SCRIPTS) and (reach.ROOT / path).is_file()):
                body = text(script)
                for literal in set(QUOTED.findall(body)) | set(TOKEN.findall(body)):
                    places = {posixpath.normpath(posixpath.join(posixpath.dirname(script), literal))}
                    places |= {posixpath.normpath(literal)} if "/" in literal else set()
                    unseen += [f"{name}: {script}: {place}" for place in sorted(places)
                               if not place.startswith("..") and (reach.ROOT / place).exists() and not self.covered(job, place)]
        self.assertEqual(unseen, [])

    def test_every_place_a_heavy_job_reads_is_in_the_repository_and_traced_or_unread_by_the_crates(self):
        for job in heavy.CI_JOBS.values():
            for path in job.reads:
                self.assertTrue((reach.ROOT / path).exists(), path)
                self.assertTrue(reach.home(path, {"crates/": "any"}) or reach.followed(path) or reach.unread(path), path)
        for path in heavy.UNRUN:
            self.assertTrue((reach.ROOT / path).exists(), path)

    def test_every_file_under_deploy_is_claimed_by_a_job_or_left_to_none(self):
        listed = reach.run("git", "ls-files", "deploy").splitlines()
        self.assertGreater(len(listed), 30)
        self.assertEqual([path for path in listed if heavy.unclaimed(path)], [])

    def test_the_fuzz_targets_are_the_harness_s_with_the_members_they_name(self):
        names = frozenset(path.name for path in (reach.ROOT / "crates").iterdir() if (path / "Cargo.toml").is_file())
        found = heavy.targets(text, names)
        declared = [binary["name"] for binary in tomllib.loads(text(heavy.FUZZ_MANIFEST))["bin"]]
        self.assertEqual([target.name for target in found], declared)
        self.assertGreater(len(found), 15)
        for target in found:
            self.assertTrue(target.crates, target.name)
            for path in target.files:
                self.assertTrue((reach.ROOT / path).is_file(), path)
        email = next(target for target in found if target.name == "email")
        self.assertEqual(email.crates, {"herald-core", "herald-dest-email"})

    def test_fuzz_runs_the_targets_the_reach_names_and_the_release_runs_fuzz_whole(self):
        fuzz = text(f"{reach.WORKFLOWS}fuzz.yml")
        self.assertIn("target: ${{ fromJSON(needs.reach.outputs.targets) }}", fuzz)
        self.assertIn("run: env -u RUSTUP_TOOLCHAIN python3 .github/scripts/heavy.py fuzz", fuzz)
        self.assertRegex(fuzz, r"\n  workflow_call:\n")
        release = text(f"{reach.WORKFLOWS}release.yml")
        self.assertIn("uses: ./.github/workflows/fuzz.yml", release)
        self.assertRegex(release, r"needs: \[verify, gate, fuzz\]")
        self.assertIn("run: python3 .github/scripts/heavy.py ci", text(reach.CI))
        self.assertIn("run: python3 .github/scripts/heavy.py codeql", text(f"{reach.WORKFLOWS}codeql.yml"))


if __name__ == "__main__":
    unittest.main()
