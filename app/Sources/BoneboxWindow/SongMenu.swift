import BoneboxLook
import SwiftUI
import UniformTypeIdentifiers

/// The name of the song. A click shows all songs and everything you can do with a
/// whole one.
struct SongMenu: View {
    @Bindable var model: AppModel

    var body: some View {
        Menu {
            ForEach(model.status?.songs ?? [], id: \.self) { song in
                Button {
                    model.send(.openSong(song))
                } label: {
                    if song == model.status?.song { Image(systemName: "checkmark") }
                    Text(song)
                }
            }
            Divider()
            Button("New Song") { model.send(.newSong) }
            Button("New Song from MIDI…") { model.chooseMidiSong() }
            Button("Open Demo Song") { model.openDemoSong() }
            Button("Rename…") { model.openRename() }
            Divider()
            Button("Take Snapshot") { model.takeSnapshot() }
            Button("Snapshots…") { model.showsSnapshots = true }
            Divider()
            Button("Export…") { model.showsExport = true }
        } label: {
            HStack(spacing: 6) {
                Text(model.status?.song ?? "").lineLimit(1)
                Image(systemName: "chevron.down").font(.look(.caption, isStrong: true))
            }
            .font(.look(.body, isStrong: true))
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .disabled(model.isRecording)
        .popover(isPresented: $model.showsSnapshots) { SnapshotsPopover(model: model) }
        .popover(isPresented: $model.showsExport) { ExportPopover(model: model) }
        .popover(isPresented: $model.showsRename) {
            PopoverFrame("Rename") {
                HStack(spacing: 12) {
                    TextField("Name", text: $model.typedName)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 240)
                        .onSubmit { model.rename() }
                    Button("Rename") { model.rename() }
                }
            }
        }
    }
}

enum Midi {
    static func choose(message: String) -> URL? {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.midi]
        panel.message = message
        return panel.runModal() == .OK ? panel.url : nil
    }

    static func isMidi(_ file: URL) -> Bool {
        ["mid", "midi"].contains(file.pathExtension.lowercased())
    }

    /// The name of the file, or of the folder around it if the file only says what
    /// is in it.
    static func songName(for file: URL) -> String {
        let name = file.deletingPathExtension().lastPathComponent
        guard name.lowercased().contains("all-instruments") else { return name }
        var folder = file.deletingLastPathComponent()
        if folder.lastPathComponent.lowercased() == "midi" { folder.deleteLastPathComponent() }
        return folder.lastPathComponent.replacingOccurrences(of: "-", with: " ").capitalized
    }
}
