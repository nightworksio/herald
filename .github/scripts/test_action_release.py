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

    def chosen(self, release: str = "", ref: str = "") -> subprocess.CompletedProcess:
        self.output.write_text("")
        self.asked.write_text("")
        env = {
            "PATH": f"{self.folder}{os.pathsep}{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(self.output),
            "ACTION_REPOSITORY": REPOSITORY,
            "RELEASE": release,
            "ACTION_REF": ref,
        }
        return subprocess.run(["bash", str(RELEASE)], env=env, capture_output=True, text=True, check=False)

    def runs(self, release: str = "", ref: str = "") -> str:
        chose = self.chosen(release, ref)
        self.assertEqual(chose.returncode, 0, chose.stdout + chose.stderr)
        lines = self.output.read_text().splitlines()
        self.assertEqual(len(lines), 1, lines)
        self.assertTrue(lines[0].startswith("release="), lines)
        return lines[0].removeprefix("release=")

    def refused(self, said: str, release: str = "", ref: str = ""):
        chose = self.chosen(release, ref)
        self.assertEqual(chose.returncode, 1, chose.stdout + chose.stderr)
        self.assertIn(f"::error::{said}", chose.stdout)
        self.assertEqual(self.output.read_text(), "")

    def asked_paths(self) -> list:
        return self.asked.read_text().splitlines()


class Version(Release):
    def test_a_version_names_itself_and_reads_nothing(self):
        self.assertEqual(self.runs("v0.1.0"), "v0.1.0")
        self.assertEqual(self.runs(ref="v0.2.0-rc.1"), "v0.2.0-rc.1")
        self.assertEqual(self.asked_paths(), [])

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
        self.assertEqual(self.asked_paths(), [f"repos/{REPOSITORY}/releases/latest"])

    def test_no_latest_release_fails(self):
        chose = self.chosen("latest")
        self.assertEqual(chose.returncode, 1)
        self.assertEqual(self.output.read_text(), "")

    def test_a_latest_release_that_is_no_version_is_refused(self):
        self.answer({f"repos/{REPOSITORY}/releases/latest": release("nightly")})
        self.refused("herald's latest release is not a release such as v0.1.0", "latest")


class Build(Release):
    def test_a_branch_or_no_ref_is_built_from_source(self):
        self.assertEqual(self.runs(ref="main"), "")
        self.assertEqual(self.runs(), "")
        self.assertEqual(self.asked_paths(), [])


if __name__ == "__main__":
    unittest.main()
