"""The rules for `./check` that only need the text of the files: exceptions of lints, and the border to the lab."""

import csv
import re
from pathlib import Path

SILENCED = re.compile(r"#!?\[(?:cfg_attr\([^\]]*)?(?:allow|expect)\(|(?:oxlint|eslint)-disable|@ts-(?:ignore|expect-error|nocheck)")
"""What turns a lint off."""

LAB = re.compile(r"""(?:path\s*=\s*|from\s+|import\s*\(?|include\w*!\()["'](?:[^"']*/)?lab/""")
"""What uses a file of the lab."""


def exceptions():
    """Returns what the owner allows: each file, and what may be in it."""
    with (Path(__file__).parent / "exceptions.tsv").open(encoding="utf-8", newline="") as file:
        return [(line["file"], line["what"]) for line in csv.DictReader(file, delimiter="\t")]


def silenced(files):
    """Returns each place that turns off a lint and is not in the list of exceptions."""
    allowed = exceptions()
    places = ((name, at, line) for name, lines in files.items() for at, line in enumerate(lines, 1) if SILENCED.search(line))
    return [f"{name}:{at}: {line.strip()}" for name, at, line in places if not any(name == file and what in line for file, what in allowed)]


def lab(root, files):
    """Returns each place outside of the lab that uses it."""
    manifests = [root / "Cargo.toml", *(path for top in ("core", "apps", "platform") for path in (root / top).glob("**/Cargo.toml") if "node_modules" not in path.parts)]
    texts = {**files, **{path.relative_to(root).as_posix(): path.read_text("utf-8").splitlines() for path in manifests}}
    places = ((name, at, line) for name, lines in texts.items() if not name.startswith("lab/") for at, line in enumerate(lines, 1))
    return [f"{name}:{at}: {line.strip()}" for name, at, line in places if LAB.search(line)]
