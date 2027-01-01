# About latency

Latency is the time between playing a note and hearing it. It goes through the cable into
the audio interface, over USB into the Mac, through the amp in the app, and back out to
the speakers. Every stop takes a few milliseconds.

On a MacBook Air with a Scarlett Solo it's about 20 ms together. Sound needs the same time
to travel seven metres, so it's like an amp on the other side of a room.

## Where the time goes

The app itself needs very little. It works in pieces of 64 samples, which is a bit more
than a millisecond. Without an audio interface, nobody plays a guitar through the app. Then it
works in pieces of 256 samples, so that the sound doesn't crackle when the Mac is busy.

The surprise is the speakers. For the ones in a MacBook Air, macOS reports about 13 ms.
Headphones with a cable avoid that part, so they're the easiest way to lower the latency.

Bluetooth is the opposite. It packs the sound, sends it and unpacks it, and that takes so
long that nobody can play a guitar through it. That's why bonebox refuses it while an audio
interface is connected, instead of letting you wonder why you can't keep time.

## Why your recordings are still in time

You play to what you hear, and what you hear is already late. If the app simply wrote down
when your note arrived, every recording would sit a little behind the drums.

bonebox knows the latency, so it moves each recording back by exactly that much. It ends up
where you heard yourself play it. The same is true for MIDI from the computer keyboard.

## Why the screen waits for the sound

The app computes the sound before you hear it. If the screen showed that moment, every note
would reach the line too early. bonebox holds the beat on the screen back until its sound
comes out of the speakers. In Perform, you can [move the notes](play-along.md) on top of that.

## How sure the number is

The Sound tab shows the latency. It's what macOS and the audio interface report, added up.
Nobody measured it with a microphone, so if a device reports a wrong number, bonebox can't
know.
