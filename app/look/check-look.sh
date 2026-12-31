#!/usr/bin/env bash
# Colours, text and corners come from BoneboxLook, so that everything stays one.
set -euo pipefail
cd "$(dirname "$0")/../.."

found=$(grep -nE \
    -e 'Color\((red|white|hue)' \
    -e '\.(black|white|red|orange|yellow|green|blue|pink|purple|gray)\b' \
    -e '\.system\(size:' \
    -e 'cornerRadius: [0-9]' \
    -r app/Sources/BoneboxWindow app/Sources/Bonebox || true)
if [ -n "$found" ]; then
    echo "$found"
    echo "Use the colours, texts and sizes of BoneboxLook. See docs/content/look.md."
    exit 1
fi
