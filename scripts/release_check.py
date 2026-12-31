"""Checks the conversions of all installed scenarios before a release (docs/app.md, "Handing it to others").

Usage: python scripts/release_check.py
"""

import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
"""The folder of the repository."""

RESULT = ROOT / "target" / "release_check.json"
"""What the last check has found, and in which code."""

KNOWN = ROOT / "scripts" / "known_differences.tsv"
"""The differences from before there was this check. The list only gets shorter."""

CODE = ["core", "constants", "platform/archive", "Cargo.toml", "Cargo.lock"]
"""What a conversion depends on."""

TESTS = "core/tests/"
"""The folder of the tests, which do not change a conversion."""

CHECK = ("core/tests/corpus.rs", "core/tests/common/", "core/tests/feel/", "core/tests/replay/")
"""The parts of the check itself, which count as code."""

FINDING = re.compile(r"^[A-Z]:[\\/].*[\\/]([^\\/]+\.scen?): (.+)$", re.MULTILINE)
"""A line about a scenario that differs: its file, and what differs."""

COUNT = re.compile(r"^(\d+) \.(scen?) files, (\d+) failed$", re.MULTILINE)
"""The line about all scenarios of a game: how many there are, their extension, and how many of them differ."""


def git(*command):
    """Runs git in the repository and returns what it prints."""
    return subprocess.run(["git", *command], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def content(name):
    """Returns the content of a file without its line endings and without the version of the program."""
    text = (ROOT / name).read_bytes().replace(b"\r\n", b"\n")
    if not name.startswith("Cargo."):
        return text
    version = re.search(rb'(?m)^version = "(.+)"$', (ROOT / "Cargo.toml").read_bytes().replace(b"\r\n", b"\n"))[1]
    return text.replace(b'version = "%s"' % version, b"version")


def fingerprint():
    """Returns a number that changes with everything that a conversion depends on, also with what is not committed."""
    names = git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *CODE).split("\0")
    names = {name for name in names if name and (name.startswith(CHECK) or not name.startswith(TESTS))}
    whole = hashlib.sha256()
    for name in sorted(name for name in names if (ROOT / name).is_file()):
        whole.update(f"{name}\0{hashlib.sha256(content(name)).hexdigest()}\n".encode())
    return whole.hexdigest()


def read(text):
    """Returns the differences in what the check has printed, or stops if it has not seen both games to the end."""
    counts = {extension: (int(all_files), int(failed)) for all_files, extension, failed in COUNT.findall(text)}
    if set(counts) != {"sce", "scen"} or not all(all_files for all_files, _ in counts.values()):
        sys.exit("the check has not seen the scenarios of both games")
    findings = FINDING.findall(text)
    if len(findings) != sum(failed for _, failed in counts.values()):
        sys.exit("the check has found something that this script cannot read")
    return sorted({(name.strip(), re.sub(r"-?\d+(\.\d+)?", "#", reason).strip()) for name, reason in findings})


def known():
    """Returns the differences in the list."""
    lines = KNOWN.read_text("utf-8").splitlines()[1:]
    return {tuple(line.split("\t")) for line in lines}


def compare(findings):
    """Stops if a difference is new, or if one in the list is right now."""
    found, listed = {tuple(finding) for finding in findings}, known()
    new, done = sorted(found - listed), sorted(listed - found)
    if new:
        lines = "\n".join(f"  {name}: {reason}" for name, reason in new)
        sys.exit(f"BLOCKED: {len(new)} new differences that no report mentions:\n{lines}\nFIX: correct the conversion or its report. Never add a line to {KNOWN.name}.")
    if done:
        lines = "\n".join(f"  {name}: {reason}" for name, reason in done)
        sys.exit(f"BLOCKED: {len(done)} differences are right now:\n{lines}\nFIX: take them out of {KNOWN.name}. The check does not have to run again for that.")


def require():
    """Stops unless the check has seen exactly this code and has found nothing new."""
    if not RESULT.is_file():
        sys.exit("BLOCKED: nobody has checked all scenarios.\nFIX: run python scripts/release_check.py, which takes about half an hour")
    result = json.loads(RESULT.read_text("utf-8"))
    if result["code"] != fingerprint():
        sys.exit("BLOCKED: the code has changed since all scenarios were checked.\nFIX: run python scripts/release_check.py, which takes about half an hour")
    compare(result["findings"])


def main():
    """Runs the check over all scenarios and writes down what it has found."""
    code = fingerprint()
    RESULT.unlink(missing_ok=True)
    environment = {name: value for name, value in os.environ.items() if not name.startswith("AIMPORT_")}
    command = ["cargo", "test", "--profile", "quick", "-p", "aimport-tests", "--test", "corpus", "--", "--include-ignored", "--exact", "corpora_convert"]
    print("This converts all installed scenarios and takes about half an hour.", flush=True)
    done = subprocess.run(command, cwd=ROOT, env=environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
    findings = read(done.stdout)
    if code != fingerprint():
        sys.exit("the code has changed while the check was running, so it does not count")
    RESULT.write_text(json.dumps({"code": code, "findings": findings}, indent=1), "utf-8")
    compare(findings)
    print(f"All scenarios are checked: nothing new, {len(findings)} known differences.")


if __name__ == "__main__":
    main()
