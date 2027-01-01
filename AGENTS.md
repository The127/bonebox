# AGENTS.md

How to work on bonebox as an AI. `CLAUDE.md` is a symlink to this file.
[README.md](README.md) says what the app is for and what it leaves out. Read it first.

## Who it's for

Someone sits on a chair with a guitar on their lap and wants to record an idea before it's
gone. They don't read instructions, have one hand free for a second, and don't care how
clever the code is. If a change doesn't help them, question it.

Three things must never happen, in this order: a recording gets lost, the sound cracks or
gets painfully loud, the app does something they didn't ask for.

## Words

Write simple technical English for the right audience. That means two things at once: short
sentences and plain grammar, but the correct technical terms of the people who read it.

- In the app and its documentation, the audience records music. They know a DAW. Write
  "Metronome", "Monitoring", "Stems" and "Latency". Don't invent an easier word like "Hear
  yourself" for a term that they know, because then they have to guess what it means.
- In the code, commits and this file, the audience writes software. Use the terms of the
  domain there too, and the same ones as in the app.
- Simple is about the sentence and not about the reader. Never talk down to anybody.
- Use one term for one thing everywhere: on the button, in the help, in the documentation
  and in the code. The list of our own terms is in
  [the style guide](docs/content/look.md#words).

## How to work here

1. Say what you understood and what you plan before you start. If the request is wrong or
   there is a better way, say so. If a detail is open, decide it and mention it.
2. Read the part that you change and what it touches, not everything. The table below
   says where things are.
3. Write the test first and see it fail. A bug gets a test that shows it before you fix it.
4. Work in small steps. Every commit is complete: code, tests, documentation.
5. Look at what you did. Tests don't see that a button is cut off. `just pictures` takes
   pictures of the real app without an audio interface. Open the ones that you changed,
   also `small.png`, which has the smallest window.
6. Say what you couldn't check. You can't hear, and you have no guitar. "The tests pass" isn't
   "it sounds right", so ask someone to listen.
7. In the end, say what is done, where to look, and what was unexpected. If something
   failed or was left out, say that first.

If you find another bug on the way, fix it in its own commit or tell about it. If a test
fails only sometimes, it's a bug too, in the test or in the app. Find out which one, and
don't just run it again.

Don't guess how Core Audio, SwiftUI or a library behaves. Measure it, or write a small
program that tries it. Three times it was different from what everyone expects: the
synthesizer of macOS crashes on two threads, the speakers of a MacBook need 13 ms, and
shadows ignore the scale of a drawing.

## Things to be careful with

- `~/Music/Bonebox` has real songs. Never test with them. Copy them first, and work on the
  copy.
- If bonebox is running, someone may be recording. Ask before you close it.
- The repository is public. Don't put in songs, names, paths or anything else of the person
  you work for. The song for the pictures is in `app/demo`, and the one that comes with the app
  in `crates/studio/demo`.
- Never look for keys or passwords, and never open one that somebody gives you. Pipe it to
  where it belongs.
- Don't copy code or sounds from other projects without asking, not even from the owner's
  own. Check the license of everything that you add, and see "Licenses" below.
- Publishing a release needs a clear yes from the owner.
- Texts are for people. Never mention an AI in code, commits or documentation, and leave
  out what only made sense in your conversation.

## Where things go

| You want to | Go to |
| --- | --- |
| Let the app do something new | `Command` in `crates/studio`, then a button in `app` |
| Let an AI change something | `Change` in `crates/studio/src/edit.rs` |
| Show something that the app knows | `Status` in `crates/studio/src/status.rs`, then `Studio.swift` |
| Change how it looks | `app/look/tokens.json` and `app/Sources/BoneboxLook` |
| Change a view | `app/Sources/BoneboxWindow` |
| Change the sound | `amp.rs`, `boneshaker.rs`, `pedals.rs` and `dynamics.rs` in `crates/engine/src`, and read "The song file" about models |
| Add an effect | `EffectKind` in `crates/project/src/effect.rs`, then `DeviceKind` in `crates/engine/src/chain.rs` |
| Save something new | `crates/project/src/file/v6.rs`, and read "The song file" |
| Explain something | `docs/content` |

## Code structure

- `crates/engine` talks to Core Audio, runs the amp and plays recordings. It knows
  nothing about songs or windows.
- `crates/project` has the song with its tracks, the undo tree and the files on disk.
- `crates/drums` has the drum kits. It turns a drum track into one recording
  before it plays, so the audio thread has nothing more to do.
- `crates/notes` reads MIDI files, finds the frets for a tab and writes sheet music.
- `crates/synth` plays notes with the synthesizer of macOS, like the drums before
  the song starts and never on the audio thread. That synthesizer crashes if two
  threads use it at once, so everything goes through one lock.
- `crates/export` writes sound files. MP3 comes from LAME, which is under the LGPL.
- `crates/studio` has every command the app knows. A command can be refused.
- `crates/remote` lets another program on the same Mac work on the open song, over a
  socket that only the same user can open.
- `crates/mcp` is the helper that AI tools start. It speaks the Model Context Protocol and
  passes each request on through `remote`. Claude Code cuts a description after 4,096
  characters, and a test checks that.
- `crates/ffi` passes commands, the status and the song to Swift as JSON.
- `app` is the SwiftUI window. It draws the status and sends commands. Every
  decision belongs in `studio`, so that AI tools can do the same as the window.
  `BoneboxLook` has the components, `BoneboxWindow` the views, `Bonebox` starts the app
  and `Pictures` takes pictures of it.

A new command goes into `Command` in `crates/studio` first and then into the
window.

`unsafe` is only allowed in `coreaudio`, `synth`, `export` and `ffi`, and every use says why it is
safe.

## The audio thread

`on_block` in `crates/engine/src/coreaudio/io.rs` runs hundreds of times a
second and has about a millisecond each time. Code that it calls never
allocates memory, takes a lock, reads a file or logs. Share values with it
through the atomics in `controls.rs` and `chain.rs`, or send it over the queue in `deck.rs`. A
test fails if a block allocates memory.

## Recording

The input always goes to a tape that holds the last five minutes. A recording is
a range of tape frames, shifted by the delay so that it lies where the player
heard it. Recordings are stored without the amp. Never change or delete one, and
never write a take in another way.

## The song file

People keep their songs for years, so this is the hardest thing to change later.
`docs/content/song-file.md` describes the format and what we promise about it.

`crates/project/src/file` has types only for the file. A change to `Song` never changes
the file by itself. If something new has to be saved:

1. Add a field with `#[serde(default)]`, or a new `kind` of item or device, in `v6.rs`.
   Every object keeps an `extra` field, which saves what a newer version wrote.
2. If a song sounds wrong without it, write its name into `needs` for the songs that use it,
   and add the name to `ABILITIES`. An older app then opens such a song only to play it.
3. If the sound of an amp or an effect changes, give it a new `model` and keep the old one.
4. Only if none of this works, make a new format. Leave `v6.rs` as it is, turn it into the
   next one like `v5.rs` does, and add an example to `file/songs`.

Never change the files in `file/songs`. They stand for the songs that people have.

## The window

Read [the style guide](docs/content/look.md) before you change a view. It has the rules,
the components and the words. In short: use what is in `BoneboxLook`, and if something is
missing, add it there and to `Gallery`. `just lint` refuses colours and sizes in a view.

Whatever changes all the time, like the beat, the levels and the value of a slider, is not
in `status` in `AppModel.swift` but next to it, and a small view of its own shows it.
Otherwise the whole window is drawn again each time, and the song stutters.

Esc always goes one step back. `stepBack` in `AppModel.swift` knows the order, so add
new views and popovers there.

All single keys rest while the cursor is in a text field. `Typing.swift` does that for
every field, so a new one needs nothing.

## Tests

A unit test sits next to the code, tests one thing and marks `// arrange`,
`// act` and `// assert`. Leave out `// arrange` if there is nothing to set up.

The tests need no audio devices. If you change `coreaudio`, also run `just delay`
with an audio interface connected.

The studio takes its time from a `Clock`. In its tests, time only goes on when the test
waits, and the audio goes on with it. Never use `Instant::now` or `sleep` there.

## Checking your work

The tools come from [mise](https://mise.jdx.dev). If `just` isn't on your PATH, write
`mise exec -- just ci`.

| Command | What it does |
| --- | --- |
| `just ci` | Every check. Run it before you call a change done. |
| `just lint`, `just test` | The quick ones. The commit hook runs them too. |
| `just pictures` | Pictures of the app in `target/pictures` |
| `just run` | Builds the app and opens it |
| `just docs` | Shows the documentation while you write |
| `just docs-pictures` | Takes the pictures of the documentation again |
| `just look` | Writes the colours and sizes for the app and the site |

Never skip the commit hook with `--no-verify`.

The app builds with Apple's command line tools and without Xcode. SwiftUI's `@State` needs a
macro that only Xcode has, so keep state in an `@Observable` model.

## Commits

A commit message is one line, `type(scope): description`, lowercase, without a
trailing period, with the crate or `app` as the scope. Sign it off with
`git commit -s`.

## Documentation

The pages are in `docs/content` and get published when they change on `main`. If a change
can be seen in the app, change its page in the same commit. Each page does one thing:

- `first-song.md` is a lesson. It has one path that always works, and no choices.
- The guides solve one problem each. They don't explain more than the reader needs.
- `shortcuts.md`, `tracks.md` and `files.md` are for looking something up.
- `delay.md` and `architecture.md` explain why something is the way it is.
- `look.md` and `song-file.md` are the rules for people who change bonebox.

The pictures come from `just docs-pictures`. Take them again if the window changed.

## Decisions

- The app opens ready to record. There is no dialog for a new project, and Record,
  Stop and Capture each work with one key, because your hands are on the
  instrument.
- A recording is never overwritten or deleted, not by you by accident and not by
  an AI. An edit only changes which part of it plays when.
- A section moves with everything in it. A repeated chorus can be linked, so that
  a change in one changes the other.
- Drums and keyboard parts stay notes that you can edit. A drum hit keeps its exact
  time and strength, and the step grid is only one way to show it. E-drums need
  that, because nobody plays exactly on the grid.
- The effects of a track are a simple chain. A sound can't split into two paths yet.
- Undo brings back everything in the song, also a knob, the volume and the tuning. Dragging a
  slider is one step. It leaves the input and Monitoring alone, because they belong to your
  room, and a microphone could howl.
- While the app runs, undo is a tree. If you undo and try something else, you can
  still go back to the first attempt.
- A song is a folder with WAV files and one JSON file with the current state.
- Beats and seconds are separate types in the code, so they can't be mixed up.
- AI tools connect over the Model Context Protocol, through a small helper that
  Claude Code starts. It opens no network port. One edit by an AI is one step
  to undo, and it can have many changes. It never overwrites a value that somebody changed
  after the AI saw it. It can't turn up the volume or the gain by more than 2, and it
  can't play, record or open a song. An AI can't change anything while you record.
- The Boneshaker is a capture for [Neural Amp
  Modeler](https://www.neuralampmodeler.com), and plays through the `nam-rs` library. It costs
  a lot of time on the audio thread, so only 3 tracks can use it.
- The pedals are put together from the parts of the `fundsp` library.

## Licenses

`app/licenses/make-licenses.py` writes the list that the app shows, on every build. It
asks Cargo what is in the app and fails if a text or a name is missing. If you add
something that isn't a crate, like a sound or a font, add it there and to
`docs/content/licenses.md`.

## Releases

- Work goes straight to `main`. release-please keeps a pull request open that raises the
  version and writes the changelog. Merging it builds the app, signs its checksum,
  publishes it and updates the cask in `The127/homebrew-tap`.
- The changelog is made of the `feat` and `fix` commits, so a commit message has to make
  sense to someone who only uses the app.
- The workflows run on GitHub's machines. The repository is public, so a pull request
  could run any code on a machine of our own. A Mac there can take a few minutes to
  start.
