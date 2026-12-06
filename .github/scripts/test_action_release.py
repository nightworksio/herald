"""The release the Action runs, .github/action/release.sh: python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

RELEASE = pathlib.Path(__file__).resolve().parent.parent / "action" / "release.sh"
REPOSITORY = "nightworksio/herald"
GH = """#!{python}
import json, subprocess, sys
answers = json.load(open({answers!r}))
arguments = sys.argv[1:]
assert arguments[0] == "api", arguments
arguments = [argument for argument in arguments[1:] if argument != "--paginate"]
jq = None
if "--jq" in arguments:
    at = arguments.index("--jq")
    jq = arguments[at + 1]
    del arguments[at:at + 2]
path, = arguments
with open({asked!r}, "a") as asked:
    asked.write(path + "\\n")
if path not in answers:
    sys.stderr.write("HTTP 404: Not Found\\n")
    sys.exit(1)
body = json.dumps(answers[path])
if jq is None:
    print(body)
else:
    sys.exit(subprocess.run(["jq", "-r", jq], input=body, text=True).returncode)
"""


def release(tag: str, draft: bool = False, prerelease: bool = False) -> dict:
    return {"tag_name": tag, "draft": draft, "prerelease": prerelease}


RELEASES = [
    release("v0.2.0-rc.1", prerelease=True),
    release("v0.2.0", draft=True),
    release("v0.1.10"),
    release("v0.1.9"),
    release("v1.0.0"),
]


class Release(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.output = self.folder / "output"
        self.asked = self.folder / "asked"
        self.answers = self.folder / "answers.json"
        gh = self.folder / "gh"
        gh.write_text(GH.format(python=sys.executable, answers=str(self.answers), asked=str(self.asked)))
        gh.chmod(0o755)
        self.answer({})

    def answer(self, answers: dict):
        self.answers.write_text(json.dumps(answers))

    def chosen(self, release: str = "", ref: str = "", command: str = "") -> subprocess.CompletedProcess:
        self.output.write_text("")
        self.asked.write_text("")
        env = {
            "PATH": f"{self.folder}{os.pathsep}{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(self.output),
            "ACTION_REPOSITORY": REPOSITORY,
            "RELEASE": release,
            "ACTION_REF": ref,
            "COMMAND": command,
        }
        return subprocess.run(["bash", str(RELEASE)], env=env, capture_output=True, text=True, check=False)

    def outputs(self, release: str = "", ref: str = "") -> dict:
        chose = self.chosen(release, ref)
        self.assertEqual(chose.returncode, 0, chose.stdout + chose.stderr)
        lines = self.output.read_text().splitlines()
        self.assertEqual([line.split("=", 1)[0] for line in lines], ["release", "commit"], lines)
        return dict(line.split("=", 1) for line in lines)

    def runs(self, release: str = "", ref: str = "") -> str:
        written = self.outputs(release, ref)
        from_pin = not release and len(ref) == 40 and written["release"] != ""
        self.assertEqual(written["commit"], ref if from_pin else "", written)
        return written["release"]

    def refused(self, said: str, release: str = "", ref: str = "", command: str = ""):
        chose = self.chosen(release, ref, command)
        self.assertEqual(chose.returncode, 1, chose.stdout + chose.stderr)
        self.assertIn(f"::error::{said}", chose.stdout)
        self.assertEqual(self.output.read_text(), "")

    def asked_for(self, *paths: str):
        self.assertEqual(self.asked.read_text().splitlines(), list(paths))


class Version(Release):
    def test_a_version_names_itself_and_reads_nothing(self):
        self.assertEqual(self.runs("v0.1.0"), "v0.1.0")
        self.assertEqual(self.runs(ref="v0.2.0-rc.1"), "v0.2.0-rc.1")
        self.asked_for()

    def test_the_input_wins_over_the_ref(self):
        self.assertEqual(self.runs("v0.1.0", ref="v0.1.9"), "v0.1.0")

    def test_any_other_input_is_refused(self):
        for asked in ("0.1.0", "main", "v0.1.0 ", "Latest", "v0.1.x"):
            self.refused("herald's release input names a release such as v0.1.0, a line such as v0.1, or latest", asked)


class Line(Release):
    def setUp(self):
        super().setUp()
        self.answer({f"repos/{REPOSITORY}/releases?per_page=100": RELEASES})

    def test_a_line_is_its_newest_release_by_version_never_a_draft_or_pre_release(self):
        self.assertEqual(self.runs("v0.1"), "v0.1.10")
        self.assertEqual(self.runs(ref="v0.1"), "v0.1.10")
        self.assertEqual(self.runs("v0"), "v0.1.10")
        self.assertEqual(self.runs("v1"), "v1.0.0")

    def test_a_line_with_no_release_is_refused(self):
        self.refused("herald has no release on the line v0.2", "v0.2")
        self.refused("herald has no release on the line v2", ref="v2")


class Latest(Release):
    def test_latest_is_the_release_github_marks_latest(self):
        self.answer({f"repos/{REPOSITORY}/releases/latest": release("v0.1.9")})
        self.assertEqual(self.runs("latest"), "v0.1.9")
        self.asked_for(f"repos/{REPOSITORY}/releases/latest")

    def test_no_latest_release_fails(self):
        chose = self.chosen("latest")
        self.assertEqual(chose.returncode, 1)
        self.assertEqual(self.output.read_text(), "")

    def test_a_latest_release_that_is_no_version_is_refused(self):
        self.answer({f"repos/{REPOSITORY}/releases/latest": release("nightly")})
        self.refused("herald's latest release is not a release such as v0.1.0", "latest")


PINNED = "a" * 40
OTHER = "b" * 40


def tag(name: str, at: str) -> dict:
    return {"name": name, "commit": {"sha": at}}


class Commit(Release):
    def setUp(self):
        super().setUp()
        self.answer({
            f"repos/{REPOSITORY}/tags?per_page=100": [
                tag("v0.1", PINNED), tag("v0.1.10", PINNED), tag("v0.1.10-rc.1", PINNED), tag("v0.1.9", OTHER),
            ],
            f"repos/{REPOSITORY}/releases?per_page=100": [
                release("v0.1.10"), release("v0.1.10-rc.1", prerelease=True), release("v0.1.9"),
            ],
        })

    def test_a_pinned_commit_runs_the_newest_release_on_it(self):
        self.assertEqual(self.runs(ref=PINNED), "v0.1.10")
        self.assertEqual(self.runs(ref=OTHER), "v0.1.9")

    def test_a_pre_release_on_the_commit_is_run_where_it_is_the_only_one(self):
        self.answer({
            f"repos/{REPOSITORY}/tags?per_page=100": [tag("v0.2.0-rc.1", PINNED)],
            f"repos/{REPOSITORY}/releases?per_page=100": [release("v0.2.0-rc.1", prerelease=True)],
        })
        self.assertEqual(self.runs(ref=PINNED), "v0.2.0-rc.1")

    def test_a_draft_or_a_tag_with_no_release_is_built_from_source(self):
        self.answer({
            f"repos/{REPOSITORY}/tags?per_page=100": [tag("v0.3.0", PINNED), tag("v0.4.0", PINNED)],
            f"repos/{REPOSITORY}/releases?per_page=100": [release("v0.3.0", draft=True)],
        })
        self.assertEqual(self.runs(ref=PINNED), "")

    def test_a_commit_no_release_is_on_is_built_from_source(self):
        self.assertEqual(self.runs(ref="c" * 40), "")

    def test_a_deploy_where_no_release_is_chosen_is_refused_before_a_build(self):
        said = "herald's deploy command deploys a release's archive: call the Action at a release's tag or commit, or name one with the release input"
        self.refused(said, ref="c" * 40, command="deploy")
        self.refused(said, ref="main", command="deploy")
        chose = self.chosen(ref=PINNED, command="deploy")
        self.assertEqual(chose.returncode, 0, chose.stdout + chose.stderr)
        self.assertIn("release=v0.1.10", self.output.read_text())

    def test_the_release_input_wins_over_the_commit(self):
        self.assertEqual(self.runs("v0.1.9", ref=PINNED), "v0.1.9")
        self.asked_for()

    def test_a_failed_read_fails_rather_than_building(self):
        self.answer({f"repos/{REPOSITORY}/tags?per_page=100": [tag("v0.1.10", PINNED)]})
        chose = self.chosen(ref=PINNED)
        self.assertEqual(chose.returncode, 1, chose.stdout + chose.stderr)
        self.assertEqual(self.output.read_text(), "")
        self.answer({})
        chose = self.chosen(ref=PINNED)
        self.assertEqual(chose.returncode, 1, chose.stdout + chose.stderr)
        self.assertEqual(self.output.read_text(), "")


class Build(Release):
    def test_a_branch_a_short_commit_or_no_ref_is_built_from_source(self):
        self.assertEqual(self.runs(ref="main"), "")
        self.assertEqual(self.runs(ref="latest"), "")
        self.assertEqual(self.runs(ref="a" * 7), "")
        self.assertEqual(self.runs(), "")
        self.asked_for()


if __name__ == "__main__":
    unittest.main()
