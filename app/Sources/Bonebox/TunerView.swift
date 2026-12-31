import SwiftUI

/// Shows the string you play and which way to turn its peg.
struct TunerView: View {
    let model: AppModel
    let tuner: Status.Tuner

    private var string: Status.Tuner.OpenString? {
        (tuner.heard?.string ?? tuner.held).map { tuner.strings[$0] }
    }

    private var isDone: Bool { tuner.strings.allSatisfy(\.inTune) }

    var body: some View {
        HStack(spacing: 60) {
            TunerHead(tuner: tuner) { model.send(.holdString($0)) }
            VStack(spacing: 24) {
                HStack(alignment: .firstTextBaseline, spacing: 4) {
                    Text(string?.name ?? "–")
                        .font(.system(size: 150, weight: .heavy, design: .rounded))
                    if let string {
                        Text("\(string.octave)").font(.system(size: 40, weight: .semibold))
                            .foregroundStyle(Look.soft)
                    }
                }
                .frame(height: 150)
                .foregroundStyle(tuner.isGood ? Look.good : Look.ink)
                scale
                Text(advice)
                    .font(.system(size: 32, weight: .semibold))
                    .foregroundStyle(
                        tuner.isGood || (tuner.heard == nil && isDone)
                            ? Look.good : tuner.heard == nil ? Look.soft : Look.warning)
                if tuner.tunings.count > 1 { tunings.padding(.top, 12) }
                Text(
                    tuner.held == nil
                        ? "Click a peg to stay on that string." : "Click the peg again to let go."
                )
                .font(.system(size: 14))
                .foregroundStyle(Look.soft)
            }
            .frame(width: 640)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var scale: some View {
        ZStack {
            Capsule().fill(Look.raised).frame(width: 500, height: 10)
            Capsule().fill(Look.good.opacity(0.5)).frame(width: 50, height: 10)
            if let heard = tuner.heard {
                Circle()
                    .fill(tuner.isGood ? Look.good : Look.warning)
                    .frame(width: 34, height: 34)
                    .offset(x: min(max(heard.cents, -50), 50) * 5)
                    .animation(.easeOut(duration: 0.12), value: heard.cents)
            }
        }
        .frame(height: 40)
        .accessibilityHidden(true)
    }

    private var tunings: some View {
        HStack(spacing: 8) {
            ForEach(tuner.tunings, id: \.self) { tuning in
                let isUsed = tuning == tuner.tuning
                Button(tuning.name) {
                    if let track = model.track {
                        model.send(.setTuning(track: track.id, tuning))
                    }
                }
                .buttonStyle(
                    BigButton(
                        fill: isUsed ? Look.bone : Look.raised, text: isUsed ? .black : Look.ink,
                        height: 40)
                )
                .accessibilityAddTraits(isUsed ? .isSelected : [])
            }
        }
    }

    private var advice: String {
        guard let heard = tuner.heard else {
            return isDone ? "All in tune. Play!" : "Play one string"
        }
        if tuner.isGood { return "In tune" }
        let much = abs(heard.cents) > 100 ? "Much too" : "Too"
        return heard.cents < 0 ? "\(much) low, tighten" : "\(much) high, loosen"
    }
}

extension Tuning {
    var name: String {
        switch self {
        case .standard: "Standard"
        case .halfStepDown: "Half step down"
        case .wholeStepDown: "Whole step down"
        case .dropD: "Drop D"
        case .dropC: "Drop C"
        }
    }
}
