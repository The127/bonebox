import AppKit

/// Option with a digit goes to the markers 1 to 10, and Shift+Option to 11 to 20.
///
/// Shift turns a digit into another character, and which one depends on the
/// keyboard. Menu shortcuts compare characters, so this looks at the key instead.
enum MarkerKeys {
    static let count = 20

    /// The codes of the keys 1 to 9 and 0, from left to right.
    private static let digits: [UInt16] = [18, 19, 20, 21, 23, 22, 26, 28, 25, 29]

    static func marker(for event: NSEvent) -> Int? {
        guard let digit = digits.firstIndex(of: event.keyCode) else { return nil }
        switch event.modifierFlags.intersection([.option, .shift, .command, .control]) {
        case .option: return digit + 1
        case [.option, .shift]: return digit + 11
        default: return nil
        }
    }

    static func label(for marker: Int) -> String {
        (marker > 10 ? "⇧⌥" : "⌥") + "\(marker % 10)"
    }
}
