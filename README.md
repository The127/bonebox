<img src="docs/icon.png" alt="" width="128">

# bonebox

bonebox is a Mac app for playing and recording your own songs. You plug in a
guitar and play. You never set up a device, a track or a mixer.

Music programs are built for mixing a finished song, so it takes many steps to
get from an idea to a recording. bonebox only covers the first part: play, record,
loop, layer and keep the good takes. When a song needs a real mix, you export the
tracks to another program.

Right now it records takes on tracks for guitar, bass, violin and voice, and it
tunes your instrument. The guitar and the bass each go through a simple amp.
Drums play from a step grid, and every
instrument can have notes that you play along to.

## Install

You need a Mac with an M series chip, macOS 26 or later and a USB audio interface.

Install it with [Homebrew](https://brew.sh):

```sh
brew install --cask the127/tap/bonebox
```

Then open it, turn the Mac's volume down and allow the microphone. macOS counts the
audio interface as one.

You can also download `Bonebox.zip` from the
[latest release](https://github.com/The127/bonebox/releases/latest). macOS blocks the
app the first time then, because it isn't signed with a paid developer account. Open
System Settings, go to Privacy & Security and click "Open Anyway".

The checksum of every release is signed by the workflow that built it. To check a
download, get `SHA256SUMS` and `SHA256SUMS.sigstore.json` too and run:

```sh
cosign verify-blob SHA256SUMS --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/The127/bonebox/.github/workflows/release.yaml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
shasum -a 256 -c SHA256SUMS
```

## Build it yourself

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

Finally, turn the Mac's volume down and allow the microphone. macOS counts the
audio interface as one. Note that macOS asks again after every build that changed
the app, because the build isn't signed with a developer account.

## Play and record

The window has two rooms. In Song you build the song, and in Play you see big notes
and can play along. While you record, you only see what you need for playing.

You hear the guitar as soon as the app is open. These keys do the rest, and every
button shows its key when you point at it:

| Key | What it does |
| --- | --- |
| R | Counts in one bar and records. Press it again to stop. |
| Space | Plays or stops |
| K | Keeps what you just played, even if you didn't record |
| A | Adds a track and asks what it's for |
| T | Opens the tuner, if the track has strings |
| H | Highlights the track. The others stay audible but step back. |
| F | Follows the song again, after you scrolled away |
| Esc | Goes one step back, out of whatever is open |
| N | Switches between Song and Play |
| L | Repeats the section, or four bars if there are none. Every pass becomes a take. |
| B | Tap it with the beat to set the speed |
| C | Turns the click on or off |
| Left, Right | Moves the playhead by one bar |
| M | Starts a new section at the playhead, or removes the start that is there |
| Option+1 to 0 | Goes to the sections 1 to 10, also while the song plays |
| Shift+Option+1 to 0 | Goes to the sections 11 to 20 |
| Up, Down | Goes to the track above or below |
| 1 to 9 | Chooses a take of the selected recording |
| Delete | Takes the selected recording out of the song |

"Keep" goes back to your last pause of five seconds, and at most five minutes.

The strip at the top shows the whole song with its sections, like verse and chorus.
Click one to go there. To add one, move the playhead and click "+ Section". It goes
until the next one starts. The numbers for the Option keys stay the same when you
add others, and you see them when you point at a section.

What you recorded is filled, and what the app plays only has a frame.

Click a track to make it ready. Its input and its sound come with it, new
recordings go there, and you hear the other tracks while you record.

A voice track starts with "Hear yourself" off, because a microphone close to the
speakers howls. If you use headphones, turn it on.

The tuner shows the head of the instrument. The string you play swings, and it
turns green once it stays in tune. If a string is so far off that the tuner takes
it for another one, click its peg. Guitar and bass can also be tuned down or to
Drop D.

The gain knob of the audio interface sets how the sound goes in, and Volume in the
app sets how loud you hear it. If it's too quiet, turn up Volume.

Set the level with the gain knob of the audio interface. Play as hard as you will
in the song and aim for the green range around -12 dB. Above 0 dB the interface
cuts the sound off, which can't be repaired. The lamp at the end of the meter then
stays red, and every take shows those places in red.

A drum track starts with a rock beat under everything you recorded. Click a step
for a normal hit, again for a loud one, and once more to take it out. You can
change it while the song plays. "Copy after" puts a copy behind the beat, which
you can then change for the chorus. While you work on drums, you still hear your
guitar, and Record still records it.

There are two drum kits. Rusty is a big rock kit, and Ritual is played with mallets.
To use a sound of your own, drop a sound file on the name of a drum. The song keeps
a copy of it.

Every track can have notes, which come from a MIDI file. Click the name of the song
at the top and choose "New Song from MIDI…", or drop the file on the window. Each
instrument gets its own track. The app plays the notes until you record the part
yourself. From then on you hear your recording there.

Press N to play along. The notes move towards you, as a tab for guitar, bass and
violin and with their names for everything else. Every instrument can show sheet music
instead, and a voice starts with it. You see the notes while you record too.

The tab looks for the easiest way to play: it knows where your hand just was, how much
time there is to move, how far fingers reach on each fret and that a riff should be
played the same way every time. If a part goes lower than your tuning, the app
suggests one that fits, like Drop C. For a violin the numbers are the fingers of the first position.

On a keys track, the letters of your computer's keyboard are a piano, laid out like in
FL Studio. The bottom row starts at C with the black keys above it, and the row with Q
starts an octave higher. It works with every keyboard language, and the screen shows
your letters. Up and Down change the octave. The letters only play in Play and while you
record. In Song they are shortcuts, so press R there to record. If you loop, you hear
the notes of the earlier rounds and can add more.

To export, press Cmd+E. You can write the whole song, one track, or every track into
a file of its own, as MP3, WAV, FLAC or M4A. The files of all tracks start at the
first bar, are equally long and keep their loudness. If you stack them in another
program, you get the same song. Note that a muted track gets a file too, but it isn't in
the whole song.

To type a speed, click the BPM at the top. Tapping needs three taps or more, and the
speed changes when you stop.

Click a recording to see its takes, and pinch to zoom. Songs are saved on their
own in `Music/Bonebox`. Undo ends when you close the app, but no recording is ever
deleted from the disk.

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
    studio --> project[project: takes, undo and files]
    studio --> drums[drums: kits and beats]
    studio --> notes[notes: MIDI files and tabs]
    studio --> synth[synth: plays notes]
    studio --> export[export: MP3, WAV and others]
```

Everything except the window is written in Rust. The window only draws and sends
commands, and AI tools will send the same commands.

The engine joins the audio interface and the speakers into one private device, so
a single callback gets the guitar and fills the speakers.

## Plan

1. Play the guitar through an amp. This works.
2. Record takes, also in a loop, lined up with what you heard. "Keep that" turns
   the last minutes you played into a take. This works.
3. Several tracks, each with its own sound. This works.
4. Arrange the song in sections, like verse and chorus. Import audio files.
5. Drums in a step grid. This works, and sections will bring their own pattern.
6. Notes to play along to, from MIDI files. This works.
7. Notes from a MIDI keyboard, and a small piano roll to change them.
8. Sheet music to print. The app can show it already.
9. E-drums.
10. A second view for a desk, next to the one for playing.

AI tools get each feature when it's built.

These decisions shape the next steps:

- The app opens ready to record. There is no dialog for a new project, and Record,
  Stop and "Keep that" each work with one key, because your hands are on the
  instrument.
- A recording is never overwritten or deleted, not by you by accident and not by
  an AI. An edit only changes which part of it plays when.
- A section moves with everything in it. A repeated chorus can be linked, so that
  a change in one changes the other.
- Drums and keyboard parts stay notes that you can edit. A drum hit keeps its exact
  time and strength, and the step grid is only one way to show it. E-drums need
  that, because nobody plays exactly on the grid.
- The effects of a track are a graph inside the engine. You see a simple chain, and
  can open the graph when a sound has to split into two paths.
- While the app runs, undo is a tree. If you undo and try something else, you can
  still go back to the first attempt.
- A song is a folder with WAV files and one JSON file with the current state.
- Beats and seconds are separate types in the code, so they can't be mixed up.
- AI tools connect over the Model Context Protocol, through a small helper that
  Claude Code starts. It opens no network port. One request by an AI is one step
  to undo, and an AI can't change anything while you record.
- Better amp sounds come from [Neural Amp
  Modeler](https://www.neuralampmodeler.com), through the `nam-rs` library.

The app leaves out a mixing console, plugins by other companies and mastering.

## Two views

The app you see now is the musician view. It assumes that you sit on a chair with
a MacBook, only have the trackpad, and hold an instrument. It's readable from a
distance and shows as little as possible, but everything you need to record a song
is there.

The engineer view comes later. It assumes that you sit at a desk with a big screen,
a mouse and a keyboard, and that your hands are free. It's the place for the effect
graph and for fine work on many tracks at once.

Both show the same song, and you can switch at any time. Nothing you did in one
view gets lost in the other, and you never have to leave the musician view to
finish a recording.

## Easy to use

A new feature is only done when someone can use it without reading anything. The
first test is to record a riff and put drums under it. If you have to stop and
search, the app is wrong.

## License

bonebox is under the [LGPL 3.0](COPYING.LESSER) or any later version. The LGPL builds on
the [GPL 3.0](COPYING), so both texts are here. The recorded drums are free for
everything (CC0), see [their README](crates/drums/kits/README.md).
