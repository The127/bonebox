# Sing with lyrics

bonebox shows the lyrics while you sing, also while you record.

![The line that you sing, and the next one below it](images/lyrics.png#only-dark)
![The line that you sing, and the next one below it](images/light/lyrics.png#only-light)

## Add the lyrics

1. Press ++w++, and click "Write or paste lyrics".
2. Paste the text, with one line for each line that you sing.
3. Put the name of a [section](sections.md) in brackets, like `[Chorus]`.
4. Click "Done".

The lyrics save themselves with the song. If you correct a line later, it keeps its place.

Put what somebody else sings in round brackets, like `(oh yeah)`. It's shown smaller.

## How the lines find their place

If a voice track has MIDI notes, the words go to these notes by themselves. A long word
takes more than one. The score of the voice shows the words below the notes.

Without notes, the lines of `[Chorus]` share the bars of the section "Chorus". If a song has
several sections with that name, the next `[Chorus]` takes the next one. `[Chorus 2]` also
finds a section that is only called "Chorus".

## Put a word on another note

![A line with its notes, and each word below the note where it starts](images/lyrics-match.png#only-dark)
![A line with its notes, and each word below the note where it starts](images/light/lyrics-match.png#only-light)

1. Click "Match words to notes". ++arrow-up++ and ++arrow-down++ go to another line.
2. Click a word, and then the note where it starts. ++arrow-left++ and ++arrow-right++ move it
   by one note.

The word stays there and gets a dot, and the words around it make room. To let bonebox find
its note again, press ++backspace++.

## Set the lines without notes

1. Click "Tap lines", and press ++space++ to play.
2. Press ++return++ whenever the big line starts. ++backspace++ goes back one line.
3. Press ++esc++ when you're done. You don't have to do all lines.
