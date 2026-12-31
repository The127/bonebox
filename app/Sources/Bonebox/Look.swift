import SwiftUI

/// The colours of the app. Warm bone on near black, and one colour for each
/// instrument.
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
