import SwiftUI

/// The normal button. It's easy to hit on a trackpad with one free hand.
package struct BigButton: ButtonStyle {
    package enum Role {
        case normal
        /// Something that is switched on, or the one thing that the app suggests.
        case filled
        /// The one that you are on, in a row of quiet ones.
        case chosen
        case quiet

        fileprivate var fill: Color {
            switch self {
            case .normal: Look.raised
            case .filled: Look.bone
            case .chosen: Look.line
            case .quiet: .clear
            }
        }

        fileprivate var text: Color {
            switch self {
            case .normal, .chosen: Look.ink
            case .filled: Look.onBright
            case .quiet: Look.soft
            }
        }
    }

    private let role: Role
    private let height: Look.Height

    @Environment(\.isEnabled) private var isEnabled

    package init(_ role: Role = .normal, height: Look.Height = .large) {
        (self.role, self.height) = (role, height)
    }

    package func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.look(.body, isStrong: true))
            .foregroundStyle(role.text)
            .padding(.horizontal, height.rawValue < Look.Height.large.rawValue ? 11 : 16)
            .frame(minWidth: height.rawValue, minHeight: height.rawValue)
            .background(
                role.fill.opacity(configuration.isPressed ? 0.7 : 1),
                in: .rect(cornerRadius: Look.Radius.large)
            )
            .opacity(isEnabled ? 1 : 0.35)
            .contentShape(.rect)
    }
}

/// One of several things to choose from. The used one has a ring.
package struct ChoiceButton: ButtonStyle {
    private let isUsed: Bool

    package init(isUsed: Bool) { self.isUsed = isUsed }

    package func makeBody(configuration: Configuration) -> some View {
        BigButton(height: .medium).makeBody(configuration: configuration)
            .overlay {
                RoundedRectangle(cornerRadius: Look.Radius.large)
                    .strokeBorder(isUsed ? Look.ink : .clear, lineWidth: 2)
            }
            .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}

/// The round buttons that move the song.
package struct RoundButton: ButtonStyle {
    package enum Role { case normal, on, record }

    private let role: Role
    private let size: Double

    @Environment(\.isEnabled) private var isEnabled

    package init(_ role: Role = .normal, size: Double = 52) {
        (self.role, self.size) = (role, size)
    }

    private var fill: Color {
        switch role {
        case .normal: Look.raised
        case .on: Look.bone
        case .record: Look.record
        }
    }

    package func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: size * 0.36, weight: .bold))
            .foregroundStyle(role == .normal ? Look.ink : Look.onBright)
            .frame(width: size, height: size)
            .background(fill.opacity(configuration.isPressed ? 0.7 : 1), in: .circle)
            .opacity(isEnabled ? 1 : 0.35)
            .contentShape(.circle)
    }
}

/// A button that stays on until you press it again.
package struct OnOffButton: View {
    private let name: String
    private let isOn: Bool
    private let help: String
    private let change: () -> Void

    package init(_ name: String, isOn: Bool, help: String, change: @escaping () -> Void) {
        (self.name, self.isOn, self.help, self.change) = (name, isOn, help, change)
    }

    package var body: some View {
        Button(name, action: change)
            .buttonStyle(BigButton(isOn ? .filled : .normal))
            .fixedSize()
            .help(help)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// A small one with a letter or a symbol, for rows with little room.
package struct SmallOnOffButton: View {
    package enum Face {
        case letter(String)
        case symbol(String)
    }

    private let face: Face
    private let isOn: Bool
    private let help: String
    private let change: () -> Void

    package init(_ face: Face, isOn: Bool, help: String, change: @escaping () -> Void) {
        (self.face, self.isOn, self.help, self.change) = (face, isOn, help, change)
    }

    package var body: some View {
        Button(action: change) {
            Group {
                switch face {
                case .letter(let letter): Text(letter)
                case .symbol(let name): Image(systemName: name)
                }
            }
            .font(.look(.small, isStrong: true))
            .foregroundStyle(isOn ? Look.onBright : Look.soft)
            .frame(width: Look.Height.small.rawValue, height: Look.Height.small.rawValue)
            .background(isOn ? Look.bone : .clear, in: .rect(cornerRadius: Look.Radius.medium))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
