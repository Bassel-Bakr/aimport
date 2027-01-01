"""The hooks of Claude Code (docs/checks.md): keep protected files, format what was edited, and run `./check` before the end.

Usage: python scripts/checks/hook.py before|after|stop
"""

import json
import sys
from pathlib import Path

import measure

ROOT = Path(__file__).resolve().parents[2]
"""The checkout with this script, which has the list of protected files."""

CODE = (".rs", ".ts", ".html", ".css", ".toml", ".json", ".py", ".lock")
"""The ends of files whose changes need a check."""


def protected():
    """Returns the paths that only the owner may change."""
    lines = (ROOT / ".github/CODEOWNERS").read_text("utf-8").splitlines()
    return [line.split()[0].lstrip("/") for line in lines if line.startswith("/")]


def checkout(path):
    """Returns the checkout of this repository that a path is in, which can be a worktree inside of another one, or nothing."""
    root = next((folder for folder in [path, *path.parents] if (folder / ".git").exists()), None)
    return root if root and measure.results(root) == measure.results(ROOT) else None


def edited(call):
    """Returns the checkout of an edited file and its path in there, or nothing if it is elsewhere."""
    path = Path(call["tool_input"].get("file_path", "")).resolve()
    root = checkout(path)
    return (root, path.relative_to(root).as_posix()) if root else (ROOT, "")


def before(call):
    """Refuses an edit of a protected file."""
    _, name = edited(call)
    if any(name == path or (path.endswith("/") and name.startswith(path)) for path in protected()):
        return f"{name} is protected (.github/CODEOWNERS). Only the owner changes it: say what you need and why."
    return None


def after(call):
    """Formats an edited file."""
    root, name = edited(call)
    if name.endswith(".rs"):
        measure.run(["rustfmt", "--edition", "2024", name], root)
    elif name.startswith("apps/page/") and name.endswith((".ts", ".html", ".css", ".json")):
        measure.run(["bun", "fmt", str(root / name)], root / "apps/page")


def stop(call):
    """Refuses the end while changed code in the folder of Claude has not passed the check. The second time it lets a stuck agent report."""
    root = checkout(Path(call["cwd"]).resolve())
    if root is None or call.get("stop_hook_active"):
        return None
    committed = measure.run(["git", "diff", "--name-only", "origin/master...", "--"], root).stdout
    changed = committed + measure.run(["git", "status", "--porcelain"], root).stdout
    if not any(line.strip('"').endswith(CODE) for line in changed.splitlines()) or measure.passed(root):
        return None
    done = measure.run([sys.executable, str(root / "check")], root)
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
