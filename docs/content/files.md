# Files and limits

## Where your songs are

Every song is a folder in `Music/Bonebox`:

| Path | What it is |
| --- | --- |
| `project.json` | [The song](song-file.md): tracks, takes, notes, beats and sections |
| `takes/` | Your recordings as WAV files, without the amp |
| `samples/` | Drum sounds that you added |
| `backups/` | How the song was the last five times that you opened it |

Songs save themselves. To back up a song or take it to another Mac, close bonebox and copy
its folder. bonebox never deletes a recording, also when you take it out of the song.

A newer version of bonebox opens all your old songs. An older version opens newer songs
too, as far as it can, and leaves alone what it doesn't know.

## If a song is damaged

bonebox takes the newest backup and tells you. The damaged file stays in the folder as
`project.damaged.json`.

To go back to an older state yourself, first close bonebox. Then copy a file from
`backups` over `project.json`. `1.json` is the newest one.

## Undo

Undo goes back to when you opened the song. It ends when you close the app or open another
song. It doesn't change volume, gain and other settings of a track.

## Limits

| What | Limit |
| --- | --- |
| Tracks | 16 |
| Sections | 20 starts |
| Speed | 40 to 240 BPM, one for the whole song |
| Time signature | 4/4 |
| Loop | 1 to 64 bars |
| "Keep the last" | 5 minutes |
| Beat of the drums | 1 or 2 bars, in sixteenths |
| MIDI files | Notes, instruments and speed |
| Sheet music | Sixteenths. Triplets look wrong. |

bonebox works without the internet. It has no account and sends nothing.
