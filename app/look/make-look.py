#!/usr/bin/env python3
"""Writes the colours and sizes of `tokens.json` for the app and the documentation.

With --check it only fails if one of the files isn't up to date.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).parents[2]
SWIFT = ROOT / "app/Sources/BoneboxLook/Tokens.swift"
CSS = ROOT / "docs/content/stylesheets/tokens.css"
GUIDE = ROOT / "docs/content/look.md"
NOTE = "`just look` writes this from `app/look/tokens.json`."

tokens = json.loads((Path(__file__).parent / "tokens.json").read_text())


def swift_color(hex):
    red, green, blue = (int(hex[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return f"Color(red: {red:.4f}, green: {green:.4f}, blue: {blue:.4f})"


def swift():
    lines = ["// " + NOTE, "", "import SwiftUI", "", "/// The colours and sizes of the app.",
             "package enum Look {"]
    for name, color in tokens["colors"].items():
        lines += [f"    /// {color['for']}.",
                  f"    package static let {name} = {swift_color(color['hex'])}"]
    lines += ["", "    /// Each instrument has a colour, which is only for its music."]
    for name, hex in tokens["instruments"].items():
        lines.append(f"    package static let {name} = {swift_color(hex)}")
    lines += ["", "    /// The materials of drawn devices, and nothing else.", "    package enum Gear {"]
    for name, hex in tokens["gear"].items():
        lines.append(f"        package static let {name} = {swift_color(hex)}")
    lines += ["    }", "", "    package enum Radius {"]
    for name, radius in tokens["radii"].items():
        lines += [f"        /// {radius['for']}.",
                  f"        package static let {name} = {radius['size']:.1f}"]
    lines += ["    }", "", "    package enum Height: Double {"]
    for name, height in tokens["heights"].items():
        lines += [f"        /// {height['for']}.", f"        case {name} = {height['size']}"]
    lines += ["    }", "", "    package enum TextSize: Double {"]
    for name, text in tokens["text"].items():
        lines += [f"        /// {text['for']}.", f"        case {name} = {text['size']}"]
    lines += ["", "        var weight: Font.Weight {", "            switch self {"]
    for name, text in tokens["text"].items():
        lines.append(f"            case .{name}: .{text['weight']}")
    lines += ["            }", "        }", "    }", "}", ""]
    return "\n".join(lines)


def kebab(name):
    return re.sub(r"([A-Z])", r"-\1", name).lower()


def css():
    values = {name: color["hex"] for name, color in tokens["colors"].items()}
    values |= tokens["instruments"]
    values |= {f"radius-{name}": f"{r['size']}px" for name, r in tokens["radii"].items()}
    lines = [f"  --{kebab(name)}: {value};" for name, value in values.items()]
    return "\n".join([f"/* {NOTE} */", "", ":root {", *lines, "}", ""])


def tables():
    def swatch(hex):
        return f'<span class="swatch" style="background: {hex}"></span> `{hex}`'

    rows = ["| Colour | Value | For |", "| --- | --- | --- |"]
    rows += [f"| `{n}` | {swatch(c['hex'])} | {c['for']} |" for n, c in tokens["colors"].items()]
    rows += [f"| `{n}` | {swatch(hex)} | Music of this instrument, and nothing else |"
             for n, hex in tokens["instruments"].items()]
    rows += [f"| `Gear.{n}` | {swatch(hex)} | Drawn devices, and nothing else |"
             for n, hex in tokens["gear"].items()]
    rows += ["", "| Text | Size | For |", "| --- | --- | --- |"]
    rows += [f"| `{n}` | {t['size']}, {t['weight']} | {t['for']} |"
             for n, t in tokens["text"].items()]
    rows += ["", "| Size | Value | For |", "| --- | --- | --- |"]
    rows += [f"| `Radius.{n}` | {r['size']} | {r['for']} |" for n, r in tokens["radii"].items()]
    rows += [f"| `Height.{n}` | {h['size']} | {h['for']} |" for n, h in tokens["heights"].items()]
    return "\n".join(rows)


def guide():
    start, end = "<!-- tokens -->", "<!-- end of tokens -->"
    before, rest = GUIDE.read_text().split(start)
    return f"{before}{start}\n\n{tables()}\n\n{end}{rest.split(end)[1]}"


old = []
for path, content in [(SWIFT, swift()), (CSS, css()), (GUIDE, guide())]:
    if not path.exists() or path.read_text() != content:
        old.append(str(path.relative_to(ROOT)))
        if "--check" not in sys.argv:
            path.write_text(content)
if old and "--check" in sys.argv:
    sys.exit(f"Not up to date, run `just look`: {', '.join(old)}")
