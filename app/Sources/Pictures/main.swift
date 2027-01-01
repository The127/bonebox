import AppKit
import BoneboxLook
import SwiftUI

@testable import BoneboxWindow

// Takes a picture of every important view, with a demo song and without an audio
// interface. Look at them after every change in the window. Run it with `just pictures`, or with
// `just pictures target/light light` for the light theme.

let arguments = CommandLine.arguments
let output = URL(filePath: arguments[1])
let demo = URL(filePath: arguments[2])
let library = FileManager.default.temporaryDirectory.appending(path: "bonebox-\(UUID())")
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
NSApplication.shared.setActivationPolicy(.accessory)
// What the last run left switched on must not show up in the pictures.
for key in ["readsLyrics", "readsSheet"] { UserDefaults.standard.removeObject(forKey: key) }
let theme = arguments.count > 3 ? Theme(rawValue: arguments[3])! : .dark
NSApplication.shared.appearance = theme.appearance
defer { try? FileManager.default.removeItem(at: library) }

@MainActor
func picture(_ name: String, of view: some View, width: Double? = nil, height: Double? = nil) {
    // Outside of the screen, so that nobody is disturbed.
    let window = NSWindow(
        contentRect: CGRect(x: -6000, y: 0, width: width ?? 100, height: height ?? 100),
        styleMask: width == nil
            ? [.borderless]
            : [.titled, .closable, .resizable, .miniaturizable, .fullSizeContentView],
        backing: .buffered, defer: false)
    window.titlebarAppearsTransparent = true
    window.titleVisibility = .hidden
    window.contentViewController = NSHostingController(rootView: view)
    if let width, let height { window.setContentSize(CGSize(width: width, height: height)) }
    window.orderFrontRegardless()
    RunLoop.main.run(until: .now + 0.8)
    let whole = window.contentView!.superview!
    let image = whole.bitmapImageRepForCachingDisplay(in: whole.bounds)!
    whole.cacheDisplay(in: whole.bounds, to: image)
    let png = image.representation(using: .png, properties: [:])!
    try! png.write(to: output.appending(path: "\(name).png"))
    window.orderOut(nil)
    print(name)
}

@MainActor
func window(_ name: String, _ model: AppModel, isSmall: Bool = false) {
    let (width, height) = isSmall ? (1100.0, 620.0) : (1360.0, 850.0)
    picture(name, of: SongWindow(model: model), width: width, height: height)
}

/// Something like the wave of a guitar.
func take(_ id: Int, at beat: Double, gain: Double) -> Song.Take {
    let peaks = (0..<700).map { index in
        let since = Double(index % 11) / 11
        let accent = 0.55 + 0.45 * abs(sin(Double(index / 11) * 1.7 + gain * 3))
        let grain = 0.8 + 0.2 * sin(Double(index) * 2.3)
        return Float(min(gain * accent * grain * (1 - since * 0.75), 1))
    }
    return Song.Take(id: id, startBeat: beat, beats: 32, peaks: peaks, missing: false)
}

@MainActor
func show() {
    picture("look", of: Gallery())
    let model = AppModel(library: library)

    func track(_ name: String) -> Int { model.status!.tracks.first { $0.name == name }!.id }
    /// As if someone played, with the recordings that the demo doesn't have.
    func play(beat: Double? = nil, change: @escaping (inout Status) -> Void = { _ in }) {
        var clips: [Int: [Song.Clip]] = [:]
        if model.status!.tracks.count > 1 {
            clips[track("Rhythm guitar")] = [
                Song.Clip(
                    id: 900, playing: 903,
                    takes: [
                        take(901, at: 64, gain: 1.35), take(902, at: 64, gain: 0.5),
                        take(903, at: 64, gain: 0.75),
                    ])
            ]
            clips[track("Bass")] = [
                Song.Clip(id: 910, playing: 911, takes: [take(911, at: 32, gain: 0.6)]),
                Song.Clip(id: 912, playing: 913, takes: [take(913, at: 64, gain: 0.6)]),
            ]
        }
        model.pretend(beat: beat, level: 0.22, clips: clips) { status in
            status.connected = Status.Connected(
                interface: "Scarlett Solo 4th Gen", output: "MacBook Air Speakers",
                inputLevels: [0.2, 0], outputLevel: 0.2, delay: .init(totalMs: 19.7))
            status.capturableSeconds = 42
            change(&status)
        }
    }

    model.pretend { status in
        status.connected = Status.Connected(
            interface: nil, output: "MacBook Air Speakers",
            inputLevels: [0, 0], outputLevel: 0, delay: .init(totalMs: 15.2))
    }
    window("no-interface", model)

    play { $0.capturableSeconds = nil }
    window("empty", model)

    model.importSong(demo)
    model.send(.renameSong("Demo song"))
    let sections = [
        (0, "Intro"), (8, "Verse"), (16, "Chorus"), (24, "Bridge"), (32, "Verse"),
        (36, "Chorus"), (44, "Outro"),
    ]
    for (bar, name) in sections {
        model.send(.setPlayhead(bar: bar))
        model.addSection()
        model.nameSection(name)
    }
    model.go(to: model.sections[2])
    model.pointsPerBeat = 17
    model.select(track: track("Rhythm guitar"))
    play(beat: 70)
    window("song", model)
    window("small", model, isSmall: true)
    let guitar = track("Rhythm guitar")
    model.send(.setAmp(track: guitar, .boneshaker1))
    for kind in [EffectKind.overdrive, .delay, .reverb] { model.add(effect: kind) }
    let delay = model.track!.effects.first { $0.kind == .delay }!
    model.send(.setEffectOn(track: guitar, delay.id, false))
    model.choose(effect: 0)
    model.open(.effects)
    play(beat: 70)
    window("effects", model)
    window("effects-small", model, isSmall: true)
    model.send(.undo)
    model.send(.undo)
    model.send(.undo)
    for kind in [EffectKind.gate, .compressor, .distortion, .chorus] { model.add(effect: kind) }
    model.send(.setAmp(track: guitar, .guitar2))
    play(beat: 70)
    window("pedals", model)
    picture("add-effect", of: AddEffectPopover(model: model))
    play(beat: 70) { $0.aiEdit = "AI changed Wishbone on Rhythm guitar." }
    window("ai-edit", model)
    window("ai-edit-small", model, isSmall: true)
    model.pretend { $0.aiEdit = nil }
    model.select(clip: 900, on: model.track!)
    play(beat: 70)
    window("takes", model)

    model.room = .perform
    play(beat: 70.5)
    window("play", model)
    window("play-small", model, isSmall: true)
    picture("timing", of: TimingPopover(model: model))
    play(beat: 70.5) { ($0.activity, $0.capturableSeconds) = (.recording, nil) }
    window("record", model)
    play(beat: 61.2) { ($0.activity, $0.capturableSeconds) = (.countingIn, nil) }
    window("count-in", model)
    model.pretend { $0.activity = .stopped }

    model.send(.setInstrument(track: track("Lead guitar"), .voice))
    let singer = model.status!.tracks.first { $0.name == "Lead guitar" }!
    model.room = .arrange
    model.select(track: singer.id)
    model.open(.lyrics)
    play(beat: 69)
    window("lyrics-empty", model)
    model.lyricsDesk.text = """
        [Verse]
        the kettle sings at seven (at seven)
        and nobody is home

        [Chorus]
        rattle on, rattle on (rattle on)
        every bone knows the song
        rattle on, darling
        we have danced all along
        """
    model.lyricsDesk.save()
    play(beat: 69)
    window("lyrics-edit", model)
    window("lyrics-edit-small", model, isSmall: true)
    model.lyricsDesk.pick(2, in: model.lyricsDesk.line!)
    model.pointsPerBeat = 60
    window("lyrics-word", model)
    model.pointsPerBeat = 17
    model.lyricsDesk.isLarge = true
    window("lyrics-large", model)
    window("lyrics-large-small", model, isSmall: true)
    model.lyricsDesk.isLarge = false
    model.lyricsDesk.toggleTapping()
    window("lyrics-tap", model)
    model.lyricsDesk.stop()
    model.room = .perform
    play(beat: 69)
    window("lyrics", model)
    window("lyrics-small", model, isSmall: true)
    play(beat: 69) { ($0.activity, $0.capturableSeconds) = (.recording, nil) }
    window("lyrics-record", model)
    model.pretend { $0.activity = .stopped }
    model.show(.score, on: singer)
    window("lyrics-score", model)
    model.show(.lyrics, on: singer)
    model.select(track: guitar)
    play(beat: 69)
    window("lyrics-guitar", model)
    window("lyrics-guitar-small", model, isSmall: true)
    model.send(.setLyrics(track: singer.id, ""))
    model.send(.setInstrument(track: singer.id, .guitar))

    model.room = .arrange
    play { status in
        let strings = [("E", 2, true), ("A", 2, true), ("D", 3, false), ("G", 3, false)]
        status.tuner = Status.Tuner(
            instrument: .guitar, tuning: .standard,
            tunings: [.standard, .halfStepDown, .wholeStepDown, .dropD, .dropC],
            strings: (strings + [("B", 3, false), ("E", 4, false)]).map {
                .init(name: $0.0, octave: $0.1, inTune: $0.2)
            }, heard: .init(string: 2, cents: -18), held: nil)
    }
    window("tuner", model)
    model.pretend { $0.tuner = nil }

    model.go(to: model.sections[0])
    model.select(track: track("Piano"))
    model.room = .perform
    // Q, E and T on every keyboard.
    for key: UInt16 in [12, 14, 17] {
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0,
            context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false,
            keyCode: key)!
        _ = model.playPiano(event)
    }
    play(beat: 0)
    window("piano", model)
    model.room = .arrange

    model.go(to: model.sections[2])
    model.select(track: track("Lead guitar"))
    model.pianoRoll.isOpen = true
    play(beat: 64)
    window("piano-roll", model)
    window("piano-roll-small", model, isSmall: true)
    let edited = model.pianoRoll.notes.filter { (68..<72).contains($0.beat) }
    model.pianoRoll.select(edited, andKeep: [])
    window("piano-roll-selected", model)
    _ = model.pianoRoll.stepBack()
    model.pianoRoll.isOpen = false

    model.go(to: model.sections[1])
    model.select(track: track("Drums"))
    play()
    window("drums", model)

    model.pretend { $0.problem = "No audio interface found. Plug it in with USB." }
    window("problem", model)

    (model.exportScope, model.exportFormat) = (.stems, .wav)
    picture("export", of: ExportPopover(model: model))
    picture("add-track", of: AddTrackPopover(model: model))
    for name in ["Before the solo", "Long chorus", ""] {
        model.takeSnapshot()
        model.typedSnapshot = name
        model.renameSnapshot()
    }
    model.takeSnapshot()
    picture("snapshots", of: SnapshotsPopover(model: model))
    model.openTempo()
    picture("speed", of: TempoPopover(model: model))
    model.showsTempo = false

    for instrument in [Instrument.voice, .keys, .guitar] { model.add(instrument) }
    model.select(track: track("Piano"))
    play(beat: 70)
    window("many-tracks", model)
    window("many-tracks-small", model, isSmall: true)
    model.add(.voice)
    window("many-tracks-end", model)

    model.openDemoSong()
    model.select(track: track("Rhythm guitar"))
    model.open(.effects)
    play(beat: 50)
    window("demo-song", model)
}

show()
