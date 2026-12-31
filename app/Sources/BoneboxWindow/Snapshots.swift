import BoneboxLook
import SwiftUI

/// All snapshots of the song. Taking one needs no name, so you can do it at once and name
/// it afterwards, or never.
struct SnapshotsPopover: View {
    @Bindable var model: AppModel

    private var snapshots: [Status.Snapshot] { model.status?.snapshots ?? [] }

    var body: some View {
        PopoverFrame(width: 460) {
            HStack {
                Text("Snapshots").font(.look(.title))
                Spacer()
                Button("Take snapshot") { model.takeSnapshot() }
                    .buttonStyle(BigButton(.filled))
                    .help("Saves the current state of the song (Cmd+S)")
            }
            if snapshots.isEmpty {
                Text("A snapshot saves the arrangement and all track settings, to restore later.")
                    .foregroundStyle(Look.soft)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                ScrollView {
                    VStack(spacing: 6) {
                        ForEach(snapshots) { SnapshotRow(model: model, snapshot: $0) }
                    }
                }
                .frame(height: min(Double(snapshots.count) * 58 - 6, 340))
            }
        }
    }
}

private struct SnapshotRow: View {
    @Bindable var model: AppModel
    let snapshot: Status.Snapshot

    @FocusState private var isTyping: Bool

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                if model.renamedSnapshot == snapshot.name {
                    TextField(snapshot.name, text: $model.typedSnapshot)
                        .textFieldStyle(.plain)
                        .font(.look(.body, isStrong: true))
                        .focused($isTyping)
                        .onSubmit { model.renameSnapshot() }
                        .onAppear { isTyping = true }
                } else {
                    Text(snapshot.name).font(.look(.body, isStrong: true)).lineLimit(1)
                }
                Text(snapshot.date.formatted(.relative(presentation: .named)))
                    .font(.look(.small)).foregroundStyle(Look.soft)
                    .help(snapshot.date.formatted(date: .complete, time: .standard))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button("Restore") { model.restore(snapshot) }
                .buttonStyle(BigButton(height: .medium))
                .help("Goes back to this state. You can undo it.")
            Menu {
                Button("Rename") { model.startRenaming(snapshot) }
                Button("Delete") { model.send(.deleteSnapshot(snapshot.name)) }
            } label: {
                Image(systemName: "ellipsis").foregroundStyle(Look.soft)
                    .frame(width: 32, height: 36).contentShape(.rect)
            }
            .menuStyle(.button).menuIndicator(.hidden).buttonStyle(.plain).fixedSize()
            .accessibilityLabel("More for \(snapshot.name)")
        }
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .frame(height: 52)
        .background(Look.ground, in: .rect(cornerRadius: Look.Radius.large))
    }
}
