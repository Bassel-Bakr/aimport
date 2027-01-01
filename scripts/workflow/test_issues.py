"""Tests the rules for the labels with issues that nobody has written."""

import unittest

from github import OWNER
from issues import NEEDED, decide

WHOLE = "\n\n".join(f"### {name}\n\n{'[a.zip](https://github.com/user-attachments/files/1/a.zip)' if name == 'Source file' else 'x'}" for name in NEEDED)
"""A report with everything in it."""


def issue(number=2, title="One", body=WHOLE, labels=("bug",), ready_by=None, edited_by=None, renamed_by=None):
    """Returns an issue as GitHub describes it. Edits come after `ready`."""
    events = [{"__typename": "LabeledEvent", "createdAt": "2027-01-02", "actor": {"login": ready_by}, "label": {"name": "ready"}}] if ready_by else []
    events += [{"__typename": "RenamedTitleEvent", "createdAt": "2027-01-03", "actor": {"login": renamed_by}}] if renamed_by else []
    edits = [{"editedAt": "2027-01-03", "editor": {"login": edited_by}}] if edited_by else []
    names = [*labels, *(["ready"] if ready_by else [])]
    return {
        "number": number,
        "title": title,
        "body": body,
        "labels": {"nodes": [{"name": name} for name in names]},
        "userContentEdits": {"nodes": edits},
        "timelineItems": {"nodes": events},
    }


class Labels(unittest.TestCase):
    """What the script does about an issue."""

    def check(self, one, add=(), remove=(), says="", others=(), has_spec=False):
        """Compares what the script decides with what it should."""
        change = decide(one, [one, *others], has_spec)
        self.assertEqual((change.add, change.remove), (set(add), set(remove)))
        self.assertIn(says, " ".join(change.say.values()))
        self.assertEqual(bool(says), bool(change.say))

    def test_mistakes_need_all_answers(self):
        """A report without a file or an answer needs more, and no longer does once it is there."""
        self.check(issue())
        self.check(issue(body=WHOLE.replace("[a.zip](https://github.com/user-attachments/files/1/a.zip)", "I have it here")), add=["needs-info"], says="Source file")
        self.check(issue(body=WHOLE.replace("### Direction\n\nx", "### Direction\n\n_No response_")), add=["needs-info"], says="Direction")
        self.check(issue(body="It is broken"), add=["needs-info"], says="Version of the game")
        self.check(issue(labels=["bug", "needs-info"]), remove=["needs-info"])

    def test_features_need_a_talk(self):
        """A new feature has to be talked about, but not one that is already further."""
        self.check(issue(labels=["enhancement"]), add=["needs-discussion"])
        self.check(issue(labels=["enhancement", "needs-discussion"]))
        self.check(issue(labels=["enhancement", "blocked"]))

    def test_only_the_owner_sets_ready(self):
        """The label of somebody else does not count, also not that of the agent."""
        self.check(issue(ready_by=OWNER))
        for other in ("somebody", "aimport-agent"):
            self.check(issue(ready_by=other), remove=["ready"], says="Only")

    def test_edits_take_ready_away(self):
        """A text that somebody else has changed has to be read again."""
        self.check(issue(ready_by=OWNER, edited_by=OWNER))
        self.check(issue(ready_by=OWNER, edited_by="somebody"), remove=["ready"], says="changed")
        self.check(issue(ready_by=OWNER, renamed_by="somebody"), remove=["ready"], says="changed")

    def test_features_need_a_spec(self):
        """A feature is only ready with a file in `specs`."""
        self.check(issue(labels=["enhancement"], ready_by=OWNER), add=["needs-discussion"], remove=["ready"], says="specs")
        self.check(issue(labels=["enhancement"], ready_by=OWNER), has_spec=True)

    def test_the_same_twice(self):
        """Issues with the same title or about the same file are named, and only for the later one."""
        self.check(issue(number=5, title="Too fast!"), others=[issue(number=3, title="too fast", body="")], says="#3")
        self.check(issue(number=5, body=WHOLE + "\nTile Frenzy.sce"), others=[issue(number=3, title="Two", body="see Frenzy.sce")], says="#3")
        self.check(issue(number=5), others=[issue(number=8), issue(number=3, title="Two", body="")])


if __name__ == "__main__":
    unittest.main()
