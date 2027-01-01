#!/usr/bin/env python3
"""Writes the list of licenses that the app shows.

It only lists what ends up in the app, and it fails if a license or the name of an
author is missing. Usage: make-licenses.py OUTPUT, from the root of the repository.
"""

import glob
import html
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
# The window and the helper for AI tools.
PROGRAMS = ["bonebox-ffi", "bonebox-mcp"]
TARGET = "aarch64-apple-darwin"
# These crates come without their license file.
OWN_FILES = {
    "https://github.com/madsmtm/objc2": HERE / "objc2.txt",
    "https://github.com/rustaudio/dasp.git": HERE / "dasp.txt",
    "https://github.com/rustaudio/sample.git": HERE / "dasp.txt",
}
# Their license files are fine, but cargo-about doesn't find the authors in them.
READ_DIRECTLY = {"libm"}
# What the standard library of Rust brings along on a Mac.
IN_RUST = [
    "adler2", "cfg-if", "gimli", "hashbrown", "libc", "memchr", "miniz_oxide", "object",
    "rustc-demangle",
]


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def entry(name, version, by, license, url, text, note=""):
    return {
        "name": name, "version": version, "by": by, "license": license, "url": url,
        "note": note, "text": text.strip("\n") + "\n",
    }


def packages():
    """The crates in the app, by name and version. Macros only run while it's built."""
    lines = run(
        "cargo", "tree", "--locked", *(f"--package={name}" for name in PROGRAMS),
        "--edges", "normal,no-proc-macro",
        "--target", TARGET, "--prefix", "none", "--format", "{p}")
    found = {tuple(line.split()[:2]) for line in lines.splitlines() if line}
    in_app = {(name, version.removeprefix("v")) for name, version in found}
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))
    return {
        key: package for package in metadata["packages"]
        if (key := (package["name"], package["version"])) in in_app
        and package["source"] is not None
    }


def crates(packages):
    texts = {}
    for name in PROGRAMS:
        folder = name.removeprefix("bonebox-")
        about = json.loads(run(
            "cargo", "about", "generate", "--fail", "--offline", "--locked", "--format", "json",
            "--manifest-path", f"crates/{folder}/Cargo.toml"))
        for license in about["licenses"]:
            for used in license["used_by"]:
                key = (used["crate"]["name"], used["crate"]["version"])
                found = texts.setdefault(key, [])
                if (license["id"], license["text"]) not in found:
                    found.append((license["id"], license["text"]))
    entries = []
    for key, package in sorted(packages.items()):
        licenses = texts.pop(key, None) or sys.exit(f"{key[0]} has no license")
        own = OWN_FILES.get(package["repository"])
        if key[0] in READ_DIRECTLY:
            own = Path(package["manifest_path"]).parent / "LICENSE.txt"
        text = own.read_text() if own else "\n\n".join(text for _, text in licenses)
        authors = ", ".join(author.split(" <")[0] for author in package["authors"])
        names = " and ".join(sorted({name for name, _ in licenses}))
        entries.append(entry(*key, authors, names, package["repository"], text))
    return entries


def lame(packages):
    """The crate only names its own license, but most of it is LAME."""
    crate = next(p for (name, _), p in packages.items() if name == "mp3lame-sys")
    folder = Path(crate["manifest_path"]).parent / "lame"
    sources = [Path(file).read_text(errors="replace")
               for file in glob.glob(str(folder / "libmp3lame" / "*.[ch]"))]
    pattern = r"^[\s*]*(Copyright \([cC]\) \d.*?)[\s*/]*$"
    lines = {line for source in sources for line in re.findall(pattern, source, re.M)}
    if len(lines) < 10:
        sys.exit("The authors of LAME are missing")
    version = re.search(r"LAME_MAJOR_VERSION\s+(\d+).*?LAME_MINOR_VERSION\s+(\d+)",
                        (folder / "libmp3lame" / "version.h").read_text(), re.S)
    text = "\n".join(sorted(lines)) + "\n\n" + (folder / "COPYING").read_text()
    return entry(
        "LAME", ".".join(version.groups()), "The LAME project", "LGPL-2.0-or-later",
        "https://lame.sourceforge.io", text,
        "bonebox uses LAME to write MP3 files. Its source code is attached to every release "
        "of bonebox.")


def rust():
    page = (Path(run("rustc", "--print", "sysroot").strip())
            / "share/doc/rust/COPYRIGHT-library.html").read_text()

    def plain(part):
        return re.sub(r"\n\s*\n+", "\n\n", html.unescape(re.sub(r"<[^>]+>", "", part))).strip()

    start = page.index('<h2 id="short-version">')
    end = page.index('<h2 id="out-of-tree-dependencies">')
    parts = [plain(page[start:end])]
    sections = re.split(r"(?=<h3>📦 )", page[end:])
    for name in IN_RUST:
        own = [s for s in sections if re.match(rf"<h3>📦 {re.escape(name)}-\d", s)]
        if not own:
            sys.exit(f"The license of {name} in the standard library is missing")
        files = re.findall(r"<code>([^<]*)</code></summary>\s*<pre>(.*?)</pre>", own[-1], re.S)
        # Each of them may be used under the MIT license or another one.
        chosen = [text for file, text in files if "MIT" in file] or [text for _, text in files]
        if not chosen:
            sys.exit(f"The license text of {name} is missing")
        title = re.search(r"📦 ([^<]+)", own[-1]).group(1)
        parts.append(title + "\n\n" + "\n\n".join(html.unescape(text).strip() for text in chosen))
    mit = (Path(run("rustc", "--print", "sysroot").strip())
           / "share/doc/rust/licenses/MIT.txt").read_text()
    # Only a template comes along. The page above names the owner.
    owner = "The Rust Project Developers"
    mit, count = re.subn(r"<year> <copyright holders>", owner, mit)
    if count != 1 or owner not in parts[0]:
        sys.exit("The license of Rust looks different now")
    parts.insert(1, mit)
    version = run("rustc", "--version").split()[1]
    return entry(
        "Rust standard library", version, owner, "MIT",
        "https://www.rust-lang.org", "\n\n\n".join(parts))


def main():
    found = packages()
    version = run(
        "plutil", "-extract", "CFBundleShortVersionString", "raw", "app/bundle/Info.plist").strip()
    ours = Path("COPYING.LESSER").read_text() + "\n\n" + Path("COPYING").read_text()
    entries = [
        entry("bonebox", version, "Karolin Kostial and contributors", "LGPL-3.0-or-later",
              "https://github.com/The127/bonebox", ours,
              "You may use, change and share bonebox. Your songs and everything you export "
              "belong to you."),
        lame(found),
        entry("Big Rusty Drums", "", "Karoryfer Samples", "CC0-1.0",
              "https://github.com/sfzinstruments/karoryfer.big-rusty-drums",
              (HERE / "cc0.txt").read_text(), "The drum kits Rusty and Ritual are made of it."),
        entry("Obsidian capture", "", "Steven Atkinson", "MIT",
              "https://github.com/sdatkinson/NeuralAmpModelerPlugin",
              Path("crates/engine/captures/LICENSE").read_text(),
              "It's the sound of the Boneshaker."),
        rust(),
        *crates(found),
    ]
    for one in entries:
        # Such a text was made up, because the real one is missing.
        if re.search(r"<copyright holders>|<year> <", one["text"]) and "GNU" not in one["text"]:
            sys.exit(f"The license of {one['name']} doesn't name its authors")
        if len(one["text"]) < 400:
            sys.exit(f"The license text of {one['name']} is too short")
    Path(sys.argv[1]).write_text(json.dumps(entries, ensure_ascii=False, indent=1) + "\n")
    print(f"{len(entries)} licenses")


main()
