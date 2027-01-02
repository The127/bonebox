import AppKit
import BoneboxLook
import SwiftUI

/// The song from left to right, with one row for each track. Click the bar
/// numbers to move the playhead, click a recording to see its takes, and pinch to
/// zoom.
struct Timeline: View {
    let model: AppModel

    static let rulerHeight = 34.0
    static let headerWidth = 262.0
    private static let beatsPerBar = 4.0

    private var pointsPerBar: Double { model.pointsPerBeat * Self.beatsPerBar }
    private var tracks: [Status.Track] { model.status?.tracks ?? [] }

    /// Always some empty bars after the end of the song.
    private var bars: Int {
        max(32, model.songBars + 16)
    }

    /// The rows share the space, but stay big enough to click. If they don't fit, the last one
    /// that you see is cut in half, so that nobody takes the list for complete.
    private func rowHeight(in height: Double) -> Double {
        let lowest = 48.0
        let space = height - Self.rulerHeight
        let share = space / Double(max(tracks.count, 1))
        if share >= lowest { return min(share, 150) }
        return space / (max((space / lowest - 0.5).rounded(.down), 1) + 0.5)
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
                            .overlay {
                                if !model.hasContent {
                                    FirstSteps(
                                        model: model,
                                        isKeys: model.recordTrack?.instrument == .keys,
                                        lacksInterface: model.lacksInterface)
                                }
                            }
                    }
                    .frame(height: height, alignment: .top)
                    .overlay { EdgeShade(edge: .top) }
                    .overlay { EdgeShade(edge: .bottom) }
                }
                .scrollIndicatorsFlash(trigger: tracks.count)
                .onAppear { list.scrollTo(model.status?.activeTrack) }
                .onChange(of: model.status?.activeTrack) { _, track in
                    withAnimation { list.scrollTo(track) }
                }
            }
        }
        .frame(minHeight: 200)
        .overlay(alignment: .bottom) {
            if model.offersToFollow {
                FollowButton(model: model)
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
                    .opacity((track.midiPlayback ? 0.8 : 0.3) * model.presence(of: track))
                    .frame(height: clipHeight(of: track, row: row))
                    .offset(y: Self.rulerHeight + row * Double(index) + 5)
                    .allowsHitTesting(false)
                }
            }
            ForEach(Array(tracks.enumerated()), id: \.element.id) { index, track in
                let clips = model.song.tracks.first { $0.id == track.id }?.clips ?? []
                ForEach(clips) { clip in
                    ClipBox(
                        clip: clip, color: Look.color(of: track.instrument),
                        isSelected: clip.id == model.selectedClip
                    ) { model.select(clip: clip.id, on: track) }
                    .opacity(model.presence(of: track))
                    .frame(
                        width: max((clip.playingTake?.beats ?? 0) * model.pointsPerBeat, 8),
                        height: clipHeight(of: track, row: row)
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
                        model.select(clip: groove.id, on: track)
                    }
                    .opacity(model.presence(of: track))
                    .frame(width: Double(groove.bars) * pointsPerBar - 2, height: row - 10)
                    .offset(
                        x: groove.start * model.pointsPerBeat,
                        y: Self.rulerHeight + row * Double(index) + 5)
                }
            }
            ForEach(Array(tracks.enumerated()), id: \.element.id) { index, track in
                let lyrics = model.song.lyrics(of: track.id)
                if !lyrics.isEmpty {
                    LyricsLane(
                        lines: lyrics, width: Double(bars) * pointsPerBar,
                        pointsPerBeat: model.pointsPerBeat
                    )
                    .equatable()
                    .opacity(model.presence(of: track))
                    .frame(height: LyricsLane.height)
                    .contentShape(.rect)
                    .gesture(
                        SpatialTapGesture().onEnded { tap in
                            let beat = tap.location.x / model.pointsPerBeat
                            let line = lyrics.last {
                                $0.kind == .sung && ($0.beat ?? .infinity) <= beat
                            }
                            if let line { model.open(lyric: line, on: track) }
                        }
                    )
                    .accessibilityLabel("Lyrics of \(track.name)")
                    .offset(
                        y: Self.rulerHeight + row * Double(index + 1) - LyricsLane.height - 3)
                }
            }
            ForEach(model.song.markers) { marker in
                Look.bone.opacity(0.6)
                    .frame(width: 1, height: height)
                    .offset(x: marker.beat * model.pointsPerBeat)
                    .allowsHitTesting(false)
            }
            Playhead(model: model, movesTimeline: true)
            ruler.modifier(StaysAtTheTop())
        }
        .frame(width: Double(bars) * pointsPerBar, height: height, alignment: .topLeading)
    }

    /// Lyrics stand below what the voice sings.
    private func clipHeight(of track: Status.Track, row: Double) -> Double {
        row - 10 - (model.song.lyrics(of: track.id).isEmpty ? 0 : LyricsLane.height)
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
                    model.select(track: tracks[row].id)
                }
                movePlayhead(to: tap.location.x)
                // A second gesture for this never gets its clicks next to this one.
                if NSApplication.shared.currentEvent?.clickCount == 2,
                    tap.location.y > Self.rulerHeight, tracks.indices.contains(row)
                {
                    model.editNotes(on: tracks[row])
                }
            }
        )
        .accessibilityLabel("Bars")
    }

    /// The bar numbers. They stay visible while you scroll down.
    private var ruler: some View {
        ZStack(alignment: .topLeading) {
            TiledCanvas(width: Double(bars) * pointsPerBar) { context, size, part in
                let labelEvery = pointsPerBar < 40 ? 4 : 1
                for bar in barNumbers(in: part) {
                    let x = Double(bar) * pointsPerBar
                    let line = CGRect(x: x, y: 0, width: 1, height: size.height)
                    context.fill(Path(line), with: .color(bar % 4 == 0 ? Look.line : Look.raised))
                    if bar % labelEvery == 0 {
                        let number = Text("\(bar + 1)").font(.look(.caption))
                            .foregroundStyle(Look.soft)
                        context.draw(number, at: CGPoint(x: x + 6, y: 17), anchor: .leading)
                    }
                }
            }
            .background(Look.ground)
            .contentShape(.rect)
            .gesture(SpatialTapGesture().onEnded { movePlayhead(to: $0.location.x) })
            loopRegion(height: Self.rulerHeight)
            Playhead(model: model)
        }
        .frame(height: Self.rulerHeight)
    }

    private func barNumbers(in part: ClosedRange<Double>) -> Range<Int> {
        let first = max(Int(part.lowerBound / pointsPerBar), 0)
        return first..<max(min(Int(part.upperBound / pointsPerBar) + 1, bars), first)
    }

    private func movePlayhead(to x: Double) {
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
}

/// The left end of a row. A click makes the track ready to record. Only the active
/// one shows its volume, so that a big band stays calm.
private struct TrackHeader: View {
    let model: AppModel
    let track: Status.Track

    private var isActive: Bool { track.id == model.status?.activeTrack }
    private var isLive: Bool { track.id == model.status?.recordTrack }

    var body: some View {
        HStack(spacing: 6) {
            Button {
                model.select(track: track.id)
            } label: {
                InstrumentIcon(
                    instrument: track.instrument, color: Look.color(of: track.instrument)
                )
                .frame(width: 22)
                .frame(maxHeight: 44)
                .padding(.vertical, 5)
                .frame(maxHeight: .infinity)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                Button {
                    model.select(track: track.id)
                } label: {
                    HStack(spacing: 6) {
                        Text(track.name).lineLimit(1)
                            .foregroundStyle(isActive ? Look.ink : Look.soft)
                        if isLive {
                            Circle().fill(Look.record).frame(width: 7, height: 7)
                                .help("Armed for recording")
                        }
                    }
                    .font(.look(.body, isStrong: true))
                    .frame(maxWidth: .infinity, minHeight: 24, alignment: .leading)
                    .frame(maxHeight: isActive ? 24 : .infinity)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .help(track.name)
                .accessibilityLabel(track.name)
                .accessibilityAddTraits(isActive ? .isSelected : [])
                if isActive { VolumeSlider(model: model, track: track.id, isSmall: true) }
            }
            .padding(.leading, 4)
            if track.id == model.status?.focusedTrack {
                SmallOnOffButton(
                    .symbol("flashlight.on.fill"), isOn: true, help: "Focus off (H)"
                ) {
                    model.toggleFocus(track.id)
                }
            }
            SmallOnOffButton(
                .letter("M"), isOn: track.muted,
                help: track.muted ? "Unmute" : "Mute"
            ) { model.send(.setMuted(track: track.id, !track.muted)) }
            SmallOnOffButton(
                .letter("S"), isOn: track.solo,
                help: track.solo ? "Unsolo" : "Solo"
            ) { model.send(.setSolo(track: track.id, !track.solo)) }
        }
        .padding(.leading, 20)
        .padding(.trailing, 10)
        .background(isActive ? Look.raised : .clear)
        .overlay(alignment: .top) { Look.raised.frame(height: 1) }
        .contextMenu {
            Button("Focus") { model.toggleFocus(track.id) }
        }
    }

}

private struct AddTrack: View {
    @Bindable var model: AppModel

    var body: some View {
        Button {
            model.asksForInstrument = true
        } label: {
            Text("+ Add track")
                .font(.look(.small, isStrong: true))
                .foregroundStyle(Look.soft)
                .padding(.leading, 20)
                .frame(minWidth: 120, minHeight: Timeline.rulerHeight, alignment: .leading)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help("Add a track (A)")
        .popover(isPresented: $model.asksForInstrument, arrowEdge: .bottom) {
            AddTrackPopover(model: model)
        }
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

/// A shadow at the edge of the view where there are more tracks. It gets weaker on the last
/// points and is gone at the end.
private struct EdgeShade: View {
    let edge: VerticalEdge

    private static let height = 16.0

    var body: some View {
        // As high as all tracks, so that it knows how many are out of view.
        Color.clear
            .overlay(alignment: .top) {
                LinearGradient(
                    colors: [Look.ground.opacity(0.75), Look.ground.opacity(0)],
                    startPoint: edge == .top ? .top : .bottom,
                    endPoint: edge == .top ? .bottom : .top
                )
                .frame(height: Self.height)
            }
            .visualEffect { [edge] shade, place in
                let tracks = place.frame(in: .scrollView(axis: .vertical))
                let view = place.bounds(of: .scrollView(axis: .vertical))?.height ?? 0
                let hidden = edge == .top ? -tracks.minY : tracks.maxY - view
                let line = edge == .top ? Timeline.rulerHeight : view - Self.height
                return
                    shade
                    .offset(y: line - tracks.minY)
                    .opacity(min(max(hidden / Self.height, 0), 1))
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// The notes of a track, high ones at the top, with a frame around each part. What
/// you recorded lies over them and is filled, so you see who plays what.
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
            for phrase in phrases {
                let frame = CGRect(
                    x: phrase.lowerBound * pointsPerBeat + 0.5, y: 0.5,
                    width: (phrase.upperBound - phrase.lowerBound) * pointsPerBeat - 3,
                    height: size.height - 1)
                guard frame.minX < part.upperBound, frame.maxX > part.lowerBound else { continue }
                context.stroke(
                    Path(roundedRect: frame, cornerRadius: Look.Radius.medium),
                    with: .color(color.opacity(0.45)))
            }
            let space = size.height - 12
            let height = max(space / steps, 2)
            var path = Path()
            for note in notes {
                let x = note.beat * pointsPerBeat
                let length = max(note.beats * pointsPerBeat - 1, 2)
                guard x < part.upperBound, x + length > part.lowerBound else { continue }
                let y = Double(highest - note.pitch) / steps * (space - height) + 6
                path.addRect(CGRect(x: x, y: y, width: length, height: height))
            }
            context.fill(path, with: .color(color))
        }
    }

    /// The parts between long rests, in whole bars.
    private var phrases: [Range<Double>] {
        notes.reduce(into: []) { phrases, note in
            let start = (note.beat / 4).rounded(.down) * 4
            let end = max(((note.beat + note.beats) / 4 - 0.01).rounded(.up) * 4, start + 4)
            if let last = phrases.last, start <= last.upperBound {
                phrases[phrases.count - 1] = last.lowerBound..<max(last.upperBound, end)
            } else {
                phrases.append(start..<end)
            }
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
            .background(color.opacity(isSelected ? 0.2 : 0))
            .clipShape(.rect(cornerRadius: Look.Radius.medium))
            .overlay {
                RoundedRectangle(cornerRadius: Look.Radius.medium)
                    .strokeBorder(
                        isSelected ? Look.ink : color.opacity(0.45), lineWidth: isSelected ? 2 : 1)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Pattern, \(groove.bars) bars")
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
                // Hides the notes that the app would play here.
                .background(Look.ground)
                .clipShape(.rect(cornerRadius: Look.Radius.medium))
                .overlay {
                    RoundedRectangle(cornerRadius: Look.Radius.medium)
                        .strokeBorder(isSelected ? Look.ink : color, lineWidth: isSelected ? 2 : 1)
                }
                .overlay(alignment: .topLeading) { badge }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Clip with \(clip.takes.count) takes")
    }

    @ViewBuilder private var badge: some View {
        let text =
            clip.playingTake?.missing == true
            ? "File is missing" : clip.takes.count > 1 ? "\(clip.takes.count) takes" : nil
        if let text {
            Text(text)
                .font(.look(.caption, isStrong: true))
                .fixedSize()
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(Look.ground, in: .rect(cornerRadius: Look.Radius.small))
                .padding(7)
        }
    }
}

/// Says what to do in an empty song.
private struct FirstSteps: View {
    let model: AppModel
    let isKeys: Bool
    let lacksInterface: Bool

    var body: some View {
        VStack(spacing: 10) {
            Text(needsInterface ? "No audio interface" : "Ready to record")
                .font(.look(.readout))
            HStack(spacing: 6) {
                if needsInterface {
                    Text("Plug one in with USB to record. Drums and keys work without it.")
                } else {
                    Text("Press")
                    KeyHint("R")
                }
                if isKeys {
                    Text("to record with the computer keyboard, or")
                    KeyHint("N")
                    Text("to try the sound.")
                } else if !needsInterface {
                    Text("to record. Or just play, and press")
                    KeyHint("K")
                    Text("to capture it afterwards.")
                }
            }
            .font(.look(.body))
            .foregroundStyle(Look.soft)
            HStack(spacing: 10) {
                Button("Write MIDI notes") { model.writeNotes() }
                    .help("Opens the piano roll of a keys track, where you click to add notes")
                if model.isFirstStart {
                    Button("Open demo song") { model.openDemoSong() }
                        .help("A short song that shows the effects, sections and tabs")
                }
            }
            .buttonStyle(BigButton())
            .padding(.top, 14)
        }
    }

    private var needsInterface: Bool { lacksInterface && !isKeys }
}
