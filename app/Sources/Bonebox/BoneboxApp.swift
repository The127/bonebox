import SwiftUI

@main
struct BoneboxApp: App {
    // Not @State, because its macro only comes with Xcode and we build without it.
    private let model = AppModel(library: .musicDirectory.appending(path: "Bonebox"))

    private let licenses = LicenseList()

    var body: some Scene {
        Window("Bonebox", id: "song") {
            SongWindow(model: model)
                .task { await model.runUntilCancelled() }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1360, height: 850)
        .commands { SongCommands(model: model) }

        Window("Licenses", id: LicensesButton.window) { LicensesView(list: licenses) }
            .defaultSize(width: 860, height: 600)
            .defaultLaunchBehavior(.suppressed)
            .restorationBehavior(.disabled)
    }
}

/// Every action has a menu item. The most important ones are single keys, because
/// you press them with an instrument in your hands.
struct SongCommands: Commands {
    let model: AppModel

    var body: some Commands {
        CommandGroup(replacing: .appInfo) {
            Button("About Bonebox") { HelpPage.showAbout() }
            LicensesButton()
        }
        CommandGroup(replacing: .help) {
            Button(HelpPage.start.title) { HelpPage.start.open() }
                .keyboardShortcut("?")
            Divider()
            ForEach(HelpPage.allCases.filter { $0 != .start }, id: \.self) { page in
                Button(page.title) { page.open() }
            }
        }
        CommandGroup(replacing: .newItem) {
            Button("New Song") { model.send(.newSong) }
                .keyboardShortcut("n")
                .disabled(model.isRecording)
        }
        CommandGroup(after: .newItem) {
            Button("New Song from MIDI…") { model.chooseMidiSong() }
                .keyboardShortcut("i")
                .disabled(model.isRecording)
        }
        CommandGroup(replacing: .importExport) {
            Button("Export…") { model.showsExport = true }
                .keyboardShortcut("e")
                .disabled(model.isRecording)
        }
        CommandGroup(replacing: .undoRedo) {
            Button("Undo") { model.send(.undo) }
                .keyboardShortcut("z")
                .disabled(!(model.status?.canUndo ?? false) || model.isRecording)
            Button("Redo") { model.send(.redo) }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(!(model.status?.canRedo ?? false) || model.isRecording)
        }
        CommandMenu("Song") {
            Button(model.activity == .stopped ? "Play" : "Stop") { model.playOrStop() }
                .keyboardShortcut(.space, modifiers: [])
            Button(model.isRecording ? "Stop Recording" : "Record") { model.recordOrStop() }
                .keyboardShortcut("r", modifiers: [])
            Button("Keep That") { model.keep() }
                .keyboardShortcut("k", modifiers: [])
                .disabled(model.status?.keepableSeconds == nil)
            Button("Tuner") { model.send(.setTuner(!model.tunerIsOn)) }
                .keyboardShortcut("t", modifiers: [])
                .disabled(model.isRecording || !(model.track?.canTune ?? false))
            Button(model.room == .song ? "Go to Play" : "Go to Song") { model.toggleRoom() }
                .keyboardShortcut("n", modifiers: [])
                .disabled(model.isRecording)
            Button("Highlight Track") { model.toggleHighlight(model.track?.id) }
                .keyboardShortcut("h", modifiers: [])
                .disabled(model.isRecording)
            Button("Follow the Song") { model.followAgain() }
                .keyboardShortcut("f", modifiers: [])
                .disabled(model.isRecording || model.follows)
            Button("Add Track…") { model.asksForInstrument = true }
                .keyboardShortcut("a", modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("Loop On or Off") { model.toggleLoop() }
                .keyboardShortcut("l", modifiers: [])
                .disabled(model.isRecording)
            Button("Tap the Beat") { model.tapTempo() }
                .keyboardShortcut("b", modifiers: [])
                .disabled(model.isRecording)
            Button("Click On or Off") { model.send(.setClick(!(model.status?.click ?? true))) }
                .keyboardShortcut("c", modifiers: [])
            Button("One Bar Back") { model.movePlayhead(by: -1) }
                .keyboardShortcut(.leftArrow, modifiers: [])
                .disabled(model.isRecording)
            Button("One Bar Forward") { model.movePlayhead(by: 1) }
                .keyboardShortcut(.rightArrow, modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("New Section…") { model.addSection() }
                .disabled(model.isRecording || model.markerHere != nil)
            Button("Set or Remove Marker") { model.send(.toggleMarker) }
                .keyboardShortcut("m", modifiers: [])
                .disabled(model.isRecording)
            Menu("Go to Marker") {
                ForEach(model.song.markers) { marker in
                    Button(
                        "\(marker.name ?? "Marker \(marker.number)")  (\(MarkerKeys.label(for: marker.number)))"
                    ) {
                        model.send(.goToMarker(marker.number))
                    }
                }
            }
            .disabled(model.isRecording || model.song.markers.isEmpty)
            Divider()
            ForEach(1..<10) { number in
                Button("Play Take \(number)") { model.chooseTake(number: number) }
                    .keyboardShortcut(KeyEquivalent(Character("\(number)")), modifiers: [])
                    .disabled(number > (model.clip?.takes.count ?? 0) || model.isRecording)
            }
            Button("Track Above") { model.chooseTrack(by: -1) }
                .keyboardShortcut(.upArrow, modifiers: [])
                .disabled(model.isRecording)
            Button("Track Below") { model.chooseTrack(by: 1) }
                .keyboardShortcut(.downArrow, modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("Remove Recording from Song") { model.removeSelectedClip() }
                .keyboardShortcut(.delete, modifiers: [])
                .disabled(model.selectedClip == nil || model.isRecording)
        }
    }
}
