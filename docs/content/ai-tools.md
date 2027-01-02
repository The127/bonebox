# Work on a song with AI tools

Claude Code and other AI tools can work on the song that you have open. You ask for more
reverb on the chorus guitar, and it happens in your window. You can go on working at the same
time.

## Connect Claude Code

1. Open bonebox, and choose "Allow AI Tools" in the Bonebox menu. bonebox remembers this.
2. Run this in a terminal:

    ```sh
    claude mcp add --scope user bonebox -- /Applications/Bonebox.app/Contents/MacOS/bonebox-mcp
    ```

3. Start Claude Code, and ask something about your song, like "What's on my lead guitar?"

Other AI tools work too, if they support local servers for the Model Context Protocol. Give
them `/Applications/Bonebox.app/Contents/MacOS/bonebox-mcp` as the command. It needs no
arguments.

To stop all AI tools, choose "Allow AI Tools" again.

## What an AI tool can do

It can see the tracks, sections, effects, takes, MIDI notes and drum patterns of the open
song, and the track that you work on. You can say "this track".

It can change:

- volume, distortion, mute and solo
- amps, effects and their knobs
- drum patterns and kits
- bars that play again somewhere else, with their MIDI notes and drum patterns
- which take plays, and which clips are in the song
- the sections with their names, and the tempo
- the lyrics of a voice, and where each line and word starts
- the MIDI notes, like a new bass line, a second voice or another key
- the names of tracks, and how their strings are tuned

It can also add a track with its own sound, effects and notes, or remove one. You
stay on your track. Before a big change it can take a [snapshot](snapshots.md), which it
can't delete.

It can also rename the song. ++cmd+z++ doesn't take that back, so the window tells you the
old name.

It can measure how loud each track is in every section, to help you with the balance. But it can't
hear the song, so tell it how a change sounds. It can't play, record or open another song.

## Who decides

You do:

- A message at the bottom tells you what changed. ++cmd+z++ takes back the whole edit, also if it
  had many changes.
- If you turn a knob while the AI tool is thinking, your value stays.
- While you record, it can't change anything.
- One edit can turn up the volume or the distortion by 2 at most, so that nothing gets loud
  in your headphones all at once.

## Your song and your privacy

bonebox itself sends nothing over the internet and opens no network port. But an AI tool may
send what it sees to the company that runs it. That's the names, settings, lyrics and MIDI
notes in your song, and never the recordings.

Any program that runs under your user on this Mac can use the connection while it's allowed.
