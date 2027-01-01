import AppKit
import BoneboxLook
import Carbon.HIToolbox
import SwiftUI

/// Turns the computer's keyboard into a piano with two rows, like FL Studio does.
///
/// This goes by where a key is and not by what is printed on it, so it works with
/// every language. The labels come from the keyboard that is set in macOS.
@MainActor
enum PianoKeys {
    /// From C upwards. The black keys are in the row above.
    private static let lower = [
        kVK_ANSI_Z, kVK_ANSI_S, kVK_ANSI_X, kVK_ANSI_D, kVK_ANSI_C, kVK_ANSI_V, kVK_ANSI_G,
        kVK_ANSI_B, kVK_ANSI_H, kVK_ANSI_N, kVK_ANSI_J, kVK_ANSI_M, kVK_ANSI_Comma, kVK_ANSI_L,
        kVK_ANSI_Period, kVK_ANSI_Semicolon, kVK_ANSI_Slash,
    ]
    /// Starts an octave higher.
    private static let upper = [
        kVK_ANSI_Q, kVK_ANSI_2, kVK_ANSI_W, kVK_ANSI_3, kVK_ANSI_E, kVK_ANSI_R, kVK_ANSI_5,
        kVK_ANSI_T, kVK_ANSI_6, kVK_ANSI_Y, kVK_ANSI_7, kVK_ANSI_U, kVK_ANSI_I, kVK_ANSI_9,
        kVK_ANSI_O, kVK_ANSI_0, kVK_ANSI_P, kVK_ANSI_LeftBracket, kVK_ANSI_Equal,
        kVK_ANSI_RightBracket,
    ]
    /// These keep their meaning while the others play notes.
    private static let others = [kVK_Space, kVK_LeftArrow, kVK_RightArrow]

    /// How many notes there are from the lowest to the highest key.
    static let count = 12 + upper.count

    /// How many half steps a key is above the lowest one.
    static func step(for key: UInt16) -> Int? {
        if let index = upper.firstIndex(of: Int(key)) { return 12 + index }
        return lower.firstIndex(of: Int(key))
    }

    static func isOther(_ key: UInt16) -> Bool { others.contains(Int(key)) }

    /// What is printed on the key for a note.
    static func label(for step: Int) -> String {
        let key = step < 12 ? lower[step] : upper[step - 12]
        return character(of: UInt16(key)).uppercased()
    }

    private static func character(of key: UInt16) -> String {
        guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
            let property = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData)
        else { return "" }
        let data = Unmanaged<CFData>.fromOpaque(property).takeUnretainedValue() as Data
        var deadKeys: UInt32 = 0
        var length = 0
        var characters = [UniChar](repeating: 0, count: 4)
        let status = data.withUnsafeBytes { layout in
            UCKeyTranslate(
                layout.bindMemory(to: UCKeyboardLayout.self).baseAddress, key,
                UInt16(kUCKeyActionDisplay), 0, UInt32(LMGetKbdType()),
                OptionBits(kUCKeyTranslateNoDeadKeysMask), &deadKeys, characters.count, &length,
                &characters)
        }
        return status == noErr ? String(utf16CodeUnits: characters, count: length) : ""
    }
}

/// The piano at the bottom of the Play room. It shows which key plays what, and you
/// can click it too.
struct PianoView: View {
    let model: AppModel

    private static let blackSteps: Set = [1, 3, 6, 8, 10]
    private static let height = 150.0

    private var steps: Range<Int> { 0..<PianoKeys.count }
    private var whites: [Int] { steps.filter { !Self.isBlack($0) } }

    private static func isBlack(_ step: Int) -> Bool { blackSteps.contains(step % 12) }

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 10) {
                Text("Play with the computer keyboard. To record, press Esc and then R.")
                    .foregroundStyle(Look.soft)
                    .opacity(model.isRecording ? 0 : 1)
                Spacer()
                Text("Octave").foregroundStyle(Look.soft)
                Button("−") { model.changeOctave(by: -1) }
                    .help("One octave lower (Down)").accessibilityLabel("One octave lower")
                Button("+") { model.changeOctave(by: 1) }
                    .help("One octave higher (Up)").accessibilityLabel("One octave higher")
            }
            .font(.look(.body))
            .buttonStyle(BigButton(height: .medium))
            GeometryReader { space in
                Canvas { context, size in draw(in: context, size: size) }
                    .paintedForever()
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onChanged { model.click(step: step(at: $0.location, in: space.size)) }
                            .onEnded { _ in model.click(step: nil) })
            }
            .frame(height: Self.height)
            .accessibilityLabel("Piano")
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
        .background(Look.panel)
    }

    private func frame(of step: Int, in size: CGSize) -> CGRect {
        let width = size.width / Double(whites.count)
        let whitesBefore = Double(steps.prefix(step).filter { !Self.isBlack($0) }.count)
        if Self.isBlack(step) {
            return CGRect(
                x: whitesBefore * width - width * 0.31, y: 0, width: width * 0.62,
                height: size.height * 0.6)
        }
        return CGRect(x: whitesBefore * width + 1, y: 0, width: width - 2, height: size.height)
    }

    private func step(at point: CGPoint, in size: CGSize) -> Int? {
        let hits = steps.filter { frame(of: $0, in: size).contains(point) }
        return hits.first(where: Self.isBlack) ?? hits.first
    }

    private func draw(in context: GraphicsContext, size: CGSize) {
        let color = Look.color(of: .keys)
        for step in whites + steps.filter(Self.isBlack) {
            let isBlack = Self.isBlack(step)
            let isHeld = model.heldPitches.contains(model.lowestPitch + step)
            let frame = frame(of: step, in: size)
            let shape = Path(
                roundedRect: frame,
                cornerRadii: .init(
                    bottomLeading: Look.Radius.small, bottomTrailing: Look.Radius.small))
            context.fill(shape, with: .color(isHeld ? color : isBlack ? Look.ground : Look.ink))
            context.stroke(shape, with: .color(Look.line))
            let label = Text(PianoKeys.label(for: step))
                .font(.look(.body, isStrong: true))
                .foregroundStyle(isBlack && !isHeld ? Look.ink : Look.onBright)
            context.draw(label, at: CGPoint(x: frame.midX, y: frame.maxY - 18))
            if step % 12 == 0 {
                let octave = Text("C\((model.lowestPitch + step) / 12 - 1)")
                    .font(.look(.caption)).foregroundStyle(Look.onBright.opacity(0.6))
                context.draw(octave, at: CGPoint(x: frame.midX, y: frame.maxY - 40))
            }
        }
    }
}
