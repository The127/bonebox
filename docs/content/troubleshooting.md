# Troubleshooting

bonebox tells you at the top of the window when it has a problem. Here is what to do.

## "This needs an audio interface. Plug it in with USB."

Without an audio interface you can play songs, edit them, export them and record keys.
Recording a guitar, a bass, a violin or a voice needs one, and so do the tuner and Capture.
bonebox doesn't use the microphone of the Mac, because that would howl through the speakers.

Turn the volume down and plug the interface in. bonebox connects to it by itself, and you hear
your guitar if Monitoring is on. If a song plays, it connects when the song stops.

## "Bonebox may not use the microphone"

Open System Settings, go to Privacy & Security and then Microphone, and turn bonebox on.
Then open it again. macOS can also ask again after an update.

## It's connected with Bluetooth

Bluetooth headphones are so slow that you can't play the guitar with them. While an audio
interface is plugged in, bonebox doesn't use them. Choose the Mac's speakers
or headphones with a cable as the sound output of the Mac, and click "Connect".

## "An audio device was unplugged" or "The sound output changed"

Plug it in again and click "Connect". bonebox waits for you, because new headphones could
be painfully loud. What you recorded until then is safe.

## You don't hear yourself

1. Look at the bar at the top right. If it doesn't move when you play, check the cable and
   the gain knob.
2. If bonebox says that there is a signal on the other input, click the button next to it.
3. Open the Sound tab and check that Monitoring is on and Volume is up.
4. Check that no other track has its S lit, because then you only hear that one.

## The microphone gives feedback

It hears the speakers. Turn Monitoring off, or use headphones.

## "This song was recorded at …, but the audio interface runs at …"

Open the app Audio MIDI Setup on your Mac, click the interface and choose the rate that
the message names. If no interface is plugged in, the output of the Mac changes to the rate
of the song by itself, and back when you close bonebox. You only see this message if the output
can't do that.

## The keys do something else than expected

On a keys track in Perform, the letters are [notes](keys.md). Press ++esc++ to get back to
Arrange.

## The AI tool doesn't know something that it should be able to do

After an update of bonebox, an AI tool that was already running still has the old connection.
In Claude Code, type `/mcp` and connect bonebox again. For other AI tools, restart them.

## Something else

[Open an issue](https://github.com/The127/bonebox/issues), and say what you did, what
happened and which Mac and audio interface you have.
