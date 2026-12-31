import SwiftUI

/// The whole window. There are two rooms: the song, where you build it, and the one
/// where you play. Recording happens in the second one, and the tuner covers both.
struct SongWindow: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            Header(model: model)
            notice
            if let note = model.status?.note, !model.isRecording {
                Notice(text: note) {
                    Button("OK") { model.send(.closeNote) }.buttonStyle(BigButton(height: 36))
                }
            }
            if let export = model.status?.export, !model.isRecording {
                ExportNotice(model: model, export: export)
            }
            if let tuner = model.status?.tuner {
                TunerView(model: model, tuner: tuner)
            } else {
                if model.hasContent { SectionStrip(model: model) }
                if model.isRecording || model.room == .play {
                    PlayRoom(model: model)
                } else {
                    Timeline(model: model)
                    if let track = model.track { TrackPanel(model: model, track: track) }
                }
            }
        }
        .foregroundStyle(Look.ink)
        .background(Look.ground)
        .ignoresSafeArea()
        .frame(minWidth: 960, minHeight: 620)
        .preferredColorScheme(.dark)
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
            Notice(text: problem) {
                if model.status?.connected == nil {
                    Button("Connect") { Task { await model.connect() } }
                        .buttonStyle(BigButton(fill: Look.bone, text: .black))
                }
            }
        } else if let input = model.betterInput, !model.isRecording {
            Notice(
                text:
                    "The sound comes from input \(input.index + 1), but this track listens to input \(input.other.index + 1)."
            ) {
                Button("Use input \(input.index + 1)") {
                    if let track = model.liveTrack { model.send(.setInput(track: track.id, input)) }
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black))
            }
        }
    }
}

private struct Notice<Action: View>: View {
    let text: String
    @ViewBuilder let action: Action

    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Look.warning)
            Text(text).font(.system(size: 14))
            Spacer()
            action
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .background(Look.raised)
    }
}
