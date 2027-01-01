# Licenses

bonebox is free software under the
[LGPL 3.0](https://github.com/The127/bonebox/blob/main/COPYING.LESSER) or any later
version. You may use it, change it and pass it on.

The license only covers the app. Your songs and everything you export belong to you, and
you can do with them what you want, also sell them.

## What is in it

| Part | License | What it does |
| --- | --- | --- |
| [LAME](https://lame.sourceforge.io) | LGPL 2.0 or later | Writes MP3 files |
| [Big Rusty Drums](https://github.com/sfzinstruments/karoryfer.big-rusty-drums) by Karoryfer Samples | CC0 | The sounds of both drum kits |
| [Obsidian capture](https://github.com/sdatkinson/NeuralAmpModelerPlugin) by Steven Atkinson | MIT | The sound of the Boneshaker |
| [GuitarSet](https://doi.org/10.5281/zenodo.3371780) by Qingyang Xi, Rachel Bittner, Johan Pauwels, Xuzhou Ye and Juan Pablo Bello | CC BY 4.0 | The numbers that decide how a tab is played were learned from it. The recordings aren't in the app. |
| [Rust standard library](https://www.rust-lang.org) | MIT | The base of everything but the window |
| Rust libraries | MIT, Apache 2.0, LGPL 3.0 and Unlicense | Effects, sound files, MIDI files, Core Audio and more |

The full list with all names and texts is in the app. Open the Bonebox menu at the top left
of the screen and choose Licenses.

The sounds for keys belong to macOS and aren't part of bonebox.

## The source code of LAME

bonebox uses LAME without changes. Its source code is attached to every
[release](https://github.com/The127/bonebox/releases) as `lame-source.tar.gz`. If you want
the app with another version of LAME, change it in the
[code of bonebox](https://github.com/The127/bonebox) and
[build it yourself](development.md).
