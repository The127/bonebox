# How bonebox looks

This page is for everyone who changes the window of bonebox. The rules come from one
picture: somebody sits on a chair with a guitar on their lap and the MacBook a metre away.
One hand is free, and only for a second.

## The rules

1. Show what matters for what the person is doing right now, and nothing else. While you
   record, almost everything disappears.
2. Everything that belongs to playing has a single key and a button of at least 44 points.
3. Nothing moves away because you clicked something else. Panels keep their place and their
   tabs.
4. Nothing hides more than one click deep.
5. A colour has one meaning.
6. A problem is a line at the top that says what to do. It's never a dialog that stops you.
7. What takes something away is in the "⋯" menu, and you can always undo it.

If somebody has to read these docs to use a feature, the feature isn't done.

## Components

![All components of bonebox](images/look.png)

They are in the Swift module `BoneboxLook`. It knows nothing about songs, so every view can
use it.

| Component | Use it for |
| --- | --- |
| `BigButton` | Every normal button. `.filled` is for the one thing that you suggest, so there is at most one at a time. |
| `RoundButton` | What moves the song: play, record and loop |
| `OnOffButton` | Something that stays on |
| `SmallOnOffButton` | The same in a row with little room, like M and S |
| `ChoiceButton` | One of several things, if there can be many |
| `Segments` | One of two or three things that exclude each other |
| `TabButton` | The parts of a panel |
| `NamedSlider` | A value from 0 to 10 |
| `Notice` | A problem, or something that is done |
| `PopoverFrame` | The inside of every popover |
| `KeyHint` | A key in a text. A button shows its key in its help text instead. |
| `Flow` | Buttons that need more than one line |

If you need something new, first check whether one of these does it. If not, add it to
`BoneboxLook` and to `Gallery`, so that it shows up in the picture above. Something that
only makes sense with a song, like the wave of a recording, stays with its view.

## Colours and sizes

All of them are in `app/look/tokens.json`. The app and this site are made from that file.
To change one, edit it there and run `just look`.

`just lint` refuses colours, text sizes and corners that are typed into a view.

<!-- tokens -->

| Colour | Value | For |
| --- | --- | --- |
| `ground` | <span class="swatch" style="background: #17161b"></span> `#17161b` | The window behind everything |
| `panel` | <span class="swatch" style="background: #1f1e25"></span> `#1f1e25` | Bars and panels |
| `raised` | <span class="swatch" style="background: #2b2933"></span> `#2b2933` | Buttons, and the row that you are on |
| `line` | <span class="swatch" style="background: #393642"></span> `#393642` | Thin lines, and the used part of a choice |
| `ink` | <span class="swatch" style="background: #f1ece1"></span> `#f1ece1` | Text, and the ring around what is chosen |
| `soft` | <span class="swatch" style="background: #b3adba"></span> `#b3adba` | Text that is less important |
| `bone` | <span class="swatch" style="background: #e9dfc8"></span> `#e9dfc8` | What is switched on, and the one thing that the app suggests |
| `onBright` | <span class="swatch" style="background: #17161b"></span> `#17161b` | Text on bone, red and the instruments |
| `record` | <span class="swatch" style="background: #ff5a4d"></span> `#ff5a4d` | Recording and clipping |
| `warning` | <span class="swatch" style="background: #ffb454"></span> `#ffb454` | A problem, or something close to one |
| `good` | <span class="swatch" style="background: #79cfa0"></span> `#79cfa0` | In tune, or a good level |
| `guitar` | <span class="swatch" style="background: #ff9f63"></span> `#ff9f63` | Music of this instrument, and nothing else |
| `bass` | <span class="swatch" style="background: #efcd62"></span> `#efcd62` | Music of this instrument, and nothing else |
| `violin` | <span class="swatch" style="background: #c6a0ff"></span> `#c6a0ff` | Music of this instrument, and nothing else |
| `voice` | <span class="swatch" style="background: #74b9ff"></span> `#74b9ff` | Music of this instrument, and nothing else |
| `drums` | <span class="swatch" style="background: #ff94b8"></span> `#ff94b8` | Music of this instrument, and nothing else |
| `keys` | <span class="swatch" style="background: #74d4cf"></span> `#74d4cf` | Music of this instrument, and nothing else |

| Text | Size | For |
| --- | --- | --- |
| `caption` | 12, regular | Numbers on a scale, and the smallest labels |
| `small` | 13, regular | Hints |
| `body` | 14, regular | Everything else |
| `title` | 17, semibold | The name of a panel or a popover |
| `heading` | 22, bold | What you read from a chair |
| `readout` | 30, bold | The bar, and advice while you play |

| Size | Value | For |
| --- | --- | --- |
| `Radius.small` | 5 | Steps, keys and badges |
| `Radius.medium` | 8 | Recordings, rows and segments |
| `Radius.large` | 12 | Buttons and cards |
| `Height.small` | 32 | Buttons in a row of many |
| `Height.medium` | 36 | Buttons in a panel |
| `Height.large` | 44 | Everything that you press while you play |
| `Height.huge` | 64 | What you hit without looking |

<!-- end of tokens -->

`stage` is for what you read from where you stand, like the bar or the string in the tuner.
It has no fixed size.

What you recorded is filled with the colour of its instrument. What the app plays only has a
frame.

## Words

People who record music know the terms from other DAWs. Use those terms, in simple
sentences:

- If there is an established term, use it: "Metronome", "Monitoring", "Stems", "Latency".
  Don't invent a friendlier one.
- If a term needs an explanation, put it into the help text of the button. The button itself
  stays short.
- A button says what it does or what it switches: "Add pattern at bar 9", "MIDI playback".
- If something goes wrong, say what and how to fix it. Never blame anybody.
- Write names like a sentence, "Import MIDI…", and only menus Like This.

These are ours:

| Term | What it means |
| --- | --- |
| Arrange | The view with the timeline |
| Perform | The view with the tab or score, and the piano |
| Capture | Turns what was played into a take, without having recorded |
| Focus | Lowers all other tracks by 12 dB |
| MIDI playback | The app plays the notes of a track, except where there is a recording |
| Section | A part of the song, from one marker to the next |
| Clip | A place with recordings. It holds one or more takes. |
| Pattern | Drum steps that repeat for some bars |
