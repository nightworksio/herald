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

    def test_a_section_takes_the_place_of_the_tags_never_published_and_names_them(self):
        section = "## [0.3.0] - 2026-11-03\n\n### Added\n\n- **store:** Something (#70)\n- A fix (#71)\n"
        written = release.prepend(CHANGELOG, section, ("v0.2.0",))
        self.assertEqual(written, CHANGELOG.replace(
            "## [0.2.0] - 2026-11-02\n\n### Added\n\n- **store:** Something (#70)\n\n",
            "## [0.3.0] - 2026-11-03\n\n0.2.0 was tagged but not published; this release holds its changes.\n\n"
            "### Added\n\n- **store:** Something (#70)\n- A fix (#71)\n\n"))
        both = release.prepend(CHANGELOG, section, ("v0.2.0-rc.1", "v0.2.0"))
        self.assertIn("\n0.2.0-rc.1 and 0.2.0 were tagged but not published; this release holds their changes.\n\n### Added\n", both)
        self.assertNotIn("## [0.2.0", both)
        self.assertIn("\n- A fix (#71)\n\n## [0.1.0] - 2026-10-31\n", both)
        three = release.prepend(CHANGELOG, section, ("v0.1.1", "v0.1.2", "v0.1.3"))
        self.assertIn("\n0.1.1, 0.1.2 and 0.1.3 were tagged but not published;", three)
        self.assertEqual(release.prepend(CHANGELOG, section, ()), release.prepend(CHANGELOG, section))

    def test_a_section_is_removed_alone_where_the_changelog_holds_it(self):
        self.assertEqual(release.without(CHANGELOG, "v0.1.0"), CHANGELOG[: CHANGELOG.index("## [0.1.0]")])
        self.assertEqual(release.without(CHANGELOG, "v0.1.1"), CHANGELOG)
        self.assertNotIn("rc.1", release.without(CHANGELOG, "0.2.0-rc.1"))
        self.assertIn("## [0.2.0] - 2026-11-02", release.without(CHANGELOG, "0.2.0-rc.1"))

    def test_the_notes_are_the_tags_section_without_its_heading(self):
        self.assertEqual(release.notes(CHANGELOG, "v0.2.0"), "### Added\n\n- **store:** Something (#70)\n")
        self.assertEqual(release.notes(CHANGELOG, "v0.2.0-rc.1"), "### Added\n\n- A candidate (#69)\n")
        self.assertEqual(release.notes(CHANGELOG, "v0.1.0"), "### Added\n\n- The first (#1)\n")

    def test_refuses_a_tag_without_a_section(self):
        with self.assertRaises(release.Refused):
            release.notes(CHANGELOG, "v0.1.1")
        with self.assertRaises(release.Refused):
            release.notes("## [2.0.0] - 2026-10-03\n\n## [1.0.0]\n", "v2.0.0")


class Published(unittest.TestCase):
    TAGS = ["v0.2.2", "v0.1.0", "v0.2.0-rc.1", "v0.2.1", "v0.2.0"]

    def test_the_nearest_published_tag_and_the_ones_after_it_never_published_are_found(self):
        published = {"v0.1.0", "v0.2.0-rc.1", "v0.2.0", "v0.2.1"}
        self.assertEqual(release.published_since(self.TAGS, published), ("v0.2.1", ["v0.2.2"]))
        self.assertEqual(release.published_since(self.TAGS, published | {"v0.2.2"}), ("v0.2.2", []))
        self.assertEqual(release.published_since(self.TAGS, {"v0.1.0", "v0.2.0-rc.1"}), ("v0.2.0-rc.1", ["v0.2.0", "v0.2.1", "v0.2.2"]))

    def test_with_no_tag_published_nothing_is_folded(self):
        self.assertEqual(release.published_since(self.TAGS, set()), (None, []))
        self.assertEqual(release.published_since([], set()), (None, []))

    def test_the_tags_never_published_are_ignored_by_an_anchored_pattern(self):
        self.assertEqual(release.ignored([]), "")
        self.assertEqual(release.ignored(["v0.2.2"]), r"^(v0\.2\.2)$")
        self.assertEqual(release.ignored(["v0.2.2", "v0.3.0-rc.1"]), r"^(v0\.2\.2|v0\.3\.0\-rc\.1)$")

    def test_the_draft_folds_the_tags_never_published_into_its_section(self):
        workflow = (pathlib.Path(__file__).resolve().parents[1] / "workflows" / "release.yml").read_text(encoding="utf-8")
        draft = workflow[workflow.index("  draft:"):workflow.index("  verify:")]
        self.assertIn("GH_TOKEN: ${{ github.token }}", draft)
        self.assertIn('read=(--ignore-tags "${IGNORED}" "${SINCE}..HEAD")', draft)
        self.assertIn("UNPUBLISHED: ${{ steps.version.outputs.unpublished }}", draft)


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

MANIFEST = """[workspace]
members = ["crates/*"]

[workspace.package]
edition = "2024"
rust-version = "1.95"

version = "0.1.0"
license = "MIT"

[workspace.dependencies]
serde = { version = "1" }
"""

LOCK = """version = 4

[[package]]
name = "herald"
version = "0.1.0"
dependencies = [
 "serde",
]

[[package]]
name = "herald-fuzz"
version = "0.0.0"

[[package]]
name = "serde"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "herald-core"
version = "9.9.9"
source = "registry+https://github.com/rust-lang/crates.io-index"
"""

CHART = """apiVersion: v2
name: herald
version: 0.1.0
appVersion: "0.1.0"
"""

SPIN = """spin_manifest_version = 2

[application]
name = "herald"
version = "0.1.0"

[component.herald]
version = "unrelated"
"""

FILES = {
    release.MANIFEST: MANIFEST,
    "Cargo.lock": LOCK,
    "fuzz/Cargo.lock": LOCK,
    release.CHART: CHART,
    release.SPIN: SPIN,
}


class Stamp(unittest.TestCase):
    def test_the_version_goes_into_the_workspace_its_locked_crates_the_chart_and_spin(self):
        written = release.stamped(FILES, {"herald", "herald-core"}, "v0.1.1-rc.1")
        self.assertEqual(written[release.MANIFEST], MANIFEST.replace('version = "0.1.0"', 'version = "0.1.1-rc.1"'))
        for lock in release.LOCKS:
            self.assertEqual(written[lock], LOCK.replace('"herald"\nversion = "0.1.0"', '"herald"\nversion = "0.1.1-rc.1"'))
        self.assertEqual(written[release.CHART], CHART.replace("0.1.0", "0.1.1-rc.1"))
        self.assertEqual(written[release.SPIN], SPIN.replace('"0.1.0"', '"0.1.1-rc.1"'))

    def test_the_same_version_changes_nothing(self):
        self.assertEqual(release.stamped(FILES, {"herald"}, "0.1.0"), FILES)

    def test_a_file_without_its_version_or_a_lock_without_the_crates_is_refused(self):
        for path, text in (
            (release.MANIFEST, "[workspace]\n"),
            (release.CHART, "name: herald\nversion: 1\nversion: 2\nappVersion: \"1\"\n"),
            (release.SPIN, '[application]\nname = "herald"\n'),
            ("fuzz/Cargo.lock", "version = 4\n"),
        ):
            with self.subTest(path=path), self.assertRaises(release.Refused):
                release.stamped({**FILES, path: text}, {"herald"}, "0.2.0")
        without_spin = {path: text for path, text in FILES.items() if path != release.SPIN}
        with self.assertRaises(release.Refused):
            release.stamped(without_spin, {"herald"}, "0.2.0")
        with self.assertRaises(release.Refused):
            release.stamped(FILES, {"herald"}, "0.2")

    def test_the_crates_are_those_taking_the_workspace_version(self):
        self.assertEqual(
            release.members(
                [
                    '[package]\nname = "herald"\nversion.workspace = true\n',
                    '[package]\nname = "herald-fuzz"\nversion = "0.0.0"\n',
                    "[workspace]\n",
                ]
            ),
            {"herald"},
        )

    def test_the_repository_holds_one_version_in_every_place_it_is_stamped(self):
        files = {path: (ROOT / path).read_text(encoding="utf-8") for path in FILES}
        crates = release.members([path.read_text(encoding="utf-8") for path in ROOT.glob(release.MEMBERS)])
        self.assertIn(release.BINARY, crates)
        version = release.workspace_version(files[release.MANIFEST])
        self.assertEqual(release.stamped(files, crates, version), files)
        moved = release.stamped(files, crates, "1000.0.0")
        for path in FILES:
            with self.subTest(path=path):
                self.assertNotEqual(moved[path], files[path])
        self.assertEqual(release.stamped(moved, crates, version), files)


class CheckPrinted(unittest.TestCase):
    def test_the_binary_names_the_tags_version(self):
        release.check_printed("herald 0.1.1\n", "v0.1.1")
        release.check_printed("herald 0.2.0-rc.1", "v0.2.0-rc.1")

    def test_another_version_is_refused(self):
        for printed in ("herald 0.0.0\n", "herald 0.1.1-rc.1", "heraldx 0.1.1", ""):
            with self.subTest(printed=printed), self.assertRaises(release.Refused):
                release.check_printed(printed, "v0.1.1")


SHIM = {
    "worker/wrangler.toml": "",
    "worker/worker.mjs": 'import { DurableObject } from "cloudflare:workers";\nimport { a } from "../host.mjs";\nimport config from "./herald.toml";',
    "worker/files.mjs": 'import { b } from "../databases.mjs";',
    "host.mjs": 'import init from "./pkg/herald_wasm.js";\nexport { Herald } from "./pkg/herald_wasm.js";',
    "databases.mjs": 'const { Database } = await import("bun:sqlite");\nawait import("./host.mjs");',
    "files.mjs": 'import { Herald } from "./host.mjs";',
    "pkg/herald_wasm.js": "",
    "pkg/herald_wasm_bg.wasm": "",
}


class WasmArchives(unittest.TestCase):
    def test_an_archive_holds_the_platform_the_bindings_and_what_they_import(self):
        self.assertEqual(
            release.archived("worker", SHIM),
            ["databases.mjs", "host.mjs", "pkg/herald_wasm.js", "pkg/herald_wasm_bg.wasm", "worker/files.mjs", "worker/worker.mjs", "worker/wrangler.toml"],
        )

    def test_a_missing_import_is_refused(self):
        files = {k: v for k, v in SHIM.items() if k != "host.mjs"}
        with self.assertRaisesRegex(release.Refused, "imports ../host.mjs"):
            release.archived("worker", files)

    def test_an_archive_without_bindings_is_refused(self):
        files = {k: v for k, v in SHIM.items() if not k.startswith("pkg/")}
        with self.assertRaisesRegex(release.Refused, "deploy/build.sh"):
            release.archived("worker", files)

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
        for bindings in (release.BINDINGS, release.MODEL_BINDINGS):
            files[f"{bindings}/herald_wasm.js"] = ""
            files[f"{bindings}/herald_wasm_bg.wasm"] = ""
        for archive in release.ARCHIVES:
            with self.subTest(archive=archive):
                held = release.sources(archive, files)
                self.assertIn("host.mjs", held)
                self.assertIn("pkg/herald_wasm.js", held)
        self.assertEqual(release.sources("worker-models", files)["pkg/herald_wasm_bg.wasm"], "pkg-models/herald_wasm_bg.wasm")
        self.assertEqual(release.sources("worker", files)["pkg/herald_wasm_bg.wasm"], "pkg/herald_wasm_bg.wasm")

    def test_the_worker_archives_hold_the_worker_and_its_bindings_but_no_config(self):
        files = {
            "worker/worker.mjs": 'import module from "../pkg/herald_wasm_bg.wasm";\nimport config from "./herald.toml";',
            "worker/wrangler.toml": "",
            "deno/main.ts": "",
            "pkg/herald_wasm_bg.wasm": "",
            "pkg-models/herald_wasm_bg.wasm": "",
        }
        expected = {
            "pkg/herald_wasm_bg.wasm": "pkg-models/herald_wasm_bg.wasm",
            "worker/worker.mjs": "worker/worker.mjs",
            "worker/wrangler.toml": "worker/wrangler.toml",
        }
        self.assertEqual(release.sources("worker-models", files), expected)
        self.assertEqual(release.sources("worker", files), {**expected, "pkg/herald_wasm_bg.wasm": "pkg/herald_wasm_bg.wasm"})

    def test_an_unknown_archive_or_one_without_its_bindings_is_refused(self):
        with self.assertRaisesRegex(release.Refused, "no wasm archive is named"):
            release.sources("lambda", SHIM)
        with self.assertRaisesRegex(release.Refused, "deploy/pkg-models holds no file"):
            release.sources("worker-models", {"worker/worker.mjs": "", "pkg/herald_wasm.js": ""})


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
