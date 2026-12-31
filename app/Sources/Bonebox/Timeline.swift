import SwiftUI

/// The song from left to right, with one row for each track. Click the bar
/// numbers to move the playhead, click a recording to see its takes, and pinch to
/// zoom.
struct Timeline: View {
    @Bindable var model: AppModel

    static let rulerHeight = 58.0
    private static let headerWidth = 262.0
    private static let beatsPerBar = 4.0

    private var pointsPerBar: Double { model.pointsPerBeat * Self.beatsPerBar }
    private var tracks: [Status.Track] { model.status?.tracks ?? [] }

    /// Always some empty bars after the last recording.
    private var bars: Int {
        let ends =
            model.clips.flatMap(\.takes).map { $0.startBeat + $0.beats }
            + model.grooves.map { $0.start + Double($0.bars) * Self.beatsPerBar }
            + model.notes.tracks.compactMap(\.notes.last).map { $0.beat + $0.beats }
        return max(32, Int((ends.max() ?? 0) / Self.beatsPerBar) + 16)
    }

    /// The rows share the space, but stay big enough to click.
    private func rowHeight(in height: Double) -> Double {
        let space = height - Self.rulerHeight
        return min(max(space / Double(max(tracks.count, 1)), 54), 150)
    }

    var body: some View {
        GeometryReader { space in
            let row = rowHeight(in: space.size.height)
            let height = max(
                Self.rulerHeight + row * Double(tracks.count), space.size.height)
            ScrollViewReader { list in
                ScrollView(.vertical) {
                    HStack(alignment: .top, spacing: 0) {
                        headers(row: row)
                        ScrollView(.horizontal) { lanes(row: row, height: height) }
                            .scrollPosition($model.scroll)
                            .onScrollPhaseChange { _, phase in
                                if phase == .interacting { model.scrolledByHand() }
                            }
                            .onScrollGeometryChange(for: ClosedRange<Double>.self) { scrolled in
                                let start = scrolled.contentOffset.x
                                return start...max(start + scrolled.containerSize.width, start)
                            } action: { _, part in
                                model.sees(part)
                            }
                            .overlay {
                                if model.clips.isEmpty, model.grooves.isEmpty,
                                    model.notes.tracks.isEmpty
                                {
                                    FirstSteps()
                                }
                            }
                    }
                    .frame(height: height, alignment: .top)
                }
                .onChange(of: model.status?.activeTrack) { _, track in
                    withAnimation { list.scrollTo(track) }
                }
            }
        }
        .frame(minHeight: 200)
        .overlay(alignment: .bottom) {
            if !model.follows {
                Button {
                    model.followAgain()
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "arrow.right.to.line")
                        Text("Follow the song")
                        KeyHint(key: "F")
                    }
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black))
                .shadow(radius: 8)
                .padding(.bottom, 12)
                .padding(.leading, Self.headerWidth)
            }
        }
        .gesture(
            MagnifyGesture()
                .onChanged { model.zoom(by: $0.magnification) }
                .onEnded { _ in model.endZoom() })
    }

    private func headers(row: Double) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            AddTrack(model: model)
                .frame(maxWidth: .infinity, minHeight: Self.rulerHeight, alignment: .leading)
                .padding(.leading, 12)
                .background(Look.panel)
                .modifier(StaysAtTheTop())
                .zIndex(1)
            ForEach(tracks) { track in
                TrackHeader(model: model, track: track).frame(height: row).id(track.id as Int?)
            }
            Spacer(minLength: 0)
        }
        .frame(width: Self.headerWidth)
        .background(Look.panel)
        .overlay(alignment: .trailing) { Look.line.frame(width: 1) }
    }

    private func lanes(row: Double, height: Double) -> some View {
        ZStack(alignment: .topLeading) {
            grid(row: row)
            loopRegion(height: height)
            ForEach(Array(tracks.enumerated()), id: \.element.id) { index, track in
                if let part = model.notes(of: track) {
                    NotesStrip(
                        notes: part.notes, color: Look.color(of: track.instrument),
                        width: Double(bars) * pointsPerBar, pointsPerBeat: model.pointsPerBeat
                    )
                    .equatable()
                    .opacity((track.playsNotes ? 0.6 : 0.25) * model.presence(of: track))
                    .frame(height: row - 14)
                    .offset(y: Self.rulerHeight + row * Double(index) + 7)
                    .allowsHitTesting(false)
                }
            }
            ForEach(Array(tracks.enumerated()), id: \.element.id) { index, track in
                let clips = model.song.tracks.first { $0.id == track.id }?.clips ?? []
                ForEach(clips) { clip in
                    ClipBox(
                        clip: clip, color: Look.color(of: track.instrument),
                        isSelected: clip.id == model.selectedClip
                    ) {
                        model.choose(track: track.id)
                        model.selectedClip = clip.id
                    }
                    .opacity(model.presence(of: track))
                    .frame(
                        width: max((clip.playingTake?.beats ?? 0) * model.pointsPerBeat, 8),
                        height: row - 10
                    )
                    .offset(
                        x: (clip.playingTake?.startBeat ?? 0) * model.pointsPerBeat,
                        y: Self.rulerHeight + row * Double(index) + 5)
                }
            }
            ForEach(Array(tracks.enumerated()), id: \.element.id) { index, track in
                let drums = model.song.tracks.first { $0.id == track.id }?.drums
                ForEach(drums?.grooves ?? []) { groove in
                    GrooveBox(groove: groove, isSelected: groove.id == model.selectedClip) {
                        model.choose(track: track.id)
                        model.selectedClip = groove.id
                    }
                    .opacity(model.presence(of: track))
                    .frame(width: Double(groove.bars) * pointsPerBar - 2, height: row - 10)
                    .offset(
                        x: groove.start * model.pointsPerBeat,
                        y: Self.rulerHeight + row * Double(index) + 5)
                }
            }
            ForEach(model.song.markers) { marker in
                Look.bone.opacity(0.6)
                    .frame(width: 1, height: height)
                    .offset(x: marker.beat * model.pointsPerBeat)
                    .allowsHitTesting(false)
            }
            playhead(height: height)
            ruler.modifier(StaysAtTheTop())
        }
        .frame(width: Double(bars) * pointsPerBar, height: height, alignment: .topLeading)
    }

    private func grid(row: Double) -> some View {
        let active = tracks.firstIndex { $0.id == model.status?.activeTrack } ?? 0
        return TiledCanvas(width: Double(bars) * pointsPerBar) { context, size, part in
            let activeRow = CGRect(
                x: 0, y: Self.rulerHeight + row * Double(active), width: size.width, height: row)
            context.fill(Path(activeRow), with: .color(Look.raised.opacity(0.45)))
            for index in 0...tracks.count {
                let y = Self.rulerHeight + row * Double(index)
                let line = CGRect(x: 0, y: y, width: size.width, height: 1)
                context.fill(Path(line), with: .color(Look.raised))
            }
            for bar in barNumbers(in: part) {
                let line = CGRect(
                    x: Double(bar) * pointsPerBar, y: 0, width: 1, height: size.height)
                context.fill(Path(line), with: .color(bar % 4 == 0 ? Look.line : Look.raised))
            }
        }
        .contentShape(.rect)
        .gesture(
            SpatialTapGesture().onEnded { tap in
                let row = Int((tap.location.y - Self.rulerHeight) / row)
                if tap.location.y > Self.rulerHeight, tracks.indices.contains(row) {
                    model.choose(track: tracks[row].id)
                }
                movePlayhead(to: tap.location.x)
            }
        )
        .accessibilityLabel("Bars")
    }

    /// The bar numbers and the markers. They stay visible while you scroll down.
    private var ruler: some View {
        ZStack(alignment: .topLeading) {
            TiledCanvas(width: Double(bars) * pointsPerBar) { context, size, part in
                let labelEvery = pointsPerBar < 40 ? 4 : 1
                for bar in barNumbers(in: part) {
                    let x = Double(bar) * pointsPerBar
                    let line = CGRect(x: x, y: 0, width: 1, height: size.height)
                    context.fill(Path(line), with: .color(bar % 4 == 0 ? Look.line : Look.raised))
                    if bar % labelEvery == 0 {
                        let number = Text("\(bar + 1)").font(.system(size: 12))
                            .foregroundStyle(Look.soft)
                        context.draw(number, at: CGPoint(x: x + 6, y: 17), anchor: .leading)
                    }
                }
            }
            .background(Look.ground)
            .contentShape(.rect)
            .gesture(SpatialTapGesture().onEnded { movePlayhead(to: $0.location.x) })
            loopRegion(height: Self.rulerHeight)
            ForEach(model.song.markers) { marker in
                MarkerFlag(number: marker.number) { model.send(.goToMarker(marker.number)) }
                    .offset(x: marker.beat * model.pointsPerBeat, y: 28)
            }
            playhead(height: Self.rulerHeight)
        }
        .frame(height: Self.rulerHeight)
    }

    private func barNumbers(in part: ClosedRange<Double>) -> Range<Int> {
        let first = max(Int(part.lowerBound / pointsPerBar), 0)
        return first..<max(min(Int(part.upperBound / pointsPerBar) + 1, bars), first)
    }

    private func movePlayhead(to x: Double) {
        model.selectedClip = nil
        model.send(.setPlayhead(bar: Int(x / pointsPerBar)))
    }

    @ViewBuilder private func loopRegion(height: Double) -> some View {
        if let status = model.status, let loop = status.loopBars {
            Look.bone.opacity(0.1)
                .overlay(alignment: .top) { Look.bone.frame(height: 3) }
                .frame(width: Double(loop) * pointsPerBar, height: height)
                .offset(x: Double(status.playheadBar) * pointsPerBar)
                .allowsHitTesting(false)
        }
    }

    private func playhead(height: Double) -> some View {
        Look.ink
            .frame(width: 2, height: height)
            .offset(x: (model.status?.beat ?? 0) * model.pointsPerBeat - 1)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// The left end of a row. A click makes the track ready to record.
private struct TrackHeader: View {
    let model: AppModel
    let track: Status.Track

    private var isActive: Bool { track.id == model.status?.activeTrack }
    private var isLive: Bool { track.id == model.status?.liveTrack }

    var body: some View {
        HStack(spacing: 4) {
            Button {
                model.selectedClip = nil
                model.choose(track: track.id)
                if track.instrument == .drums { model.selectNearestGroove() }
            } label: {
                HStack(spacing: 10) {
                    InstrumentIcon(
                        instrument: track.instrument, color: Look.color(of: track.instrument)
                    )
                    .frame(width: 28)
                    .frame(maxHeight: 54)
                    .padding(.vertical, 5)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(track.name)
                            .font(.system(size: track.name.count > 8 ? 13 : 15, weight: .semibold))
                            .lineLimit(isLive ? 1 : 2)
                            .help(track.name)
                        if isLive {
                            Label("Ready", systemImage: "circle.fill")
                                .font(.system(size: 12))
                                .labelStyle(SmallLabel())
                                .foregroundStyle(Look.record)
                        }
                    }
                    Spacer(minLength: 0)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(track.name)
            .accessibilityAddTraits(isActive ? .isSelected : [])

            RowButton(
                symbol: track.muted ? "speaker.slash.fill" : "speaker.wave.2.fill",
                isOn: track.muted, help: track.muted ? "Let it play" : "Silence this track"
            ) { model.send(.setMuted(track: track.id, !track.muted)) }
            RowButton(
                symbol: "flashlight.on.fill", isOn: track.id == model.status?.highlightedTrack,
                help: "Make this track stand out (H)"
            ) { model.toggleHighlight(track.id) }
            RowButton(
                symbol: "headphones", isOn: track.solo,
                help: track.solo ? "Hear all tracks" : "Hear only this track"
            ) { model.send(.setSolo(track: track.id, !track.solo)) }
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .background(isActive ? Look.raised : .clear)
        .overlay(alignment: .top) { Look.raised.frame(height: 1) }
    }
}

private struct SmallLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 5) {
            configuration.icon.font(.system(size: 7))
            configuration.title
        }
    }
}

private struct RowButton: View {
    let symbol: String
    let isOn: Bool
    let help: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 14))
                .foregroundStyle(isOn ? .black : Look.soft)
                .frame(width: 32, height: 36)
                .background(isOn ? Look.bone : .clear, in: .rect(cornerRadius: 9))
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
    }
}

private struct AddTrack: View {
    @Bindable var model: AppModel

    var body: some View {
        Button {
            model.asksForInstrument = true
        } label: {
            HStack(spacing: 8) {
                Image(systemName: "plus")
                Text("Add track")
                KeyHint(key: "A")
            }
        }
        .buttonStyle(BigButton())
        .fixedSize()
        .popover(isPresented: $model.asksForInstrument, arrowEdge: .bottom) {
            AddTrackPopover(model: model)
        }
    }
}

private struct MarkerFlag: View {
    let number: Int
    let goThere: () -> Void

    var body: some View {
        Button(action: goThere) {
            HStack(spacing: 5) {
                Text("\(number)").fontWeight(.bold)
                Text(MarkerKeys.label(for: number)).opacity(0.65).accessibilityHidden(true)
            }
            .font(.system(size: 12))
            .foregroundStyle(.black)
            .padding(.horizontal, 8)
            .frame(height: 24)
            .background(Look.bone, in: .rect(bottomTrailingRadius: 6, topTrailingRadius: 6))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help("Go to marker \(number). With the playhead here, M removes it.")
        .accessibilityLabel("Go to marker \(number)")
    }
}

/// Keeps a view at the top edge while everything else scrolls down.
private struct StaysAtTheTop: ViewModifier {
    func body(content: Content) -> some View {
        content.visualEffect { content, place in
            content.offset(y: max(-place.frame(in: .scrollView(axis: .vertical)).minY, 0))
        }
    }
}

/// The notes of a track, high ones at the top. Recordings lie over them.
private struct NotesStrip: View, Equatable {
    let notes: [Notes.Note]
    let color: Color
    let width: Double
    let pointsPerBeat: Double

    var body: some View {
        let lowest = notes.map(\.pitch).min() ?? 0
        let highest = notes.map(\.pitch).max() ?? 0
        let steps = Double(max(highest - lowest, 8) + 1)
        TiledCanvas(width: width) { context, size, part in
            let height = max(size.height / steps, 2)
            var path = Path()
            for note in notes {
                let x = note.beat * pointsPerBeat
                let length = max(note.beats * pointsPerBeat - 1, 2)
                guard x < part.upperBound, x + length > part.lowerBound else { continue }
                let y = Double(highest - note.pitch) / steps * (size.height - height)
                path.addRect(CGRect(x: x, y: y, width: length, height: height))
            }
            context.fill(path, with: .color(color))
        }
    }
}

/// A beat, drawn as often as it repeats.
private struct GrooveBox: View {
    let groove: Song.Groove
    let isSelected: Bool
    let select: () -> Void

    private var color: Color { Look.color(of: .drums) }

    var body: some View {
        Button(action: select) {
            GeometryReader { space in
                TiledCanvas(width: space.size.width) { context, size, part in
                    draw(in: context, size: size, part: part)
                }
            }
            .padding(5)
            .background(color.opacity(isSelected ? 0.28 : 0.15))
            .clipShape(.rect(cornerRadius: 9))
            .overlay {
                RoundedRectangle(cornerRadius: 9)
                    .strokeBorder(isSelected ? Look.ink : color, lineWidth: isSelected ? 2 : 1)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Beat, \(groove.bars) bars")
    }

    private func draw(in context: GraphicsContext, size: CGSize, part: ClosedRange<Double>) {
        let beats = Double(groove.bars * 4)
        let length = Double(groove.pattern.bars * 4)
        let row = size.height / Double(Drum.allCases.count)
        for start in stride(from: 0, to: beats, by: length) {
            for hit in groove.pattern.hits where start + hit.at < beats {
                let x = (start + hit.at) / beats * size.width + 1
                guard part.contains(x) else { continue }
                let index = Double(Drum.allCases.firstIndex(of: hit.drum) ?? 0)
                let mark = CGRect(x: x, y: index * row + 1, width: 3, height: max(row - 2, 2))
                context.fill(Path(mark), with: .color(color.opacity(0.35 + hit.strength * 0.65)))
            }
        }
    }
}

private struct ClipBox: View {
    let clip: Song.Clip
    let color: Color
    let isSelected: Bool
    let select: () -> Void

    var body: some View {
        Button(action: select) {
            Waveform(peaks: clip.playingTake?.peaks ?? [], color: color)
                .padding(.vertical, 6)
                .background(color.opacity(isSelected ? 0.28 : 0.15))
                .clipShape(.rect(cornerRadius: 9))
                .overlay {
                    RoundedRectangle(cornerRadius: 9)
                        .strokeBorder(isSelected ? Look.ink : color, lineWidth: isSelected ? 2 : 1)
                }
                .overlay(alignment: .topLeading) { badge }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Recording with \(clip.takes.count) takes")
    }

    @ViewBuilder private var badge: some View {
        let text =
            clip.playingTake?.missing == true
            ? "File is missing" : clip.takes.count > 1 ? "\(clip.takes.count) takes" : nil
        if let text {
            Text(text)
                .font(.system(size: 12, weight: .semibold))
                .fixedSize()
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(Look.ground, in: .rect(cornerRadius: 5))
                .padding(7)
        }
    }
}

/// Says what to do in an empty song.
private struct FirstSteps: View {
    var body: some View {
        VStack(spacing: 10) {
            Text("Just play.").font(.system(size: 30, weight: .bold))
            HStack(spacing: 6) {
                Text("If it was good, press")
                KeyHint(key: "K")
                Text("to keep it. Or press")
                KeyHint(key: "R")
                Text("to record with a click.")
            }
            .font(.system(size: 15))
            .foregroundStyle(Look.soft)
        }
        .allowsHitTesting(false)
    }
}
