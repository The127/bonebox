import CBonebox
import Foundation

/// The commands of `crates/studio`.
enum Command: Encodable {
    case connect, record, play, stop, capture, undo, redo, newSong, openDemoSong, toggleMarker
    case goToMarker(Int)
    case nameMarker(Int, String)
    case setPlayhead(bar: Int)
    case setLoop(bars: Int?)
    case setTempo(Double)
    case setMetronome(Bool)
    case setTuner(Bool)
    case chooseTake(clip: Int, take: Int)
    case removeClip(Int)
    case openSong(String)
    case renameSong(String)
    case importSong(path: String, name: String)
    case importNotes(track: Int, path: String)
    case export(ExportWhat, SoundFormat, path: String)
    case endExport
    case closeNote
    case setLyrics(track: Int, String)
    case startLyric(track: Int, line: Int)
    case putWord(track: Int, line: Int, word: Int, beat: Double)
    case moveWord(track: Int, line: Int, word: Int, notes: Int)
    case releaseWord(track: Int, line: Int, word: Int)
    case takeSnapshot
    case restoreSnapshot(String)
    case renameSnapshot(String, to: String)
    case deleteSnapshot(String)
    case pressKey(track: Int, pitch: Int, strength: Double)
    case releaseKey(pitch: Int)
    case removeNotes(track: Int)
    case editNotes(track: Int, remove: [RollNote], add: [RollNote])
    case quantizeNotes(track: Int, [RollNote], grid: Double, strength: Double)
    case setMidiPlayback(track: Int, Bool)
    case setProgram(track: Int, Int)
    case setInstrument(track: Int, Instrument)
    case holdString(Int?)
    case setTuning(track: Int, Tuning)
    case addTrack(Instrument)
    case removeTrack(Int)
    case chooseTrack(Int)
    case setGain(track: Int, Float)
    case setVolume(track: Int, Float)
    case setAmp(track: Int, Amp)
    case addEffect(track: Int, EffectKind)
    case removeEffect(track: Int, Int)
    case moveEffect(track: Int, Int, to: Int)
    case setEffectOn(track: Int, Int, Bool)
    case setKnob(track: Int, effect: Int, String, Float)
    case setInput(track: Int, Socket)
    case setMonitoring(track: Int, Bool)
    case setMuted(track: Int, Bool)
    case setSolo(track: Int, Bool)
    case focus(Int?)
    case addGroove(track: Int, bar: Int, bars: Int, like: Int?)
    case setGrooveBars(groove: Int, Int)
    case setPatternBars(groove: Int, Int)
    case setStyle(groove: Int, Style)
    case setHit(groove: Int, Drum, beat: Double, strength: Double)
    case setKit(track: Int, KitName)
    case loadSample(track: Int, Drum, path: String)
    case removeSample(track: Int, Drum)
    case playDrum(track: Int, Drum)

    private enum Key: String, CodingKey {
        case command, value, input, number, bar, bars, on, clip, take, track, instrument, string,
            tuning
        case like, groove, style, drum, beat, strength, kit, path, name, program, what, format,
            pitch, new, amp, effect, kind, knob, to, text, line, word, notes, remove, add, grid
    }

    func encode(to encoder: any Encoder) throws {
        var json = encoder.container(keyedBy: Key.self)
        func name(_ name: String) throws { try json.encode(name, forKey: .command) }
        switch self {
        case .connect: try name("connect")
        case .record: try name("record")
        case .play: try name("play")
        case .stop: try name("stop")
        case .capture: try name("capture")
        case .undo: try name("undo")
        case .redo: try name("redo")
        case .newSong: try name("new_song")
        case .openDemoSong: try name("open_demo_song")
        case .toggleMarker: try name("toggle_marker")
        case .nameMarker(let number, let text):
            try name("name_marker")
            try json.encode(number, forKey: .number)
            try json.encode(text, forKey: .name)
        case .goToMarker(let number):
            try name("go_to_marker")
            try json.encode(number, forKey: .number)
        case .setPlayhead(let bar):
            try name("set_playhead")
            try json.encode(bar, forKey: .bar)
        case .setLoop(let bars):
            try name("set_loop")
            try json.encode(bars, forKey: .bars)
        case .setTempo(let value):
            try name("set_tempo")
            try json.encode(value, forKey: .value)
        case .setMetronome(let on):
            try name("set_metronome")
            try json.encode(on, forKey: .on)
        case .setTuner(let on):
            try name("set_tuner")
            try json.encode(on, forKey: .on)
        case .chooseTake(let clip, let take):
            try name("choose_take")
            try json.encode(clip, forKey: .clip)
            try json.encode(take, forKey: .take)
        case .removeClip(let clip):
            try name("remove_clip")
            try json.encode(clip, forKey: .clip)
        case .openSong(let song):
            try name("open_song")
            try json.encode(song, forKey: .name)
        case .renameSong(let song):
            try name("rename_song")
            try json.encode(song, forKey: .name)
        case .importSong(let path, let song):
            try name("import_song")
            try json.encode(path, forKey: .path)
            try json.encode(song, forKey: .name)
        case .export(let what, let format, let path):
            try name("export")
            try json.encode(what, forKey: .what)
            try json.encode(format, forKey: .format)
            try json.encode(path, forKey: .path)
        case .endExport: try name("end_export")
        case .closeNote: try name("close_note")
        case .setLyrics(let track, let text):
            try name("set_lyrics")
            try json.encode(track, forKey: .track)
            try json.encode(text, forKey: .text)
        case .startLyric(let track, let line):
            try name("start_lyric")
            try json.encode(track, forKey: .track)
            try json.encode(line, forKey: .line)
        case .putWord(let track, let line, let word, let beat):
            try name("put_word")
            try json.encode(track, forKey: .track)
            try json.encode(line, forKey: .line)
            try json.encode(word, forKey: .word)
            try json.encode(beat, forKey: .beat)
        case .moveWord(let track, let line, let word, let notes):
            try name("move_word")
            try json.encode(track, forKey: .track)
            try json.encode(line, forKey: .line)
            try json.encode(word, forKey: .word)
            try json.encode(notes, forKey: .notes)
        case .releaseWord(let track, let line, let word):
            try name("release_word")
            try json.encode(track, forKey: .track)
            try json.encode(line, forKey: .line)
            try json.encode(word, forKey: .word)
        case .takeSnapshot: try name("take_snapshot")
        case .restoreSnapshot(let snapshot):
            try name("restore_snapshot")
            try json.encode(snapshot, forKey: .name)
        case .renameSnapshot(let snapshot, let new):
            try name("rename_snapshot")
            try json.encode(snapshot, forKey: .name)
            try json.encode(new, forKey: .new)
        case .deleteSnapshot(let snapshot):
            try name("delete_snapshot")
            try json.encode(snapshot, forKey: .name)
        case .pressKey(let track, let pitch, let strength):
            try name("press_key")
            try json.encode(track, forKey: .track)
            try json.encode(pitch, forKey: .pitch)
            try json.encode(strength, forKey: .strength)
        case .releaseKey(let pitch):
            try name("release_key")
            try json.encode(pitch, forKey: .pitch)
        case .removeNotes(let track):
            try name("remove_notes")
            try json.encode(track, forKey: .track)
        case .editNotes(let track, let remove, let add):
            try name("edit_notes")
            try json.encode(track, forKey: .track)
            try json.encode(remove, forKey: .remove)
            try json.encode(add, forKey: .add)
        case .quantizeNotes(let track, let notes, let grid, let strength):
            try name("quantize_notes")
            try json.encode(track, forKey: .track)
            try json.encode(notes, forKey: .notes)
            try json.encode(grid, forKey: .grid)
            try json.encode(strength, forKey: .strength)
        case .importNotes(let track, let path):
            try name("import_notes")
            try json.encode(track, forKey: .track)
            try json.encode(path, forKey: .path)
        case .setMidiPlayback(let track, let on):
            try name("set_midi_playback")
            try json.encode(track, forKey: .track)
            try json.encode(on, forKey: .on)
        case .setProgram(let track, let program):
            try name("set_program")
            try json.encode(track, forKey: .track)
            try json.encode(program, forKey: .program)
        case .setInstrument(let track, let instrument):
            try name("set_instrument")
            try json.encode(track, forKey: .track)
            try json.encode(instrument, forKey: .instrument)
        case .holdString(let string):
            try name("hold_string")
            try json.encode(string, forKey: .string)
        case .setTuning(let track, let tuning):
            try name("set_tuning")
            try json.encode(track, forKey: .track)
            try json.encode(tuning, forKey: .tuning)
        case .addTrack(let instrument):
            try name("add_track")
            try json.encode(instrument, forKey: .instrument)
        case .removeTrack(let track):
            try name("remove_track")
            try json.encode(track, forKey: .track)
        case .chooseTrack(let track):
            try name("choose_track")
            try json.encode(track, forKey: .track)
        case .setGain(let track, let value):
            try name("set_gain")
            try json.encode(track, forKey: .track)
            try json.encode(value, forKey: .value)
        case .setVolume(let track, let value):
            try name("set_volume")
            try json.encode(track, forKey: .track)
            try json.encode(value, forKey: .value)
        case .setAmp(let track, let amp):
            try name("set_amp")
            try json.encode(track, forKey: .track)
            try json.encode(amp, forKey: .amp)
        case .addEffect(let track, let kind):
            try name("add_effect")
            try json.encode(track, forKey: .track)
            try json.encode(kind, forKey: .kind)
        case .removeEffect(let track, let effect):
            try name("remove_effect")
            try json.encode(track, forKey: .track)
            try json.encode(effect, forKey: .effect)
        case .moveEffect(let track, let effect, let place):
            try name("move_effect")
            try json.encode(track, forKey: .track)
            try json.encode(effect, forKey: .effect)
            try json.encode(place, forKey: .to)
        case .setEffectOn(let track, let effect, let on):
            try name("set_effect_on")
            try json.encode(track, forKey: .track)
            try json.encode(effect, forKey: .effect)
            try json.encode(on, forKey: .on)
        case .setKnob(let track, let effect, let knob, let value):
            try name("set_knob")
            try json.encode(track, forKey: .track)
            try json.encode(effect, forKey: .effect)
            try json.encode(knob, forKey: .knob)
            try json.encode(value, forKey: .value)
        case .setInput(let track, let input):
            try name("set_input")
            try json.encode(track, forKey: .track)
            try json.encode(input, forKey: .input)
        case .setMonitoring(let track, let on):
            try name("set_monitoring")
            try json.encode(track, forKey: .track)
            try json.encode(on, forKey: .on)
        case .setMuted(let track, let on):
            try name("set_muted")
            try json.encode(track, forKey: .track)
            try json.encode(on, forKey: .on)
        case .setSolo(let track, let on):
            try name("set_solo")
            try json.encode(track, forKey: .track)
            try json.encode(on, forKey: .on)
        case .focus(let track):
            try name("focus")
            try json.encode(track, forKey: .track)
        case .addGroove(let track, let bar, let bars, let like):
            try name("add_groove")
            try json.encode(track, forKey: .track)
            try json.encode(bar, forKey: .bar)
            try json.encode(bars, forKey: .bars)
            try json.encode(like, forKey: .like)
        case .setGrooveBars(let groove, let bars):
            try name("set_groove_bars")
            try json.encode(groove, forKey: .groove)
            try json.encode(bars, forKey: .bars)
        case .setPatternBars(let groove, let bars):
            try name("set_pattern_bars")
            try json.encode(groove, forKey: .groove)
            try json.encode(bars, forKey: .bars)
        case .setStyle(let groove, let style):
            try name("set_style")
            try json.encode(groove, forKey: .groove)
            try json.encode(style, forKey: .style)
        case .setHit(let groove, let drum, let beat, let strength):
            try name("set_hit")
            try json.encode(groove, forKey: .groove)
            try json.encode(drum, forKey: .drum)
            try json.encode(beat, forKey: .beat)
            try json.encode(strength, forKey: .strength)
        case .setKit(let track, let kit):
            try name("set_kit")
            try json.encode(track, forKey: .track)
            try json.encode(kit, forKey: .kit)
        case .loadSample(let track, let drum, let path):
            try name("load_sample")
            try json.encode(track, forKey: .track)
            try json.encode(drum, forKey: .drum)
            try json.encode(path, forKey: .path)
        case .removeSample(let track, let drum):
            try name("remove_sample")
            try json.encode(track, forKey: .track)
            try json.encode(drum, forKey: .drum)
        case .playDrum(let track, let drum):
            try name("play_drum")
            try json.encode(track, forKey: .track)
            try json.encode(drum, forKey: .drum)
            try json.encode(1.0, forKey: .strength)
        }
    }
}

/// An amp by its name in the song file.
enum Amp: String, Codable {
    case guitar1 = "guitar-1"
    case guitar2 = "guitar-2"
    case bass1 = "bass-1"
    case bass2 = "bass-2"
    case boneshaker1 = "boneshaker-1"
    case clean1 = "clean-1"
    case drums1 = "drums-1"
}

/// In the usual order of a chain.
enum EffectKind: String, Codable, CaseIterable {
    case gate, compressor, overdrive, distortion, amp, chorus, delay, reverb
}

enum Instrument: String, Codable, CaseIterable {
    case guitar, bass, violin, voice, drums, keys
}

/// From the top row of the grid to the bottom one.
enum Drum: String, Codable, CaseIterable, CodingKeyRepresentable {
    case crash
    case openHat = "open_hat"
    case hiHat = "hi_hat"
    case highTom = "high_tom"
    case floorTom = "floor_tom"
    case snare, kick
}

enum KitName: String, Codable, CaseIterable {
    case rusty, ritual
}

enum Style: String, Codable, CaseIterable {
    case rock
    case halfTime = "half_time"
    case dance, fast, march, toms, empty
}

/// What an export writes.
struct ExportWhat: Encodable {
    var kind: String
    var id: Int?

    static let mixdown = ExportWhat(kind: "mixdown")
    static let stems = ExportWhat(kind: "stems")
    static func track(_ id: Int) -> ExportWhat { ExportWhat(kind: "track", id: id) }
}

enum SoundFormat: String, Codable, CaseIterable {
    case mp3, wav, flac, m4a
}

enum Tuning: String, Codable {
    case standard
    case halfStepDown = "half_step_down"
    case wholeStepDown = "whole_step_down"
    case dropD = "drop_d"
    case dropC = "drop_c"
}

enum Socket: String, Codable {
    case one, two

    var index: Int { self == .one ? 0 : 1 }
    var other: Socket { self == .one ? .two : .one }
}

struct Status: Decodable, Equatable {
    var song: String
    var songs: [String]
    var revision: Int
    var notesRevision: Int
    var activity: Activity
    var beat: Double
    var playheadBar: Int
    var loopBars: Int?
    var tempo: Double
    var metronome: Bool
    var capturableSeconds: Double?
    var canUndo: Bool
    var canRedo: Bool
    var tracks: [Track]
    var activeTrack: Int
    var liveTrack: Int
    var recordTrack: Int
    var focusedTrack: Int?
    var newestClip: Int?
    var export: Export?
    var note: String?
    var aiEdit: String?
    var snapshots: [Snapshot]
    var tuner: Tuner?
    var connected: Connected?
    var problem: String?

    struct Track: Decodable, Equatable, Identifiable {
        var id: Int
        var name: String
        var instrument: Instrument
        var amp: Amp
        var amps: [Amp]
        var effects: [Effect]
        var canTune: Bool
        var hasNotes: Bool
        var program: Int
        var gain: Float
        var volume: Float
        var input: Socket
        var monitoring: Bool
        var muted: Bool
        var solo: Bool
        var midiPlayback: Bool
    }

    struct Effect: Decodable, Equatable, Identifiable {
        var id: Int
        var kind: EffectKind
        var isOn: Bool
        var knobs: [Knob]
    }

    struct Knob: Decodable, Equatable {
        var name: String
        var value: Float
    }

    enum Activity: String, Decodable {
        case stopped, playing, recording
        case countingIn = "counting_in"
    }

    struct Snapshot: Decodable, Equatable, Identifiable {
        var name: String
        var taken: Double

        var id: String { name }
        var date: Date { Date(timeIntervalSince1970: taken) }
    }

    struct Export: Decodable, Equatable {
        var state: State
        var progress: Double?
        var path: String?
        var reason: String?

        var url: URL? { path.map { URL(filePath: $0) } }

        enum State: String, Decodable {
            case running, done, failed
        }
    }

    struct Tuner: Decodable, Equatable {
        var instrument: Instrument
        var tuning: Tuning
        var tunings: [Tuning]
        var strings: [OpenString]
        var heard: Heard?
        var held: Int?

        /// Nobody hears a smaller difference, and a string never stands still.
        var isGood: Bool { heard.map { abs($0.cents) <= 5 } ?? false }

        struct OpenString: Decodable, Equatable {
            var name: String
            var octave: Int
            var inTune: Bool
        }

        struct Heard: Decodable, Equatable {
            var string: Int
            var cents: Double
        }
    }

    struct Connected: Decodable, Equatable {
        /// Without one, songs only play.
        var interface: String?
        var output: String
        var inputLevels: [Float]
        var outputLevel: Float
        var delay: Delay?
    }

    struct Delay: Decodable, Equatable {
        var totalMs: Double
    }
}

/// What there is to play.
struct Notes: Decodable, Equatable {
    var tracks: [Track] = []

    struct Track: Decodable, Equatable, Identifiable {
        var id: Int
        /// From the lowest to the highest. Empty if there is no tab.
        var strings: [String]
        var notes: [Note]
        /// Set if some notes are too low for the current tuning.
        var betterTuning: Tuning?
        var sheet: Sheet
    }

    struct Note: Decodable, Equatable {
        var pitch: Int
        var name: String
        var beat: Double
        var beats: Double
        var strength: Double
        var string: Int?
        var fret: Int?
        var octaves: Int
        var hand: Int?
    }
}

/// The same as sheet music. `crates/notes` decides what is written.
struct Sheet: Decodable, Equatable {
    /// Negative for flats.
    var sharps: Int
    var staves: [Staff]

    struct Staff: Decodable, Equatable {
        var clef: Clef
        var symbols: [Symbol]
    }

    enum Clef: String, Decodable {
        case treble, bass
        case trebleLow = "treble_low"
        case bassLow = "bass_low"
    }

    struct Symbol: Decodable, Equatable {
        var beat: Double
        /// 1 is a whole note and 16 a sixteenth.
        var value: Int
        var dotted: Bool
        var tied: Bool
        /// From low to high. Empty for a rest.
        var heads: [Head]
    }

    struct Head: Decodable, Equatable {
        var letter: String
        var change: Int
        /// Steps above the middle line.
        var line: Int
        var sign: Sign?
    }

    enum Sign: String, Decodable {
        case sharp, flat, natural
    }
}

struct Song: Decodable, Equatable {
    var tracks: [Track] = []
    var markers: [Marker] = []

    struct Track: Decodable, Equatable, Identifiable {
        var id: Int
        var clips: [Clip]
        var drums: Drums?
        var lyrics: [Line]

        init(from decoder: any Decoder) throws {
            let json = try decoder.container(keyedBy: CodingKeys.self)
            id = try json.decode(Int.self, forKey: .id)
            clips = try json.decode([Clip].self, forKey: .clips)
            drums = try json.decodeIfPresent(Drums.self, forKey: .drums)
            lyrics = try json.decode([Line].self, forKey: .lyrics)
            for index in lyrics.indices { lyrics[index].id = index }
        }

        private enum CodingKeys: CodingKey { case id, clips, drums, lyrics }
    }

    struct Drums: Decodable, Equatable {
        var kit: KitName
        var own: [Drum: String]
        var grooves: [Groove]
    }

    struct Groove: Decodable, Equatable, Identifiable {
        var id: Int
        var start: Double
        var bars: Int
        var pattern: Pattern
    }

    struct Pattern: Decodable, Equatable {
        var bars: Int
        var hits: [Hit]

        /// Half a step around, because a hit doesn't have to be on the grid.
        func strength(of drum: Drum, at beat: Double) -> Double {
            hits.first { $0.drum == drum && abs($0.at - beat) < 0.125 }?.strength ?? 0
        }
    }

    struct Hit: Decodable, Equatable {
        var drum: Drum
        var at: Double
        var strength: Double
    }

    struct Marker: Decodable, Equatable, Identifiable {
        var number: Int
        var beat: Double
        var name: String?

        var id: Int { number }
    }

    struct Clip: Decodable, Equatable, Identifiable {
        var id: Int
        var playing: Int
        var takes: [Take]

        var playingTake: Take? { takes.first { $0.id == playing } }
    }

    struct Take: Decodable, Equatable, Identifiable {
        var id: Int
        var startBeat: Double
        var beats: Double
        var peaks: [Float]
        var missing: Bool
    }
}

/// The Rust side of the app.
@MainActor
final class Studio {
    struct Problem: LocalizedError {
        let errorDescription: String?
    }

    private var studio: OpaquePointer?
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    init(library: URL) throws {
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        var problem: UnsafeMutablePointer<CChar>?
        studio = bonebox_open(library.path(percentEncoded: false), &problem)
        if studio == nil {
            defer { bonebox_free_text(problem) }
            throw Problem(errorDescription: problem.map { String(cString: $0) })
        }
    }

    /// Ends a recording and saves the song. Nothing works afterwards.
    func close() {
        bonebox_free(studio)
        studio = nil
    }

    /// Lets AI tools work on the song, or stops them.
    func allowAiTools(_ allow: Bool) throws {
        guard let studio, let problem = bonebox_allow_ai_tools(studio, allow) else { return }
        defer { bonebox_free_text(problem) }
        throw Problem(errorDescription: String(cString: problem))
    }

    /// Runs a command. If it's refused, the status says why.
    func execute(_ command: Command) throws {
        guard let studio else { return }
        let json = String(decoding: try encoder.encode(command), as: UTF8.self)
        bonebox_free_text(bonebox_execute(studio, json))
    }

    func status() throws -> Status? {
        guard let studio else { return nil }
        return try decode(bonebox_status(studio))
    }

    func song() throws -> Song {
        guard let studio else { return Song() }
        return try decode(bonebox_song(studio))
    }

    func notes() throws -> Notes {
        guard let studio else { return Notes() }
        return try decode(bonebox_notes(studio))
    }

    private func decode<Value: Decodable>(_ json: UnsafeMutablePointer<CChar>) throws -> Value {
        defer { bonebox_free_text(json) }
        return try decoder.decode(Value.self, from: Data(String(cString: json).utf8))
    }
}
