import BoneboxLook
import SwiftUI
import UniformTypeIdentifiers

/// Asks what to export and as what. The choice stays for the next time.
struct ExportPopover: View {
    @Bindable var model: AppModel

    var body: some View {
        PopoverFrame("Export \(model.status?.song ?? "")", width: 480) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    choice("Mixdown", isUsed: model.exportScope == .mixdown) {
                        model.exportScope = .mixdown
                    }
                    choice("Stems", isUsed: model.exportScope == .stems) {
                        model.exportScope = .stems
                    }
                    if let track = model.track {
                        choice("\(track.name) only", isUsed: model.exportScope == .activeTrack) {
                            model.exportScope = .activeTrack
                        }
                    }
                }
                hint(model.exportScope.hint)
            }
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    ForEach(SoundFormat.allCases, id: \.self) { format in
                        choice(format.name, isUsed: model.exportFormat == format) {
                            model.exportFormat = format
                        }
                    }
                }
                hint(model.exportFormat.hint)
            }
            HStack {
                Spacer()
                Button("Export…") { model.export() }
                    .buttonStyle(BigButton(.filled))
                    .keyboardShortcut(.defaultAction)
            }
        }
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(.look(.small)).foregroundStyle(Look.soft)
            .fixedSize(horizontal: false, vertical: true)
            .frame(minHeight: 34, alignment: .topLeading)
    }

    private func choice(_ name: String, isUsed: Bool, choose: @escaping () -> Void) -> some View {
        Button(action: choose) { Text(name).lineLimit(1) }
            .buttonStyle(ChoiceButton(isUsed: isUsed))
    }
}

enum ExportScope {
    case mixdown, stems, activeTrack

    var hint: String {
        switch self {
        case .mixdown: "The full mix without the metronome. Muted tracks are left out."
        case .stems:
            "One file per track, plus the mixdown. "
                + "All start at bar 1 and add up to the mix in any DAW."
        case .activeTrack: "This track alone, normalized to -1 dB."
        }
    }
}

extension SoundFormat {
    var name: String { rawValue.uppercased() }

    var hint: String {
        switch self {
        case .mp3: "320 kbit/s. Plays everywhere."
        case .wav: "24 bit, uncompressed. For any other DAW."
        case .flac: "24 bit, lossless, about half the size of WAV."
        case .m4a: "AAC, 256 kbit/s. For Apple devices."
        }
    }

    var type: UTType { UTType(filenameExtension: rawValue) ?? .audio }
}

/// Tells how far an export is, and where it went.
struct ExportNotice: View {
    let model: AppModel
    let export: Status.Export

    var body: some View {
        switch export.state {
        case .running:
            HStack(spacing: 14) {
                Text("Exporting…")
                ProgressView(value: export.progress ?? 0).frame(maxWidth: 320).tint(Look.bone)
                Spacer()
                close("Cancel")
            }
            .modifier(NoticeBar())
        case .done:
            Notice("Exported \(export.url?.lastPathComponent ?? "")", kind: .good) {
                Button("Show in Finder") {
                    if let url = export.url {
                        NSWorkspace.shared.activateFileViewerSelecting([url])
                    }
                    model.send(.endExport)
                }
                .buttonStyle(BigButton(.filled, height: .medium))
                close("Done")
            }
        case .failed:
            Notice(export.reason ?? "The export failed.") { close("OK") }
        }
    }

    private func close(_ name: String) -> some View {
        Button(name) { model.send(.endExport) }.buttonStyle(BigButton(height: .medium))
    }
}
