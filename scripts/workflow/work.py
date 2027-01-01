"""The queue of the agent (docs/workflow.md).

Usage: python scripts/workflow/work.py next
       python scripts/workflow/work.py causes
       python scripts/workflow/work.py done|blocked|refused|guarded|resolved <issue> <model> <tries> <lines> <cause>
"""

import csv
import datetime
import json
import subprocess
import sys
from pathlib import Path

import issues
from github import OWNER, REPOSITORY, gh

ROOT = Path(subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], cwd=Path(__file__).parent, capture_output=True, encoding="utf-8", check=True).stdout.strip()).parent
"""The main checkout, also when this runs in a worktree. So there is only one log."""

PAUSE = ROOT / "PAUSE"
"""As long as this file is there, nothing new begins."""

LOG = ROOT / ".claude" / "work-log.tsv"
"""What became of each issue that the agent has worked on. It stays on this computer."""

COLUMNS = ["day", "issue", "result", "model", "tries", "lines", "cause"]
"""The columns of that file."""

AGENT = "app/aimport-agent"
"""The name of the agent as the author of a pull request."""

WAITING, FAILED = 3, 2
"""How many pull requests may wait for the owner, and how many issues in a row may fail."""


def log():
    """Returns the lines of the log, the oldest first."""
    if not LOG.is_file():
        return []
    with LOG.open(encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file, delimiter="\t"))


def causes(lines):
    """Returns the issues of each cause of a mistake, by its name. They begin anew with a guard against it."""
    found = {}
    for line in lines:
        if line["result"] == "guarded":
            found[line["cause"]] = []
        elif line["cause"]:
            found.setdefault(line["cause"], []).append(line["issue"])
    return found


def repeated(lines):
    """Returns the causes that have led to more than one mistake, with their issues."""
    return {cause: numbers for cause, numbers in causes(lines).items() if len(numbers) > 1}


def stopped(is_paused, results, waiting):
    """Returns why nothing new may begin, or nothing."""
    if is_paused:
        return "the file PAUSE is there"
    if len(results) >= FAILED and set(results[-FAILED:]) == {"blocked"}:
        return f"{FAILED} issues in a row have failed"
    return f"{waiting} pull requests wait for the owner" if waiting >= WAITING else ""


def choose(open_issues):
    """Returns the oldest issue that the owner wants, or nothing."""
    ready = [issue for issue in open_issues if "ready" in issues.labels(issue) and not issues.labels(issue) & {"in-progress", "blocked"}]
    fine = [issue for issue in ready if not issues.refused(issue)]
    return min(fine, key=lambda issue: issue["number"], default=None)


def conflicting(pulls, open_issues):
    """Returns the oldest issue whose pull request by the agent has conflicts with `master`, or nothing. The name of a branch begins with the number of its issue."""
    numbers = {pull["headRefName"].split("-")[0] for pull in pulls if pull["author"]["login"] == AGENT and pull["mergeable"] == "CONFLICTING"}
    fine = [issue for issue in open_issues if str(issue["number"]) in numbers and "blocked" not in issues.labels(issue) and not issues.refused(issue)]
    return min(fine, key=lambda issue: issue["number"], default=None)


def upcoming():
    """Returns the next issue and whether only the conflicts of its pull request are left to do. Stops with the reason if nothing may begin."""
    pulls = json.loads(gh("pr", "list", "--repo", REPOSITORY, "--limit", "100", "--json", "author,headRefName,mergeable"))
    open_issues = issues.read()
    conflict = conflicting(pulls, open_issues)
    waiting = 0 if conflict else sum(pull["author"]["login"] != OWNER for pull in pulls)
    if reason := stopped(PAUSE.is_file(), [line["result"] for line in log() if line["result"] in ("done", "blocked")], waiting):
        sys.exit(f"STOP: {reason}")
    issue = conflict or choose(open_issues)
    if issue is None:
        sys.exit("STOP: no issue is ready")
    return issue, conflict is not None


def begin():
    """Takes the next issue, or says why not."""
    issue, has_conflicts = upcoming()
    gh("issue", "edit", str(issue["number"]), "--repo", REPOSITORY, "--add-label", "in-progress")
    kinds = {"bug": "fix", "enhancement": "feat"}
    kind = next((kinds[label] for label in kinds if label in issues.labels(issue)), "chore")
    print(json.dumps({"number": issue["number"], "kind": kind, "title": issue["title"], "conflicts": has_conflicts}))


def finish(result, number, *about):
    """Writes down what became of an issue, and changes its labels if the agent has a question."""
    is_new = not LOG.is_file()
    with LOG.open("a", encoding="utf-8", newline="") as file:
        lines = csv.writer(file, delimiter="\t")
        lines.writerows([COLUMNS] * is_new + [[datetime.date.today().isoformat(), number, result, *about]])
    if result == "blocked":
        gh("issue", "edit", number, "--repo", REPOSITORY, "--add-label", "blocked", "--remove-label", "in-progress")


if __name__ == "__main__":
    if sys.argv[1:] == ["next"]:
        begin()
    elif sys.argv[1:] == ["causes"]:
        print("\n".join(f"{cause}: {', '.join(numbers) or 'has a guard'}" for cause, numbers in causes(log()).items()))
    else:
        finish(*sys.argv[1:])
