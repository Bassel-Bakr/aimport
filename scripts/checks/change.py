"""What a change does to the tests, for `./check --change` (docs/checks.md)."""

import re
from dataclasses import dataclass
from pathlib import Path

from checks import measure

EXPECTED = ("core/tests/cases/", "core/tests/recorded/", "core/tests/confirmed/", "scripts/known_differences.tsv")
"""Files that say what has to come out. New ones are fine, but a changed one needs the owner."""

CASES = "core/tests/cases/"
"""The folder with the scenarios that are tests themselves."""

TEST_FILE = re.compile(r"(^|/)tests(/|\.rs$)|\.test\.ts$")
"""The path of a file that only tests need."""

RUST = re.compile(r"((?:^[ \t]*(?:///.*|#\[.*\])\n)*?^[ \t]*#\[test\]\n(?:^[ \t]*(?:///.*|#\[.*\])\n)*)^[ \t]*fn (\w+)", re.MULTILINE)
"""A test in Rust: what stands above it, and its name."""

PAGE = re.compile(r"^test(?:\.\w+)*\((?:.*\)\()?\s*'((?:[^'\\]|\\.)*)'", re.MULTILINE)
"""The name of a test of the page."""

ASSERT = re.compile(r"\bassert\w*[!(]|\bexpect\(")
"""A claim of a test."""

ISSUE = re.compile(r"#\d+\b")
"""The number of an issue."""


@dataclass
class Test:
    """A test in a version of the code."""

    text: str
    """All of it, with what stands above it."""
    file: str
    """Where it is."""


@dataclass
class Change:
    """Everything that is different from a version of the code."""

    root: Path
    """The folder with the change."""
    base: str
    """The commit that it is compared with."""
    status: dict
    """What happened to each file: `A`, `M` or `D`."""


def read(root, base):
    """Returns the change in a folder, also what is not committed."""
    lines = measure.run(["git", "diff", "--no-renames", "--name-status", "-z", base], root).stdout.split("\0")
    status = dict(zip(lines[1::2], lines[::2]))
    new = measure.run(["git", "ls-files", "-z", "--others", "--exclude-standard"], root).stdout.split("\0")
    return Change(root, base, status | {name: "A" for name in new if name})


def before(change, name):
    """Returns the text of a file before the change, or nothing."""
    return measure.run(["git", "show", f"{change.base}:{name}"], change.root).stdout if change.status[name] != "A" else ""


def after(change, name):
    """Returns the text of a file with the change, or nothing."""
    return (change.root / name).read_text("utf-8", errors="replace") if change.status[name] != "D" else ""


def tests_in(name, text):
    """Returns the tests in a file by their names."""
    found = list((RUST if name.endswith(".rs") else PAGE).finditer(text)) if name.endswith((".rs", ".test.ts")) else []
    ends = [match.start() for match in found[1:]] + [len(text)]
    return {match[match.lastindex]: Test(text[match.start() : end], name) for match, end in zip(found, ends)}


def all_tests(change, version):
    """Returns the tests in all changed files in a version of them."""
    return {key: test for name in change.status for key, test in tests_in(name, version(change, name)).items()}


def weaker(change):
    """Returns what makes the tests weaker, which only the owner may allow."""
    old, new = all_tests(change, before), all_tests(change, after)
    found = [f"{test.file}: the test '{key}' is gone" for key, test in old.items() if key not in new]
    for key, test in new.items():
        was = old.get(key, Test("", ""))
        if "#[ignore" in test.text and "#[ignore" not in was.text:
            found.append(f"{test.file}: '{key}' is ignored")
        if len(ASSERT.findall(test.text)) < len(ASSERT.findall(was.text)):
            found.append(f"{test.file}: '{key}' claims less than before")
    return found + [f"{name}: what is expected was changed" for name, kind in change.status.items() if kind != "A" and name.startswith(EXPECTED) and not name.endswith(".rs")]


def touched(change):
    """Returns the tests that are new or different, and the cases that are."""
    old, new = all_tests(change, before), all_tests(change, after)
    tests = {key: test for key, test in new.items() if key not in old or old[key].text.strip() != test.text.strip()}
    cases = [name for name, kind in change.status.items() if kind != "D" and name.startswith(CASES) and name.endswith(".json")]
    return tests, cases


def nameless(change):
    """Returns new tests that do not say for which issue they are."""
    old, (tests, cases) = all_tests(change, before), touched(change)
    found = [f"{test.file}: '{key}' names no issue" for key, test in tests.items() if key not in old and not ISSUE.search(test.text)]
    return found + [f"{name}: names no issue" for name in cases if change.status[name] == "A" and not ISSUE.search(after(change, name))]


def package(root, name):
    """Returns the name of the crate that a file belongs to."""
    folder = next(parent for parent in (root / name).parents if (parent / "Cargo.toml").is_file())
    return re.search(r'^name = "(.+)"$', (folder / "Cargo.toml").read_text("utf-8"), re.MULTILINE)[1]


def ran(root, environment, tests, cases):
    """Runs some tests, and returns whether each one passed. It is nothing for a test that did not run, and an error if they do not compile."""
    rust = {key: test for key, test in tests.items() if test.file.endswith(".rs")}
    page = {key: test for key, test in tests.items() if not test.file.endswith(".rs")}
    passed = dict.fromkeys([*tests, *cases])
    command = ["cargo", "test", "--profile", "quick", "--locked", "--no-fail-fast"]
    if rust:
        packages = [part for name in sorted({package(root, test.file) for test in rust.values()}) for part in ("-p", name)]
        built = measure.run([*command, *packages, "--no-run"], root, env=environment)
        if built.returncode:
            return f"the tests do not compile:\n{built.stderr[-3000:]}"
        text = measure.run([*command, *packages, "--", *rust], root, env=environment).stdout
        for name, result in re.findall(r"^test (?:.*::)?(\w+)(?: - should panic)? \.\.\. (ok|FAILED)", text, re.MULTILINE):
            if name in rust:
                passed[name] = result == "ok" and passed[name] is not False
    for name in cases:
        only = {**environment, "AIMPORT_ONLY": name.removeprefix(CASES).removesuffix(".json")}
        passed[name] = measure.run([*command, "-p", "aimport-tests", "--test", "cases"], root, env=only).returncode == 0
    if page and (typed := measure.run(["bun", "check"], root / "apps/page")).returncode:
        return f"the tests of the page do not compile:\n{(typed.stdout + typed.stderr)[-3000:]}"
    for name, test in page.items():
        pattern = re.escape(re.sub(r"%\w|\$\w+", "", name)[:40].strip())
        done = measure.run(["bun", "test", test.file.removeprefix("apps/page/"), "-t", pattern], root / "apps/page")
        passed[name] = done.returncode == 0
    return passed


def proves(change, old, environment):
    """Returns why the tests do not prove a fix. All have to compile in the version before it, which is in the folder `old`. Each new one
    has to fail there, or one of the changed ones if none is new."""
    tests, cases = touched(change)
    if not tests and not cases:
        return ["a fix needs a test, or a new row in one"]
    for name in filter(TEST_FILE.search, change.status):
        place = old / name
        if change.status[name] == "D":
            place.unlink(missing_ok=True)
        else:
            place.parent.mkdir(parents=True, exist_ok=True)
            place.write_bytes((change.root / name).read_bytes())
    passed = ran(old, environment, tests, cases)
    if isinstance(passed, str):
        return [f"without the fix, {passed}"]
    known = all_tests(change, before)
    if new := [name for name in passed if name not in known and change.status.get(name) != "M"]:
        return [f"{name}: does not fail without the fix" for name in new if passed[name] is not False]
    return [] if False in passed.values() else ["no changed test fails without the fix: " + ", ".join(passed)]


def unsteady(change, environment, times):
    """Returns the new and changed tests that do not pass each time."""
    tests, cases = touched(change)
    for turn in range(times if tests or cases else 0):
        passed = ran(change.root, environment, tests, cases)
        if isinstance(passed, str):
            return [passed]
        if wrong := [name for name, result in passed.items() if not result]:
            return [f"{name}: failed or did not run in turn {turn + 1} of {times}" for name in wrong]
    return []
