"""decisions.py's records and their index: python3 -m unittest discover .github/scripts"""
import io
import pathlib
import shutil
import tempfile
import unittest
import unittest.mock

import decisions
import release

FIRST = "0001-a-first-decision.md"
SECOND = "0002-a-second-decision.md"


def record(number: str = "0001", title: str = "A first decision", status: str = "Accepted") -> str:
    """A record's text, opening with `number`, `title` and `status`."""
    return f"# ADR-{number}: {title}\n\n**Status:** {status}\n**Date:** 2026-12-10\n\n## Context\n"


class Read(unittest.TestCase):
    def refused(self, files: dict[str, str]) -> str:
        with self.assertRaises(release.Refused) as raised:
            decisions.decisions(files)
        return str(raised.exception)

    def test_a_record_is_read_by_its_number_title_and_status(self):
        found = decisions.decisions(
            {
                SECOND: record("0002", "A `second` decision", "Superseded by [ADR-0001](0001-a-first-decision.md)"),
                FIRST: record(),
                decisions.README: "# Architecture Decision Records\n",
            }
        )
        self.assertEqual(
            found,
            [
                decisions.Decision("0001", FIRST, "A first decision", "Accepted"),
                decisions.Decision("0002", SECOND, "A `second` decision", "Superseded by [ADR-0001](0001-a-first-decision.md)"),
            ],
        )

    def test_a_file_named_otherwise_is_refused(self):
        for name in ("1-short.md", "0001-Upper.md", "0001-a_b.md", "0001-.md", "0001-a--b.md", "0001-a.txt", "notes.md"):
            with self.subTest(name=name):
                self.assertIn(f"{name}: the file is not named", self.refused({name: record()}))

    def test_a_title_line_of_another_form_is_refused(self):
        for text in ("# 0001: A decision\n\n**Status:** Accepted\n", "ADR-0001: A decision\n\n**Status:** Accepted\n", "# ADR-0001:\n\n**Status:** Accepted\n", ""):
            with self.subTest(text=text):
                self.assertIn(f"{FIRST}: the first line is not", self.refused({FIRST: text}))

    def test_a_title_naming_another_number_is_refused(self):
        self.assertIn("the title names ADR-0002, where the file is 0001", self.refused({FIRST: record("0002")}))

    def test_a_status_line_not_third_is_refused(self):
        self.assertIn(f"{FIRST}: the second line is not blank.", self.refused({FIRST: "# ADR-0001: A\n**Status:** Accepted\n\n"}))
        self.assertIn(f"{FIRST}: the third line is not", self.refused({FIRST: "# ADR-0001: A\n\n**Date:** 2026-12-10\n**Status:** Accepted\n"}))

    def test_a_status_of_another_word_is_refused(self):
        for status in ("Proposed", "accepted", "Acceptedly so", "", " Accepted"):
            with self.subTest(status=status):
                self.assertIn(f"{FIRST}: the third line is not", self.refused({FIRST: record(status=status)}))

    def test_a_status_followed_by_what_changed_it_is_read(self):
        status = "Accepted; decision 2 amended in place on 2026-12-10 by [ADR-0002](0002-a-second-decision.md)"
        self.assertEqual(decisions.decisions({FIRST: record(status=status)})[0].status, status)

    def test_a_number_two_records_hold_is_refused(self):
        refused = self.refused({FIRST: record(), "0001-another-decision.md": record()})
        self.assertIn(f"ADR-0001 is held by {FIRST} and 0001-another-decision.md.", refused)

    def test_every_record_breaking_the_form_is_named_at_once(self):
        refused = self.refused({FIRST: record("0003"), SECOND: record("0002", status="Proposed"), "x.md": ""})
        self.assertEqual(len(refused.splitlines()), 3)


class Page(unittest.TestCase):
    def test_markdown_is_rendered_and_everything_else_escaped(self):
        rendered = decisions.inline("`a<b>` & [the `x` <one>](0002-a-second-decision.md) [y](https://example.com/z)", FIRST)
        self.assertEqual(
            rendered,
            "<code>a&lt;b&gt;</code> &amp; "
            f'<a href="{decisions.SOURCE}/.docs/decisions/0002-a-second-decision.md">the <code>x</code> &lt;one&gt;</a> '
            '<a href="https://example.com/z">y</a>',
        )

    def test_a_link_is_made_absolute_from_the_record(self):
        self.assertEqual(decisions.linked("../settings.md#keys", FIRST), f"{decisions.SOURCE}/.docs/settings.md#keys")
        self.assertEqual(decisions.linked("#decision", FIRST), f"{decisions.SOURCE}/.docs/decisions/{FIRST}#decision")
        self.assertEqual(decisions.linked("mailto:a@example.com", FIRST), "mailto:a@example.com")

    def test_the_index_holds_a_row_for_each_record_under_the_site_s_stylesheet(self):
        page = decisions.page(decisions.decisions({FIRST: record(), SECOND: record("0002", "A <second>")}))
        self.assertIn('<link rel="stylesheet" href="style.css">', page)
        self.assertIn(f'<tr><td><a href="{decisions.SOURCE}/.docs/decisions/{FIRST}">0001</a></td><td>A first decision</td><td>Accepted</td></tr>', page)
        self.assertIn("<td>A &lt;second&gt;</td>", page)
        self.assertNotIn("<script", page)


class Main(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / decisions.DECISIONS).mkdir(parents=True)
        (self.root / decisions.DECISIONS / FIRST).write_text(record(), encoding="utf-8")
        (self.root / decisions.DECISIONS / decisions.README).write_text("# ADRs\n", encoding="utf-8")
        patched = unittest.mock.patch.object(decisions, "ROOT", self.root)
        patched.start()
        self.addCleanup(patched.stop)

    def run_main(self, *arguments: str) -> tuple[int, str]:
        with unittest.mock.patch("sys.stderr", new_callable=io.StringIO) as stderr:
            code = decisions.main(list(arguments))
        return code, stderr.getvalue()

    def test_check_passes_records_of_the_form(self):
        self.assertEqual(self.run_main("check"), (0, ""))

    def test_check_refuses_with_what_is_wrong(self):
        (self.root / decisions.DECISIONS / SECOND).write_text(record("0001"), encoding="utf-8")
        code, said = self.run_main("check")
        self.assertEqual(code, 2)
        self.assertIn(f"{SECOND}: the title names ADR-0001, where the file is 0002.", said)

    def test_site_writes_the_index_into_its_directory(self):
        site = self.root / "_site"
        self.assertEqual(self.run_main("site", str(site)), (0, ""))
        self.assertIn(FIRST, (site / decisions.PAGE).read_text(encoding="utf-8"))

    def test_site_writes_nothing_for_records_it_refuses(self):
        (self.root / decisions.DECISIONS / FIRST).write_text(record(status="Proposed"), encoding="utf-8")
        site = self.root / "_site"
        self.assertEqual(self.run_main("site", str(site))[0], 2)
        self.assertFalse(site.exists())

    def test_other_arguments_are_refused_with_the_usage(self):
        for arguments in ((), ("site",), ("check", "x"), ("index",)):
            with self.subTest(arguments=arguments):
                code, said = self.run_main(*arguments)
                self.assertEqual(code, 2)
                self.assertIn("usage:", said)


if __name__ == "__main__":
    unittest.main()
