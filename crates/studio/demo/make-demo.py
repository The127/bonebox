#!/usr/bin/env python3
"""Writes "Skeleton Crew", the demo song of bonebox, as a MIDI file.

It was written for bonebox and is under the same license. `demo.rs` adds the effects.
"""

import sys

TICKS = 480
TEMPO = 132
BAR = 4
INTRO, RIFF, CHORUS, BREAK, SOLO, LAST_CHORUS, OUTRO = 0, 4, 12, 20, 28, 36, 44
KICK, SNARE, HAT, OPEN_HAT, CRASH, LOW_TOM, HIGH_TOM = 36, 38, 42, 46, 49, 41, 48

# Every note is (beat, length, pitch, velocity).
rhythm, lead, clean, bass, organ, drums = [], [], [], [], [], []

# Two bars, as (beat, length, pitches).
MAIN_RIFF = [
    (0, 0.5, [40, 47]), (0.5, 0.25, [40]), (1, 0.25, [40]), (1.5, 0.5, [43]),
    (2, 0.25, [40]), (2.5, 0.5, [45]), (3, 0.5, [46]), (3.5, 0.5, [45]),
    (4, 0.5, [40, 47]), (4.5, 0.25, [40]), (5, 0.25, [40]), (5.5, 0.5, [43]),
    (6, 0.25, [40]), (6.5, 0.5, [50]), (7, 0.5, [47]), (7.5, 0.5, [43]),
]
ROOTS = {"E": 40, "C": 48, "G": 43, "D": 50, "A": 45, "B": 47}
CHORUS_CHORDS = "ECGDECAB"
PADS = {
    "E": [59, 64, 67], "C": [60, 64, 67], "G": [59, 62, 67], "D": [57, 62, 66],
    "A": [57, 60, 64], "B": [59, 63, 66],
}
PICKED = {
    "E": [52, 59, 64, 67, 71, 67, 64, 59], "C": [48, 55, 59, 64, 67, 64, 59, 55],
    "G": [43, 50, 59, 62, 67, 62, 59, 50], "D": [50, 57, 62, 66, 69, 66, 62, 57],
    "A": [45, 52, 57, 60, 64, 60, 57, 52], "B": [47, 54, 59, 63, 66, 63, 59, 54],
}
MELODY = [
    [(71, 1.5), (69, 0.5), (67, 1), (64, 1)], [(67, 1.5), (69, 0.5), (67, 2)],
    [(71, 1.5), (74, 0.5), (71, 1), (69, 1)], [(69, 3), (66, 1)],
    [(71, 1.5), (74, 0.5), (76, 2)], [(76, 1.5), (74, 0.5), (72, 2)],
    [(72, 1), (71, 1), (69, 1), (72, 1)], [(75, 3), (None, 1)],
]
SOLO_BARS = [
    [(76, 0.5), (79, 0.5), (81, 1), (79, 0.5), (76, 0.5), (74, 0.5), (76, 0.5)],
    [(71, 0.5), (74, 0.5), (76, 3)],
    [(pitch, 0.25) for pitch in
     [76, 79, 76, 74, 76, 74, 71, 74, 71, 69, 71, 69, 67, 69, 67, 64]],
    [(64, 1), (67, 0.5), (69, 0.5), (70, 0.5), (71, 1.5)],
    [(71, 0.5), (76, 0.5), (79, 0.5), (83, 1.5), (81, 0.5), (79, 0.5)],
    [(81, 0.5), (79, 0.5), (76, 0.5), (74, 0.5), (76, 2)],
    [(pitch, 0.25) for pitch in [79, 76, 71] * 5 + [79]],
    [(83, 2), (81, 0.5), (79, 0.5), (78, 0.5), (75, 0.5)],
]


def line(track, bar, phrases, velocity):
    for number, phrase in enumerate(phrases):
        at = (bar + number) * BAR
        for pitch, length in phrase:
            if pitch is not None:
                accent = 10 if at % 1 == 0 else 0
                track.append((at, length * 0.95, pitch, velocity + accent))
            at += length


def riff(bar, bars, with_bass=True):
    for start in range(bar * BAR, (bar + bars) * BAR, 2 * BAR):
        for at, length, pitches in MAIN_RIFF:
            velocity = 112 if length == 0.5 else 92
            for pitch in pitches:
                rhythm.append((start + at, length * 0.95, pitch, velocity))
            if with_bass:
                bass.append((start + at, length * 0.95, pitches[0] - 12, velocity - 6))


def chorus(bar):
    for number, name in enumerate(CHORUS_CHORDS):
        start, root = (bar + number) * BAR, ROOTS[name]
        for at, length in [(0, 1.5), (1.5, 0.5), (2, 1), (3, 0.5), (3.5, 0.5)]:
            for pitch in (root, root + 7, root + 12):
                rhythm.append((start + at, length * 0.95, pitch, 112 if at == 0 else 98))
        for eighth in range(8):
            velocity = 104 if eighth % 2 == 0 else 90
            bass.append((start + eighth / 2, 0.45, root - 12, velocity))
        organ.extend((start, BAR - 0.05, pitch, 84) for pitch in PADS[name])
    line(lead, bar, MELODY, 96)


def quiet_part(bar):
    for number, name in enumerate(CHORUS_CHORDS):
        start = (bar + number) * BAR
        for eighth, pitch in enumerate(PICKED[name]):
            clean.append((start + eighth / 2, 0.9, pitch, 92 if eighth % 4 == 0 else 76))
        bass.append((start, 2.9, ROOTS[name] - 12, 84))
        bass.append((start + 3, 0.9, ROOTS[name] - 12, 74))
        organ.extend((start, BAR - 0.05, pitch, 66) for pitch in PADS[name])
    line(lead, bar + 4, [[(76, 4)], [(79, 3), (78, 1)], [(76, 4)], [(75, 3), (None, 1)]], 70)


def hit(at, drum, velocity):
    drums.append((at, 0.1, drum, velocity))


def fill(start):
    for step, drum in enumerate([SNARE, SNARE, HIGH_TOM, HIGH_TOM, LOW_TOM, LOW_TOM, SNARE, SNARE]):
        hit(start + 2 + step / 4, drum, 88 + step * 4)


def beat(bar, bars, kicks, is_open):
    """Two bars of a beat again and again, with a crash at the start and a fill at the end."""
    for number in range(bars):
        start, is_last = (bar + number) * BAR, number == bars - 1
        if number == 0:
            hit(start, CRASH, 112)
        for at in kicks[number % 2]:
            if not (is_last and at >= 2):
                hit(start + at, KICK, 112 if at == 0 else 100)
        hit(start + 1, SNARE, 110)
        if is_last:
            fill(start)
        else:
            hit(start + 3, SNARE, 112)
        for eighth in range(4 if is_last else 8):
            if eighth == 0 and number == 0:
                continue
            on_beat = eighth % 2 == 0
            if is_open and not on_beat:
                continue
            hit(start + eighth / 2, OPEN_HAT if is_open else HAT, 92 if on_beat else 68)


# The guitar starts alone, and the drums count it in.
riff(INTRO, 4, with_bass=False)
for quarter in range(4):
    hit(2 * BAR + quarter, HAT, 84)
    hit(3 * BAR + quarter / 2, HAT, 88)
fill(3 * BAR)

RIFF_KICKS = [[0, 1.5, 2.5], [0, 0.5, 1.5, 2.5, 3.5]]
CHORUS_KICKS = [[0, 1.5, 2], [0, 1.5, 2, 3.5]]
riff(RIFF, 8)
beat(RIFF, 8, RIFF_KICKS, is_open=False)
chorus(CHORUS)
beat(CHORUS, 8, CHORUS_KICKS, is_open=True)

quiet_part(BREAK)
hit(BREAK * BAR, CRASH, 90)
for bar in range(BREAK, SOLO - 1):
    hit(bar * BAR, KICK, 88)
    if bar >= BREAK + 4:
        hit(bar * BAR + 2, SNARE, 80)
    for quarter in range(4):
        if (bar, quarter) != (BREAK, 0):
            hit(bar * BAR + quarter, HAT, 70 if quarter == 0 else 56)
for eighth in range(8):
    hit((SOLO - 1) * BAR + eighth / 2, SNARE, 60 + eighth * 7)
    hit((SOLO - 1) * BAR + eighth / 2, KICK, 60 + eighth * 6)

riff(SOLO, 8)
line(lead, SOLO, SOLO_BARS, 104)
beat(SOLO, 8, RIFF_KICKS, is_open=False)
chorus(LAST_CHORUS)
beat(LAST_CHORUS, 8, CHORUS_KICKS, is_open=True)

riff(OUTRO, 2)
beat(OUTRO, 2, RIFF_KICKS, is_open=False)
END = (OUTRO + 2) * BAR
rhythm.extend((END, 4, pitch, 118) for pitch in (40, 47, 52))
lead.append((END, 4, 76, 108))
bass.append((END, 4, 28, 110))
organ.extend((END, 4, pitch, 84) for pitch in PADS["E"])
hit(END, CRASH, 118)
hit(END, KICK, 118)


def number(value):
    digits = [value & 127]
    while value := value >> 7:
        digits.insert(0, value & 127 | 128)
    return bytes(digits)


def chunk(name, data):
    return name + len(data).to_bytes(4, "big") + data


def track(name, channel=None, program=0, notes=()):
    events = [(0, 0, b"\xff\x03" + number(len(name)) + name.encode())]
    if channel is None:
        events.append((0, 1, b"\xff\x51\x03" + round(60_000_000 / TEMPO).to_bytes(3, "big")))
    else:
        events.append((0, 1, bytes([0xC0 | channel, program])))
    for at, length, pitch, velocity in notes:
        start, end = round(at * TICKS), round((at + length) * TICKS)
        events.append((start, 3, bytes([0x90 | channel, pitch, min(velocity, 127)])))
        # Before the next note, which can have the same pitch.
        events.append((end, 2, bytes([0x80 | channel, pitch, 0])))
    data, last = b"", 0
    for at, _, event in sorted(events):
        data += number(at - last) + event
        last = at
    return chunk(b"MTrk", data + b"\x00\xff\x2f\x00")


tracks = [
    track("Skeleton Crew"),
    track("Rhythm guitar", 0, 29, rhythm),
    track("Lead guitar", 1, 29, lead),
    track("Clean guitar", 2, 27, clean),
    track("Bass", 3, 33, bass),
    track("Organ", 4, 19, organ),
    track("Drums", 9, 0, drums),
]
header = b"".join(value.to_bytes(2, "big") for value in (1, len(tracks), TICKS))
with open(sys.argv[1], "wb") as file:
    file.write(chunk(b"MThd", header) + b"".join(tracks))
