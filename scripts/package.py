"""Builds the program for other people (docs/app.md, "Handing it to others").

Usage: python scripts/package.py
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import release_check

ROOT = Path(__file__).resolve().parent.parent
"""The folder of the repository."""

TARGET = ROOT / "target" / "package"
"""The folder for the build, so that it does not disturb the usual ones."""

PAGE = ROOT / "apps" / "page"
"""The folder of the page."""

PAGE_PARTS = {
    "Geist": PAGE / "node_modules/@fontsource-variable/geist/LICENSE",
    "Tailwind CSS": PAGE / "node_modules/tailwindcss/LICENSE",
}
"""The licenses of what is in the page besides its scripts."""

LICENSES = ROOT / "scripts" / "licenses"
"""The folder with the licenses that crates name, but do not have as a file."""

MISSING = {
    "webview2-com": ["webview2-com.txt"],
    "webview2-com-sys": ["webview2-com.txt", "webview2-loader.txt"],
}
"""The crates without such a file, and their licenses in that folder. The second one is that of Microsoft."""

LUCIDE = """ISC License

Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2023 as part of Feather (MIT).
All other copyright (c) for Lucide are held by Lucide Contributors.

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted,
provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
"""
"""The license of the icons, whose package has none in a file."""


def run(*command, **options):
    """Runs a command in the repository and returns what it prints."""
    done = subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8", **options)
    return done.stdout


def private_folders():
    """Returns the folders whose names must not be in the program, and what replaces them there."""
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME", home / ".cargo"))
    rust = Path(run("rustc", "--print", "sysroot").strip())
    return {home: "home", ROOT: "aimport", cargo: "cargo", rust: "rust"}


def build_page(made, *options):
    """Builds the page into the folder `made`, and returns the licenses of its scripts."""
    bun = shutil.which("bun") or sys.exit("bun is missing")
    subprocess.run([bun, "install", "--frozen-lockfile", "--silent"], cwd=PAGE, check=True)
    command = [bun, "run", "build", *options, "--output-path", str(made)]
    subprocess.run(command, cwd=PAGE, check=True, stdout=subprocess.DEVNULL)
    return (made / "3rdpartylicenses.txt").read_text("utf-8")


def constants():
    """Returns all numbers of the program as one object, with the names of their files (docs/constants.md)."""
    folder = ROOT / "constants"
    names = {file.relative_to(folder).with_suffix("").as_posix(): file for file in sorted(folder.rglob("*.json"))}
    return "{%s}" % ",".join(f'"{name}":{file.read_text("utf-8")}' for name, file in names.items())


def build(texts, numbers):
    """Builds the program with the files `texts` and `numbers` inside, without private paths, and so that it needs no runtime of Visual C++."""
    flags = [f"--remap-path-prefix={folder}={name}" for folder, name in private_folders().items()]
    flags += ["-Ctarget-feature=+crt-static"]
    files = {"AIMPORT_LICENSES": str(texts), "AIMPORT_CONSTANTS": str(numbers)}
    environment = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags), **files}
    run("cargo", "build", "-q", "--profile", "desktop", "-p", "aimport-desktop", "--features", "compiled-rules", "--target-dir", str(TARGET), env=environment)
    return (TARGET / "desktop" / "aimport-window.exe").read_bytes()


def crates(own):
    """Yields the name and the folder of each crate by others that is inside one of our own programs."""
    listed = run("cargo", "tree", "-p", own, "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    used = set(re.findall(r"^(\S+) v(\S+)", listed, re.MULTILINE))
    data = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked"))
    for package in data["packages"]:
        if package["source"] and (package["name"], package["version"]) in used:
            yield f"{package['name']} {package['version']}", Path(package["manifest_path"]).parent


def join(texts, used):
    """Joins the licenses in `texts` and those of crates. The same text is only there once."""
    for name, folder in sorted(used):
        files = [path for path in folder.iterdir() if re.match(r"(?i)(licen[sc]e|copying|unlicense)", path.name)]
        files = files or [LICENSES / file for file in MISSING.get(name.split()[0], [])]
        if not files:
            sys.exit(f"{name} has no file with its license")
        for path in files:
            texts.setdefault(path.read_text("utf-8").replace("\r\n", "\n"), []).append(name)
    line = "=" * 80
    parts = [f"{line}\n{', '.join(names)}\n{line}\n\n{text.strip()}\n" for text, names in texts.items()]
    rust = "The program also has parts of the standard library of Rust (MIT or Apache-2.0, https://www.rust-lang.org).\n"
    own = f"{line}\naimport\n{line}\n\n{(ROOT / 'LICENSE').read_text('utf-8')}"
    return "\n".join([own, rust, *parts])


def licenses(scripts, own):
    """Returns the text with the licenses of everything by others in the page and in one of our own programs."""
    texts = {LUCIDE: ["Lucide"], scripts: ["The scripts of the page"]}
    for name, path in PAGE_PARTS.items():
        texts.setdefault(path.read_text("utf-8"), []).append(name)
    return join(texts, crates(own))


def has_rules(program):
    """Tells whether a program runs compiled rules, and stops if it finds others (docs/logic.md). Only such a program has this text."""
    return b"these rules are not those that were compiled with the program" in program


def names_user(content):
    """Tells whether a file has the name of the user, which can also be a part of another word."""
    name = re.escape(Path.home().name.encode())
    return re.search(rb"(?i)(?<![a-z])" + name + rb"(?![a-z])", content) is not None


def check(program):
    """Stops if the program has the name of the user, lacks the licenses, or needs the runtime of Visual C++."""
    if names_user(program):
        sys.exit("the program has the name of the user")
    if LUCIDE.encode() not in program:
        sys.exit("the program lacks the licenses")
    if not has_rules(program):
        sys.exit("the program has no compiled rules")
    if b"vcruntime" in program.lower():
        sys.exit("the program needs the runtime of Visual C++")


def version():
    """Returns the version of the program, which is the one in `Cargo.toml`."""
    return tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["workspace"]["package"]["version"]


def main():
    """Builds, checks and writes the program."""
    release_check.require()
    texts = TARGET / "LICENSES.txt"
    texts.parent.mkdir(parents=True, exist_ok=True)
    texts.write_bytes(licenses(build_page(TARGET / "page"), "aimport-desktop").encode())
    numbers = TARGET / "constants.json"
    numbers.write_text(constants(), "utf-8")
    program = build(texts, numbers)
    check(program)
    path = ROOT / "dist" / f"AimPort-{version()}.exe"
    path.parent.mkdir(exist_ok=True)
    path.write_bytes(program)
    print(f"{path}: {path.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
