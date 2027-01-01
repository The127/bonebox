# Architecture

bonebox has two halves. The window is written in SwiftUI, and everything else in Rust. The
window only draws and sends commands. It never decides anything.

```mermaid
flowchart LR
    window[Window, SwiftUI] --> studio
    ai[AI tools] --> mcp[mcp: a helper for each AI tool]
    mcp --> remote[remote: a socket in the app]
    remote --> studio
    studio[studio: every command] --> engine[engine: devices and amp]
    studio --> project[project: takes, undo and files]
    studio --> drums[drums: kits and beats]
    studio --> notes[notes: MIDI files and tabs]
    studio --> synth[synth: plays notes]
    studio --> export[export: MP3, WAV and others]
```

The split lets [AI tools](ai-tools.md) work on a song too. They use the same studio as the
window, so they follow the same rules and can't do anything that you can't.

An AI tool starts a small helper, which speaks the Model Context Protocol. The helper passes
each request to the open app over a socket in the file system. Only your user can open it, and
it's only there while you allow AI tools. The window and the AI tools take turns, so an edit
never mixes with what you do. Each change also names the value that the AI tool saw. If you
changed that value since then, the whole edit is refused.

## The tape

The audio interface and the speakers are two devices with two clocks. bonebox joins them
into one private device, so a single function gets the guitar and fills the speakers. Without
an interface, the device has only the speakers, and the function gets silence.

That function runs hundreds of times a second and has about a millisecond each time. If
it's late once, you hear a crack. So it never waits for anything, reads no files and asks
for no memory.

Your input always goes to a tape that holds the last five minutes. A recording is nothing
but a range on that tape. That's why Capture works: the tape was running anyway,
and the app only has to decide later that a piece of it matters.

## Effects

Every track has a chain of its own, and so does the guitar that you hear while you play. If you
add or move an effect, bonebox builds a new chain next to the old one and fades over to it, so
nothing cracks. A slider only changes a number that the function above reads.

The Boneshaker is a small neural network that learned the sound of a real amp. One of them
takes about 6% of the time on an M5, and more on older Macs. That's why only 3 tracks can use
it, and why it rests while a track is silent.

## Nothing gets lost

A recording is written once and never changed. Every edit only says which part of it plays
when. The guitar is stored without the amp, so its sound can change years later.

A change makes a new version of the song and leaves the old one alone, so undo only has to
go back to it.

## Notes and drums

Instruments that the app plays are turned into sound before the song starts. The function
above then only has to play files, no matter how many instruments there are.

A tab isn't in a MIDI file, which only says which note plays when. bonebox searches for the
easiest way to play it. It knows where your hand just was, how much time there is to move,
how far fingers reach on each fret, and that a riff should be played the same way every
time.

How much each of these counts is learned from
[GuitarSet](https://doi.org/10.5281/zenodo.3371780), where six guitarists were recorded string
by string. People play a solo in the middle of the neck and avoid open strings, but they play
chords close to the nut. bonebox picks the same string as they did for about 79% of the notes in
chords and 69% in solos. It can't be 100%, because two guitarists don't play a solo on the same
strings either.

## What bonebox leaves out

There is no mixing console, no plugins by other companies and no mastering. Many programs
do that well. bonebox is for the time before, when the idea is still warm.
