"""Checks what a pull request says about itself, and who has to look at it (docs/workflow.md).

Usage: python scripts/workflow/pulls.py <number>
"""

import json
import re
import sys

import issues
from github import REPOSITORY, gh

TITLE = re.compile(r"(feat|fix|perf|refactor|test|docs|build|ci|chore)\(#(\d+)\): \S.*[^.\s]")
"""What a title has to look like: what kind of change it is, and for which issue."""

BUDGET = re.compile(r"^\*\*Lines:\*\* (\d+)", re.MULTILINE)
"""How many lines a feature may have, in its file in `specs`."""

FIX, LARGEST = 40, 360
"""How many lines a fix may have, and the largest feature. What is larger has to be split."""

UNCOUNTED = re.compile(r"(^|/)tests(/|\.rs$)|\.test\.ts$|(^|/)(Cargo|bun)\.lock$|^(docs|specs)/|\.md$")
"""Files whose lines do not count: tests, what tools write, and texts."""

TEXTS = re.compile(r"\.md$|^LICENSE$")
"""Files that a change of the docs may have."""

OUTPUT = re.compile(r"^core/tests/(cases|recorded|confirmed)/|^constants/|^scripts/known_differences\.tsv$")
"""Files that change with what a conversion gives."""

GUARDED = re.compile(r"(^|/)Cargo\.(toml|lock)$|(^|/)(package\.json|bun\.lock)$|\.(png|jpg|svg)$")
"""Dependencies and pictures."""

EVERYTHING = True
"""Whether the owner looks at every pull request. Only once many in a row were fine, this may change."""


def net(files):
    """Returns how many lines a change adds, less those that it removes."""
    return sum(file["additions"] - file["deletions"] for file in files if not UNCOUNTED.search(file["path"]))


def budget(kind, number, specs=issues.SPECS):
    """Returns how many lines a change may add, or nothing if its kind has no limit. A feature without a file in `specs` may add none."""
    if kind == "fix":
        return FIX
    if kind != "feat":
        return None
    texts = [file.read_text("utf-8") for file in specs.glob(f"{number}-*.md")]
    found = BUDGET.search(texts[0]) if texts else None
    return int(found[1]) if found else 0


def wrong(pull, issue, allowed):
    """Returns what a pull request lacks. `issue` is the open one that it names, if there is one, and `allowed` how many lines it may add."""
    title = TITLE.fullmatch(pull["title"])
    if not title:
        return ["the title has to look like: fix(#42): keep target size when importing from Aimbeast"]
    kind, number, paths, found = title[1], title[2], [file["path"] for file in pull["files"]], []
    if not pull["headRefName"].startswith(f"{number}-"):
        found.append(f"the branch has to begin with {number}-")
    if f"Fixes #{number}" not in pull["body"]:
        found.append(f"the text does not say: Fixes #{number}")
    if issue is None:
        found.append(f"#{number} is no open issue")
    elif reason := issues.refused(issue, allowed != 0):
        found.append(f"#{number} is not ready: {reason}")
    if allowed is not None and net(pull["files"]) > min(allowed, LARGEST):
        found.append(f"it adds {net(pull['files'])} lines, and may add {min(allowed, LARGEST)}")
    if kind == "docs" and not all(TEXTS.search(path) for path in paths):
        found.append("a change of the docs has other files too")
    if kind == "refactor" and any(OUTPUT.search(path) for path in paths):
        found.append("a refactoring changes what comes out")
    if kind == "fix" and not any(commit["messageHeadline"].startswith("fix") for commit in pull["commits"]):
        found.append("no commit is a fix, so nothing asks for its proof")
    if kind == "perf":
        found.append("there is no benchmark yet that could prove it (docs/workflow.md)")
    return found


def reasons(pull, protected):
    """Returns why the owner has to look at a pull request."""
    title, paths = TITLE.fullmatch(pull["title"]), [file["path"] for file in pull["files"]]
    found = ["for now, the owner looks at each one"] if EVERYTHING else []
    if not title or title[1] not in ("docs", "fix", "refactor"):
        found.append("it is no small fix, refactoring or change of the docs")
    for about, touches in (("what comes out", OUTPUT.search), ("dependencies or pictures", GUARDED.search), ("protected files", lambda path: path.startswith(protected))):
        if any(touches(path) for path in paths):
            found.append(f"it changes {about}")
    return found


def protected():
    """Returns the paths that only the owner may change."""
    lines = (issues.SPECS.parent / ".github/CODEOWNERS").read_text("utf-8").splitlines()
    return tuple(line.split()[0].lstrip("/") for line in lines if line.startswith("/"))


def main():
    """Checks a pull request, says who has to look at it, and stops with an error if it lacks something."""
    fields = "title,body,headRefName,files,commits"
    pull = json.loads(gh("pr", "view", sys.argv[1], "--repo", REPOSITORY, "--json", fields))
    title = TITLE.fullmatch(pull["title"])
    kind, number = (title[1], int(title[2])) if title else ("", 0)
    issue = next((one for one in issues.read() if one["number"] == number), None)
    allowed = budget(kind, number)
    print(f"{net(pull['files'])} lines net" + (f" of {allowed}" if allowed is not None else ""))
    print("Needs you: " + "; ".join(why) if (why := reasons(pull, protected())) else "Lane: auto")
    if found := wrong(pull, issue, allowed):
        sys.exit("\n".join(found))


if __name__ == "__main__":
    main()
