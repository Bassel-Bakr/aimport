"""Builds the app that runs in a browser (docs/web.md).

Usage: python scripts/web.py [--serve PORT]
"""

import argparse
import os
import shutil
import subprocess
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from package import LUCIDE, PAGE, PAGE_PARTS, ROOT, crates, join, names_user, private_folders

TARGET = ROOT / "target" / "web"
"""The folder for the build of the converter."""

KIND = "wasm32-unknown-unknown"
"""What Rust calls WebAssembly in a browser."""

SITE = ROOT / "dist" / "web"
"""The folder for the finished page."""


def run(*command, folder=ROOT, **options):
    """Runs a command, and stops if it fails."""
    program = shutil.which(command[0])
    if program is None:
        sys.exit(f"{command[0]} is missing")
    done = subprocess.run([program, *command[1:]], cwd=folder, **options)
    if done.returncode:
        sys.exit(f"{' '.join(command)} failed")


def build_converter():
    """Builds the converter without private paths, and returns it."""
    flags = [f"--remap-path-prefix={folder}={name}" for folder, name in private_folders().items()]
    environment = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    place = ["--target", KIND, "--target-dir", str(TARGET)]
    run("cargo", "build", "-q", "--profile", "web", "-p", "aimport-web", *place, env=environment)
    return (TARGET / KIND / "web" / "aimport_web.wasm").read_bytes()


def build_page():
    """Builds the page, and returns its folder and the licenses of its scripts."""
    run("bun", "install", "--frozen-lockfile", "--silent", folder=PAGE)
    made = TARGET / "page"
    options = ["--configuration", "web", "--output-path", str(made)]
    run("bun", "run", "build", *options, folder=PAGE, stdout=subprocess.DEVNULL)
    return made / "browser", (made / "3rdpartylicenses.txt").read_text("utf-8")


def licenses(scripts):
    """Returns the text with the licenses of everything by others that is in the page."""
    texts = {LUCIDE: ["Lucide"], scripts: ["The scripts of the page"]}
    for name, path in PAGE_PARTS.items():
        texts.setdefault(path.read_text("utf-8"), []).append(name)
    return join(texts, crates("aimport-web"))


def check(folder):
    """Stops if a file has the name of the user."""
    for path in folder.rglob("*"):
        if path.is_file() and names_user(path.read_bytes()):
            sys.exit(f"{path} has the name of the user")


def serve(port):
    """Shows the page to this computer until somebody stops it."""
    handler = partial(SimpleHTTPRequestHandler, directory=SITE)
    print(f"http://127.0.0.1:{port}/", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()


def main():
    """Builds the page, and shows it if somebody wants that."""
    parser = argparse.ArgumentParser(description="Builds the app that runs in a browser.")
    parser.add_argument("--serve", type=int, metavar="PORT", help="show it at this port afterwards")
    port = parser.parse_args().serve
    converter = build_converter()
    page, scripts = build_page()
    shutil.rmtree(SITE, ignore_errors=True)
    shutil.copytree(page, SITE)
    (SITE / "aimport.wasm").write_bytes(converter)
    (SITE / "LICENSES.txt").write_text(licenses(scripts), "utf-8")
    check(SITE)
    size = sum(path.stat().st_size for path in SITE.rglob("*") if path.is_file())
    print(f"{SITE}: {size / 1e6:.1f} MB", flush=True)
    if port:
        serve(port)


if __name__ == "__main__":
    main()
