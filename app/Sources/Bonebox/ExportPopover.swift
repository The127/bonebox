import SwiftUI
import UniformTypeIdentifiers

/// Asks what to export and as what. The choice stays for the next time.
struct ExportPopover: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("Export \(model.status?.song ?? "")").font(.system(size: 18, weight: .semibold))
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    choice("Whole song", isUsed: model.exportScope == .song) {
                        model.exportScope = .song
                    }
                    choice("Every track", isUsed: model.exportScope == .everyTrack) {
                        model.exportScope = .everyTrack
                    }
                    if let track = model.track {
                        choice("Only \(track.name)", isUsed: model.exportScope == .activeTrack) {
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
                    .buttonStyle(BigButton(fill: Look.bone, text: .black))
                    .keyboardShortcut(.defaultAction)
            }
        }
        .foregroundStyle(Look.ink)
        .padding(22)
        .frame(width: 480)
        .background(Look.panel)
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(.system(size: 13)).foregroundStyle(Look.soft)
            .fixedSize(horizontal: false, vertical: true)
            .frame(minHeight: 34, alignment: .topLeading)
    }

    private func choice(_ name: String, isUsed: Bool, choose: @escaping () -> Void) -> some View {
        Button(action: choose) { Text(name).lineLimit(1) }
            .buttonStyle(
                BigButton(
                    fill: isUsed ? Look.ink : Look.raised, text: isUsed ? .black : Look.ink,
                    height: 40)
            )
            .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}

enum ExportScope {
    case song, everyTrack, activeTrack

    var hint: String {
        switch self {
        case .song: "What you hear, without the click. Muted tracks are left out."
        case .everyTrack:
            "A file for each track and one for the whole song. "
                + "Stack the tracks in another program and you get the same song."
        case .activeTrack: "This track alone, as loud as possible."
        }
    }
}

extension SoundFormat {
    var name: String { rawValue.uppercased() }

    var hint: String {
        switch self {
        case .mp3: "For sending to friends. Plays everywhere."
        case .wav: "For FL Studio and every other music program. Best quality, big files."
        case .flac: "The same quality as WAV in half the size."
        case .m4a: "For Apple devices. Small and good."
        }
    }

    var type: UTType { UTType(filenameExtension: rawValue) ?? .audio }
}

/// Tells how far an export is, and where it went.
struct ExportNotice: View {
    let model: AppModel
    let export: Status.Export

    var body: some View {
        HStack(spacing: 14) {
            switch export.state {
            case .running:
                Text("Exporting…")
                ProgressView(value: export.progress ?? 0).frame(maxWidth: 320).tint(Look.bone)
                Spacer()
                Button("Cancel") { model.send(.endExport) }.buttonStyle(BigButton(height: 36))
            case .done:
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Look.good)
                Text("Exported \(export.url?.lastPathComponent ?? "")").lineLimit(1)
                Spacer()
                Button("Show in Finder") {
                    if let url = export.url {
                        NSWorkspace.shared.activateFileViewerSelecting([url])
                    }
                    model.send(.endExport)
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black, height: 36))
                Button("Done") { model.send(.endExport) }.buttonStyle(BigButton(height: 36))
            case .failed:
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Look.warning)
                Text(export.reason ?? "The export didn't work.")
                Spacer()
                Button("OK") { model.send(.endExport) }.buttonStyle(BigButton(height: 36))
            }
        }
        .font(.system(size: 14))
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .background(Look.raised)
    }
}
