# Work on bonebox

You need a Mac with an M series chip and macOS 26 or later, Apple's command line tools and
[mise](https://mise.jdx.dev). You don't need Xcode.

First, get the code and install the tools and the commit hooks:

```sh
git clone https://github.com/The127/bonebox.git
cd bonebox
mise trust
mise install
mise exec -- just setup
```

Then build and open the app:

```sh
mise exec -- just run
```

Note that macOS asks for the microphone again after every build that changed the app,
because the build isn't signed with a developer account.

## Check your work

```sh
mise exec -- just ci
```

This runs the linters, the tests, the license check and the build. The tests need no audio
interface. The commit hooks run most of it too.

## See what you changed

```sh
mise exec -- just pictures
```

This takes a picture of every important view, with a demo song, and puts them into
`target/pictures`. You don't need an audio interface. The colours, texts and components are
in [How bonebox looks](look.md).

## Work on these pages

```sh
mise exec -- just docs
```

This opens the documentation at `localhost:8000` and builds it again whenever you save. The
pages are in `docs/content`, and the look is in `docs/content/stylesheets/bonebox.css`.

## Send a change

A new feature is only done when someone can use it without reading anything. The first test
is to record a riff and put drums under it. If you have to stop and search, the app is
wrong.

[AGENTS.md](https://github.com/The127/bonebox/blob/main/AGENTS.md) explains the parts of
the code and the rules for the audio thread. Sign off your commits with `git commit -s`,
and write their messages as [Conventional Commits](https://www.conventionalcommits.org),
like `fix: ...`.
