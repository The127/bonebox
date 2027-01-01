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

    /// Returns `false` if the cursor is in no text.
    static func undo() -> Bool {
        guard let field else { return false }
        field.undoManager?.undo()
        return true
    }

    /// Returns `false` if the cursor is in no text.
    static func redo() -> Bool {
        guard let field else { return false }
        field.undoManager?.redo()
        return true
    }

    static var isActive: Bool { field != nil }

    /// Takes the cursor out of the text, so that single keys work again. Returns `false` if it
    /// was in none.
    @discardableResult static func end() -> Bool {
        guard let field else { return false }
        field.window?.makeFirstResponder(nil)
        return true
    }

    private static var field: NSTextView? {
        (NSApplication.shared.keyWindow?.firstResponder as? NSTextView).flatMap {
            $0.isEditable ? $0 : nil
        }
    }
}
