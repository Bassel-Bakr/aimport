"""Compares the browser version with the program, for `./check --change`: both answer the same about all of our own cases (docs/checks.md)."""

import shutil
from pathlib import Path

from checks import measure

KIND = "wasm32-unknown-unknown"
"""What Rust calls WebAssembly in a browser."""


def numbers(root):
    """Returns all numbers of the program as one object, as the browser version gets them."""
    folder = root / "constants"
    files = {file.relative_to(folder).with_suffix("").as_posix(): file for file in sorted(folder.rglob("*.json"))}
    return "{%s}" % ",".join(f'"{name}":{file.read_text("utf-8")}' for name, file in files.items())


def differences(root, tools, environment):
    """Returns the cases about which both do not say the same."""
    target = Path(environment["CARGO_TARGET_DIR"])
    saved, constants = target / "browser", target / "constants.json"
    shutil.rmtree(saved, ignore_errors=True)
    constants.write_text(numbers(root), "utf-8")
    save = {**environment, "AIMPORT_SAVE": str(saved)}
    test = ["cargo", "test", "--profile", "quick", "--locked", "-q"]
    steps = [
        ["cargo", "build", "--profile", "quick", "--locked", "-q", "-p", "aimport-web", "--features", "compiled-rules", "--target", KIND],
        [*test, "-p", "aimport-tests", "--test", "cases"],
        [*test, "-p", "aimport-web", "--", "saved_cases_are_answered"],
        ["bun", str(tools / "scripts/checks/wasm.ts"), str(target / KIND / "quick" / "aimport_web.wasm"), str(constants), str(saved)],
    ]
    for step in steps:
        done = measure.run(step, root, env=save)
        if done.returncode:
            return [f"{' '.join(step[:3])}: {(done.stdout + done.stderr)[-3000:]}"]
    return []
