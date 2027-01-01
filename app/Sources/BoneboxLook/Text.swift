import AppKit
import SwiftUI

extension Font {
    /// The text of the app. `isStrong` is for names and for everything that you press.
    package static func look(_ size: Look.TextSize, isStrong: Bool = false) -> Font {
        .system(size: size.rawValue, weight: isStrong ? .semibold : size.weight)
    }

    /// Big rounded letters that you read from where you stand with your instrument.
    package static func stage(_ size: Double) -> Font {
        .system(size: size, weight: .heavy, design: .rounded)
    }
}

extension NSFont {
    /// The same for views that are made with AppKit.
    package static func look(_ size: Look.TextSize, isStrong: Bool = false) -> NSFont {
        .systemFont(ofSize: size.rawValue, weight: isStrong ? .semibold : .regular)
    }
}
