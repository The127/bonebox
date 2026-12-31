# AGENTS.md

Instructions for AI coding tools working on bonebox. `CLAUDE.md` is a symlink to
this file. [README.md](README.md) says what the app is for and what it leaves
out. Read it first.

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
- `crates/ffi` passes commands, the status and the song to Swift as JSON.
- `app` is the SwiftUI window. It draws the status and sends commands. Every
  decision belongs in `studio`, so that AI tools can do the same as the window.

A new command goes into `Command` in `crates/studio` first and then into the
window.

## The audio thread

`on_block` in `crates/engine/src/coreaudio/io.rs` runs hundreds of times a
second and has about a millisecond each time. Code that it calls never
allocates memory, takes a lock, reads a file or logs. Share values with it
through the atomics in `controls.rs`, or send it over the queue in `deck.rs`. A
test fails if a block allocates memory.

## Recording

The input always goes to a tape that holds the last five minutes. A recording is
a range of tape frames, shifted by the delay so that it lies where the player
heard it. Recordings are stored without the amp. Never change or delete one, and
never write a take in another way.

## The song file

`project.json` has a format number. A new field with `#[serde(default)]` is fine.
If you change anything else, raise the number and keep reading every older format, because people have recordings in them. Each
old format has its own types and a test in `crates/project/src/folder.rs`.

## The window

People use it on a trackpad with an instrument in their hands. Every action that
belongs to playing has a single key, and its button is at least 44 points high.
Show only what belongs to what the user is doing or clicked, at most one click
deep. A problem is always visible.

Whatever changes all the time, like the beat and the levels, is not in `status` in
`AppModel.swift` but next to it. Otherwise the whole window is drawn 30 times a second.

Esc always goes one step back. `stepBack` in `AppModel.swift` knows the order, so add
new views and popovers there.

All single keys rest while the cursor is in a text field. `Typing.swift` does that for
every field, so a new one needs nothing.

`unsafe` is only allowed in `coreaudio`, `synth`, `export` and `ffi`, and every use says why it is
safe.

## Tests

A unit test sits next to the code, tests one thing and marks `// arrange`,
`// act` and `// assert`. Leave out `// arrange` if there is nothing to set up.

The tests need no audio devices. If you change `coreaudio`, also run `just delay`
with an audio interface connected.

- The studio takes its time from a `Clock`. In its tests, time only goes on when the test
  waits, and the audio goes on with it. Never use `Instant::now` or `sleep` there.

## Checking your work

`just ci` runs every check. Run it before you call a change done. The commit hook
runs the linters and the tests. Never skip it with `--no-verify`.

The app builds with Apple's command line tools and without Xcode. SwiftUI's
`@State` needs a macro that only Xcode has, so keep state in an `@Observable`
model.

## Commits

A commit message is one line, `type(scope): description`, lowercase, without a
trailing period, with the crate or `app` as the scope. Sign it off with
`git commit -s`.

## Releases

- Work goes straight to `main`. release-please keeps a pull request open that raises the
  version and writes the changelog. Merging it builds the app, signs its checksum,
  publishes it and updates the cask in `The127/homebrew-tap`.
- The changelog is made of the `feat` and `fix` commits, so a commit message has to make
  sense to someone who only uses the app.
- The workflows run on GitHub's machines. The repository is public, so a pull request
  could run any code on a machine of our own. A Mac there can take a few minutes to
  start.
