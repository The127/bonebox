<img src="docs/content/images/icon.png" alt="" width="128">

# bonebox

bonebox is a multitrack recorder for macOS. It's made for writing songs with a guitar in your
hands: open the app, play, and record with one key.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/content/images/light/song.png">
  <img src="docs/content/images/song.png" alt="The Arrange view with six tracks">
</picture>

A DAW is built for producing a finished track. bonebox covers the step before that, from the
first riff to a rough arrangement. When the song is ready for mixing, export the stems and
continue in your DAW.

## Features

- **Recording:** up to 16 tracks for guitar, bass, violin, vocals, drums and MIDI instruments.
  Recording in a loop creates a new take on every pass.
- **Capture:** turns what you just played into a take, even if you weren't recording. The input
  buffer holds the last five minutes.
- **Low latency:** about 20 ms from the string to the speakers of a MacBook Air, and less with
  wired headphones. Recordings are latency compensated.
- **Amps and effects:** a guitar amp, a bass amp and the Boneshaker, a high gain amp captured
  with Neural Amp Modeler. Add overdrive, distortion, compressor, noise gate, chorus, delay and
  reverb in any order. Recordings are stored dry, so you can change everything later.
- **Drums:** a step sequencer with two sampled kits. You can replace every sample.
- **MIDI:** import MIDI files, or play with the computer keyboard.
- **Tab and score:** shows imported MIDI as a tab with playable fingerings, or as a score, and
  scrolls along while you play.
- **Tuner:** for guitar, bass and violin, with E♭ standard, D standard, Drop D and Drop C.
- **AI tools:** Claude Code and others can edit the open song while you work on it, if you allow
  it. One undo takes back a whole edit.
- **Export:** mixdown, stems or single tracks as WAV, FLAC, MP3 or M4A.

bonebox works offline and has no account. Only an AI tool that you connect yourself may send
what it sees to its company. It doesn't host plugins (VST or AU) and has no
mixing or mastering tools.

## Requirements

- a Mac with Apple silicon (M1 or later)
- macOS 26 or later
- a USB audio interface, to record a guitar, a bass, a violin or a voice

## Installation

```sh
brew install --cask the127/tap/bonebox
```

Before you open bonebox for the first time, turn the volume of the Mac down, because input
monitoring is on by default. macOS then asks for access to the microphone. bonebox needs this
permission to read the input of your audio interface.

You can also [download the app](https://github.com/The127/bonebox/releases/latest) without
Homebrew. See [Installation](https://the127.github.io/bonebox/install/) for how to open it.

## Documentation

- [Record your first song](https://the127.github.io/bonebox/first-song/)
- [Keyboard shortcuts](https://the127.github.io/bonebox/shortcuts/)
- [Troubleshooting](https://the127.github.io/bonebox/troubleshooting/)
- [Architecture](https://the127.github.io/bonebox/architecture/)

## Development

bonebox is written in Rust, with a user interface in SwiftUI. You need Apple's command line
tools and [mise](https://mise.jdx.dev), but not Xcode.

```sh
mise trust
mise install
mise exec -- just setup
mise exec -- just run
```

[Development](https://the127.github.io/bonebox/development/) describes the tests and how to
contribute.

## License

© 2026 Karolin Kostial and contributors.

bonebox is licensed under the [LGPL 3.0](COPYING.LESSER) or later. The LGPL adds permissions to
the [GPL 3.0](COPYING), which is why the repository contains both. The drum samples are in the
public domain ([CC0](crates/drums/kits/README.md)). The songs you make with bonebox are yours.
