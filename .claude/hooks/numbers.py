"""Refuses numbers that are in no game, and all changes of this guard. It never asks the user (docs/constants.md, "Where a number comes from")."""

import json
import re
import subprocess
import sys
from pathlib import Path

GUARDED = re.compile(
    r"(allowed|unsourced)\.tsv|core[\\/]+sources[\\/]+(src|build|Cargo)|aimport-sources|\.claude[\\/]+(hooks|settings)", re.IGNORECASE
)
LISTS = "core/sources/lists/"
LOOKS = re.compile(r"^\s*(cat|head|tail|wc|grep|rg|git (diff|show|log|status|blame))\b(?!.*--output)[^>|;&\n`$]*$")
COMMITS = re.compile(r"\bgit\b[^\n;|&]*\bcommit\b")
ADDS = re.compile(r"\bgit\b[^\n;|&]*\b(add|stage)\b")
ONLY_USER = "Only the user changes that, by hand. Do not ask for it and do not work around it."


def lines(text: str) -> list[str]:
    """Returns the lines of a list without its first one."""
    return [line for line in text.splitlines() if line.strip() and not line.startswith("number\t")]


def allowing(old: list[str], new: list[str]) -> str | None:
    """Refuses new numbers that are in no game. Fewer of them are fine."""
    added = [line for line in new if line not in old]
    if not added:
        return None
    return (
        "BLOCKED: the user refuses every number that does not come from the games:\n"
        + "\n".join(added)
        + "\nFIX: read what the game does there. Without a number from the game, leave the feature out and tell the user."
    )


def shrinking(old: list[str], new: list[str]) -> str | None:
    """Refuses new lines in the list of old numbers. Fewer or lower ones are fine."""
    before = dict(line.split("\t", 1) for line in old if "\t" in line)

    def is_less(line: str) -> bool:
        """Tells whether a line only lowers how often the code has a number."""
        name, _, value = line.partition("\t")
        known = before.get(name, "")
        return value.isdigit() and known.isdigit() and int(value) < int(known)

    added = [line for line in new if line not in old and not is_less(line)]
    return "BLOCKED: the list of old numbers only gets shorter. These are new:\n" + "\n".join(added) if added else None


RULES = {"allowed.tsv": allowing, "unsourced.tsv": shrinking}


def editing(call: dict) -> str | None:
    """Decides about a change of a file with the tools for that."""
    given = call.get("tool_input", {})
    path = Path(str(given.get("file_path", given.get("relative_path", ""))))
    rule = RULES.get(path.name.lower())
    if rule and call.get("tool_name") in {"Edit", "Write"}:
        old = path.read_text(encoding="utf-8") if path.is_file() else ""
        times = -1 if given.get("replace_all") else 1
        new = given["content"] if "content" in given else old.replace(given.get("old_string", ""), given.get("new_string", ""), times)
        return rule(lines(old), lines(new))
    if GUARDED.search(str(path)):
        return f"BLOCKED: {path} belongs to the guard against made-up numbers. {ONLY_USER}"
    found = GUARDED.search(json.dumps(given, ensure_ascii=False))
    if found and path.suffix.lower() != ".md":
        return f"BLOCKED: the text for {path} names the guard ({found.group(0)}), so it could change it. {ONLY_USER}"
    return None


def folders(call: dict) -> list[Path]:
    """Returns the folders in which a command may run git."""
    named = re.findall(r"(?:\bcd|-C)\s+[\"']?([^\s\"'&;]+)", call["tool_input"].get("command", ""))
    named = [re.sub(r"^/([a-zA-Z])/", r"\1:/", folder) for folder in named]
    return [Path(folder) for folder in [call.get("cwd") or ".", *named] if Path(folder).is_dir()]


def git(folder: Path, *arguments: str) -> str:
    """Runs git in a folder, and returns what it says."""
    run = subprocess.run(["git", *arguments], capture_output=True, encoding="utf-8", cwd=folder, check=False)
    return run.stdout or ""


def committing(call: dict) -> str | None:
    """Refuses a commit that can have a change of the guard. New files that git does not know only count if the command also adds some."""
    adds = ADDS.search(call["tool_input"]["command"])
    for folder in folders(call):
        root = Path(git(folder, "rev-parse", "--show-toplevel").strip() or folder)
        status = git(root, "status", "--porcelain", "--untracked-files=all").splitlines()
        changed = [line[3:] for line in status if GUARDED.search(line) and (adds or not line.startswith("??"))]
        others = [name for name in changed if name not in {LISTS + own for own in RULES}]
        if others:
            return f"BLOCKED: this commit can have changes of the guard: {', '.join(others)}. {ONLY_USER} If they are only untracked, add the other files in a command of its own first."
        for name, rule in RULES.items():
            own = root / LISTS / name
            new = lines(own.read_text(encoding="utf-8")) if own.is_file() else []
            if refused := rule(lines(git(root, "show", f"HEAD:{LISTS}{name}")), new):
                return refused
    return None


def judge(call: dict) -> str | None:
    """Returns why a call is refused, if it is."""
    command = call.get("tool_input", {}).get("command")
    if command is None:
        return editing(call)
    if LOOKS.match(command):
        return None
    if found := GUARDED.search(command):
        return f"BLOCKED: a command names the guard ({found.group(0)}), so it could change it. FIX: look at it with Read or Grep, and shorten the lists with Edit. {ONLY_USER}"
    return committing(call) if COMMITS.search(command) else None


def main() -> None:
    """Reads a call from the standard input, and answers if it is refused."""
    sys.stdin.reconfigure(encoding="utf-8")
    if reason := judge(json.load(sys.stdin)):
        said = {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}
        print(json.dumps({"hookSpecificOutput": said}))


if __name__ == "__main__":
    main()
