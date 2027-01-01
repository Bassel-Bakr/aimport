"""The hooks of Claude Code (docs/checks.md): keep protected files, format what was edited, and run `./check` before the end.

Usage: python scripts/checks/hook.py before|after|stop
"""

import json
import sys
from pathlib import Path

import measure

ROOT = Path(__file__).resolve().parents[2]
"""The folder of the repository."""

CODE = (".rs", ".ts", ".html", ".css", ".toml", ".json", ".py", ".lock")
"""The ends of files whose changes need a check."""


def protected():
    """Returns the paths that only the owner may change."""
    lines = (ROOT / ".github/CODEOWNERS").read_text("utf-8").splitlines()
    return [line.split()[0].lstrip("/") for line in lines if line.startswith("/")]


def edited(call):
    """Returns the path of an edited file in the repository, or nothing if it is elsewhere."""
    path = Path(call["tool_input"].get("file_path", "")).resolve()
    return path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else ""


def before(call):
    """Refuses an edit of a protected file."""
    name = edited(call)
    if any(name == path or (path.endswith("/") and name.startswith(path)) for path in protected()):
        return f"{name} is protected (.github/CODEOWNERS). Only the owner changes it: say what you need and why."
    return None


def after(call):
    """Formats an edited file."""
    name = edited(call)
    if name.endswith(".rs"):
        measure.run(["rustfmt", "--edition", "2024", name], ROOT)
    elif name.startswith("apps/page/") and name.endswith((".ts", ".html", ".css", ".json")):
        measure.run(["bun", "fmt", str(ROOT / name)], ROOT / "apps/page")


def stop(call):
    """Refuses the end while changed code has not passed the check. The second time it only says so, to let a stuck agent report."""
    changed = measure.run(["git", "diff", "--name-only", "origin/master...", "--"], ROOT).stdout + measure.run(["git", "status", "--porcelain"], ROOT).stdout
    if call.get("stop_hook_active") or not any(line.strip('"').endswith(CODE) for line in changed.splitlines()) or measure.passed(ROOT):
        return None
    done = measure.run([sys.executable, str(ROOT / "check")], ROOT)
    return f"./check fails. Fix it, or say what is in the way:\n{done.stdout[-6000:]}{done.stderr[-500:]}" if done.returncode else None


def main():
    """Reads a call from the standard input, and refuses it if a hook has a reason."""
    sys.stdin.reconfigure(encoding="utf-8")
    hooks = {"before": before, "after": after, "stop": stop}
    if reason := hooks[sys.argv[1]](json.load(sys.stdin)):
        print(reason, file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
