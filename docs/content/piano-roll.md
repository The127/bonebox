# Edit MIDI notes

You recorded a good part, but one note is wrong or a little late. You don't have to play it
again. In the piano roll you can change every single note.

![The piano roll with the notes of a guitar](images/piano-roll.png#only-dark)
![The piano roll with the notes of a guitar](images/light/piano-roll.png#only-light)

Double-click the notes of a track in the timeline, or choose the track and press ++e++. In an
empty song, click "Write MIDI notes" in the middle. It works for every
track except drums, which have [patterns](drums.md). ++esc++ brings you back.

The line at the bottom always says what you can do where you point.

## Change notes

- Click an empty place to add a note. Keep the button pressed and drag to set its length. The
  next note gets the same length.
- Drag a note to move it. You hear it when its pitch changes.
- Drag the right edge of a note to change its length.
- Click a note and press ++backspace++ to remove it.

Every drag is one step for ++cmd+z++.

## Change several notes at once

Click "Select" and drag a frame around the notes, or hold ++shift++ and drag without the button.
++shift++ and a click adds a single note to them or takes it out. Then drag one of them, and the
others come along.

To repeat them, click "Copy" and then "Paste" as often as you like. Each time, the notes go on
right behind the last ones. To put them somewhere else, click the number of a bar before you
paste, or right-click the exact place and choose "Paste Here". You can also go to another track
first. ++cmd+c++ and ++cmd+v++ do the same as the buttons, and ++cmd+d++ repeats the selected
notes at once.

"Split" cuts every selected note in two. That turns quarter notes into 8th notes.

A click next to several selected notes only lets them go, and adds nothing.

## Fix the timing

The grid says where notes land. 1/8T and 1/16T are triplets. Hold ++cmd++ while you drag to
ignore it once.

Click "Quantize" to pull notes onto the grid. If nothing is selected, it takes all notes of the
track. 100 % puts them exactly on it. With 50 % they only go half of the way, which keeps some
of how you played.

## Make notes louder or softer

The bars at the bottom show the velocity of each note. Drag over them to draw new ones. If
notes are selected, drag one of their bars, and all of them get louder or softer together.

## Move around

Pinch to zoom, or hold ++cmd++ and scroll. Click a bar number to move the playhead. The song
can play or loop while you edit, and you hear every change.

## Go to another track

Click a track at the top, or press ++arrow-up++ or ++arrow-down++ while no note is selected. You
stay at the same bars.

The pale notes in the background belong to your other tracks. Double right-click one to edit it.
On a trackpad, that's a double tap with two fingers. Turn them off with "Other tracks".

All keys are in [Keyboard shortcuts](shortcuts.md#piano-roll).
