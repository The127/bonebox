import SwiftUI

/// The whole window. It shows only what you need for what you're doing: the big
/// stage while you record, the tuner while you tune, and otherwise the song.
struct SongWindow: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            Header(model: model)
            notice
            if model.tunerIsOn {
                TunerView(note: model.status?.note)
            } else if model.isRecording {
                StageView(model: model)
            } else {
                Timeline(model: model)
                panel
            }
        }
        .foregroundStyle(Look.ink)
        .background(Look.ground)
        .ignoresSafeArea()
        .frame(minWidth: 960, minHeight: 560)
        .preferredColorScheme(.dark)
    }

    /// One click deep and never deeper: either the takes of what you clicked, or
    /// the sound.
    @ViewBuilder private var panel: some View {
        Group {
            if let clip = model.clip {
                TakesPanel(model: model, clip: clip)
            } else {
                SoundPanel(model: model)
            }
        }
        .padding(20)
        // Always the same height, so that the song doesn't jump when you click.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .frame(height: 260)
        .background(Look.panel)
        .overlay(alignment: .top) { Look.line.frame(height: 1) }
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
            Notice(text: "Your guitar seems to be in input \(input.index + 1).") {
                Button("Use input \(input.index + 1)") { model.send(.setInput(input)) }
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
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Look.guitar)
            Text(text).font(.system(size: 14))
            Spacer()
            action
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .background(Look.raised)
    }
}
