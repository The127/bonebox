# Sing with lyrics

Lyrics belong to a voice track. Each voice can have its own, like a lead singer and a choir.

![The Lyrics tab, with the text on the left and one line with its notes on the right](images/lyrics-edit.png#only-dark)
![The Lyrics tab, with the text on the left and one line with its notes on the right](images/light/lyrics-edit.png#only-light)

## Add the lyrics

1. Click a voice track. If there is none, press ++a++ and choose Voice.
2. Open the Lyrics tab, and paste the text. Use one line for each line that you sing.
3. Put the name of a [section](sections.md) in brackets, like `[Chorus]`.

The text saves itself. If you correct a line later, it keeps its place.

For more room, click "Enlarge". You see the whole text, and all lines with their notes below
each other. ++esc++ goes back to the timeline.

![The large view, with the text and all lines with their notes](images/lyrics-large.png#only-dark)
![The large view, with the text and all lines with their notes](images/light/lyrics-large.png#only-light)

Put what somebody else answers in round brackets, like `(oh yeah)`. It's shown smaller.

## Read them while you sing

Press ++n++ to go to Perform. A voice track shows all its lyrics, with the line that you sing
as the biggest one. They move along with the song, also while you record.

![The line that you sing, and the next one below it](images/lyrics.png#only-dark)
![The line that you sing, and the next one below it](images/light/lyrics.png#only-light)

- Click a line to go there. If the song plays, it goes on from there.
- Scroll to look at another part. While the song plays, the lyrics hold on to the line that
  you sing like a magnet, until they come loose. To follow again, scroll back until they catch,
  or press ++f++.

If you play another instrument and sing, stay on its track. This line and the next one are
at the bottom, below your tab.

## How the words find their place

If the voice track has MIDI notes, every word goes to its notes by itself. bonebox looks at
the syllables, at the breaths and at the sections. A long word takes more than one note.

This works best with a clean melody. If the notes come from a transcription with gaps and
extra notes, expect to move some words.

Without notes, the lines of `[Chorus]` share the bars of the section "Chorus". If a song has
several sections with that name, the next `[Chorus]` takes the next one. `[Chorus 2]` also
finds a section that is only called "Chorus".

## Move a word

1. Click the line in the timeline, or put the cursor into it in the text.
2. Click the word, and then the note where it starts. ++arrow-left++ and ++arrow-right++ move
   it by one note.

The word stays there and gets a line below it. The words around it make room, so one
correction often fixes the whole line. To let bonebox find its note again, press
++backspace++.

## Set where the lines start

1. Go to the first line, click "Tap", and press ++space++ to play.
2. Press ++return++ whenever the line that you see starts. ++backspace++ goes back one line.
3. Press ++esc++ when you're done. You don't have to do all lines.

If there are notes, this also keeps every mistake within its line.
