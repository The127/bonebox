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


THEMES = ("dark", "light")


def check_contrast():
    """People read this from a metre away, so text needs the contrast that WCAG asks for."""
    def brightness(hex):
        parts = (int(hex[i:i + 2], 16) / 255 for i in (1, 3, 5))
        red, green, blue = (p / 12.92 if p <= 0.04045 else ((p + 0.055) / 1.055) ** 2.4
                            for p in parts)
        return 0.2126 * red + 0.7152 * green + 0.0722 * blue

    colors, instruments = tokens["colors"], tokens["instruments"]
    everything = {**colors, **instruments}
    pairs = [(text, on, 4.5) for text in ("ink", "soft") for on in ("ground", "panel", "raised")]
    pairs += [(text, on, 4.5) for text in ("bone", "record", "warning", "good")
              for on in ("ground", "panel")]
    pairs += [("onBright", on, 4.5) for on in ("bone", "record", *instruments)]
    pairs += [(name, "ground", 4.5) for name in instruments]
    for theme in THEMES:
        for text, on, least in pairs:
            light, dark = sorted((brightness(everything[n][theme]) for n in (text, on)),
                                 reverse=True)
            contrast = (light + 0.05) / (dark + 0.05)
            if contrast < least:
                sys.exit(f"{text} on {on} is hard to read in the {theme} theme: "
                         f"{contrast:.1f}, and it needs {least}")


def both(color):
    return f"Color(dark: 0x{color['dark'][1:]}, light: 0x{color['light'][1:]})"


def swift_color(hex):
    red, green, blue = (int(hex[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return f"Color(red: {red:.4f}, green: {green:.4f}, blue: {blue:.4f})"


def swift():
    lines = ["// " + NOTE, "", "import SwiftUI", "", "/// The colours and sizes of the app.",
             "package enum Look {"]
    for name, color in tokens["colors"].items():
        lines += [f"    /// {color['for']}.",
                  f"    package static let {name} = {both(color)}"]
    lines += ["", "    /// Each instrument has a colour, which is only for its music."]
    for name, color in tokens["instruments"].items():
        lines.append(f"    package static let {name} = {both(color)}")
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
    def block(selector, values):
        lines = [f"  --{kebab(name)}: {value};" for name, value in values.items()]
        return [f"{selector} {{", *lines, "}", ""]

    def colors(theme):
        both = {**tokens["colors"], **tokens["instruments"]}
        return {name: color[theme] for name, color in both.items()}

    sizes = {f"radius-{name}": f"{r['size']}px" for name, r in tokens["radii"].items()}
    return "\n".join([f"/* {NOTE} */", "", *block(":root", sizes),
                      *block('[data-md-color-scheme="default"]', colors("light")),
                      *block('[data-md-color-scheme="slate"]', colors("dark"))])


def tables():
    def swatch(hex):
        return f'<span class="swatch" style="background: {hex}"></span> `{hex}`'

    rows = ["| Colour | Dark | Light | For |", "| --- | --- | --- | --- |"]
    rows += [f"| `{n}` | {swatch(c['dark'])} | {swatch(c['light'])} | {c['for']} |" for n, c in tokens["colors"].items()]
    rows += [f"| `{n}` | {swatch(c['dark'])} | {swatch(c['light'])} | "
             "Music of this instrument, and nothing else |"
             for n, c in tokens["instruments"].items()]
    rows += ["", "| Colour | Value | For |", "| --- | --- | --- |"]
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


check_contrast()
old = []
for path, content in [(SWIFT, swift()), (CSS, css()), (GUIDE, guide())]:
    if not path.exists() or path.read_text() != content:
        old.append(str(path.relative_to(ROOT)))
        if "--check" not in sys.argv:
            path.write_text(content)
if old and "--check" in sys.argv:
    sys.exit(f"Not up to date, run `just look`: {', '.join(old)}")
