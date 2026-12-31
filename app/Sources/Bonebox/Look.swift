import SwiftUI

/// The colours of the app. Each one has a single meaning, so that you can read the
/// window from a distance:
///
/// - `record` is for recording and for problems with it.
/// - `bone` fills what is switched on, and the one thing that the app suggests.
/// - `line` fills the part of a choice that is used.
/// - The colours of the instruments are only for music.
enum Look {
    static let ground = Color(red: 0.090, green: 0.086, blue: 0.106)
    static let panel = Color(red: 0.122, green: 0.118, blue: 0.145)
    static let raised = Color(red: 0.169, green: 0.161, blue: 0.200)
    static let line = Color(red: 0.224, green: 0.212, blue: 0.259)
    static let ink = Color(red: 0.945, green: 0.925, blue: 0.882)
    static let soft = Color(red: 0.702, green: 0.678, blue: 0.729)
    static let bone = Color(red: 0.914, green: 0.875, blue: 0.784)
    static let warning = Color(red: 1.0, green: 0.624, blue: 0.388)
    static let record = Color(red: 1.0, green: 0.353, blue: 0.302)
    static let good = Color(red: 0.475, green: 0.812, blue: 0.627)

    static func color(of instrument: Instrument?) -> Color {
        switch instrument {
        case .bass: Color(red: 0.937, green: 0.804, blue: 0.384)
        // Not green, because green means that something is good.
        case .violin: Color(red: 0.776, green: 0.627, blue: 1.0)
        case .voice: Color(red: 0.455, green: 0.725, blue: 1.0)
        case .drums: Color(red: 1.0, green: 0.580, blue: 0.722)
        case .keys: Color(red: 0.455, green: 0.831, blue: 0.812)
        case .guitar, nil: Color(red: 1.0, green: 0.624, blue: 0.388)
        }
    }
}

/// A button that is easy to hit on a trackpad with one free hand.
struct BigButton: ButtonStyle {
    var fill = Look.raised
    var text = Look.ink
    var height = 44.0

    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 14, weight: .semibold))
            .foregroundStyle(text)
            .padding(.horizontal, height < 44 ? 11 : 16)
            .frame(minWidth: height, minHeight: height)
            .background(
                fill.opacity(configuration.isPressed ? 0.7 : 1), in: .rect(cornerRadius: 12)
            )
            .opacity(isEnabled ? 1 : 0.35)
            .contentShape(.rect)
    }
}

/// One of several things to choose from. The used one has a ring.
struct ChoiceButton: ButtonStyle {
    let isUsed: Bool
    var height = 36.0

    func makeBody(configuration: Configuration) -> some View {
        BigButton(height: height).makeBody(configuration: configuration)
            .overlay {
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(isUsed ? Look.ink : .clear, lineWidth: 2)
            }
            .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}

/// A few choices next to each other in one box, for things that exclude each other.
struct Segments<Value: Hashable>: View {
    let options: [(value: Value, name: String)]
    let used: Value
    var height = 32.0
    let choose: (Value) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(options, id: \.value) { option in
                let isUsed = option.value == used
                Button {
                    if !isUsed { choose(option.value) }
                } label: {
                    Text(option.name)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(isUsed ? Look.ink : Look.soft)
                        .padding(.horizontal, 14)
                        .frame(minHeight: height)
                        .background(isUsed ? Look.line : .clear, in: .rect(cornerRadius: 8))
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isUsed ? .isSelected : [])
            }
        }
        .padding(3)
        .background(Look.ground, in: .rect(cornerRadius: 11))
        .fixedSize()
    }
}

/// The round buttons that move the song.
struct RoundButton: ButtonStyle {
    var fill = Look.raised
    var symbol = Look.ink
    var size = 52.0

    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: size * 0.36, weight: .bold))
            .foregroundStyle(symbol)
            .frame(width: size, height: size)
            .background(fill.opacity(configuration.isPressed ? 0.7 : 1), in: .circle)
            .opacity(isEnabled ? 1 : 0.35)
            .contentShape(.circle)
    }
}

/// Shows the key that does the same as a button.
struct KeyHint: View {
    let key: String

    var body: some View {
        Text(key)
            .font(.system(size: 11, weight: .semibold, design: .rounded))
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .overlay { RoundedRectangle(cornerRadius: 5).strokeBorder(lineWidth: 1).opacity(0.4) }
            .accessibilityHidden(true)
    }
}
