import SwiftUI

@main
struct BoneboxApp: App {
    // Not @State, because its macro only comes with Xcode and we build without it.
    private let model = AmpModel()

    var body: some Scene {
        Window("Guitar", id: "guitar") {
            AmpView(model: model)
        }
        .windowResizability(.contentMinSize)
        .defaultSize(width: 460, height: 520)
        .commands {
            CommandMenu("Guitar") {
                PlayButton(model: model)
                    .keyboardShortcut(.space, modifiers: [])
                Divider()
                Button("More Gain") { model.gain = min(model.gain + 1, 10) }
                    .keyboardShortcut(.upArrow)
                Button("Less Gain") { model.gain = max(model.gain - 1, 0) }
                    .keyboardShortcut(.downArrow)
            }
        }
    }
}

struct PlayButton: View {
    let model: AmpModel

    var body: some View {
        Button(
            model.isPlaying ? "Stop" : "Play",
            systemImage: model.isPlaying ? "stop.fill" : "play.fill"
        ) {
            Task { await model.togglePlaying() }
        }
    }
}
