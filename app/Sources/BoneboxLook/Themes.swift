import AppKit
import SwiftUI

extension Color {
    /// A colour that is different in the dark and in the light theme, as 0xRRGGBB.
    init(dark: Int, light: Int) {
        func color(_ hex: Int) -> NSColor {
            let part = { (shift: Int) in CGFloat((hex >> shift) & 0xff) / 255 }
            return NSColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
        }
        let (dark, light) = (color(dark), color(light))
        self.init(
            nsColor: NSColor(name: nil) { appearance in
                appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
            })
    }
}
