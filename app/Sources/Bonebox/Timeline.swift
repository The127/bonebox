import SwiftUI

/// The song from left to right. Click the bar numbers to move the playhead,
/// click a recording to see its takes, and pinch to zoom.
struct Timeline: View {
    let model: AppModel

    private static let rulerHeight = 58.0
    private static let beatsPerBar = 4.0

    private var pointsPerBar: Double { model.pointsPerBeat * Self.beatsPerBar }

    /// Always some empty bars after the last recording.
    private var bars: Int {
        let ends = model.song.clips.flatMap(\.takes).map { $0.startBeat + $0.beats }
        return max(32, Int((ends.max() ?? 0) / Self.beatsPerBar) + 16)
    }

    var body: some View {
        GeometryReader { space in
            ScrollView(.horizontal) {
                ZStack(alignment: .topLeading) {
                    grid
                    loopRegion(height: space.size.height)
                    ForEach(model.song.clips) { clip in
                        ClipBox(clip: clip, isSelected: clip.id == model.selectedClip) {
                            model.selectedClip = clip.id
                        }
                        .frame(
                            width: max((clip.playingTake?.beats ?? 0) * model.pointsPerBeat, 8),
                            height: max(space.size.height - Self.rulerHeight - 24, 60)
                        )
                        .offset(
                            x: (clip.playingTake?.startBeat ?? 0) * model.pointsPerBeat,
                            y: Self.rulerHeight + 8)
                    }
                    ForEach(model.song.markers) { marker in
                        MarkerFlag(number: marker.number, height: space.size.height) {
                            model.send(.goToMarker(marker.number))
                        }
                        .offset(x: marker.beat * model.pointsPerBeat, y: 28)
                    }
                    playhead(height: space.size.height)
                }
                .frame(
                    width: Double(bars) * pointsPerBar, height: space.size.height,
                    alignment: .topLeading)
            }
            .overlay { if model.song.clips.isEmpty { FirstSteps() } }
        }
        .frame(minHeight: 180)
        .gesture(
            MagnifyGesture()
                .onChanged { model.zoom(by: $0.magnification) }
                .onEnded { _ in model.endZoom() })
    }

    private var grid: some View {
        Canvas { context, size in
            let labelEvery = pointsPerBar < 40 ? 4 : 1
            for bar in 0..<bars {
                let x = Double(bar) * pointsPerBar
                let line = CGRect(x: x, y: 0, width: 1, height: size.height)
                context.fill(Path(line), with: .color(bar % 4 == 0 ? Look.line : Look.raised))
                if bar % labelEvery == 0 {
                    let number = Text("\(bar + 1)").font(.system(size: 12)).foregroundStyle(
                        Look.soft)
                    context.draw(number, at: CGPoint(x: x + 6, y: 17), anchor: .leading)
                }
            }
        }
        .contentShape(.rect)
        .gesture(
            SpatialTapGesture().onEnded { tap in
                if tap.location.y <= Self.rulerHeight || model.selectedClip == nil {
                    model.send(.setPlayhead(bar: Int(tap.location.x / pointsPerBar)))
                }
                model.selectedClip = nil
            }
        )
        .accessibilityLabel("Bars")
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

private struct MarkerFlag: View {
    let number: Int
    let height: Double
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
            .background(
                Look.bone,
                in: .rect(bottomTrailingRadius: 6, topTrailingRadius: 6)
            )
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .background(alignment: .topLeading) {
            Look.bone.opacity(0.6)
                .frame(width: 1, height: max(height - 28, 0))
                .allowsHitTesting(false)
        }
        .help("Go to marker \(number). With the playhead here, M removes it.")
        .accessibilityLabel("Go to marker \(number)")
    }
}

private struct ClipBox: View {
    let clip: Song.Clip
    let isSelected: Bool
    let select: () -> Void

    var body: some View {
        Button(action: select) {
            Waveform(peaks: clip.playingTake?.peaks ?? [], color: Look.guitar)
                .padding(.vertical, 6)
                .background(Look.guitar.opacity(isSelected ? 0.28 : 0.15))
                .clipShape(.rect(cornerRadius: 9))
                .overlay {
                    RoundedRectangle(cornerRadius: 9)
                        .strokeBorder(
                            isSelected ? Look.ink : Look.guitar, lineWidth: isSelected ? 2 : 1)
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
