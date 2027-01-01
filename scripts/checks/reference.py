"""Finds code of the games in a change, for `./check`. The decompiled code is only on computers that have it (docs/game-functions.md)."""

import os
from concurrent.futures import ProcessPoolExecutor
from functools import partial
from pathlib import Path

RUN = 5
"""How many lines in a row are a copy."""

SHORT = 12
"""A line with fewer characters than this says nothing, such as a bracket."""


def folder(main):
    """Returns the folder with the decompiled code, if there is one with something in it: that of the variable, `/ref`, or the one in the main checkout."""
    places = [Path(os.environ.get("AIMPORT_REF", "/ref")), main / "decompiled"]
    return next((place for place in places if place.is_dir() and any(place.iterdir())), None)


def plain(line):
    """Returns a line without what an editor changes, or nothing if it is too short to count."""
    line = " ".join(line.strip().lstrip("/*#-> ").split())
    return line if len(line) >= SHORT else ""


def windows(lines):
    """Returns all runs of lines that count."""
    kept = [text for text in map(plain, lines) if text]
    return {tuple(kept[at : at + RUN]) for at in range(len(kept) - RUN + 1)}


def search(wanted, starts, path):
    """Returns the runs that a file of the games has too."""
    kept = [text for text in map(plain, path.read_text("utf-8", errors="replace").splitlines()) if text]
    found = (tuple(kept[at : at + RUN]) for at, text in enumerate(kept) if text in starts)
    return {run for run in found if run in wanted}


def copies(added, reference):
    """Returns the changed files that have code of the games. `added` has the new lines of each."""
    runs = {name: windows(lines) for name, lines in added.items()}
    wanted = set().union(*runs.values())
    if not wanted:
        return []
    files = [path for path in reference.rglob("*") if path.is_file()]
    with ProcessPoolExecutor() as pool:
        found = set().union(*pool.map(partial(search, wanted, {run[0] for run in wanted}), files, chunksize=8))
    return [f"{name}: {' / '.join(next(iter(own & found)))[:160]}" for name, own in runs.items() if own & found]
