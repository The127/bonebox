import BoneboxLook
import SwiftUI

/// Every action has a menu item. The most important ones are single keys, because
/// you press them with an instrument in your hands.
package struct SongCommands: Commands {
    private let model: AppModel

    package init(model: AppModel) { self.model = model }

    package var body: some Commands {
        CommandGroup(replacing: .appInfo) {
            Button("About Bonebox") { HelpPage.showAbout() }
            LicensesButton()
            Divider()
            AiToolsToggle(model: model)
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
            Button("Open Demo Song") { model.openDemoSong() }
                .disabled(model.isRecording)
        }
        CommandGroup(replacing: .saveItem) {
            // Songs save themselves, so the usual key is free for this.
            Button("Take Snapshot") { model.takeSnapshot() }
                .keyboardShortcut("s")
                .disabled(model.isRecording)
            Button("Snapshots…") { model.showsSnapshots = true }
                .keyboardShortcut("s", modifiers: [.command, .shift])
                .disabled(model.isRecording)
        }
        CommandGroup(replacing: .importExport) {
            Button("Export…") { model.showsExport = true }
                .keyboardShortcut("e")
                .disabled(model.isRecording)
        }
        CommandGroup(replacing: .undoRedo) {
            Button("Undo") { model.undo() }
                .keyboardShortcut("z")
                .disabled(
                    !(model.status?.canUndo ?? false || model.tab == .lyrics)
                        || model.isRecording)
            Button("Redo") { model.redo() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                .disabled(
                    !(model.status?.canRedo ?? false || model.tab == .lyrics)
                        || model.isRecording)
        }
        CommandGroup(before: .toolbar) {
            AppearanceMenu(model: model)
            Divider()
        }
        CommandMenu("Song") {
            Button(model.activity == .stopped ? "Play" : "Stop") { model.playOrStop() }
                .keyboardShortcut(.space, modifiers: [])
            Button(model.isRecording ? "Stop Recording" : "Record") { model.recordOrStop() }
                .keyboardShortcut("r", modifiers: [])
            Button("Capture Last Performance") { model.capture() }
                .keyboardShortcut("k", modifiers: [])
                .disabled(model.status?.capturableSeconds == nil)
            Button("Tuner") { model.send(.setTuner(!model.tunerIsOn)) }
                .keyboardShortcut("t", modifiers: [])
                .disabled(model.isRecording || !(model.track?.canTune ?? false))
            Button(model.room == .arrange ? "Go to Perform" : "Go to Arrange") {
                model.toggleRoom()
            }
            .keyboardShortcut("n", modifiers: [])
            .disabled(model.isRecording)
            Button("Focus Track") { model.toggleFocus(model.track?.id) }
                .keyboardShortcut("h", modifiers: [])
                .disabled(model.isRecording)
            Button("Follow Playhead") { model.followAgain() }
                .keyboardShortcut("f", modifiers: [])
                .disabled(model.isRecording || model.follows)
            Button(model.showsPianoRoll ? "Close Piano Roll" : "Open Piano Roll") {
                model.togglePianoRoll()
            }
            .keyboardShortcut("e", modifiers: [])
            .disabled(model.isRecording || !model.canEditNotes)
            Button("Add Track…") { model.asksForInstrument = true }
                .keyboardShortcut("a", modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("Loop") { model.toggleLoop() }
                .keyboardShortcut("l", modifiers: [])
                .disabled(model.isRecording)
            Button("Tap Tempo") { model.tapTempo() }
                .keyboardShortcut("b", modifiers: [])
                .disabled(model.isRecording)
            Button("Metronome") { model.send(.setMetronome(!(model.status?.metronome ?? true))) }
                .keyboardShortcut("c", modifiers: [])
            Button("Previous Bar") { model.movePlayhead(by: -1) }
                .keyboardShortcut(.leftArrow, modifiers: [])
                .disabled(model.isRecording)
            Button("Next Bar") { model.movePlayhead(by: 1) }
                .keyboardShortcut(.rightArrow, modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("Add Section…") { model.addSection() }
                .disabled(model.isRecording || model.markerHere != nil)
            Button("Add or Remove Section") { model.send(.toggleMarker) }
                .keyboardShortcut("m", modifiers: [])
                .disabled(model.isRecording)
            Menu("Go to Section") {
                ForEach(model.song.markers) { marker in
                    Button(
                        "\(marker.name ?? "Section \(marker.number)")  (\(MarkerKeys.label(for: marker.number)))"
                    ) {
                        model.send(.goToMarker(marker.number))
                    }
                }
            }
            .disabled(model.isRecording || model.song.markers.isEmpty)
            Divider()
            ForEach(1..<10) { number in
                Button("Take \(number)") { model.chooseTake(number: number) }
                    .keyboardShortcut(KeyEquivalent(Character("\(number)")), modifiers: [])
                    .disabled(number > (model.clip?.takes.count ?? 0) || model.isRecording)
            }
            Button("Previous Track") { model.chooseTrack(by: -1) }
                .keyboardShortcut(.upArrow, modifiers: [])
                .disabled(model.isRecording)
            Button("Next Track") { model.chooseTrack(by: 1) }
                .keyboardShortcut(.downArrow, modifiers: [])
                .disabled(model.isRecording)
            Divider()
            Button("Remove Clip") { model.removeSelectedClip() }
                .keyboardShortcut(.delete, modifiers: [])
                .disabled(model.selectedClip == nil || model.isRecording)
        }
    }
}

/// A view of its own, like `AppearanceMenu`.
private struct AiToolsToggle: View {
    let model: AppModel

    var body: some View {
        Toggle(
            "Allow AI Tools",
            isOn: Binding(get: { model.allowsAiTools }, set: { model.allowAiTools($0) }))
    }
}

/// A view of its own, so that nothing but the theme builds it again. An open menu flickers if it
/// changes.
private struct AppearanceMenu: View {
    @Bindable var model: AppModel

    var body: some View {
        Picker("Appearance", selection: $model.theme) {
            ForEach(Theme.allCases, id: \.self) { Text($0.name) }
        }
    }
}
