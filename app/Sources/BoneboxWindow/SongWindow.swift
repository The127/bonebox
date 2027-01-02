import BoneboxLook
import SwiftUI

/// The whole window. There are two rooms: the song, where you build it, and the one
/// where you play. Recording happens in the second one, and the tuner covers both.
package struct SongWindow: View {
    @Bindable private var model: AppModel

    package init(model: AppModel) { self.model = model }

    package var body: some View {
        VStack(spacing: 0) {
            Header(model: model)
            notice
            if let note = model.status?.note, !model.isRecording {
                Notice(note) {
                    Button("OK") { model.send(.closeNote) }.buttonStyle(BigButton(height: .medium))
                }
            }
            if let export = model.status?.export, !model.isRecording {
                ExportNotice(model: model, export: export)
            }
            if let tuner = model.status?.tuner {
                TunerView(model: model, tuner: tuner)
            } else {
                if model.hasContent { SectionStrip(model: model) }
                if model.isRecording || model.room == .perform {
                    PerformRoom(model: model)
                } else if model.showsPianoRoll {
                    PianoRollPage(model: model)
                } else if model.showsLyricsPage {
                    LyricsPage(desk: model.lyricsDesk)
                } else {
                    Timeline(model: model)
                    if let track = model.track { TrackPanel(model: model, track: track) }
                }
            }
        }
        .overlay(alignment: .bottom) {
            if let edit = model.status?.aiEdit, !model.isRecording {
                Toast(edit, key: "⌘Z", action: "takes it back")
                    .frame(maxWidth: 760)
                    // Above the line of the piano roll that says what you can do.
                    .padding(.bottom, 44)
                    .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.2), value: model.status?.aiEdit)
        .foregroundStyle(Look.ink)
        .background(Look.ground)
        .ignoresSafeArea()
        .frame(minWidth: 1100, minHeight: 620)
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first(where: Midi.isMidi), !model.isRecording else {
                return false
            }
            model.importSong(file)
            return true
        }
    }

    @ViewBuilder private var notice: some View {
        if let problem = model.problem ?? model.status?.problem {
            Notice(problem) {
                if model.status?.connected == nil {
                    Button("Connect") { Task { await model.connect() } }
                        .buttonStyle(BigButton(.filled))
                }
            }
        } else if let input = model.betterInput, !model.isRecording {
            Notice(
                "There is a signal on input \(input.index + 1), but this track uses input \(input.other.index + 1)."
            ) {
                Button("Use input \(input.index + 1)") {
                    if let track = model.liveTrack { model.send(.setInput(track: track.id, input)) }
                }
                .buttonStyle(BigButton(.filled))
            }
        }
    }
}
