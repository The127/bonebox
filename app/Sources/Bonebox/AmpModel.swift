import AVFoundation
import Observation

/// What the window shows. It asks the studio for its status while it's open.
@MainActor
@Observable
final class AmpModel {
    private(set) var status: Status?
    private(set) var problem: String?
    private(set) var inputMeters = [MeterLevel(), MeterLevel()]
    private(set) var outputMeter = MeterLevel()

    @ObservationIgnored private let studio = Studio()

    var isPlaying: Bool { status?.playing != nil }

    var gain: Float {
        get { status?.gain ?? 0 }
        set { send(.setGain(newValue)) }
    }

    var volume: Float {
        get { status?.volume ?? 0 }
        set { send(.setVolume(newValue)) }
    }

    var input: Socket {
        get { status?.input ?? .one }
        set { send(.setInput(newValue)) }
    }

    func refreshUntilCancelled() async {
        while !Task.isCancelled {
            refresh()
            try? await Task.sleep(for: .milliseconds(33))
        }
    }

    func togglePlaying() async {
        if isPlaying {
            send(.stop)
        } else if await AVCaptureDevice.requestAccess(for: .audio) {
            send(.start)
        } else {
            // Without the permission macOS delivers silence and no error.
            problem = """
                Bonebox may not use the microphone, and macOS counts the guitar as one. \
                Allow it in System Settings under Privacy & Security > Microphone.
                """
        }
    }

    private func send(_ command: Command) {
        do {
            try studio.execute(command)
        } catch {
            problem = error.localizedDescription
            return
        }
        problem = nil
        refresh()
    }

    private func refresh() {
        do {
            let current = try studio.status()
            if current != status { status = current }
            let levels = current.playing?.inputLevels ?? [0, 0]
            for (index, peak) in levels.enumerated() { inputMeters[index].update(peak: peak) }
            outputMeter.update(peak: current.playing?.outputLevel ?? 0)
        } catch {
            problem = error.localizedDescription
        }
    }
}
