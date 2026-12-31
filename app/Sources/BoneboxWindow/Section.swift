import BoneboxLook
import SwiftUI

/// A part of the song, like a verse. It starts at a marker and goes until the next
/// one.
struct Section: Equatable, Identifiable {
    /// Missing for what comes before the first marker.
    let marker: Song.Marker?
    let bar: Int
    let bars: Int

    var id: Int { bar }

    var name: String {
        guard let marker else { return "Start" }
        return marker.name ?? "Section \(marker.number)"
    }

    static func all(markers: [Song.Marker], songBars: Int) -> [Section] {
        let sorted = markers.sorted { $0.beat < $1.beat }
        var starts: [(marker: Song.Marker?, bar: Int)] = sorted.map { ($0, Int($0.beat / 4)) }
        if starts.first?.bar != 0 { starts.insert((nil, 0), at: 0) }
        // A marker behind the last note still needs some room.
        let end = max(songBars, (starts.last?.bar ?? 0) + 4)
        let ends = starts.dropFirst().map(\.bar) + [end]
        return zip(starts, ends).map { start, end in
            Section(marker: start.marker, bar: start.bar, bars: end - start.bar)
        }
    }
}

/// The whole song in one line. A click on a section goes there.
struct SectionStrip: View {
    @Bindable var model: AppModel

    private static let gap = 3.0

    var body: some View {
        let sections = model.sections
        let bars = Double(sections.last.map { $0.bar + $0.bars } ?? 1)
        HStack(spacing: 0) {
            if !model.isRecording { add }
            GeometryReader { space in
                let perBar = space.size.width / bars
                ZStack(alignment: .topLeading) {
                    ForEach(sections) { section in
                        block(section)
                            .frame(width: max(Double(section.bars) * perBar - Self.gap, 4))
                            .offset(x: Double(section.bar) * perBar)
                    }
                    SongProgress(model: model, pointsPerBar: perBar)
                        .frame(height: 3)
                        .offset(y: space.size.height + 3)
                }
            }
            .frame(height: 32)
        }
        .padding(.leading, model.isRecording ? 20 : 0)
        .padding(.trailing, 20)
        .padding(.top, 7)
        .padding(.bottom, 9)
        .background(Look.panel)
    }

    private func block(_ section: Section) -> some View {
        let isHere = section == model.section
        let isLooped = isHere && model.status?.loopBars != nil
        let isAtStart = model.activity == .stopped && model.status?.playheadBar == section.bar
        return Button {
            // A click on the one where you are already is about the section itself.
            if let marker = section.marker, marker == model.markerHere, isAtStart {
                model.openNaming(of: marker)
            } else {
                model.go(to: section)
            }
        } label: {
            Text(model.song.markers.isEmpty ? "No sections yet" : section.name)
                .font(.look(.small, isStrong: true))
                .lineLimit(1)
                .foregroundStyle(isLooped ? Look.onBright : isHere ? Look.ink : Look.soft)
                .padding(.horizontal, 10)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .background(isLooped ? Look.bone : isHere ? Look.line : Look.raised)
                .clipShape(.rect(cornerRadius: Look.Radius.medium))
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .allowsHitTesting(!model.isRecording)
        .help(section.marker.map { "\(section.name) (\(MarkerKeys.label(for: $0.number)))" } ?? "")
        .accessibilityLabel("Go to \(section.name)")
        .accessibilityAddTraits(isHere ? .isSelected : [])
        .contextMenu {
            Button("Loop") { model.loop(section) }
            if let marker = section.marker {
                Button("Rename…") { model.openNaming(of: marker) }
                Button("Remove") { model.remove(marker) }
            }
        }
    }

    /// Above "+ Add track", and as wide as the names of the tracks, so that the sections start
    /// where the song does.
    private var add: some View {
        let isTaken = model.markerHere != nil
        return Button("+ Add section") { model.addSection() }
            .buttonStyle(BigButton(height: .small))
            .disabled(isTaken)
            .fixedSize()
            .help(
                isTaken
                    ? "A section starts here already. Click it to rename it."
                    : "Add a section at the playhead (M)"
            )
            .padding(.leading, 20)
            .frame(width: Timeline.headerWidth, alignment: .leading)
            .popover(
                isPresented: Binding(
                    get: { model.namedMarker != nil }, set: { if !$0 { model.namedMarker = nil } }),
                arrowEdge: .bottom
            ) { SectionPopover(model: model) }
    }
}

/// How much of the song is over. It's a view of its own because it changes all the
/// time.
private struct SongProgress: View {
    let model: AppModel
    let pointsPerBar: Double

    var body: some View {
        Capsule()
            .fill(model.isRecording ? Look.record : Look.ink)
            .frame(width: max(model.beat / 4 * pointsPerBar, 3))
            .accessibilityHidden(true)
    }
}

/// Names a section. One click is enough for the usual names.
private struct SectionPopover: View {
    @Bindable var model: AppModel

    private static let names = [
        ["Intro", "Verse", "Pre-chorus", "Chorus"], ["Bridge", "Solo", "Breakdown", "Outro"],
    ]

    var body: some View {
        PopoverFrame("Section name") {
            ForEach(Self.names, id: \.self) { row in
                HStack(spacing: 8) {
                    ForEach(row, id: \.self) { name in
                        Button(name) { model.nameSection(name) }.buttonStyle(BigButton())
                    }
                }
            }
            HStack(spacing: 8) {
                TextField("Custom name", text: $model.typedSection)
                    .textFieldStyle(.roundedBorder)
                    .controlSize(.large)
                    .onSubmit { model.nameSection(model.typedSection) }
                Button("Remove section") {
                    if let marker = model.namedMarker { model.remove(marker) }
                }
                .buttonStyle(BigButton(height: .medium))
            }
        }
    }
}
