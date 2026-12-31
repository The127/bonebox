import AppKit
import SwiftUI

/// The pages that explain the app. They open in the browser.
enum HelpPage: String, CaseIterable {
    case start = ""
    case firstSong = "first-song/"
    case keys = "shortcuts/"
    case troubleshooting = "troubleshooting/"

    private static let site = "https://the127.github.io/bonebox/"
    private static let project = "https://github.com/The127/bonebox"

    var title: String {
        switch self {
        case .start: "Bonebox Help"
        case .firstSong: "Your First Song"
        case .keys: "Keyboard Shortcuts"
        case .troubleshooting: "Troubleshooting"
        }
    }

    @MainActor
    func open() {
        if let url = URL(string: Self.site + rawValue) { NSWorkspace.shared.open(url) }
    }

    /// The window that every Mac app has, with links to the help and the code.
    @MainActor
    static func showAbout() {
        let centered = NSMutableParagraphStyle()
        centered.alignment = .center
        let credits = NSMutableAttributedString()
        for (name, link) in [("Help", site), ("Source code and license", project)] {
            if credits.length > 0 { credits.append(NSAttributedString(string: "\n")) }
            credits.append(NSAttributedString(string: name, attributes: [.link: link]))
        }
        credits.addAttributes(
            [.paragraphStyle: centered, .font: NSFont.systemFont(ofSize: 12)],
            range: NSRange(location: 0, length: credits.length))
        NSApplication.shared.orderFrontStandardAboutPanel(options: [.credits: credits])
        NSApplication.shared.activate()
    }
}
