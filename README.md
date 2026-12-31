<img src="docs/content/images/icon.png" alt="" width="128">

# bonebox

bonebox is a Mac app for playing and recording your own songs. You plug in a guitar and
play. You never set up a device, a track or a mixer.

![A song in bonebox](docs/content/images/song.png)

Music programs are built for mixing a finished song, so it takes many steps to get from
an idea to a recording. bonebox only covers the first part: play, record, loop, layer and
keep the good takes. When a song needs a real mix, you export the tracks to another
program.

It records guitar, bass, violin and voice, has a step sequencer for drums and MIDI
instruments, tunes your instrument and shows tabs or a score to play along to. It leaves out a mixing console, plugins by
other companies and mastering.

## Install

You need a Mac with an M series chip, macOS 26 or later and a USB audio interface.

```sh
brew install --cask the127/tap/bonebox
```

First, turn the Mac's volume down. Then open bonebox and allow the microphone. macOS counts
the audio interface as one.

## Documentation

Everything else is at **[the127.github.io/bonebox](https://the127.github.io/bonebox/)**:

- [Your first song](https://the127.github.io/bonebox/first-song/) is the best place to
  start.
- [Keyboard shortcuts](https://the127.github.io/bonebox/shortcuts/) lists them all.
- [Troubleshooting](https://the127.github.io/bonebox/troubleshooting/) helps if you
  hear nothing.
- [Work on bonebox](https://the127.github.io/bonebox/development/) shows how to build it.

## License

© 2026 Karolin Kostial and contributors.

bonebox is under the [LGPL 3.0](COPYING.LESSER) or any later version. The LGPL builds on
the [GPL 3.0](COPYING), so both texts are here. The recorded drums are free for
everything (CC0), see [their README](crates/drums/kits/README.md).
