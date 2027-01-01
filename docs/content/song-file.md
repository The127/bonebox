# The song file

Every song has a file called `project.json`. You never need it to use bonebox. This page
is for people who want to read or write songs with their own tools.

It's plain JSON. This is a short song:

```json
{
  "format": 6,
  "app": "0.1.0",
  "needs": [],
  "last_id": 3,
  "tempo": [{ "at": 0.0, "bpm": 92.0 }],
  "meter": [{ "at": 0.0, "beats": 4, "unit": 4 }],
  "media": { "takes/0001.wav": { "rate": 48000.0 } },
  "sections": [{ "number": 1, "at": 32.0, "name": "Chorus" }],
  "tracks": [
    {
      "id": 1,
      "name": "Guitar",
      "for": "guitar",
      "chain": [{ "id": "amp", "kind": "amp", "model": "guitar-1", "gain": 5.0 }],
      "items": [
        {
          "id": 2,
          "kind": "audio",
          "playing": 3,
          "takes": [
            { "id": 3, "media": "takes/0001.wav", "at": 32.0, "first_frame": 0, "frames": 96000 }
          ]
        }
      ]
    }
  ]
}
```

## What is in it

| Field | What it is |
| --- | --- |
| `format` | The number of the format. It only changes if an older app can't read the file at all. |
| `app` | The version of bonebox that saved it |
| `needs` | What an app has to know to play the song right |
| `last_id` | The highest `id` so far. An `id` is never used twice. |
| `tempo`, `meter` | The speed and the time signature, each from a place on |
| `media` | Every sound file, by its path in the folder of the song |
| `sections` | Where the parts of the song start |
| `tracks` | The tracks from top to bottom |

`at` and `length` count quarter notes from the start of the song. They are never seconds.

A track has two lists. In both, `kind` says what a thing is:

| List | What it holds | Kinds |
| --- | --- | --- |
| `items` | What is on the timeline | `audio`, `notes`, `beat` |
| `chain` | What makes the sound, in order | `general_midi`, `drum_kit`, `amp`, `effect` |

A voice can also have `lyrics`, line by line. `at` is where a line starts, and `words` has single
words that somebody moved. Both are missing until somebody sets them:

```json
"lyrics": [{ "text": "[Chorus]" }, { "text": "leave it on", "at": 32.0, "words": [{ "word": 2, "at": 34.5 }] }]
```

`mixer`, `input`, `tuning` and `plays_notes` are the settings of a track. They are missing
until somebody changes one.

An `effect` looks like this. Its `knobs` go from 0 to 10, and `on` is missing if it's on:

```json
{ "id": "7", "kind": "effect", "model": "delay-1", "on": false, "knobs": { "time": 6.0, "feedback": 4.0, "mix": 3.0 } }
```

An `amp` can have `on` and `knobs` too. If a song has an effect, or a track without an amp,
`needs` has `effects`.

## What bonebox promises

- Every version opens the songs of all versions before it.
- If bonebox finds a field or a kind that it doesn't know, it leaves it in the file. You
  see a note that something is missing on the screen.
- If `needs` has something that it doesn't know, you can play the song but not change it.
- The sound of a `model` stays the same. A better one gets a new name.

This also means that you can add fields of your own, and bonebox keeps them. Start their
names with `x_`, so that they never clash with ours.
