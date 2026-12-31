#!/usr/bin/env -S uv run --script
# /// script
# dependencies = ["numpy"]
# ///
"""Makes the files in kits/ from the Big Rusty Drums by Karoryfer Samples (CC0).

Usage: make-kit.py DOWNLOAD_FOLDER

It downloads only the hits that are missing, mixes the microphones of each hit to
one channel, cuts the silence before it and levels the drums against each other.
Needs uv and ffmpeg.
"""

import subprocess
import sys
import urllib.request
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

SOURCE = (
    "https://raw.githubusercontent.com/sfzinstruments/"
    "karoryfer.big-rusty-drums/master/Samples/"
)
RATE = 44_100
VERSIONS = (1, 2)

CLOSE = {"cl": 1.0, "oh": 0.6}
CYMBAL = {"cl": 0.6, "oh": 1.0}
# The microphone below a snare hears it upside down.
SNARE = {"top": 1.0, "btm": -0.4, "oh": 0.7}
KICK = {"kick": 1.0, "oh": 0.5}

# drum: folder, file, microphones with their level, strengths from soft to loud,
# peak of the loudest hit, longest seconds
RUSTY = {
    "kick": ("kick_24/kick", "k", KICK, (4, 8, 11, 14), 0.95, 1.2),
    "snare": ("snare_14/center", "sn_center", SNARE, (2, 5, 8, 10), 0.9, 1.2),
    "hi_hat": ("hihat_14/cl", "ht_cl", CYMBAL, (2, 4, 6), 0.35, 0.6),
    "open_hat": ("hihat_14/open", "ht_open", CYMBAL, (2, 4, 6), 0.4, 2.2),
    "high_tom": ("tom_14/center", "t14", CLOSE, (2, 4, 6), 0.8, 1.6),
    "floor_tom": ("tom_18/center", "t18", CLOSE, (3, 5, 8), 0.85, 1.8),
    "crash": ("crash_17/cr", "cr", CYMBAL, (2, 4, 5), 0.6, 3.5),
}
# Mallets, a kick that rings and a crash with rivets.
RITUAL = {
    "kick": ("kick_24_nodamp/kick", "k_nodamp", KICK, (2, 4, 6), 0.95, 2.5),
    "snare": ("snare_14/rimshot", "sn_rims", SNARE, (2, 4, 6), 0.9, 1.4),
    "hi_hat": ("hihat_14/chik", "ht_chik", CYMBAL, (1, 3, 5), 0.35, 0.6),
    "open_hat": ("hihat_14/footspl", "ht_footspl", CYMBAL, (1, 2, 4), 0.4, 2.2),
    "high_tom": ("tom_18/mallet", "t18_m", CLOSE, (2, 4, 7), 0.8, 2.2),
    "floor_tom": ("tom_22/mallet", "t22_m", CLOSE, (2, 4, 7), 0.9, 2.5),
    "crash": ("crash_sizzle_17/cr", "crs", CYMBAL, (2, 4, 6), 0.6, 4.0),
}
KITS = {"rusty": RUSTY, "ritual": RITUAL}


def fetch(downloads, folder, microphone, name):
    target = downloads / f"{microphone}_{name}.flac"
    if not target.exists():
        with urllib.request.urlopen(f"{SOURCE}{folder}/{microphone}/{name}.flac") as reply:
            target.write_bytes(reply.read())
    return target


def decode(path):
    command = ["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(command, check=True, capture_output=True).stdout, "<f4")


def mix(tracks):
    length = min(len(samples) for samples, _ in tracks)
    return sum(samples[:length] * level for samples, level in tracks)


def cut(hit, seconds):
    loud = np.abs(hit) > np.abs(hit).max() * 0.02
    start = max(int(np.argmax(loud)) - RATE // 1000, 0)
    hit = hit[start : start + int(seconds * RATE)].copy()
    fade = min(len(hit), RATE // 5)
    hit[-fade:] *= np.linspace(1, 0, fade)
    return hit


def make(drum, choice, downloads, kit):
    folder, file, microphones, strengths, peak, seconds = choice
    hits = {}
    for layer, strength in enumerate(strengths, 1):
        for version in VERSIONS:
            name = f"{file}_vl{strength}_rr{version}"
            with ThreadPoolExecutor(4) as pool:
                files = list(pool.map(lambda m: fetch(downloads, folder, m, name), microphones))
            tracks = [(decode(path), level) for path, level in zip(files, microphones.values())]
            hits[layer, version] = cut(mix(tracks), seconds)
    level = peak / max(np.abs(hit).max() for hit in hits.values())
    for (layer, version), hit in hits.items():
        with wave.open(str(kit / f"{drum}_{layer}_{version}.wav"), "wb") as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(RATE)
            out.writeframes((hit * level * 32_767).astype("<i2").tobytes())
    peaks = [float(np.abs(hits[i, 1]).max() * level) for i in range(1, len(strengths) + 1)]
    print(kit.name, drum, [round(peak, 3) for peak in peaks])


def main():
    downloads = Path(sys.argv[1])
    for name, drums in KITS.items():
        folder = Path(__file__).parent / "kits" / name
        folder.mkdir(parents=True, exist_ok=True)
        for drum, choice in drums.items():
            make(drum, choice, downloads, folder)


if __name__ == "__main__":
    main()
