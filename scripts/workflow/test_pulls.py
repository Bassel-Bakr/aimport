"""Tests the rules for pull requests, the queue and the digest."""

import datetime
import unittest

import digest
import pulls
import work
from github import OWNER
from test_issues import issue


def pull(title="fix(#2): keep the size", branch="2-size", body="Fixes #2", **files):
    """Returns a pull request with the added lines of some files."""
    listed = [{"path": path, "additions": count, "deletions": 0} for path, count in (files or {"core/a.rs": 5}).items()]
    return {"title": title, "headRefName": branch, "body": body, "files": listed, "commits": [{"messageHeadline": title}]}


READY = issue(ready_by=OWNER)
"""An issue that the owner wants."""


class Pulls(unittest.TestCase):
    """What a pull request has to say, and who looks at it."""

    def check(self, one, says="", issue=READY, allowed=40):
        """Compares what is wrong with what should be."""
        found = pulls.wrong(one, issue, allowed)
        self.assertEqual(bool(found), bool(says), found)
        self.assertIn(says, " ".join(found))

    def test_names(self):
        """The title, the branch and the text name the issue, which has to be open and ready."""
        self.check(pull())
        for title in ("fix: no issue", "feature(#2): wrong kind", "fix(#2): a full stop."):
            self.check(pull(title), says="title")
        self.check(pull(branch="size"), says="branch")
        self.check(pull(body="It works"), says="Fixes #2")
        self.check(pull(), issue=None, says="no open issue")
        self.check(pull(), issue=issue(ready_by="somebody"), says="not ready")

    def test_budgets(self):
        """Tests and written files do not count, and nothing is larger than the largest feature."""
        self.check(pull(**{"core/a.rs": 41}), says="41 lines")
        self.check(pull(**{"core/a.rs": 40, "core/a/tests.rs": 500, "Cargo.lock": 90, "docs/a.md": 90}))
        self.check(pull("feat(#2): a large one", **{"core/a.rs": 400}), allowed=pulls.budget("feat", "**Lines:** 900"), says="may add 360")
        self.check(pull("refactor(#2): a long one", **{"core/a.rs": 400}), allowed=None)

    def test_budget_of_a_feature(self):
        """It stands in the text of its issue. Without one, the largest counts."""
        text = "A larger size\r\n\r\n**Lines:** 130 net\r\n"
        self.assertEqual([pulls.budget(*one) for one in (("feat", text), ("feat", "A larger size"), ("fix", text), ("docs", text))], [130, 360, 40, None])

    def test_kinds(self):
        """Docs are only texts, a refactoring changes no result, and nothing proves that something is faster yet."""
        self.check(pull("docs(#2): say more", **{"docs/a.md": 9}))
        self.check(pull("docs(#2): say more", **{"core/a.rs": 1}), says="other files")
        self.check(pull("refactor(#2): say less", **{"core/tests/cases/a.txt": 1}), says="comes out")
        self.check(pull("perf(#2): be faster"), says="benchmark")
        self.check({**pull(), "commits": [{"messageHeadline": "chore(#2): keep the size"}]}, says="no commit is a fix")

    def test_lanes(self):
        """What is not small and safe needs the owner, and for now everything does."""
        protected = ("check", "scripts/checks/")
        self.assertEqual(len(pulls.reasons(pull(), protected)), 1)
        for one in (pull("feat(#2): more"), pull(**{"constants/a.json": 1}), pull(**{"Cargo.toml": 1}), pull(**{"scripts/checks/a.py": 1}), pull(**{"apps/page/a.png": 1})):
            self.assertEqual(len(pulls.reasons(one, protected)), 2, one)


class Queue(unittest.TestCase):
    """What the agent does next."""

    def test_it_stops(self):
        """It stops if it is paused, if two in a row failed, or if three wait."""
        self.assertEqual(work.stopped(False, ["blocked", "done", "blocked"], 2), "")
        self.assertIn("PAUSE", work.stopped(True, [], 0))
        self.assertIn("row", work.stopped(False, ["done", "blocked", "blocked"], 0))
        self.assertIn("3", work.stopped(False, [], 3))

    def test_there_is_one_log(self):
        """A result that is written down in a worktree is in the log of the main checkout, where `scripts/watch.py` looks for it (#6)."""
        self.assertTrue((work.LOG.parents[1] / ".git").is_dir())

    def test_mistakes_repeat(self):
        """A cause counts from its second mistake on, and begins anew with a guard."""
        lines = [{"issue": str(number), "result": result, "cause": cause} for number, result, cause in ((1, "done", "wrong unit"), (2, "refused", "wrong unit"), (3, "done", "missing default"), (4, "blocked", ""))]
        self.assertEqual(work.repeated(lines), {"wrong unit": ["1", "2"]})
        lines += [{"issue": "5", "result": "guarded", "cause": "wrong unit"}, {"issue": "6", "result": "done", "cause": "wrong unit"}]
        self.assertEqual(work.repeated(lines), {})
        self.assertEqual(work.causes(lines)["wrong unit"], ["6"])

    def test_the_oldest_comes_first(self):
        """Only what the owner wants and what nobody works on is taken."""
        some = [issue(number=9, ready_by=OWNER), issue(number=4, ready_by="somebody"), issue(number=5, labels=["bug", "blocked"], ready_by=OWNER), issue(number=7, ready_by=OWNER)]
        self.assertEqual(work.choose(some)["number"], 7)
        self.assertIsNone(work.choose(some[1:3]))


    def test_conflicts(self):
        """Only the agent's own pull requests are looked at, and none for which it has a question or whose issue was changed."""

        def request(number, state="CONFLICTING", author=work.AGENT):
            """Returns a pull request for an issue."""
            return {"author": {"login": author}, "headRefName": f"{number}-size", "mergeable": state}

        some = [issue(number=number, labels=["bug", "in-progress"], ready_by=OWNER) for number in (9, 5, 4, 3)]
        some += [issue(number=2, labels=["bug", "blocked"], ready_by=OWNER), issue(number=1, ready_by=OWNER, edited_by="somebody")]
        pulls_there = [request(9), request(5), request(4, "MERGEABLE"), request(3, author="somebody"), request(2), request(1)]
        self.assertEqual(work.conflicting(pulls_there, some)["number"], 5)
        self.assertIsNone(work.conflicting(pulls_there[2:], some))


class Digest(unittest.TestCase):
    """What the owner reads."""

    def test_everything_has_its_place(self):
        """Each thing is in its part, and a quiet day has a digest too."""
        now = datetime.datetime(2027, 1, 10, tzinfo=datetime.UTC)
        merged = {"number": 11, "title": "Merged", "body": "## Try in the game\nJump twice.\n", "state": "MERGED", "mergedAt": "2027-01-09T10:00:00Z"}
        waiting = {"number": 12, "title": "Waiting", "body": "", "state": "OPEN", "mergedAt": None}
        stuck = {**issue(number=13, title="Stuck", labels=["in-progress"]), "updatedAt": "2027-01-07T00:00:00Z"}
        asked = {**issue(number=14, title="Asked", labels=["blocked"]), "updatedAt": "2027-01-09T00:00:00Z", "comments": {"nodes": [{"author": {"login": "aimport-agent"}, "body": "Which one?"}]}}
        failed = [{"issue": "14", "result": "blocked", "tries": "3", "day": "2027-01-09", "cause": "wrong unit"}, {"issue": "9", "result": "done", "tries": "1", "day": "2027-01-01", "cause": "wrong unit"}]
        text = digest.write([merged, waiting], [stuck, asked], failed, now, "2027-01-09", (1000, 990))
        parts = dict(part.split("\n", 1) for part in text.split("## ")[1:])
        for title, words in {"Waiting for you": "Waiting", "Questions for you": "Which one?", "Try in the game": "Jump twice.", "Done": "Merged", "Failed": "#14 after 3", "The same mistake again": "wrong unit: #14, #9", "Stuck": "Stuck"}.items():
            self.assertIn(words, parts[title])
        self.assertIn("1,000 lines, +10", text)
        self.assertEqual(digest.write([], [], [], now, "2027-01-09", (5, 5)).count("Nothing."), 7)


if __name__ == "__main__":
    unittest.main()
