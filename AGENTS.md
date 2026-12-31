# AGENTS.md

Instructions for AI coding tools working on bonebox. `CLAUDE.md` is a symlink to
this file. [README.md](README.md) says what the app is for and what it leaves
out. Read it first.

## Code structure

- `crates/engine` talks to Core Audio and runs the amp. It knows nothing about
  songs or windows.
- `crates/studio` has every command the app knows. A command can be refused.
- `crates/ffi` passes commands and the status to Swift as JSON.
- `app` is the SwiftUI window. It draws the status and sends commands. Every
  decision belongs in `studio`, so that AI tools can do the same as the window.

A new command goes into `Command` in `crates/studio` first and then into the
window.

## The audio thread

`on_block` in `crates/engine/src/coreaudio/io.rs` runs hundreds of times a
second and has about a millisecond each time. Code that it calls never
allocates memory, takes a lock, reads a file or logs. Share values with it
through the atomics in `controls.rs`. A test fails if the amp allocates memory.

`unsafe` is only allowed in `coreaudio` and `ffi`, and every use says why it is
safe.

## Tests

A unit test sits next to the code, tests one thing and marks `// arrange`,
`// act` and `// assert`. Leave out `// arrange` if there is nothing to set up.

The tests need no audio devices. If you change `coreaudio`, also run `just delay`
with an audio interface connected.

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
