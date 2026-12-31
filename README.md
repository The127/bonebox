# bonebox

bonebox is a Mac app for playing and recording your own songs. You plug in a
guitar and play. You never set up a device, a track or a mixer.

Music programs are built for mixing a finished song, so it takes many steps to
get from an idea to a recording. bonebox only covers the first part: play, record,
loop, layer and keep the good takes. When a song needs a real mix, you export the
tracks to another program.

Right now it does the first step: it plays your guitar through a simple amp.

## Run it

You need a Mac with an M series chip and macOS 26 or later, Apple's command line
tools, [mise](https://mise.jdx.dev) and a USB audio interface.

First, install the tools and the commit hooks:

```sh
mise trust
mise install
mise exec -- just setup
```

Then build and open the app:

```sh
mise exec -- just run
```

Finally, turn the Mac's volume down, press Play and allow the microphone. macOS
counts the audio interface as one. Note that macOS asks again after every build
that changed the app, because the build isn't signed with a developer account.

If the level of your input doesn't move while you play, choose the other input.

## Delay

You hear every note a little late, because the sound goes through the Mac first.
The window shows by how much. On a MacBook Air with a Scarlett Solo it's about
20 ms, and 13 ms of that come from the built-in speakers. Wired headphones avoid
that part. Bluetooth is far too slow, so bonebox refuses it.

The number adds up what macOS reports. It isn't measured with a microphone.

## How it is built

```mermaid
flowchart LR
    window[Window, SwiftUI] --> studio
    ai[AI tools, planned] -.-> studio
    studio[studio: every command] --> engine[engine: devices and amp]
    studio -.-> project[project: takes and undo, planned]
```

Everything except the window is written in Rust. The window only draws and sends
commands, and AI tools will send the same commands.

The engine joins the audio interface and the speakers into one private device, so
a single callback gets the guitar and fills the speakers.

## Plan

1. Play the guitar through an amp. This works.
2. Record a take and play it back, lined up with what you heard.
3. Import a WAV file and play along.
4. Loops and layers.
5. A drum machine.

These decisions shape the next steps:

- Everything is audio. Imports are audio files, and a drum pattern becomes a
  track like any other. There is no piano roll and no mixer.
- A take is never overwritten. An edit only changes which part of it plays when.
- While the app runs, undo is a tree. If you undo and try something else, you can
  still go back to the first attempt.
- A project is a folder with WAV files and one JSON file with the current state.
- Beats and seconds are separate types in the code, so they can't be mixed up.
- AI tools connect over the Model Context Protocol, through a small helper that
  Claude Code starts. It opens no network port. One request by an AI is one step
  to undo.
- Better amp sounds come from [Neural Amp
  Modeler](https://www.neuralampmodeler.com), through the `nam-rs` library.
