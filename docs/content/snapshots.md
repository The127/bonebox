# Snapshots

A snapshot is a state of the song that you can come back to. Take one before you try
something that could go wrong, like a new chorus or another mix.

Press ++cmd+s++. The snapshot is saved at once. Type a name for it, or just go on.

![The list of snapshots](images/snapshots.png#only-dark){ width="460" }
![The list of snapshots](images/light/snapshots.png#only-light){ width="460" }

Songs save themselves all the time, so you never need ++cmd+s++ to save your work.

## Go back to a snapshot

Press ++shift+cmd+s++, and click "Restore" next to the snapshot. ++cmd+z++ takes you back.

bonebox also saves the state from right before as "Before last restore". It's still there after
you close the app, when undo is gone. It has the input and Monitoring of the tracks too, which
undo doesn't change.

## What is in a snapshot

Everything except the recordings themselves: tracks, takes, MIDI, patterns, sections, tempo
and track settings. Recordings never change and never get deleted, so the snapshot only
remembers which ones it uses. That's why it takes no time and almost no space.

If you delete a snapshot, its file moves to `snapshots/deleted` in the
[folder of the song](files.md).
