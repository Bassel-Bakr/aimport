"""Which lines the tests reach, and which mistakes they would not notice, for `./check --change` (docs/checks.md)."""

import re
from collections import defaultdict
from pathlib import Path

from checks import change as changes
from checks import measure

LEFT_OUT = ("lab/", "apps/page/src/app/parts/", "apps/page/src/app/state/", "platform/window/")
"""Code without coverage: experiments, and what only a real window or browser shows."""


def parse(text, root):
    """Returns how often each line was reached, and the lines with a branch that was not."""
    lines, branches, name = defaultdict(dict), defaultdict(set), ""
    for line in text.splitlines():
        kind, _, rest = line.partition(":")
        if kind == "SF":
            path = (root / rest).resolve()
            name = path.relative_to(root.resolve()).as_posix() if path.is_relative_to(root.resolve()) else ""
        elif kind == "DA" and name:
            at, count = rest.split(",")[:2]
            lines[name][int(at)] = lines[name].get(int(at), 0) + int(count)
        elif kind == "BRDA" and name and rest.split(",")[3] in ("-", "0"):
            branches[name].add(int(rest.split(",")[0]))
    return lines, branches


def reached(root, environment):
    """Runs all tests, and returns what they reach of the code that is no test, or what went wrong."""
    cover = {**environment, "RUSTC_BOOTSTRAP": "1"}
    measure.run(["cargo", "llvm-cov", "clean", "--profraw-only"], root, env=cover)
    done = measure.run(["cargo", "llvm-cov", "--branch", "--no-clean", "--profile", "quick", "--workspace", "--locked", "--lcov"], root, env=cover)
    page = Path(environment["CARGO_TARGET_DIR"]) / "page-coverage"
    web = measure.run(["bun", "test", "--coverage", "--coverage-reporter=lcov", f"--coverage-dir={page}"], root / "apps/page")
    if done.returncode or web.returncode:
        raise SystemExit(f"the tests fail while they are measured:\n{(done.stderr + web.stderr)[-3000:]}")
    lines, branches = parse(done.stdout, root)
    more, more_branches = parse((page / "lcov.info").read_text("utf-8"), root / "apps/page")
    lines |= {f"apps/page/{name}": found for name, found in more.items()}
    branches |= {f"apps/page/{name}": found for name, found in more_branches.items()}
    keep = [name for name in lines if not changes.TEST_FILE.search(name) and not name.startswith(LEFT_OUT)]
    return {name: lines[name] for name in keep}, branches


def count(lines):
    """Returns how many lines of each file no test reaches."""
    return {name: sum(not times for times in found.values()) for name, found in lines.items()}


def new_lines(change):
    """Returns the numbers of the new and changed lines of each file."""
    found, name = defaultdict(set), ""
    diff = measure.run(["git", "diff", "--unified=0", "--no-color", "--no-ext-diff", "--dst-prefix=b/", change.base], change.root).stdout
    for line in diff.splitlines():
        if line.startswith("+++ "):
            name = line[6:]
        elif place := re.match(r"@@ .*\+(\d+)(?:,(\d+))? @@", line):
            first = int(place[1])
            found[name] |= set(range(first, first + int(place[2] or 1)))
    for name, kind in change.status.items():
        if kind == "A" and name not in found:
            found[name] = set(range(1, len(changes.after(change, name).splitlines()) + 1))
    return found


def unreached(change, lines, branches):
    """Returns the new lines that no test reaches, and those with a branch that none takes."""
    wrong = []
    for name, numbers in new_lines(change).items():
        wrong += [f"{name}:{at}: no test gets here" for at in sorted(numbers) if lines.get(name, {}).get(at) == 0]
        wrong += [f"{name}:{at}: no test takes one of its branches" for at in sorted(numbers & branches.get(name, set())) if name in lines and lines[name].get(at)]
    return wrong


def survivors(change, environment, allowed):
    """Returns small mistakes in the changed code that no test notices."""
    folder = Path(environment["CARGO_TARGET_DIR"]) / "mutants"
    folder.mkdir(parents=True, exist_ok=True)
    diff = folder / "change.diff"
    diff.write_text(measure.run(["git", "diff", "--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", change.base, "--", "*.rs"], change.root).stdout, "utf-8")
    files = [name for name in change.status if name.endswith(".rs") and change.status[name] != "D" and not changes.TEST_FILE.search(name)]
    if not files:
        return []
    packages = ",".join(sorted({changes.package(change.root, name) for name in files} | {"aimport-tests"}))
    temporary = {**environment, "TMP": str(folder), "TEMP": str(folder), "TMPDIR": str(folder)}
    temporary.pop("CARGO_TARGET_DIR")
    command = ["cargo", "mutants", "--in-diff", str(diff), "--test-package", packages, "--profile", "quick", "--jobs", "3", "--no-shuffle", "--output", str(folder), "--exclude", "**/tests/**", "--exclude", "**/tests.rs"]
    done = measure.run(command, change.root, env=temporary)
    if done.returncode not in (0, 2, 3):
        return [f"the mistakes cannot be tried: {(done.stdout + done.stderr)[-3000:]}"]
    missed = (folder / "mutants.out" / "missed.txt").read_text("utf-8").splitlines() if done.returncode else []
    return [f"no test notices this: {line}" for line in missed if not any(line.replace(chr(92), "/").startswith(file) and what in line for file, what in allowed)]
