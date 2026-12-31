import SwiftUI

/// Something that is part of the app, and what you may do with it. The build writes
/// the list.
struct License: Decodable, Identifiable {
    let name: String
    let version: String
    let by: String
    let license: String
    let url: String
    let note: String
    let text: String

    var id: String { name }

    static func all(in file: URL?) -> [License] {
        guard let file, let json = try? Data(contentsOf: file) else { return [] }
        return (try? JSONDecoder().decode([License].self, from: json)) ?? []
    }
}

@MainActor
@Observable
final class LicenseList {
    let licenses: [License]
    var chosen: License.ID?

    init(file: URL? = Bundle.main.url(forResource: "Licenses", withExtension: "json")) {
        licenses = License.all(in: file)
        chosen = licenses.first?.id
    }
}

struct LicensesView: View {
    @Bindable var list: LicenseList

    var body: some View {
        HStack(spacing: 0) {
            ScrollView {
                VStack(spacing: 2) {
                    ForEach(list.licenses) { license in
                        row(license)
                    }
                }
                .padding(12)
            }
            .frame(width: 270)
            .background(Look.panel)
            if let license = list.licenses.first(where: { $0.id == list.chosen }) {
                LicenseText(license: license).id(license.id)
            } else {
                Text("The list of licenses is missing in this build.")
                    .foregroundStyle(Look.soft)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .foregroundStyle(Look.ink)
        .background(Look.ground)
        .frame(minWidth: 760, minHeight: 440)
        .preferredColorScheme(.dark)
    }

    private func row(_ license: License) -> some View {
        let isChosen = license.id == list.chosen
        return Button {
            list.chosen = license.id
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(license.name).font(.system(size: 14, weight: .semibold))
                Text(license.license).font(.system(size: 12)).foregroundStyle(Look.soft)
            }
            .lineLimit(1)
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(isChosen ? Look.line : .clear, in: .rect(cornerRadius: 8))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

private struct LicenseText: View {
    let license: License

    private var origin: String {
        [license.version, license.by.isEmpty ? "" : "by \(license.by)"]
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(license.name).font(.system(size: 22, weight: .bold))
                    if !origin.isEmpty { Text(origin).foregroundStyle(Look.soft) }
                    if let url = URL(string: license.url) {
                        Link(license.url, destination: url).tint(Look.bone)
                    }
                }
                if !license.note.isEmpty { Text(license.note) }
                Text(license.text)
                    .font(.system(size: 12, design: .monospaced))
                    .foregroundStyle(Look.soft)
                    .padding(.top, 6)
            }
            .font(.system(size: 14))
            .textSelection(.enabled)
            .padding(24)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// Opens the list of everything that is part of the app.
struct LicensesButton: View {
    static let window = "licenses"

    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Licenses") { openWindow(id: Self.window) }
    }
}
