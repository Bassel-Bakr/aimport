"""Keeps the labels of all open issues right (docs/workflow.md).

Usage: python scripts/workflow/issues.py
"""

import json
import re
from dataclasses import dataclass, field
from pathlib import Path

from github import OWNER, REPOSITORY, gh, query

SPECS = Path(__file__).resolve().parents[2] / "specs"
"""The folder with what a feature has to do. The name of each file begins with the number of its issue."""

LABELS = {"needs-info": "d93f0b", "needs-discussion": "fbca04", "ready": "0e8a16", "in-progress": "1d76db", "blocked": "b60205"}
"""The states of an issue with their colours."""

EMPTY = "_No response_"
"""What GitHub writes for a field that somebody left empty."""

NEEDED = ["Source file", "Direction", "What should happen", "What happens instead", "Version of AimPort", "Version of the game"]
"""The fields of the form for mistakes that have to be there."""

FILE = re.compile(r"github\.com/(?:user-attachments/files|[\w.-]+/[\w.-]+/files)/|steamcommunity\.com/|\.scen?\b", re.IGNORECASE)
"""An attached file, a link to the workshop, or the name of a scenario."""

NAME = re.compile(r"[^\s/\\()\[\]\"']+\.scen?\b", re.IGNORECASE)
"""The name of the file of a scenario."""

ISSUES = """query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) {
  issues(states: OPEN, first: 50, after: $after) { pageInfo { hasNextPage endCursor } nodes {
    number title body updatedAt labels(first: 20) { nodes { name } } comments(last: 100) { nodes { body author { login } } }
    userContentEdits(last: 50) { nodes { editedAt editor { login } } }
    timelineItems(last: 100, itemTypes: [LABELED_EVENT, RENAMED_TITLE_EVENT]) { nodes { __typename
      ... on LabeledEvent { createdAt actor { login } label { name } }
      ... on RenamedTitleEvent { createdAt actor { login } } } } } } } }"""
"""What this script has to know about each issue."""


@dataclass
class Change:
    """What has to change about an issue."""

    add: set = field(default_factory=set)
    """The labels that it gets."""
    remove: set = field(default_factory=set)
    """The labels that it loses."""
    say: dict = field(default_factory=dict)
    """The comments that it gets once, each by a hidden mark."""


def login(person):
    """Returns the name of somebody, or nothing if the account is gone."""
    return (person or {}).get("login", "")


def labels(issue):
    """Returns the labels of an issue."""
    return {label["name"] for label in issue["labels"]["nodes"]}


def answers(body):
    """Returns the fields of a form with what somebody wrote into them."""
    parts = re.split(r"^### (.+)$", body.replace("\r\n", "\n"), flags=re.MULTILINE)
    return {name.strip(): text.strip() for name, text in zip(parts[1::2], parts[2::2])}


def missing(body):
    """Returns what a report about a mistake lacks."""
    given = answers(body)
    lacks = [name for name in NEEDED if given.get(name, "") in ("", EMPTY)]
    has_file = "Source file" in lacks or FILE.search(given["Source file"])
    return lacks if has_file else ["Source file", *lacks]


def refused(issue, has_spec):
    """Returns why `ready` does not count, or nothing. Only the owner may set it, and only for what they have read."""
    events = issue["timelineItems"]["nodes"]
    given = [event for event in events if event["__typename"] == "LabeledEvent" and event["label"]["name"] == "ready"]
    if not given or login(given[-1]["actor"]) != OWNER:
        return f"Only @{OWNER} can set `ready`."
    since = given[-1]["createdAt"]
    edits = [(edit["editedAt"], login(edit["editor"])) for edit in issue["userContentEdits"]["nodes"]]
    edits += [(event["createdAt"], login(event["actor"])) for event in events if event["__typename"] == "RenamedTitleEvent"]
    if any(when > since and who != OWNER for when, who in edits):
        return "The text was changed after it became `ready`, so it has to be read again."
    if "enhancement" in labels(issue) and not has_spec:
        return "A feature needs a file in `specs` first, which `/discuss` writes."
    return ""


def alike(issue, others):
    """Returns the numbers of other issues with the same title or about the same file."""

    def marks(one):
        """Returns what two issues about the same thing share."""
        words = " ".join(re.findall(r"\w+", one["title"].lower()))
        return {words, *(name.lower() for name in NAME.findall(one["body"]))} - {""}

    return [other["number"] for other in others if other["number"] < issue["number"] and marks(issue) & marks(other)]


def decide(issue, others, has_spec):
    """Returns what has to change about an issue."""
    change, has = Change(), labels(issue)
    if "bug" in has and (lacks := missing(issue["body"])):
        change.add, change.say = {"needs-info"}, {f"missing {', '.join(lacks)}": "To look into this, we still need: " + ", ".join(f"**{name}**" for name in lacks) + ". Please edit the text above."}
    elif "needs-info" in has:
        change.remove = {"needs-info"}
    if "ready" in has and (reason := refused(issue, has_spec)):
        change.remove |= {"ready"}
        change.say[f"refused {issue['timelineItems']['nodes'][-1]['createdAt'] if issue['timelineItems']['nodes'] else ''}"] = reason
        has -= {"ready"}
    if "enhancement" in has and not has & {"ready", "in-progress", "blocked"}:
        change.add |= {"needs-discussion"}
    if same := alike(issue, others):
        change.say["alike"] = "This may be the same as " + ", ".join(f"#{number}" for number in same) + "."
    change.add -= has
    return change


def apply(issue, change):
    """Changes an issue on GitHub. A comment with the same mark is not written twice."""
    number, place = str(issue["number"]), ("--repo", REPOSITORY)
    for option, names in (("--add-label", change.add), ("--remove-label", change.remove)):
        if names:
            gh("issue", "edit", number, *place, option, ",".join(sorted(names)))
    said = "\n".join(comment["body"] for comment in issue["comments"]["nodes"])
    for mark, text in change.say.items():
        if f"<!-- {mark} -->" not in said:
            gh("issue", "comment", number, *place, "--body-file", "-", given=f"{text}\n\n<!-- {mark} -->")
    if change.add or change.remove:
        print(f"#{number}: {' '.join([*(f'+{name}' for name in sorted(change.add)), *(f'-{name}' for name in sorted(change.remove))])}")


def read():
    """Returns all open issues."""
    issues, after = [], None
    while True:
        page = query(ISSUES, after=after)["issues"]
        issues += page["nodes"]
        if not page["pageInfo"]["hasNextPage"]:
            return issues
        after = page["pageInfo"]["endCursor"]


def has_spec(number):
    """Tells whether a feature has a file in `specs`."""
    return any(SPECS.glob(f"{number}-*.md"))


def main():
    """Makes the labels that are missing, and goes through all open issues."""
    there = {label["name"] for label in json.loads(gh("label", "list", "--repo", REPOSITORY, "--limit", "200", "--json", "name"))}
    for name in LABELS.keys() - there:
        gh("label", "create", name, "--repo", REPOSITORY, "--color", LABELS[name])
    issues = read()
    for issue in issues:
        apply(issue, decide(issue, issues, has_spec(issue["number"])))
    print(f"{len(issues)} open issues are looked through.")


if __name__ == "__main__":
    main()
