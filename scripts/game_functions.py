"""Finds the game functions that AimPort follows, and tells which of them an update of a game has changed.

    python scripts/game_functions.py check decompiled/kovaaks-272222f0
    python scripts/game_functions.py find decompiled/kovaaks-<new build>

The table is in docs/game-functions.md. Both commands need a decompiled build, which is never part of this repository.
"""

import hashlib
import re
import sys
from pathlib import Path

TABLE = Path(__file__).parent.parent / "docs" / "game-functions.md"
"""Where the functions are listed."""

ROW = re.compile(r"^\| `([0-9a-f]{9})` \| `([0-9a-f]{12})` \| ([^|]+) \|", re.M)
"""A row of the table: the address, the fingerprint and the name."""

START = re.compile(r"^// ([0-9a-f]{9}) \S+$", re.M)
"""The line before each function in a decompiled file."""

PLACES = re.compile(r"\b(_?[A-Za-z]*_?(?:FUN|DAT|LAB|PTR|UNK|code|switchD|caseD|joined)_[0-9A-Za-z_]+|[a-z]*(?:Var|Stack|local|extraout)_?[0-9A-Za-z_]*|uRam[0-9a-f]+|fRam[0-9a-f]+)\b")
"""Names with an address or a number of their own, which are others in each build."""


def functions(folder):
    """Yields the address and the code of each function in a decompiled build."""
    for path in sorted(Path(folder).glob("*.c")):
        text = path.read_text(encoding="utf-8", errors="replace")
        starts = list(START.finditer(text))
        ends = [start.start() for start in starts[1:]] + [len(text)]
        for start, end in zip(starts, ends):
            yield start[1], text[start.end() : end]


def fingerprint(code):
    """Returns a short number for what a function does, whatever its address is."""
    plain = re.sub(r"\s+", " ", PLACES.sub("@", code)).strip()
    return hashlib.sha1(plain.encode()).hexdigest()[:12]


def main():
    """Checks the table against a build, or looks for its functions in another one."""
    if len(sys.argv) < 3 or sys.argv[1] not in ("check", "find", "print"):
        sys.exit(__doc__)
    command, folder, wanted = sys.argv[1], sys.argv[2], sys.argv[3:]
    if command == "print":
        for address, code in functions(folder):
            if address in wanted:
                print(address, fingerprint(code))
        return
    rows = ROW.findall(TABLE.read_text(encoding="utf-8"))
    found = {}
    codes = {}
    for address, code in functions(folder):
        mark = fingerprint(code)
        codes[address] = mark
        found.setdefault(mark, []).append(address)
    changed = 0
    for address, mark, name in rows:
        if command == "check":
            is_same = codes.get(address) == mark
            places = [address] if is_same else []
        else:
            places = found.get(mark, [])
        changed += not places
        print(f"{'same   ' if places else 'CHANGED'} {address} {name.strip()} {' '.join(places[:3])}")
    print(f"{len(rows) - changed} of {len(rows)} functions are the same")


if __name__ == "__main__":
    main()
