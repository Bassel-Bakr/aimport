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

from package import ROOT, build_page, constants, has_rules, licenses, names_user, private_folders

TARGET = ROOT / "target" / "web"
"""The folder for the build of the converter."""

KIND = "wasm32-unknown-unknown"
"""What Rust calls WebAssembly in a browser."""

SITE = ROOT / "dist" / "web"
"""The folder for the finished page."""

PAGES = ["about", "features", "game-settings", "changelog", "credits"]
"""The addresses at which the page opens one of its pages about AimPort. GitHub Pages needs a file for each."""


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
    run("cargo", "build", "-q", "--profile", "web", "-p", "aimport-web", "--features", "compiled-rules", *place, env=environment)
    return (TARGET / KIND / "web" / "aimport_web.wasm").read_bytes()


def check(folder):
    """Stops if a file has the name of the user."""
    for path in folder.rglob("*"):
        if path.is_file() and names_user(path.read_bytes()):
            sys.exit(f"{path} has the name of the user")


class Handler(SimpleHTTPRequestHandler):
    """Finds a page without the end of its name, like GitHub Pages."""

    def translate_path(self, path):
        """Returns the file for a path."""
        found = Path(super().translate_path(path))
        page = found.with_name(found.name + ".html")
        return str(page if not found.exists() and page.is_file() else found)


def serve(port):
    """Shows the page to this computer until somebody stops it."""
    handler = partial(Handler, directory=SITE)
    print(f"http://127.0.0.1:{port}/", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()


def main():
    """Builds the page, and shows it if somebody wants that."""
    parser = argparse.ArgumentParser(description="Builds the app that runs in a browser.")
    parser.add_argument("--serve", type=int, metavar="PORT", help="show it at this port afterwards")
    port = parser.parse_args().serve
    converter = build_converter()
    if not has_rules(converter):
        sys.exit("the converter has no compiled rules")
    made = TARGET / "page"
    scripts = build_page(made, "--configuration", "web")
    shutil.rmtree(SITE, ignore_errors=True)
    shutil.copytree(made / "browser", SITE)
    for name in PAGES:
        shutil.copy(SITE / "index.html", SITE / f"{name}.html")
    (SITE / "aimport.wasm").write_bytes(converter)
    (SITE / "constants.json").write_text(constants(), "utf-8")
    (SITE / "LICENSES.txt").write_text(licenses(scripts, "aimport-web"), "utf-8")
    check(SITE)
    size = sum(path.stat().st_size for path in SITE.rglob("*") if path.is_file())
    print(f"{SITE}: {size / 1e6:.1f} MB", flush=True)
    if port:
        serve(port)


if __name__ == "__main__":
    main()
