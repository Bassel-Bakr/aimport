"""Starts `/work-next` in a fresh Claude when an issue is ready (docs/workflow.md).

Usage: python3 scripts/watch.py     Ctrl+C stops it.
"""

import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
"""The folder of the repository."""

sys.path.insert(0, str(ROOT / "scripts" / "workflow"))

CLAUDE = ["claude", "-p", "/work-next", "--permission-mode", "auto"]
"""What builds the next issue. Nobody can answer it."""


def update():
    """Brings `master` up to date, and returns why that failed, or nothing."""

    def git(*command):
        """Runs git."""
        return subprocess.run(["git", *command], cwd=ROOT, capture_output=True, encoding="utf-8", check=False)

    if git("branch", "--show-current").stdout.strip() != "master":
        return "the checkout is not on master"
    if (done := git("fetch", "-q", "origin", "master")).returncode:
        return f"GitHub cannot be reached: {done.stderr.strip()}"
    if (done := git("merge", "-q", "--ff-only", "origin/master")).returncode:
        return f"master cannot be brought up to date without a merge: {done.stderr.strip()}"
    return ""


def one_round():
    """Starts Claude if there is something to do. The scripts of the queue are only loaded after the update, so that they are the new ones."""
    if reason := update():
        sys.exit(f"STOP: {reason}")
    import github
    import issues
    import work

    issues.main()
    pulls = json.loads(work.gh("pr", "list", "--repo", work.REPOSITORY, "--limit", "100", "--json", "author,isDraft"))
    waiting = sum(pull["author"]["login"] != work.OWNER for pull in pulls)
    before = work.log()
    if reason := work.stopped(work.PAUSE.is_file(), [line["result"] for line in before if line["result"] in ("done", "blocked")], waiting):
        sys.exit(f"STOP: {reason}")
    if (issue := work.choose(issues.read(), issues.has_spec)) is None:
        sys.exit("STOP: no issue is ready")
    number = str(issue["number"])
    print(f"#{number}: Claude starts", flush=True)
    file = ROOT / ".claude" / "runs" / f"{datetime.datetime.now():%Y-%m-%d-%H%M%S}-{number}.log"
    file.parent.mkdir(parents=True, exist_ok=True)
    with file.open("w", encoding="utf-8") as kept, subprocess.Popen(CLAUDE, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace") as claude:
        for line in claude.stdout:
            print(line, end="", flush=True)
            kept.write(line)
    if all(line["issue"] != number for line in work.log()[len(before) :]):
        github.token.cache_clear()
        work.finish("blocked", number, "", "", "", "")
        said = f"The run of Claude ended without a result, for example at a limit of use. What it printed is in `{file.relative_to(ROOT).as_posix()}` on the computer of the agent."
        work.gh("issue", "comment", number, "--repo", work.REPOSITORY, "--body-file", "-", given=said)


def watch():
    """Starts a round every five minutes, each in a new process."""
    while True:
        subprocess.run([sys.executable, __file__, "round"], check=False)
        time.sleep(5 * 60)


if __name__ == "__main__":
    one_round() if sys.argv[1:] == ["round"] else watch()
