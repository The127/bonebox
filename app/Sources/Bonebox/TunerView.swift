import SwiftUI

/// Shows the note you play and which way to turn the peg.
struct TunerView: View {
    let note: Status.Note?

    /// Nobody hears a smaller difference, and a string never stands still.
    private static let goodEnough = 4.0

    private var isInTune: Bool { note.map { abs($0.cents) <= Self.goodEnough } ?? false }

    var body: some View {
        VStack(spacing: 28) {
            Spacer()
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                Text(note?.name ?? "–")
                    .font(.system(size: 200, weight: .heavy, design: .rounded))
                if let note {
                    Text("\(note.octave)").font(.system(size: 48, weight: .semibold))
                        .foregroundStyle(Look.soft)
                }
            }
            .frame(height: 210)
            .foregroundStyle(isInTune ? Look.good : Look.ink)
            scale
            Text(advice)
                .font(.system(size: 34, weight: .semibold))
                .foregroundStyle(isInTune ? Look.good : note == nil ? Look.soft : Look.guitar)
            Spacer()
            Text("Works for guitar, bass and violin. You don't hear the guitar while you tune.")
                .font(.system(size: 14))
                .foregroundStyle(Look.soft)
                .padding(.bottom, 24)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var scale: some View {
        ZStack {
            Capsule().fill(Look.raised).frame(width: 600, height: 10)
            Capsule().fill(Look.good.opacity(0.5)).frame(width: 48, height: 10)
            if let note {
                Circle()
                    .fill(isInTune ? Look.good : Look.guitar)
                    .frame(width: 34, height: 34)
                    .offset(x: note.cents * 6)
                    .animation(.easeOut(duration: 0.12), value: note.cents)
            }
        }
        .frame(height: 40)
        .accessibilityHidden(true)
    }

    private var advice: String {
        guard let note else { return "Play one string" }
        if isInTune { return "In tune" }
        return note.cents < 0 ? "Too low, tighten" : "Too high, loosen"
    }
}
