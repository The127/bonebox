import AVFoundation
import AppKit
import Observation

/// What the window shows, and what you clicked. Everything about the song itself
/// lives in the studio.
@MainActor
@Observable
package final class AppModel {
    /// Everything that changes all the time is 0 here and has a place of its own
    /// below, so that only the views that show it are drawn again.
    private(set) var status: Status?
    /// Where the song is. Negative during the count-in at the start.
    private(set) var beat = 0.0
    private(set) var song = Song()
    private(set) var notes = Notes()
    private(set) var problem: String?
    private(set) var inputMeters = [MeterLevel(), MeterLevel()]
    /// The take that is being recorded, for drawing.
    private(set) var livePeaks: [Float] = []
    private(set) var pass = 1

    var selectedClip: Int?
    var showsTempo = false
    var asksForInstrument = false
    var showsRename = false
    var showsExport = false
    var showsSnapshots = false {
        didSet { if !showsSnapshots { renameSnapshot() } }
    }
    /// The name of the snapshot that gets a new one right now.
    private(set) var renamedSnapshot: String?
    var typedSnapshot = ""
    var exportScope = ExportScope.mixdown
    var exportFormat = SoundFormat.mp3
    var typedName = ""
    var room = Room.arrange {
        didSet {
            releaseAllKeys()
            lyricsDesk.stop()
        }
    }
    /// The note of the lowest letter key, as a MIDI number.
    private(set) var lowestPitch = 48
    /// The notes that sound because of a key, by the code of the key.
    private var heldKeys: [UInt16: Int] = [:]
    private var clickedPitch: Int?
    /// The marker that gets a name right now.
    var namedMarker: Song.Marker?
    var typedSection = ""
    private var chosenTab = PanelTab.sound
    /// The id of the effect whose knobs you see. It stays when you go to another track, so it
    /// may not exist there.
    private var chosenEffect: Int?
    var asksForEffect = false
    /// The instruments that show a score instead of a tab or names. Singers see
    /// best there how a melody rises and how long a note is.
    private(set) var readsSheet: Set<Instrument>
    /// Whether the timeline follows the song. It stops when you scroll yourself.
    private(set) var follows = true
    /// How much earlier than their sound the notes in Perform reach the line. Your eyes and
    /// the screen take a while too, and nothing can measure that.
    private(set) var notesEarlierMs: Double
    static let mostTimingMs = -300.0...300.0
    var showsTiming = false
    /// Whether a voice shows its lyrics in Perform, and not its notes.
    private(set) var readsLyrics =
        UserDefaults.standard.object(forKey: readsLyricsKey) as? Bool ?? true
    private static let readsLyricsKey = "readsLyrics"
    /// Where the lyrics in Perform are.
    @ObservationIgnored let lyricsGlide = LyricsGlide()
    /// What you do in the Lyrics tab.
    @ObservationIgnored private(set) lazy var lyricsDesk = LyricsDesk(model: self)
    /// What you do in the piano roll.
    @ObservationIgnored private(set) lazy var pianoRoll = PianoRollDesk(model: self)
    var theme: Theme {
        didSet {
            UserDefaults.standard.set(theme.rawValue, forKey: Self.themeKey)
            showTheme()
        }
    }
    /// Whether AI tools on this Mac can see and edit the song.
    private(set) var allowsAiTools = false
    var typedTempo = ""
    private(set) var taps = TapTempo()
    var pointsPerBeat = 28.0

    @ObservationIgnored private var knobs: [Int: Knobs] = [:]
    @ObservationIgnored private var studio: Studio?
    @ObservationIgnored private var quietRefreshes = 0
    @ObservationIgnored private var clock = SongClock()
    /// What Perform shows right now.
    @ObservationIgnored let belt = Belt()
    @ObservationIgnored private var levels: [Float] = [0, 0]
    /// The track whose lyrics are on the desk.
    @ObservationIgnored private var lyricsTrack: Int?
    private static let readsSheetKey = "readsSheet"
    private static let notesEarlierKey = "notesEarlierMs"
    private static let themeKey = "theme"
    private static let allowsAiToolsKey = "allowsAiTools"
    @ObservationIgnored private var tapping: Task<Void, Never>?
    @ObservationIgnored private var pointsPerBeatBeforeZoom: Double?

    package init(library: URL) {
        let saved = UserDefaults.standard.stringArray(forKey: Self.readsSheetKey)
        readsSheet = Set(saved?.compactMap(Instrument.init) ?? [.voice])
        let savedTheme = UserDefaults.standard.string(forKey: Self.themeKey)
        theme = savedTheme.flatMap(Theme.init) ?? .system
        notesEarlierMs = UserDefaults.standard.double(forKey: Self.notesEarlierKey)
        do {
            studio = try Studio(library: library)
        } catch {
            problem = error.localizedDescription
        }
        if UserDefaults.standard.bool(forKey: Self.allowsAiToolsKey) { allowAiTools(true) }
        refresh()
        NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.lyricsDesk.save()
                self?.studio?.close()
            }
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            let isTaken = MainActor.assumeIsolated { self?.take(event) ?? false }
            return isTaken ? nil : event
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyUp) { [weak self] event in
            MainActor.assumeIsolated { self?.release(key: event.keyCode) }
            return event
        }
        // Another app gets the end of a key press, so the note would never stop.
        NotificationCenter.default.addObserver(
            forName: NSApplication.didResignActiveNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.releaseAllKeys() }
        }
    }

    var activity: Status.Activity { status?.activity ?? .stopped }
    var isRecording: Bool { activity == .recording || activity == .countingIn }
    var tunerIsOn: Bool { status?.tuner != nil }
    var inputMeter: MeterLevel { inputMeters[liveTrack?.input.index ?? 0] }
    var track: Status.Track? { status?.tracks.first { $0.id == status?.activeTrack } }
    /// Where you hear yourself and record.
    var liveTrack: Status.Track? { status?.tracks.first { $0.id == status?.liveTrack } }
    func knobs(of track: Int) -> Knobs {
        if let knobs = knobs[track] { return knobs }
        let new = Knobs()
        knobs[track] = new
        return new
    }

    /// What Record fills.
    /// The tracks that have notes and no patterns.
    var players: [Status.Track] { status?.tracks.filter { $0.instrument != .drums } ?? [] }
    var recordTrack: Status.Track? { status?.tracks.first { $0.id == status?.recordTrack } }
    var grooves: [Song.Groove] { song.tracks.flatMap { $0.drums?.grooves ?? [] } }
    func notes(of track: Status.Track?) -> Notes.Track? {
        notes.tracks.first { $0.id == track?.id }
    }

    /// While the song plays, this doesn't read `beat`. Otherwise every new beat would draw
    /// the notes once more between two pictures of the screen, and they would shake.
    func beat(at date: Date) -> Double {
        activity == .stopped ? beat : clock.beat(at: date)
    }

    /// The beat to play now, which is what Perform shows.
    func beatToPlay(at date: Date) -> Double { beat(at: date) + beatsEarlier }
    var beatToPlay: Double { beat + beatsEarlier }

    private var beatsEarlier: Double {
        guard let status, status.activity != .stopped else { return 0 }
        return notesEarlierMs / 1_000 * status.tempo / 60
    }

    var timing: String {
        let ms = Int(abs(notesEarlierMs))
        return ms == 0 ? "With the sound" : "\(ms) ms \(notesEarlierMs > 0 ? "earlier" : "later")"
    }

    func setNotesEarlier(ms: Double) {
        notesEarlierMs = ms
        UserDefaults.standard.set(ms, forKey: Self.notesEarlierKey)
    }

    /// Whether there is anything to hear or to play.
    var hasContent: Bool {
        !clips.isEmpty || !grooves.isEmpty || !notes.tracks.isEmpty || !song.markers.isEmpty
    }

    /// Until the last sound or note.
    var songBars: Int {
        let ends =
            clips.compactMap(\.playingTake).map { $0.startBeat + $0.beats }
            + grooves.map { $0.start + Double($0.bars * 4) }
            + notes.tracks.compactMap(\.notes.last).map { $0.beat + $0.beats }
        return Int(((ends.max() ?? 0) / 4 - 0.01).rounded(.up))
    }

    var clips: [Song.Clip] { song.tracks.flatMap(\.clips) }
    var clip: Song.Clip? { clips.first { $0.id == selectedClip } }

    /// Whether a track is silent, because it or everything around it is.
    func isSilent(_ track: Status.Track) -> Bool {
        let anySolo = status?.tracks.contains { $0.solo } ?? false
        return track.muted || (anySolo && !track.solo)
    }

    /// How strongly a track is drawn, just like it sounds.
    func presence(of track: Status.Track) -> Double {
        if isSilent(track) { return 0.35 }
        let highlighted = status?.focusedTrack
        return highlighted == nil || highlighted == track.id ? 1 : 0.55
    }

    /// Whether the sound works, but there is nothing to record a guitar with.
    var lacksInterface: Bool {
        status?.connected.map { $0.interface == nil } ?? false
    }

    /// The other input, if only that one gets a signal.
    var betterInput: Socket? {
        quietRefreshes > 60 ? liveTrack?.input.other : nil
    }

    func send(_ command: Command) {
        // What you typed belongs to this song and not to the next one.
        lyricsDesk.save()
        do {
            try studio?.execute(command)
            problem = nil
        } catch {
            problem = error.localizedDescription
        }
        refresh()
    }

    func allowAiTools(_ allow: Bool) {
        do {
            try studio?.allowAiTools(allow)
            allowsAiTools = allow
            UserDefaults.standard.set(allow, forKey: Self.allowsAiToolsKey)
        } catch {
            allowsAiTools = false
            problem = error.localizedDescription
        }
    }

    func connect() async {
        let isAllowed = await AVCaptureDevice.requestAccess(for: .audio)
        // A song plays without the permission, and also without an interface.
        send(.connect)
        if !isAllowed, status?.connected?.interface != nil {
            // Without the permission macOS delivers silence and no error.
            problem = """
                Bonebox may not use the microphone, and macOS counts the guitar as one. \
                Allow it in System Settings under Privacy & Security > Microphone.
                """
        }
    }

    package func runUntilCancelled() async {
        await connect()
        while !Task.isCancelled {
            refresh()
            updateMeters()
            try? await Task.sleep(for: .milliseconds(33))
        }
    }

    // What the big keys do.

    func playOrStop() {
        if isRecording { return recordOrStop() }
        follows = true
        send(activity == .stopped ? .play : .stop)
    }

    func recordOrStop() {
        lyricsDesk.stop()
        livePeaks = []
        pass = 1
        if !isRecording { resetMeters() }
        send(isRecording ? .stop : .record)
        if !isRecording {
            room = .arrange
            if recordTrack?.instrument == .keys { open(.notes) } else { selectNewestClip() }
        }
    }

    func capture() {
        send(.capture)
        room = .arrange
        selectNewestClip()
    }

    func toggleLoop() {
        if status?.loopBars != nil {
            send(.setLoop(bars: nil))
        } else if let section, !song.markers.isEmpty {
            loop(section)
        } else {
            send(.setLoop(bars: 4))
        }
    }

    // Sections of the song.

    var sections: [Section] { Section.all(markers: song.markers, songBars: songBars) }

    /// The one that you hear, or where the playhead is.
    var section: Section? {
        let sections = sections
        return sections.last { Double($0.bar * 4) <= beat } ?? sections.first
    }

    var markerHere: Song.Marker? {
        let bar = Int(max(beat, 0) / 4)
        return song.markers.first { Int($0.beat / 4) == bar }
    }

    func go(to section: Section) {
        if status?.loopBars == nil { move(to: section) } else { loop(section) }
    }

    func loop(_ section: Section) {
        let wasPlaying = activity == .playing
        move(to: section)
        // The studio doesn't loop more than that.
        send(.setLoop(bars: min(section.bars, 64)))
        if wasPlaying { send(.play) }
    }

    private func move(to section: Section) {
        follows = true
        if let marker = section.marker {
            send(.goToMarker(marker.number))
        } else {
            send(.setPlayhead(bar: section.bar))
        }
    }

    /// Starts a section where the song is, and asks for its name.
    func addSection() {
        let before = Set(song.markers.map(\.number))
        send(.toggleMarker)
        if let new = song.markers.first(where: { !before.contains($0.number) }) {
            openNaming(of: new)
        }
    }

    func openNaming(of marker: Song.Marker) {
        typedSection = marker.name ?? ""
        namedMarker = marker
    }

    func nameSection(_ name: String) {
        if let namedMarker { send(.nameMarker(namedMarker.number, name)) }
        namedMarker = nil
    }

    func remove(_ marker: Song.Marker) {
        namedMarker = nil
        // The studio only removes the marker at the playhead.
        send(.goToMarker(marker.number))
        send(.toggleMarker)
    }

    /// Handles the keys that a menu shortcut can't. Returns `false` for all others.
    private func take(_ event: NSEvent) -> Bool {
        let isPlain = event.modifierFlags.isDisjoint(with: [.command, .control, .option])
        // The field for the speed only takes numbers, so B can tap there too.
        if showsTempo, isPlain, event.charactersIgnoringModifiers == "b" {
            if !event.isARepeat { tapTempo() }
            return true
        }
        let escape: UInt16 = 53
        if event.keyCode == escape { return stepBack() }
        if Typing.take(event) { return true }
        if isPlain, takeForLyrics(event.keyCode) { return true }
        if showsPianoRoll, !isRecording, !hasPopover, !tunerIsOn, !Typing.isActive,
            pianoRoll.take(event)
        {
            return true
        }
        if let marker = MarkerKeys.marker(for: event) {
            // Also without a marker, because the answer says how to set one.
            follows = true
            send(.goToMarker(marker))
            return true
        }
        return isPlain && playPiano(event)
    }

    // The computer keyboard as a MIDI keyboard.

    /// The track that the letter keys play. Only Perform has this, so that the
    /// same keys can be shortcuts everywhere else.
    var pianoTrack: Status.Track? {
        guard room == .perform || isRecording, !tunerIsOn, recordTrack?.instrument == .keys else {
            return nil
        }
        return recordTrack
    }

    var heldPitches: Set<Int> {
        Set(heldKeys.values).union(clickedPitch.map { [$0] } ?? [])
    }

    /// Letters without a note do nothing here, so that a slip never opens something.
    func playPiano(_ event: NSEvent) -> Bool {
        guard let track = pianoTrack, !hasPopover, !PianoKeys.isOther(event.keyCode) else {
            return false
        }
        let (up, down): (UInt16, UInt16) = (126, 125)
        if event.keyCode == up || event.keyCode == down {
            changeOctave(by: event.keyCode == up ? 1 : -1)
        } else if !event.isARepeat, let step = PianoKeys.step(for: event.keyCode) {
            heldKeys[event.keyCode] = lowestPitch + step
            press(lowestPitch + step, on: track)
        }
        return true
    }

    func click(step: Int?) {
        let pitch = step.map { lowestPitch + $0 }
        guard pitch != clickedPitch else { return }
        if let clickedPitch { send(.releaseKey(pitch: clickedPitch)) }
        clickedPitch = pitch
        if let pitch, let track = pianoTrack { press(pitch, on: track) }
    }

    func changeOctave(by octaves: Int) {
        let new = lowestPitch + octaves * 12
        if (24...84).contains(new) { lowestPitch = new }
    }

    private func press(_ pitch: Int, on track: Status.Track) {
        send(.pressKey(track: track.id, pitch: pitch, strength: 0.8))
    }

    private func release(key: UInt16) {
        if let pitch = heldKeys.removeValue(forKey: key) { send(.releaseKey(pitch: pitch)) }
    }

    private func releaseAllKeys() {
        for key in heldKeys.keys { release(key: key) }
        click(step: nil)
    }

    private var hasPopover: Bool {
        showsTempo || showsRename || asksForInstrument || showsExport || showsSnapshots
            || namedMarker != nil || asksForEffect || showsTiming
    }

    /// For all windows of the app, with its menus and popovers.
    package func showTheme() {
        NSApplication.shared.appearance = theme.appearance
    }

    func toggleSheet(for instrument: Instrument) {
        readsSheet.formSymmetricDifference([instrument])
        UserDefaults.standard.set(readsSheet.map(\.rawValue), forKey: Self.readsSheetKey)
    }

    func show(_ reading: Reading, on track: Status.Track) {
        if !song.lyrics(of: track.id).isEmpty { readLyrics(reading == .lyrics) }
        let isSheet = readsSheet.contains(track.instrument)
        if reading != .lyrics, isSheet != (reading == .score) { toggleSheet(for: track.instrument) }
    }

    func toggleFocus(_ track: Int?) {
        send(.focus(status?.focusedTrack == track ? nil : track))
    }

    // Following the song.

    /// While nothing plays, there is nothing to follow.
    var offersToFollow: Bool { !follows && activity != .stopped }

    func followAgain() {
        follows = true
    }

    func scrolledByHand() {
        follows = false
    }

    /// Esc always goes one step back: first out of what lies on top, then out of a
    /// view, and in the end it stops the song. Nothing gets lost by it.
    private func stepBack() -> Bool {
        if hasPopover {
            (namedMarker, showsSnapshots) = (nil, false)
            (showsTempo, showsRename, showsTiming) = (false, false, false)
            (asksForInstrument, showsExport, asksForEffect) = (false, false, false)
        } else if let export = status?.export, export.state != .running {
            send(.endExport)
        } else if tunerIsOn {
            send(.setTuner(false))
        } else if isRecording {
            recordOrStop()
        } else if Typing.end() || lyricsDesk.stop() {
            return true
        } else if showsPianoRoll {
            if !pianoRoll.stepBack() { pianoRoll.isOpen = false }
        } else if showsLyricsPage {
            lyricsDesk.isLarge = false
        } else if room == .perform {
            room = .arrange
        } else if problem != nil || status?.problem != nil, status?.connected != nil {
            // Any command clears an old problem.
            send(.connect)
        } else if status?.focusedTrack != nil {
            send(.focus(nil))
        } else if selectedClip != nil {
            selectedClip = nil
        } else if activity != .stopped {
            send(.stop)
        } else {
            return false
        }
        return true
    }

    // The lyrics.

    /// Whether the active track can have lyrics. Another instrument keeps the ones that it has.
    private var hasLyricsTab: Bool {
        track?.instrument == .voice || !song.lyrics(of: track?.id).isEmpty
    }

    /// What you sing while you look at a track in Perform: its own lyrics, or those of the first
    /// voice that you hear.
    func lyricsToSing(on track: Status.Track?) -> [Song.Line] {
        let own = song.lyrics(of: track?.id)
        if own.contains(where: { $0.kind == .sung }) { return own }
        let voices = status?.tracks.filter { !isSilent($0) } ?? []
        return voices.lazy.map { self.song.lyrics(of: $0.id) }
            .first { $0.contains { $0.kind == .sung } } ?? []
    }

    /// Goes to the bar where a line starts. If the song plays, it plays on from there.
    func jump(to line: Song.Line) {
        guard let beat = line.beat, !isRecording else { return }
        follows = true
        send(.setPlayhead(bar: Int(max(beat, 0) / 4)))
    }

    func readLyrics(_ reads: Bool) {
        readsLyrics = reads
        UserDefaults.standard.set(reads, forKey: Self.readsLyricsKey)
    }

    /// Opens a line from the timeline.
    func open(lyric: Song.Line, on track: Status.Track) {
        choose(track: track.id)
        selectedClip = nil
        chosenTab = .lyrics
        lyricsDesk.choose(line: lyric.id)
        if let beat = lyric.beat { send(.setPlayhead(bar: Int(max(beat, 0) / 4))) }
    }

    /// Whether the lyrics have the whole window instead of the timeline.
    /// Only tracks with notes have one. Drums have patterns.
    var canEditNotes: Bool { track.map { $0.instrument != .drums } ?? false }

    var showsPianoRoll: Bool { room == .arrange && pianoRoll.isOpen && canEditNotes }

    func togglePianoRoll() {
        let isOpen = showsPianoRoll
        room = .arrange
        pianoRoll.isOpen = !isOpen
    }

    /// Starts with notes in an empty song. It needs something that plays them.
    func writeNotes() {
        if track?.instrument != .keys {
            if let keys = players.first(where: { $0.instrument == .keys }) {
                select(track: keys.id)
            } else {
                add(.keys)
            }
        }
        pianoRoll.isOpen = canEditNotes
    }

    /// Opens the notes of a track. One that only has recordings stays as it is.
    func editNotes(on track: Status.Track) {
        let isEmpty = song.tracks.first { $0.id == track.id }?.clips.isEmpty ?? true
        guard track.hasNotes || isEmpty, track.instrument != .drums else { return }
        select(track: track.id)
        pianoRoll.isOpen = true
    }

    var showsLyricsPage: Bool {
        room == .arrange && tab == .lyrics && lyricsDesk.isLarge
    }

    private func takeForLyrics(_ key: UInt16) -> Bool {
        guard room == .arrange, tab == .lyrics, !isRecording, !hasPopover, !tunerIsOn else {
            return false
        }
        return lyricsDesk.take(key: key)
    }

    /// Undoes what you typed while the cursor is in a text, and a change of the song otherwise.
    func undo() {
        if !Typing.undo() { send(.undo) }
    }

    func redo() {
        if !Typing.redo() { send(.redo) }
    }

    func toggleRoom() {
        room = room == .arrange ? .perform : .arrange
    }

    func chooseMidiSong() {
        if let file = Midi.choose(message: "Choose a MIDI file. Each instrument gets a track.") {
            importSong(file)
        }
    }

    /// Puts it into the library if it isn't there yet.
    func openDemoSong() {
        selectedClip = nil
        send(.openDemoSong)
    }

    /// Whether nobody did anything with the app yet.
    var isFirstStart: Bool { !hasContent && status?.songs.count == 1 }

    func importSong(_ file: URL) {
        selectedClip = nil
        send(
            .importSong(path: file.path(percentEncoded: false), name: Midi.songName(for: file)))
    }

    func chooseNotes(for track: Status.Track) {
        if let file = Midi.choose(message: "Choose a MIDI file with the notes for \(track.name).") {
            send(.importNotes(track: track.id, path: file.path(percentEncoded: false)))
        }
    }

    /// Asks where the files go, and starts.
    func export() {
        showsExport = false
        guard let status else { return }
        let what: ExportWhat
        var name = status.song
        switch exportScope {
        case .mixdown: what = .mixdown
        case .stems: what = .stems
        case .activeTrack:
            guard let track else { return }
            what = .track(track.id)
            name += " \(track.name)"
        }
        let panel = exportScope == .stems ? folderPanel() : filePanel(name: name)
        guard panel.runModal() == .OK, let url = panel.url else { return }
        send(.export(what, exportFormat, path: url.path(percentEncoded: false)))
    }

    private func filePanel(name: String) -> NSSavePanel {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [exportFormat.type]
        panel.nameFieldStringValue = "\(name).\(exportFormat.rawValue)"
        return panel
    }

    private func folderPanel() -> NSSavePanel {
        let panel = NSOpenPanel()
        (panel.canChooseDirectories, panel.canChooseFiles) = (true, false)
        panel.canCreateDirectories = true
        panel.prompt = "Export here"
        panel.message = "The files go into a new folder in the one you choose."
        return panel
    }

    // Snapshots.

    /// Takes one at once, and lets you type a name for it.
    func takeSnapshot() {
        renameSnapshot()
        send(.takeSnapshot)
        guard problem == nil, status?.problem == nil else { return }
        if let newest = status?.snapshots.first { startRenaming(newest) }
        showsSnapshots = true
    }

    func startRenaming(_ snapshot: Status.Snapshot) {
        typedSnapshot = ""
        renamedSnapshot = snapshot.name
    }

    /// Keeps the old name if nobody typed a new one.
    func renameSnapshot() {
        let new = typedSnapshot.trimmingCharacters(in: .whitespaces)
        if let renamedSnapshot, !new.isEmpty { send(.renameSnapshot(renamedSnapshot, to: new)) }
        renamedSnapshot = nil
        typedSnapshot = ""
    }

    func restore(_ snapshot: Status.Snapshot) {
        // It may get its new name only now.
        renameSnapshot()
        guard let current = status?.snapshots.first(where: { $0.taken == snapshot.taken }) else {
            return
        }
        showsSnapshots = false
        selectedClip = nil
        send(.restoreSnapshot(current.name))
    }

    func openRename() {
        typedName = status?.song ?? ""
        showsRename = true
    }

    func rename() {
        send(.renameSong(typedName))
        showsRename = false
    }

    func openTempo() {
        showTempo(status?.tempo ?? 120)
        showsTempo = true
    }

    /// What is in the text field. Typing counts more than what was tapped before.
    func typeTempo(_ text: String) {
        guard text != typedTempo else { return }
        endTapping()
        typedTempo = text
    }

    func useTypedTempo() {
        endTapping()
        // Germans type a comma.
        let typed = typedTempo.replacingOccurrences(of: ",", with: ".")
        if let tempo = Double(typed.trimmingCharacters(in: .whitespaces)) {
            send(.setTempo(tempo))
        }
        showsTempo = false
    }

    /// Goes on from the tapped tempo, also if the song doesn't have it yet.
    func nudgeTempo(by beatsPerMinute: Double) {
        let tempo = taps.beatsPerMinute ?? status?.tempo ?? 120
        endTapping()
        setTempo(tempo + beatsPerMinute)
    }

    /// Without this, the tapped tempo would come a moment later and replace a newer one.
    private func endTapping() {
        tapping?.cancel()
        taps = TapTempo()
    }

    private func setTempo(_ tempo: Double) {
        send(.setTempo(min(max(tempo, 40), 240)))
        showTempo(status?.tempo ?? tempo)
    }

    /// The speed only changes once the tapping ends, so that it's one step to undo.
    func tapTempo() {
        guard !isRecording else { return }
        taps.tap(at: ProcessInfo.processInfo.systemUptime)
        if let tempo = taps.beatsPerMinute { showTempo(tempo) }
        tapping?.cancel()
        tapping = Task {
            try? await Task.sleep(for: .seconds(TapTempo.pause))
            guard !Task.isCancelled else { return }
            if let tempo = taps.beatsPerMinute { setTempo(tempo) }
            taps = TapTempo()
        }
    }

    private func showTempo(_ tempo: Double) {
        typedTempo = tempo.formatted(.number.precision(.fractionLength(0...1)))
    }

    func movePlayhead(by bars: Int) {
        follows = true
        send(.setPlayhead(bar: max(0, (status?.playheadBar ?? 0) + bars)))
    }

    // The panel of the active track.

    var tabs: [PanelTab] {
        switch track?.instrument {
        case .drums: [.beat, .sound, .effects]
        case .keys where !hasLyricsTab: [.sound, .effects, .notes]
        default:
            hasLyricsTab
                ? [.sound, .effects, .takes, .lyrics, .notes] : [.sound, .effects, .takes, .notes]
        }
    }

    /// The effect whose knobs you see. Without a choice it's the amp.
    var effect: Status.Effect? {
        let effects = track?.effects ?? []
        return effects.first { $0.id == chosenEffect } ?? effects.first { $0.kind == .amp }
            ?? effects.first
    }

    func choose(effect: Int) { chosenEffect = effect }

    func add(effect kind: EffectKind) {
        asksForEffect = false
        guard let track else { return }
        let before = Set(track.effects.map(\.id))
        send(.addEffect(track: track.id, kind))
        chosenEffect = self.track?.effects.first { !before.contains($0.id) }?.id ?? chosenEffect
    }

    func move(effect: Int, to place: Int) {
        guard let track, track.effects.firstIndex(where: { $0.id == effect }) != place else {
            return
        }
        send(.moveEffect(track: track.id, effect, to: place))
    }

    var tab: PanelTab { tabs.contains(chosenTab) ? chosenTab : tabs[0] }

    func open(_ tab: PanelTab) {
        chosenTab = tab
        selectNearest()
    }

    func select(track: Int) {
        choose(track: track)
        if self.track?.instrument == .drums { chosenTab = .beat }
        selectNearest()
    }

    func select(clip: Int, on track: Status.Track) {
        choose(track: track.id)
        selectedClip = clip
        chosenTab = track.instrument == .drums ? .beat : .takes
    }

    /// Chooses what is at the playhead, or else the first thing, so that a tab isn't
    /// empty without a reason.
    private func selectNearest() {
        let onTrack = song.tracks.first { $0.id == status?.activeTrack }
        let playhead = Double(status?.playheadBar ?? 0) * 4
        switch tab {
        case .beat:
            let grooves = onTrack?.drums?.grooves ?? []
            let here = grooves.first {
                $0.start <= playhead && playhead < $0.start + Double($0.bars * 4)
            }
            selectedClip = (here ?? grooves.first)?.id
        case .takes:
            let clips = onTrack?.clips ?? []
            let here = clips.first {
                guard let take = $0.playingTake else { return false }
                return take.startBeat <= playhead && playhead < take.startBeat + take.beats
            }
            selectedClip = (here ?? clips.first)?.id
        case .sound, .effects, .lyrics, .notes:
            selectedClip = nil
        }
    }

    private func choose(track: Int) {
        guard track != status?.activeTrack else { return }
        let wasLive = status?.liveTrack
        send(.chooseTrack(track))
        guard status?.liveTrack != wasLive else { return }
        quietRefreshes = 0
        resetMeters()
    }

    func add(_ instrument: Instrument) {
        asksForInstrument = false
        selectedClip = nil
        resetMeters()
        send(.addTrack(instrument))
        if let track { select(track: track.id) }
    }

    func addGroove(on track: Int) {
        send(
            .addGroove(
                track: track, bar: status?.playheadBar ?? 0, bars: status?.loopBars ?? 4, like: nil)
        )
        selectNewestClip()
    }

    func repeatGroove(_ groove: Song.Groove, on track: Int) {
        let end = Int(groove.start / 4) + groove.bars
        send(.addGroove(track: track, bar: end, bars: groove.bars, like: groove.id))
        selectNewestClip()
    }

    func loadSample(_ file: URL, track: Int, drum: Drum) {
        do {
            let wav = try SampleImport.wav(from: file)
            defer { try? FileManager.default.removeItem(at: wav.deletingLastPathComponent()) }
            send(.loadSample(track: track, drum, path: wav.path(percentEncoded: false)))
        } catch {
            problem = "\(file.lastPathComponent) isn't a sound file that macOS can read."
        }
    }

    func resetMeters() {
        for index in inputMeters.indices { inputMeters[index].reset() }
    }

    func chooseTrack(by rows: Int) {
        guard let tracks = status?.tracks,
            let row = tracks.firstIndex(where: { $0.id == status?.activeTrack }),
            tracks.indices.contains(row + rows)
        else { return }
        select(track: tracks[row + rows].id)
    }

    func removeSelectedClip() {
        guard let selectedClip else { return }
        send(.removeClip(selectedClip))
        self.selectedClip = nil
    }

    func chooseTake(number: Int) {
        guard let clip, clip.takes.indices.contains(number - 1) else { return }
        send(.chooseTake(clip: clip.id, take: clip.takes[number - 1].id))
    }

    func zoom(by factor: Double) {
        let before = pointsPerBeatBeforeZoom ?? pointsPerBeat
        pointsPerBeatBeforeZoom = before
        pointsPerBeat = min(max(before * factor, 6), 120)
    }

    func endZoom() {
        pointsPerBeatBeforeZoom = nil
    }

    private func selectNewestClip() {
        guard problem == nil, status?.problem == nil, let newest = status?.newestClip else {
            return
        }
        selectedClip = newest
        chosenTab = track?.instrument == .drums ? .beat : .takes
    }

    private func refresh() {
        do {
            guard let current = try studio?.status() else { return }
            let isNewSong = current.revision != status?.revision
            if isNewSong {
                song = try studio?.song() ?? Song()
            }
            if current.notesRevision != status?.notesRevision {
                notes = try studio?.notes() ?? Notes()
            }
            if current.activity != .stopped {
                clock.hear(current.beat, at: .now, tempo: current.tempo)
            }
            if current.activity == .recording {
                if status?.activity == .recording, current.beat < beat {
                    livePeaks = []
                    pass += 1
                }
                livePeaks.append(current.connected?.inputLevels[inputIndex(in: current)] ?? 0)
            }
            if current.beat != beat { beat = current.beat }
            levels = current.connected?.inputLevels ?? [0, 0]
            var steady = current
            steady.beat = 0
            for index in steady.tracks.indices {
                knobs(of: steady.tracks[index].id).update(from: steady.tracks[index])
                (steady.tracks[index].volume, steady.tracks[index].gain) = (0, 0)
                for effect in steady.tracks[index].effects.indices {
                    for knob in steady.tracks[index].effects[effect].knobs.indices {
                        steady.tracks[index].effects[effect].knobs[knob].value = 0
                    }
                }
            }
            steady.connected?.inputLevels = [0, 0]
            steady.connected?.outputLevel = 0
            // It's measured each time and never exactly the same. Without this, the window and
            // the menus would be built again 30 times a second, and an open menu flickers.
            if let last = status?.connected?.delay, let delay = current.connected?.delay,
                abs(last.totalMs - delay.totalMs) < 1
            {
                steady.connected?.delay = last
            }
            // The button only shows whole seconds.
            steady.capturableSeconds = current.capturableSeconds?.rounded(.down)
            if let song = status?.song, song != current.song {
                endTapping()
                follows = true
            }
            if steady != status { status = steady }
            if track?.id != lyricsTrack { pianoRoll.trackChanged() }
            if isNewSong || track?.id != lyricsTrack {
                lyricsTrack = track?.id
                lyricsDesk.songChanged(track: track?.id)
            }
            lyricsDesk.heard(beat: beatToPlay)
        } catch {
            problem = error.localizedDescription
        }
    }

    /// Shows something that needs a guitar or a recording, for pictures. The next refresh
    /// ends it.
    func pretend(
        beat: Double? = nil, level: Float? = nil, clips: [Int: [Song.Clip]] = [:],
        status change: (inout Status) -> Void = { _ in }
    ) {
        if let beat {
            self.beat = beat
            clock = SongClock()
            clock.hear(beat, at: .now, tempo: status?.tempo ?? 120)
        }
        if let level {
            for _ in 0..<5 { inputMeters[liveTrack?.input.index ?? 0].update(peak: level) }
        }
        for (track, clips) in clips {
            if let index = song.tracks.firstIndex(where: { $0.id == track }) {
                song.tracks[index].clips = clips
            }
        }
        if var status {
            change(&status)
            self.status = status
        }
    }

    private func inputIndex(in status: Status) -> Int {
        status.tracks.first { $0.id == status.liveTrack }?.input.index ?? 0
    }

    private func updateMeters() {
        for (index, peak) in levels.enumerated() { inputMeters[index].update(peak: peak) }
        guard let input = liveTrack?.input else { return }
        if levels[input.index] > 0.01 {
            quietRefreshes = 0
        } else if levels[input.other.index] > 0.05 {
            quietRefreshes += 1
        }
    }
}

/// The two views of a song: one to build it and one to play it.
enum Room {
    case arrange, perform
}
