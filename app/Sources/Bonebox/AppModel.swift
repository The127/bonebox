import AVFoundation
import AppKit
import Observation

/// What the window shows, and what you clicked. Everything about the song itself
/// lives in the studio.
@MainActor
@Observable
final class AppModel {
    private(set) var status: Status?
    private(set) var song = Song()
    private(set) var problem: String?
    private(set) var inputMeters = [MeterLevel(), MeterLevel()]
    /// The take that is being recorded, for drawing.
    private(set) var livePeaks: [Float] = []
    private(set) var pass = 1

    var selectedClip: Int?
    var showsTempo = false
    var pointsPerBeat = 28.0

    @ObservationIgnored private var studio: Studio?
    @ObservationIgnored private var quietRefreshes = 0
    @ObservationIgnored private var pointsPerBeatBeforeZoom: Double?

    init(library: URL) {
        do {
            studio = try Studio(library: library)
        } catch {
            problem = error.localizedDescription
        }
        refresh()
        NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.studio?.close() }
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let marker = MarkerKeys.marker(for: event) else { return event }
            // Also without a marker, because the answer says how to set one.
            MainActor.assumeIsolated { self?.send(.goToMarker(marker)) }
            return nil
        }
    }

    var activity: Status.Activity { status?.activity ?? .stopped }
    var isRecording: Bool { activity == .recording || activity == .countingIn }
    var tunerIsOn: Bool { status?.tuner ?? false }
    var clip: Song.Clip? { song.clips.first { $0.id == selectedClip } }

    /// The other input, if only that one gets a signal.
    var betterInput: Socket? {
        quietRefreshes > 60 ? status?.input.other : nil
    }

    func send(_ command: Command) {
        do {
            try studio?.execute(command)
            problem = nil
        } catch {
            problem = error.localizedDescription
        }
        refresh()
    }

    func connect() async {
        if await AVCaptureDevice.requestAccess(for: .audio) {
            send(.connect)
        } else {
            // Without the permission macOS delivers silence and no error.
            problem = """
                Bonebox may not use the microphone, and macOS counts the guitar as one. \
                Allow it in System Settings under Privacy & Security > Microphone.
                """
        }
    }

    func runUntilCancelled() async {
        await connect()
        while !Task.isCancelled {
            refresh()
            updateMeters()
            try? await Task.sleep(for: .milliseconds(33))
        }
    }

    // What the big keys do.

    func playOrStop() {
        send(activity == .stopped ? .play : .stop)
    }

    func recordOrStop() {
        livePeaks = []
        pass = 1
        send(isRecording ? .stop : .record)
        if !isRecording { selectNewestClip() }
    }

    func keep() {
        send(.keep)
        selectNewestClip()
    }

    func toggleLoop() {
        send(.setLoop(bars: status?.loopBars == nil ? 4 : nil))
    }

    func movePlayhead(by bars: Int) {
        send(.setPlayhead(bar: max(0, (status?.playheadBar ?? 0) + bars)))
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
        // The studio puts the clip that changed last at the end.
        if problem == nil, status?.problem == nil { selectedClip = song.clips.last?.id }
    }

    private func refresh() {
        do {
            guard let current = try studio?.status() else { return }
            if current.revision != status?.revision {
                song = try studio?.song() ?? Song()
            }
            if current.activity == .recording {
                if let before = status, before.activity == .recording, current.beat < before.beat {
                    livePeaks = []
                    pass += 1
                }
                livePeaks.append(current.connected?.inputLevels[current.input.index] ?? 0)
            }
            if current != status { status = current }
        } catch {
            problem = error.localizedDescription
        }
    }

    private func updateMeters() {
        let levels = status?.connected?.inputLevels ?? [0, 0]
        for (index, peak) in levels.enumerated() { inputMeters[index].update(peak: peak) }
        guard let input = status?.input else { return }
        if levels[input.index] > 0.01 {
            quietRefreshes = 0
        } else if levels[input.other.index] > 0.05 {
            quietRefreshes += 1
        }
    }
}
