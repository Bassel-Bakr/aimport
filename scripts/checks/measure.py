"""Measures the code for `./check`: what both linters find, long files, duplicates and unused dependencies.

Each finding has a name that stays the same when lines move, and a list of sizes, so that two versions can be compared.
"""

import hashlib
import json
import re
import shutil
import subprocess
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

LINES, FILE_LINES, PARAMETERS, COMPLEXITY = 40, 300, 4, 10
"""The limits of a function and a file. `clippy.toml` has the same ones."""

BLOCK = 10
"""How many equal lines of code are a duplicate."""

LIMITS = {"clippy::too_many_lines": "lines", "clippy::too_many_arguments": "parameters", "clippy::cognitive_complexity": "complexity"}
"""The lints of Rust that measure a function."""

PAGE_LIMITS = {"max-lines-per-function": ("lines", LINES), "max-params": ("parameters", PARAMETERS), "complexity": ("complexity", COMPLEXITY)}
"""The same for the page."""

SIZE = re.compile(r"\((\d+)(?:/\d+)?\)|complexity of (\d+)")
"""The size in a message of a linter."""

NAME = re.compile(r"\bfn (\w+)|(?:[Ff]unction|[Mm]ethod) '(.+?)'")
"""The name of a function in the code or in a message."""

UNUSED = re.compile(r"unused dependency `(.+?)`\s+--> (.+?):\d+")
"""What Cargo says about a dependency that nobody uses."""


def run(command, root, **options):
    """Runs a program and returns what it did, without stopping if it fails."""
    program = shutil.which(command[0]) or command[0]
    return subprocess.run([program, *command[1:]], cwd=root, capture_output=True, encoding="utf-8", errors="replace", **options)


def sources(root):
    """Returns the lines of each file of code in git, also of new ones."""
    listed = run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.rs", "*.ts"], root).stdout
    names = sorted({name for name in listed.split("\0") if name and (root / name).is_file()})
    return {name: (root / name).read_text("utf-8").splitlines() for name in names}


def clippy(root, environment):
    """Returns the findings in Rust, and the errors that stop the build."""
    command = ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--message-format=json", "--"]
    done = run([*command, *(f"-W{lint}" for lint in LIMITS)], root, env=environment)
    found, seen = defaultdict(list), set()
    for line in done.stdout.splitlines():
        message = json.loads(line).get("message") if line.startswith("{") else None
        if not isinstance(message, dict) or not message.get("code") or not message["spans"]:
            continue
        span, code = message["spans"][0], message["code"]["code"]
        path = span["file_name"].replace("\\", "/")
        place = (path, span["line_start"], span["column_start"], code)
        if place in seen or not (root / path).is_file():
            continue
        seen.add(place)
        size, name = SIZE.search(message["message"]), NAME.search(" ".join(part["text"] for part in span["text"]))
        found[f"{LIMITS.get(code, code)} | {path} | {name[1] if name else '-'}"].append(int(size[1]) if size and code in LIMITS else 1)
    for name, path in UNUSED.findall(done.stderr):
        found[f"unused dependency | {path.replace(chr(92), '/')} | {name}"] = [1]
    return found, "" if done.returncode == 0 else done.stderr[-3000:] or "clippy failed"


def prepare(root):
    """Installs what the page needs and writes its help, because a new checkout has neither."""
    for command in (["bun", "install", "--frozen-lockfile", "--silent"], ["bun", "run", "help"]):
        run(command, root / "apps/page")


def page(root):
    """Returns the findings of the page, and what stops its linter."""
    folder = root / "apps/page"
    rules = [part for rule, (_, limit) in PAGE_LIMITS.items() for part in ("--rule", f"{rule}: [error, {limit}]")]
    done, found = run(["bun", "lint", "--format", "json", *rules], folder), defaultdict(list)
    try:
        files = json.loads(done.stdout)
    except ValueError:
        return found, done.stderr[-3000:] or "the linter of the page failed"
    for file in files:
        path = Path(file["filePath"]).relative_to(folder.resolve()).as_posix()
        for message in file["messages"]:
            kind = PAGE_LIMITS.get(message["ruleId"], (message["ruleId"],))[0]
            size, name = SIZE.search(message["message"]), NAME.search(message["message"])
            found[f"{kind} | apps/page/{path} | {name[2] if name else '-'}"].append(int(size[1] or size[2]) if size else 1)
    return found, ""


def duplicates(files):
    """Returns the places of all lines of code in blocks that are there more than once."""
    blocks = defaultdict(list)
    for name, lines in files.items():
        code = [(at, line.strip()) for at, line in enumerate(lines, 1) if line.strip() and not line.strip().startswith(("//", "/*", "*"))]
        for start in range(len(code) - BLOCK + 1):
            part = code[start : start + BLOCK]
            if sum(len(line) > 8 for _, line in part) >= 6 and not all(line.startswith(("use ", "pub use ", "import ")) for _, line in part):
                blocks["\n".join(line for _, line in part)].append([(name, at) for at, _ in part])
    return {place for copies in blocks.values() if len(copies) > 1 for copy in copies for place in copy}


def measure(root, environment):
    """Returns all findings of a version of the code, and the errors that stop a check."""
    files = sources(root)
    with ThreadPoolExecutor() as pool:
        rust, web = pool.submit(clippy, root, environment), pool.submit(page, root)
    found = {**rust.result()[0], **web.result()[0]}
    found |= {f"file lines | {name} | -": [len(lines)] for name, lines in files.items() if len(lines) > FILE_LINES}
    found["duplicate lines | everywhere | -"] = [len(duplicates(files))]
    return found, [error for error in (rust.result()[1], web.result()[1]) if error]


def worse(base, now):
    """Returns the findings that are new or larger than before, each with its size before and now."""
    lines = []
    for name, sizes in sorted(now.items()):
        before = sorted(base.get(name, []), reverse=True)
        before += [0] * (len(sizes) - len(before))
        lines += [f"{name}: {old or 'new'} -> {new}" for old, new in zip(before, sorted(sizes, reverse=True)) if new > old]
    return lines


def results(root):
    """Returns the folder for results, which all worktrees share."""
    common = run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], root).stdout.strip()
    return Path(common).parent / "target" / "check-results"


def state(root):
    """Returns a number that changes with the last commit and with everything that is not committed."""
    whole = hashlib.sha256()
    for command in (["rev-parse", "HEAD"], ["diff", "HEAD"], ["ls-files", "--others", "--exclude-standard"]):
        text = run(["git", *command], root).stdout
        whole.update(text.encode())
    for name in text.splitlines():
        whole.update((root / name).read_bytes())
    return whole.hexdigest()


def passed(root):
    """Tells whether exactly this state has passed the whole check."""
    return (results(root) / f"passed-{state(root)}").is_file()
