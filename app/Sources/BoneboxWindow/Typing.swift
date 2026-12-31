import AppKit

/// Single keys control the app, so they have to rest while someone types.
@MainActor
enum Typing {
    /// Gives a key to the text field that has the cursor, before any shortcut sees
    /// it. Returns `false` if there is no such field. Shortcuts with Command keep
    /// working, like copy and paste.
    static func take(_ event: NSEvent) -> Bool {
        guard event.modifierFlags.isDisjoint(with: [.command, .control]),
            let field = event.window?.firstResponder as? NSTextView, field.isEditable
        else { return false }
        field.keyDown(with: event)
        return true
    }
}
