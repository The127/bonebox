# Style guide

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
8. A list that goes on never ends at the edge of a row. Cut the last row in half, and put a
   shadow where there is more, because macOS hides the scroll bar.
9. The window speaks. The pointer, the buttons and the empty places show what you can do there,
   in words if a picture isn't clear. Nobody has to know a key to find something.

If somebody has to read these docs to use a feature, the feature isn't done.

## Components

![All components of bonebox](images/look.png#only-dark)
![All components of bonebox](images/light/look.png#only-light)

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
| `Stompbox` | A pedal in the chain of a track, with a picture from `GearArt` |
| `AmpHead` | The amp in the chain of a track |
| `Dial` | A knob from 0 to 10 on one of them. Use `NamedSlider` everywhere else. |
| `TabButton` | The parts of a panel |
| `NamedSlider` | A value from 0 to 10 |
| `Notice` | A problem, or something that is done |
| `Toast` | Something that happened by itself while you work. It moves nothing and takes no clicks. |
| `PopoverFrame` | The inside of every popover |
| `KeyHint` | A key in a text. A button shows its key in its help text instead. |
| `Flow` | Buttons that need more than one line |

If you need something new, first check whether one of these does it. If not, add it to
`BoneboxLook` and to `Gallery`, so that it shows up in the picture above. Something that
only makes sense with a song, like the wave of a recording, stays with its view.

## Colours and sizes

All of them are in `app/look/tokens.json`. The app and this site are made from that file.
To change one, edit it there and run `just look`.

Every colour has a dark and a light version, and the window follows the system. `just look`
fails if a text would be hard to read in one of them. Look at your change in both with
`just pictures` and `just pictures target/light light`.

`just lint` refuses colours, text sizes and corners that are typed into a view.

<!-- tokens -->

| Colour | Dark | Light | For |
| --- | --- | --- | --- |
| `ground` | <span class="swatch" style="background: #17161b"></span> `#17161b` | <span class="swatch" style="background: #f4f0e7"></span> `#f4f0e7` | The window behind everything |
| `panel` | <span class="swatch" style="background: #1f1e25"></span> `#1f1e25` | <span class="swatch" style="background: #fcf9f2"></span> `#fcf9f2` | Bars and panels |
| `raised` | <span class="swatch" style="background: #2b2933"></span> `#2b2933` | <span class="swatch" style="background: #e9e3d6"></span> `#e9e3d6` | Buttons, and the row that you are on |
| `line` | <span class="swatch" style="background: #393642"></span> `#393642` | <span class="swatch" style="background: #d2c9b8"></span> `#d2c9b8` | Thin lines, and the used part of a choice |
| `ink` | <span class="swatch" style="background: #f1ece1"></span> `#f1ece1` | <span class="swatch" style="background: #221f1b"></span> `#221f1b` | Text, and the ring around what is chosen |
| `soft` | <span class="swatch" style="background: #b3adba"></span> `#b3adba` | <span class="swatch" style="background: #5f574d"></span> `#5f574d` | Text that is less important |
| `bone` | <span class="swatch" style="background: #e9dfc8"></span> `#e9dfc8` | <span class="swatch" style="background: #5c4526"></span> `#5c4526` | What is switched on, and the one thing that the app suggests |
| `onBright` | <span class="swatch" style="background: #17161b"></span> `#17161b` | <span class="swatch" style="background: #fffaf0"></span> `#fffaf0` | Text on bone, red and the instruments |
| `record` | <span class="swatch" style="background: #ff5a4d"></span> `#ff5a4d` | <span class="swatch" style="background: #cf2e1f"></span> `#cf2e1f` | Recording and clipping |
| `warning` | <span class="swatch" style="background: #ffb454"></span> `#ffb454` | <span class="swatch" style="background: #945400"></span> `#945400` | A problem, or something close to one |
| `good` | <span class="swatch" style="background: #79cfa0"></span> `#79cfa0` | <span class="swatch" style="background: #1b7546"></span> `#1b7546` | In tune, or a good level |
| `guitar` | <span class="swatch" style="background: #ff9f63"></span> `#ff9f63` | <span class="swatch" style="background: #b04a0c"></span> `#b04a0c` | Music of this instrument, and nothing else |
| `bass` | <span class="swatch" style="background: #efcd62"></span> `#efcd62` | <span class="swatch" style="background: #806200"></span> `#806200` | Music of this instrument, and nothing else |
| `violin` | <span class="swatch" style="background: #c6a0ff"></span> `#c6a0ff` | <span class="swatch" style="background: #7a46c8"></span> `#7a46c8` | Music of this instrument, and nothing else |
| `voice` | <span class="swatch" style="background: #74b9ff"></span> `#74b9ff` | <span class="swatch" style="background: #1d6cba"></span> `#1d6cba` | Music of this instrument, and nothing else |
| `drums` | <span class="swatch" style="background: #ff94b8"></span> `#ff94b8` | <span class="swatch" style="background: #bd2f66"></span> `#bd2f66` | Music of this instrument, and nothing else |
| `keys` | <span class="swatch" style="background: #74d4cf"></span> `#74d4cf` | <span class="swatch" style="background: #0c7670"></span> `#0c7670` | Music of this instrument, and nothing else |

| Colour | Value | For |
| --- | --- | --- |
| `Gear.iron` | <span class="swatch" style="background: #0f0e12"></span> `#0f0e12` | Drawn devices, and nothing else |
| `Gear.metal` | <span class="swatch" style="background: #c9c6cf"></span> `#c9c6cf` | Drawn devices, and nothing else |
| `Gear.brass` | <span class="swatch" style="background: #b89a5e"></span> `#b89a5e` | Drawn devices, and nothing else |
| `Gear.leather` | <span class="swatch" style="background: #4a3528"></span> `#4a3528` | Drawn devices, and nothing else |
| `Gear.cloth` | <span class="swatch" style="background: #5b4a3a"></span> `#5b4a3a` | Drawn devices, and nothing else |
| `Gear.glow` | <span class="swatch" style="background: #ff8a3c"></span> `#ff8a3c` | Drawn devices, and nothing else |
| `Gear.slate` | <span class="swatch" style="background: #4d5866"></span> `#4d5866` | Drawn devices, and nothing else |
| `Gear.petrol` | <span class="swatch" style="background: #2f625f"></span> `#2f625f` | Drawn devices, and nothing else |
| `Gear.mustard` | <span class="swatch" style="background: #9a6a22"></span> `#9a6a22` | Drawn devices, and nothing else |
| `Gear.blood` | <span class="swatch" style="background: #8a2b33"></span> `#8a2b33` | Drawn devices, and nothing else |
| `Gear.midnight` | <span class="swatch" style="background: #3d4f8f"></span> `#3d4f8f` | Drawn devices, and nothing else |
| `Gear.plum` | <span class="swatch" style="background: #653f7d"></span> `#653f7d` | Drawn devices, and nothing else |
| `Gear.moss` | <span class="swatch" style="background: #46583a"></span> `#46583a` | Drawn devices, and nothing else |

| Text | Size | For |
| --- | --- | --- |
| `engraving` | 10, regular | The labels of the knobs on a drawn device |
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

Effects look like the real thing, because guitarists know their pedals by how they look. The
materials of `Gear` are only for these drawings, so they don't take a meaning away from another
colour. They look the same in the light theme, like the piano. A new pedal needs a paint and a picture made of bones.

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
| Boneshaker and the names of the pedals | Our names for effects. The usual term always stands next to them, like "Catacomb" and "Reverb". |
| Clip | A place with recordings. It holds one or more takes. |
| Pattern | Drum steps that repeat for some bars |
