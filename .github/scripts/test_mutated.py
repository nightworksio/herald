"""mutated.py's scope of a ci run: python3 -m unittest discover .github/scripts"""
import json
import os
import re
import unittest
import unittest.mock

import mutated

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
        self.assertEqual(found, {"herald-core", "herald-store-sqlite"})

    def test_a_path_outside_every_crate_a_build_or_test_may_read_is_named(self):
        for path in ["Cargo.lock", "Cargo.toml", ".docs/settings.md", "README.md", ".cargo/mutants.toml",
                     ".github/workflows/ci.yml", ".github/scripts/install-tool.sh", ".github/dogfood/herald.toml",
                     "deploy/tests/fixture.mjs",
                     "crates/herald-gone/src/lib.rs"]:
            self.assertEqual(mutated.changed(["crates/herald-core/src/lib.rs", path], self.CRATES), path)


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
        found = mutated.since(None, [], METADATA, mutated.NIGHTLY_BASIS)
        self.assertTrue(found.whole)
        self.assertEqual(found.why, "no green scheduled run is found at this commit or an ancestor, so the whole workspace is mutated")
        self.assertEqual(found.outputs(), {"shards": "--workspace", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "true", "wasi": "true", "fastly": "true"})

    def test_a_read_path_outside_the_crates_mutates_the_whole_workspace(self):
        found = mutated.since("g1", ["crates/herald-core/src/lib.rs", "Cargo.lock"], METADATA, mutated.NIGHTLY_BASIS)
        self.assertTrue(found.whole)
        self.assertIn("Cargo.lock changed since g1", found.why)

    def test_the_changed_crates_and_their_dependents_are_mutated_the_runtimes_by_their_own_jobs(self):
        found = mutated.since("g1", ["crates/herald-ports/src/lib.rs"], METADATA, mutated.NIGHTLY_BASIS)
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
        found = mutated.since("g1", ["crates/herald-wasi/src/lib.rs", "crates/herald-spin/src/lib.rs"], metadata, mutated.NIGHTLY_BASIS)
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "false", "wasi": "true", "fastly": "false"})

    def test_nothing_changed_mutates_nothing(self):
        found = mutated.since("g1", [".docs/decisions/0002-y.md"], METADATA, mutated.NIGHTLY_BASIS)
        self.assertEqual(found.outputs(), {"shards": "", "excluded": EXCLUDING, "examined": "", "matrix": WHOLE, "total": "96", "wasm": "false", "wasi": "false", "fastly": "false"})
        self.assertEqual(found.why, "no crate changed since g1, so nothing is mutated")


class FromGreen(unittest.TestCase):
    """A release's gate and the nightly run, from the runs GitHub lists and
    this clone's history."""
    TAGGED = "refs/tags/v0.2.0"

    def answering(self, scheduled: str | Exception, released: str | Exception, ancestry: str | Exception,
                  diffs: dict[str, str | Exception]):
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

    def gate(self, scheduled, released, ancestry, diffs=None):
        asked, patched, environment = self.answering(scheduled, released, ancestry, diffs or {})
        with patched, environment:
            return asked, mutated.scope("push", "", self.TAGGED)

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
