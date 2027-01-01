import SwiftUI

/// A few choices next to each other in one box, for things that exclude each other.
package struct Segments<Value: Hashable>: View {
    private let options: [(value: Value, name: String)]
    private let used: Value
    private let choose: (Value) -> Void

    package init(
        _ options: [(value: Value, name: String)], used: Value, choose: @escaping (Value) -> Void
    ) {
        (self.options, self.used, self.choose) = (options, used, choose)
    }

    package var body: some View {
        HStack(spacing: 2) {
            ForEach(options, id: \.value) { option in
                let isUsed = option.value == used
                Button {
                    if !isUsed { choose(option.value) }
                } label: {
                    Text(option.name)
                        .font(.look(.body, isStrong: true))
                        .foregroundStyle(isUsed ? Look.ink : Look.soft)
                        .padding(.horizontal, 14)
                        .frame(minHeight: Look.Height.small.rawValue)
                        .background(
                            isUsed ? Look.line : .clear, in: .rect(cornerRadius: Look.Radius.medium)
                        )
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isUsed ? .isSelected : [])
            }
        }
        .padding(3)
        .background(Look.ground, in: .rect(cornerRadius: Look.Radius.large))
        .fixedSize()
    }
}

/// Opens one part of a panel. Tabs stay where they are, whatever is below.
package struct TabButton: View {
    private let name: String
    private let isUsed: Bool
    private let open: () -> Void

    package init(_ name: String, isUsed: Bool, open: @escaping () -> Void) {
        (self.name, self.isUsed, self.open) = (name, isUsed, open)
    }

    package var body: some View {
        Button(action: open) {
            Text(name)
                .font(.look(.body, isStrong: true))
                .foregroundStyle(isUsed ? Look.ink : Look.soft)
                .padding(.horizontal, 6)
                .frame(maxHeight: .infinity)
                .overlay(alignment: .bottom) {
                    (isUsed ? Look.ink : .clear).frame(height: 2)
                }
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}

/// A slider from 0 to 10 with its name and value.
package struct NamedSlider: View {
    private let name: String
    private let value: Float
    private let change: (Float) -> Void

    package init(_ name: String, value: Float, change: @escaping (Float) -> Void) {
        (self.name, self.value, self.change) = (name, value, change)
    }

    package var body: some View {
        HStack(spacing: 16) {
            Text(name).lineLimit(1).frame(width: 72, alignment: .leading)
            Slider(value: Binding(get: { value }, set: { change($0) }), in: 0...10) { Text(name) }
                .labelsHidden()
                .controlSize(.large)
                .tint(Look.soft)
            Text(value, format: .number.precision(.fractionLength(1)))
                .monospacedDigit()
                .foregroundStyle(Look.soft)
                .frame(width: 32, alignment: .trailing)
        }
        .font(.look(.body))
        .frame(minHeight: 28)
    }
}
