"""Writes what has happened since the last digest (docs/workflow.md).

Usage: python scripts/workflow/digest.py
"""

import datetime
import json
import re
import subprocess

import work
from github import OWNER, REPOSITORY, gh
from issues import labels, login, read

FOLDER = work.ROOT / ".claude" / "digests"
"""The folder with all digests, each with its day as the name."""

STUCK = datetime.timedelta(days=2)
"""After how long without a change an issue in progress is stuck."""

TRY = re.compile(r"^#+ Try in the game\s*\n(.*?)(?=^#|\Z)", re.MULTILINE | re.DOTALL)
"""The part of a pull request about what the owner can try."""


def git(*command):
    """Runs git and returns what it prints."""
    return subprocess.run(["git", *command], cwd=work.ROOT, capture_output=True, encoding="utf-8", check=True).stdout.strip()


def lines_of_code(commit):
    """Returns how many lines of code a version has."""
    counts = git("grep", "-c", "", commit, "--", "*.rs", "*.ts").splitlines()
    return sum(int(line.rsplit(":", 1)[1]) for line in counts)


def section(title, lines):
    """Returns a part of the digest."""
    return f"## {title}\n" + ("\n".join(f"- {line}" for line in lines) or "Nothing.")


def question(issue):
    """Returns what the agent has asked last in an issue."""
    said = [comment["body"] for comment in issue["comments"]["nodes"] if login(comment["author"]) != OWNER]
    return said[-1].splitlines()[0] if said else "no question is there"


def write(pulls, open_issues, log, now, since, code):
    """Returns the digest. `code` is the number of lines now and at the last digest."""
    merged = [pull for pull in pulls if pull["mergedAt"] and pull["mergedAt"][:10] >= since]
    waiting = [pull for pull in pulls if pull["state"] == "OPEN"]
    named = lambda one: f"[#{one['number']}](https://github.com/{REPOSITORY}/issues/{one['number']}) {one['title']}"  # noqa: E731
    old = (now - STUCK).isoformat()
    return "\n\n".join([
        f"# {now.date()}",
        section("Waiting for you", map(named, waiting)),
        section("Questions for you", [f"{named(issue)}: {question(issue)}" for issue in open_issues if "blocked" in labels(issue)]),
        section("Try in the game", [f"{named(pull)}: {' '.join(found[1].split())}" for pull in merged + waiting if (found := TRY.search(pull["body"]))]),
        section("Done", map(named, merged)),
        section("Failed", [f"#{line['issue']} after {line['tries']} tries" for line in log if line["result"] == "blocked" and line["day"] >= since]),
        section("The same mistake again", [f"{cause}: {', '.join(f'#{number}' for number in numbers)}" for cause, numbers in work.repeated(log).items()]),
        section("Stuck", [named(issue) for issue in open_issues if "in-progress" in labels(issue) and issue["updatedAt"] < old]),
        f"**Code:** {code[0]:,} lines, {code[0] - code[1]:+,}",
    ])


def main():
    """Writes the digest of today and prints it."""
    now = datetime.datetime.now(datetime.UTC)
    last = sorted(file.stem for file in FOLDER.glob("*.md") if file.stem < now.date().isoformat())
    since = last[-1] if last else (now - datetime.timedelta(days=1)).date().isoformat()
    git("fetch", "-q", "origin", "master")
    before = git("rev-list", "-1", f"--before={since}T00:00:00Z", "origin/master")
    pulls = json.loads(gh("pr", "list", "--repo", REPOSITORY, "--state", "all", "--limit", "100", "--json", "number,title,body,state,mergedAt"))
    text = write(pulls, read(), work.log(), now, since, (lines_of_code("origin/master"), lines_of_code(before)))
    FOLDER.mkdir(parents=True, exist_ok=True)
    (FOLDER / f"{now.date()}.md").write_text(text + "\n", "utf-8")
    print(text)


if __name__ == "__main__":
    main()
