"""The deciding half of release.py: python3 -m unittest discover .github/scripts"""
import pathlib
import unittest

import release

CHANGELOG = """# Changelog

Every release.

## [0.2.0] - 2026-11-02

### Added

- **store:** Something (#70)

## [0.2.0-rc.1] - 2026-11-01

### Added

- A candidate (#69)

## [0.1.0] - 2026-10-31

### Added

- The first (#1)
"""


class Level(unittest.TestCase):
    def test_a_feature_is_a_minor_and_a_fix_or_perf_a_patch(self):
        self.assertEqual(release.level("feat(store): keep more (#1)"), "minor")
        self.assertEqual(release.level("fix: a thing (#2)"), "patch")
        self.assertEqual(release.level("perf(core): faster (#3)"), "patch")

    def test_a_bang_or_a_breaking_footer_is_a_major(self):
        self.assertEqual(release.level("refactor(config)!: rename (#4)"), "major")
        self.assertEqual(release.level("fix: moved (#5)\n\nBREAKING CHANGE: the key moved"), "major")

    def test_every_other_commit_asks_nothing(self):
        for message in ("docs: words (#6)", "chore: tidy", "refactor: inside", "Merge branch 'x'"):
            self.assertIsNone(release.level(message))


class NextVersion(unittest.TestCase):
    def test_the_highest_level_since_the_last_tag_moves_the_version(self):
        self.assertEqual(release.next_version("v1.2.3", ["fix: a", "docs: b"], ""), "1.2.4")
        self.assertEqual(release.next_version("v1.2.3", ["fix: a", "feat: b"], ""), "1.3.0")
        self.assertEqual(release.next_version("v1.2.3", ["feat!: a", "fix: b"], ""), "2.0.0")

    def test_below_one_a_breaking_change_is_a_minor(self):
        self.assertEqual(release.next_version("v0.4.1", ["feat!: a"], ""), "0.5.0")

    def test_after_a_pre_release_comes_its_release(self):
        self.assertEqual(release.next_version("v0.2.0-rc.1", ["fix: a"], ""), "0.2.0")

    def test_a_given_version_wins_where_it_comes_after_the_last(self):
        self.assertEqual(release.next_version("v0.9.0", ["fix: a"], "1.0.0"), "1.0.0")
        self.assertEqual(release.next_version(None, [], "v0.1.0"), "0.1.0")
        self.assertEqual(release.next_version("v0.1.0", [], "0.2.0-rc.1"), "0.2.0-rc.1")
        self.assertEqual(release.next_version("v0.2.0-rc.1", [], "0.2.0-rc.2"), "0.2.0-rc.2")
        self.assertEqual(release.next_version("v0.2.0-rc.2", [], "0.2.0"), "0.2.0")

    def test_refuses_what_cannot_be_released(self):
        cases = [
            ("v1.0.0", ["docs: a"], ""),
            (None, ["feat: a"], ""),
            ("v1.2.0", [], "1.1.9"),
            ("v1.2.0", [], "2.0"),
            ("v1.2.0", [], "1.2.0-rc.1"),
            ("v1.2.0", [], "1.2.0"),
        ]
        for last, messages, given in cases:
            with self.assertRaises(release.Refused):
                release.next_version(last, messages, given)


class Changelog(unittest.TestCase):
    def test_puts_a_section_above_every_earlier_one_below_the_header(self):
        written = release.prepend(CHANGELOG, "## [0.3.0] - 2026-11-03\n\n### Fixed\n\n- A fix (#71)\n")
        self.assertTrue(written.startswith("# Changelog\n\nEvery release.\n\n## [0.3.0] - 2026-11-03\n"))
        self.assertIn("- A fix (#71)\n\n## [0.2.0] - 2026-11-02\n", written)

    def test_puts_the_first_section_below_the_header(self):
        written = release.prepend("# Changelog\n\nEvery release.\n", "## [0.1.0] - 2026-10-31\n\n- One\n")
        self.assertEqual(written, "# Changelog\n\nEvery release.\n\n## [0.1.0] - 2026-10-31\n\n- One\n")

    def test_starts_a_changelog_with_the_header(self):
        section = "## [0.1.0] - 2026-10-31\n\n- One\n"
        for missing in ("", "\n"):
            self.assertEqual(release.prepend(missing, section), release.HEADER + "\n" + section)
        second = release.prepend(release.prepend("", section), "## [0.2.0] - 2026-11-02\n\n- Two\n")
        self.assertEqual(second, release.HEADER + "\n## [0.2.0] - 2026-11-02\n\n- Two\n\n" + section)

    def test_the_notes_are_the_tags_section_without_its_heading(self):
        self.assertEqual(release.notes(CHANGELOG, "v0.2.0"), "### Added\n\n- **store:** Something (#70)\n")
        self.assertEqual(release.notes(CHANGELOG, "v0.2.0-rc.1"), "### Added\n\n- A candidate (#69)\n")
        self.assertEqual(release.notes(CHANGELOG, "v0.1.0"), "### Added\n\n- The first (#1)\n")

    def test_refuses_a_tag_without_a_section(self):
        with self.assertRaises(release.Refused):
            release.notes(CHANGELOG, "v0.1.1")
        with self.assertRaises(release.Refused):
            release.notes("## [2.0.0] - 2026-10-03\n\n## [1.0.0]\n", "v2.0.0")


class Line(unittest.TestCase):
    def test_a_release_line_is_the_major_and_minor_while_the_major_is_0(self):
        self.assertEqual(release.line("v0.1.0"), "0.1")
        self.assertEqual(release.line("0.1.4"), "0.1")
        self.assertEqual(release.line("v1.4.0"), "1")
        with self.assertRaises(release.Refused):
            release.line("v0.1")

    def test_a_pre_release_moves_no_line(self):
        self.assertEqual(release.line("v0.2.0-rc.1"), "")


class Outputs(unittest.TestCase):
    def test_each_value_is_one_line(self):
        self.assertEqual(release.outputs({"line": "0.1", "prerelease": "false"}), "line=0.1\nprerelease=false\n")
        with self.assertRaises(release.Refused):
            release.outputs({"version": "1\nline=evil"})


ROOT = pathlib.Path(__file__).resolve().parents[2]
SHIM = {
    "vercel/vercel.json": "",
    "vercel/api/herald.mjs": 'import { a } from "../../host.mjs";\nimport { b } from "../../databases.mjs";\nimport { waitUntil } from "@vercel/functions";',
    "host.mjs": 'import init from "./pkg/herald_wasm.js";\nexport { Herald } from "./pkg/herald_wasm.js";',
    "databases.mjs": 'const { Database } = await import("bun:sqlite");\nawait import("./host.mjs");',
    "files.mjs": 'import { Herald } from "./host.mjs";',
    "pkg/herald_wasm.js": "",
    "pkg/herald_wasm_bg.wasm": "",
}


class WasmArchives(unittest.TestCase):
    def test_an_archive_holds_the_platform_the_bindings_and_what_they_import(self):
        self.assertEqual(
            release.archived("vercel", SHIM),
            ["databases.mjs", "host.mjs", "pkg/herald_wasm.js", "pkg/herald_wasm_bg.wasm", "vercel/api/herald.mjs", "vercel/vercel.json"],
        )

    def test_a_missing_import_is_refused(self):
        files = {k: v for k, v in SHIM.items() if k != "host.mjs"}
        with self.assertRaisesRegex(release.Refused, "imports ../../host.mjs"):
            release.archived("vercel", files)

    def test_an_archive_without_bindings_is_refused(self):
        files = {k: v for k, v in SHIM.items() if not k.startswith("pkg/")}
        with self.assertRaisesRegex(release.Refused, "deploy/build.sh"):
            release.archived("vercel", files)

    def test_an_unknown_platform_is_refused(self):
        with self.assertRaisesRegex(release.Refused, "deploy/deno holds no file"):
            release.archived("deno", SHIM)

    def test_each_platform_in_deploy_resolves_every_import(self):
        deploy = ROOT / release.DEPLOY
        files = {
            path.relative_to(deploy).as_posix(): path.read_text(encoding="utf-8") if path.suffix in release.SCRIPTS else ""
            for path in deploy.rglob("*")
            if path.is_file() and "node_modules" not in path.parts
        }
        files["pkg/herald_wasm.js"] = ""
        for platform in release.PLATFORMS:
            held = release.archived(platform, files)
            self.assertIn("host.mjs", held)
            self.assertIn("pkg/herald_wasm.js", held)


SECURITY = """# Security

## Verifying a release

```sh
gh attestation verify <file> --source-ref refs/tags/v<version>
```

Then the images:

```sh
cosign verify ghcr.io/nightworksio/<package>:<version>
```

## Scope

```sh
not run
```
"""


class Verifications(unittest.TestCase):
    FILES = ["SHA256SUMS", "herald-a.tar.gz", "herald-a.tar.gz.sigstore.json", "herald-a.spdx.json", "herald-a.cdx.json"]

    def test_each_block_runs_for_every_value_of_its_placeholders(self):
        self.assertEqual(
            release.verifications(SECURITY, "0.1.0", self.FILES),
            [
                "gh attestation verify SHA256SUMS --source-ref refs/tags/v0.1.0\n",
                "gh attestation verify herald-a.tar.gz --source-ref refs/tags/v0.1.0\n",
                *(f"cosign verify ghcr.io/nightworksio/{package}:0.1.0\n" for package in release.PACKAGES),
            ],
        )

    def test_an_archive_is_every_shipped_file_but_the_checksums(self):
        self.assertEqual(
            release.expanded("<archive>", {"archive": ["herald-a.tar.gz"]}),
            ["herald-a.tar.gz"],
        )
        commands = release.verifications(SECURITY.replace("<file>", "<archive>"), "0.1.0", self.FILES)
        self.assertEqual(commands[0], "gh attestation verify herald-a.tar.gz --source-ref refs/tags/v0.1.0\n")

    def test_an_unknown_placeholder_is_refused(self):
        security = SECURITY.replace("<file>", "<digest>")
        with self.assertRaisesRegex(release.Refused, "<digest>"):
            release.verifications(security, "0.1.0", self.FILES)

    def test_a_file_name_a_shell_would_read_is_refused(self):
        files = [*self.FILES, "a;b"]
        with self.assertRaisesRegex(release.Refused, "named"):
            release.verifications(SECURITY, "0.1.0", files)

    def test_a_release_without_checksums_is_refused(self):
        files = self.FILES[1:]
        with self.assertRaisesRegex(release.Refused, "no SHA256SUMS"):
            release.verifications(SECURITY, "0.1.0", files)

    def test_a_policy_without_the_section_or_a_command_is_refused(self):
        with self.assertRaisesRegex(release.Refused, "no section"):
            release.documented("# Security\n")
        with self.assertRaisesRegex(release.Refused, "no command"):
            release.documented("## Verifying a release\n\nRead on.\n")

    def test_every_documented_command_names_the_reusable_workflow_and_the_tag(self):
        commands = release.verifications((ROOT / release.SECURITY).read_text(), "0.1.0", self.FILES)
        verifying = [command for command in commands if "verify" in command]
        self.assertTrue(verifying)
        for command in verifying:
            self.assertIn("nightworksio/herald/.github/workflows/release-build.yml", command.replace("\\.", "."))
            self.assertIn("refs/tags/v0.1.0", command)

    def test_deploy_documents_no_verification_the_release_does_not_run(self):
        readme = (ROOT / release.DEPLOY / "README.md").read_text()
        self.assertFalse("attestation verify" in readme or "cosign verify" in readme)


if __name__ == "__main__":
    unittest.main()
