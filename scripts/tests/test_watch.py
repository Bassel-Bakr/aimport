"""Tests `scripts/watch.py` with a made-up Claude and GitHub (#6)."""

import contextlib
import functools
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import watch

import github
import issues
import work

SILENT = "print('I have done nothing')"
"""A Claude that writes no result down."""


def result(number):
    """Returns a Claude that writes a result for an issue into the log, as `/work-next` does."""
    return f"import work; from pathlib import Path; work.LOG = Path({str(work.LOG)!r}); work.finish('done', '{number}', 'm', '1', '1', '')"


def issue(number):
    """Returns a ready issue as GitHub describes it."""
    event = {"__typename": "LabeledEvent", "createdAt": "2027-01-02", "actor": {"login": work.OWNER}, "label": {"name": "ready"}}
    return {
        "number": number,
        "title": f"Issue {number}",
        "body": "",
        "labels": {"nodes": [{"name": "ready"}]},
        "comments": {"nodes": []},
        "userContentEdits": {"nodes": []},
        "timelineItems": {"nodes": [event]},
    }


class Folder(unittest.TestCase):
    """A test with a folder of its own instead of the repository."""

    def setUp(self):
        """Makes the folder."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()

    def patch(self, place, name, value):
        """Replaces something until the test ends."""
        patcher = mock.patch.object(place, name, value)
        patcher.start()
        self.addCleanup(patcher.stop)


class Rounds(Folder):
    """What a round does."""

    def setUp(self):
        """Makes up GitHub, and an up-to-date checkout."""
        super().setUp()
        self.open, self.pulls, self.calls = [], [], []
        self.patch(watch, "ROOT", self.root)
        self.patch(watch, "update", lambda: "")
        self.patch(work, "LOG", self.root / "work-log.tsv")
        self.patch(work, "PAUSE", self.root / "PAUSE")
        self.patch(work, "gh", self.gh)
        self.patch(issues, "gh", self.gh)
        self.patch(issues, "read", lambda: self.open)

    def gh(self, *arguments, given=None):
        """Answers as GitHub, and remembers what would change an issue."""
        if arguments[:2] == ("label", "list"):
            return json.dumps([{"name": name} for name in issues.LABELS])
        if arguments[:2] == ("pr", "list"):
            return json.dumps(self.pulls)
        self.calls.append((*arguments, given))
        return ""

    def round(self, claude=SILENT):
        """Runs a round with a made-up Claude, and returns what the window says."""
        self.patch(watch, "CLAUDE", [sys.executable, "-c", f"import sys; sys.path.insert(0, {str(Path(work.__file__).parent)!r}); {claude}"])
        window = io.StringIO()
        with contextlib.redirect_stdout(window):
            try:
                watch.one_round()
            except SystemExit as stop:
                print(stop)
        return window.getvalue()

    def runs(self):
        """Returns the files of the runs."""
        return sorted((self.root / ".claude" / "runs").glob("*.log"))

    def test_nothing_is_ready(self):
        """No Claude starts without a ready issue (#6)."""
        self.assertIn("no issue is ready", self.round())
        self.assertEqual(self.runs(), [])

    def test_the_older_first(self):
        """Of two ready issues the older one is built first, and the other one in a later round (#6)."""
        self.open = [issue(9), issue(8)]
        self.assertIn("#8: Claude starts", self.round(result(8)))
        self.assertEqual(len(self.runs()), 1)
        self.open = [issue(9)]
        self.assertIn("#9: Claude starts", self.round(result(9)))

    def test_limits(self):
        """No Claude starts with `PAUSE`, three waiting pull requests or two failures in a row (#6)."""
        self.open = [issue(8)]
        self.pulls = [{"author": {"login": work.AGENT}, "headRefName": "7-a", "mergeable": "MERGEABLE"}] * work.WAITING
        self.assertIn("pull requests wait", self.round())
        self.pulls = []
        work.PAUSE.touch()
        self.assertIn("PAUSE", self.round())
        work.PAUSE.unlink()
        for number in ("1", "2"):
            work.finish("blocked", number, "", "", "", "")
        self.assertIn("have failed", self.round())
        self.assertEqual(self.runs(), [])

    def test_conflicts(self):
        """A pull request with conflicts starts Claude too, also if it is the last one that may wait (#6)."""
        self.open = [issue(8)]
        self.pulls = [{"author": {"login": work.AGENT}, "headRefName": "8-a", "mergeable": "CONFLICTING"}] * work.WAITING
        self.assertIn("#8: Claude starts", self.round(result(8)))

    def test_no_result(self):
        """A run without a result blocks the issue, says so, and counts as a failure (#6)."""
        self.open = [issue(8)]
        self.round()
        self.assertEqual([(line["issue"], line["result"]) for line in work.log()], [("8", "blocked")])
        edit, comment = self.calls
        self.assertEqual(edit[-5:-1], ("--add-label", "blocked", "--remove-label", "in-progress"))
        self.assertEqual(comment[:3], ("issue", "comment", "8"))
        self.assertIn("without a result", comment[-1])

    def test_a_run_longer_than_a_token(self):
        """A run without a result gets a new token for what comes after it, because one lasts only an hour (#6)."""
        self.open, tokens, used = [issue(8)], iter(["before", "after"]), []
        self.patch(github, "token", functools.cache(lambda: next(tokens)))
        self.patch(work, "gh", lambda *arguments, given=None: used.append(github.token()) or self.gh(*arguments, given=given))
        self.round()
        self.assertEqual(used, ["before", "after", "after"])

    def test_a_result(self):
        """A run with a result changes no label and gets no comment (#6)."""
        self.open = [issue(8)]
        self.round(result(8))
        self.assertEqual([line["result"] for line in work.log()], ["done"])
        self.assertEqual(self.calls, [])

    def test_what_claude_prints(self):
        """Both streams are in the window and in the file of the run (#6)."""
        self.open = [issue(8)]
        window = self.round("print('one', flush=True); print('two', file=sys.stderr)")
        kept = self.runs()[0].read_text("utf-8")
        for word in ("one\n", "two\n"):
            self.assertIn(word, window)
            self.assertIn(word, kept)


class Update(Folder):
    """How the checkout is brought up to date."""

    def setUp(self):
        """Makes a made-up GitHub with one commit, and a checkout of it."""
        super().setUp()
        self.remote, self.clone = self.root / "remote", self.root / "clone"
        self.git(self.root, "init", "-q", "-b", "master", str(self.remote))
        self.commit(self.remote, "one")
        self.git(self.root, "clone", "-q", str(self.remote), str(self.clone))
        self.patch(watch, "ROOT", self.clone)

    def git(self, folder, *command):
        """Runs git."""
        name = ("-c", "user.name=a", "-c", "user.email=a@b", "-c", "commit.gpgsign=false")
        subprocess.run(["git", *name, *command], cwd=folder, check=True, capture_output=True)

    def commit(self, folder, name):
        """Commits a new file."""
        (folder / name).write_text(name, "utf-8")
        self.git(folder, "add", name)
        self.git(folder, "commit", "-q", "-m", name)

    def test_new_commits(self):
        """What is new on GitHub is there afterwards (#6)."""
        self.commit(self.remote, "spec")
        self.assertEqual(watch.update(), "")
        self.assertTrue((self.clone / "spec").is_file())

    def test_another_branch(self):
        """Nothing starts from a branch other than `master` (#6)."""
        self.git(self.clone, "switch", "-q", "-c", "other")
        self.assertIn("not on master", watch.update())

    def test_a_merge_would_be_needed(self):
        """Nothing is merged (#6)."""
        self.commit(self.remote, "theirs")
        self.commit(self.clone, "ours")
        self.assertIn("without a merge", watch.update())

    def test_github_is_away(self):
        """The reason says that GitHub cannot be reached (#6)."""
        self.remote.rename(self.root / "away")
        self.assertIn("cannot be reached", watch.update())


class Watch(unittest.TestCase):
    """The loop around the rounds."""

    def test_a_new_round_after_five_minutes(self):
        """Each round is a new process, also after one that has failed (#6)."""
        with mock.patch.object(watch.subprocess, "run") as started, mock.patch.object(watch.time, "sleep", side_effect=[None, KeyboardInterrupt]) as slept:
            self.assertRaises(KeyboardInterrupt, watch.watch)
        self.assertEqual([call.args[0][-1] for call in started.call_args_list], ["round", "round"])
        self.assertEqual(slept.call_args.args, (300,))


if __name__ == "__main__":
    unittest.main()
