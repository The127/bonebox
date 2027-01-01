// `just look` writes this from `app/look/tokens.json`.

import SwiftUI

/// The colours and sizes of the app.
package enum Look {
    /// The window behind everything.
    package static let ground = Color(dark: 0x17161b, light: 0xf4f0e7)
    /// Bars and panels.
    package static let panel = Color(dark: 0x1f1e25, light: 0xfcf9f2)
    /// Buttons, and the row that you are on.
    package static let raised = Color(dark: 0x2b2933, light: 0xe9e3d6)
    /// Thin lines, and the used part of a choice.
    package static let line = Color(dark: 0x393642, light: 0xd2c9b8)
    /// Text, and the ring around what is chosen.
    package static let ink = Color(dark: 0xf1ece1, light: 0x221f1b)
    /// Text that is less important.
    package static let soft = Color(dark: 0xb3adba, light: 0x5f574d)
    /// What is switched on, and the one thing that the app suggests.
    package static let bone = Color(dark: 0xe9dfc8, light: 0x5c4526)
    /// Text on bone, red and the instruments.
    package static let onBright = Color(dark: 0x17161b, light: 0xfffaf0)
    /// Recording and clipping.
    package static let record = Color(dark: 0xff5a4d, light: 0xcf2e1f)
    /// A problem, or something close to one.
    package static let warning = Color(dark: 0xffb454, light: 0x945400)
    /// In tune, or a good level.
    package static let good = Color(dark: 0x79cfa0, light: 0x1b7546)

    /// Each instrument has a colour, which is only for its music.
    package static let guitar = Color(dark: 0xff9f63, light: 0xb04a0c)
    package static let bass = Color(dark: 0xefcd62, light: 0x806200)
    package static let violin = Color(dark: 0xc6a0ff, light: 0x7a46c8)
    package static let voice = Color(dark: 0x74b9ff, light: 0x1d6cba)
    package static let drums = Color(dark: 0xff94b8, light: 0xbd2f66)
    package static let keys = Color(dark: 0x74d4cf, light: 0x0c7670)

    /// The materials of drawn devices, and nothing else.
    package enum Gear {
        package static let iron = Color(red: 0.0588, green: 0.0549, blue: 0.0706)
        package static let metal = Color(red: 0.7882, green: 0.7765, blue: 0.8118)
        package static let brass = Color(red: 0.7216, green: 0.6039, blue: 0.3686)
        package static let leather = Color(red: 0.2902, green: 0.2078, blue: 0.1569)
        package static let cloth = Color(red: 0.3569, green: 0.2902, blue: 0.2275)
        package static let glow = Color(red: 1.0000, green: 0.5412, blue: 0.2353)
        package static let slate = Color(red: 0.3020, green: 0.3451, blue: 0.4000)
        package static let petrol = Color(red: 0.1843, green: 0.3843, blue: 0.3725)
        package static let mustard = Color(red: 0.6039, green: 0.4157, blue: 0.1333)
        package static let blood = Color(red: 0.5412, green: 0.1686, blue: 0.2000)
        package static let midnight = Color(red: 0.2392, green: 0.3098, blue: 0.5608)
        package static let plum = Color(red: 0.3961, green: 0.2471, blue: 0.4902)
        package static let moss = Color(red: 0.2745, green: 0.3451, blue: 0.2275)
    }

    package enum Radius {
        /// Steps, keys and badges.
        package static let small = 5.0
        /// Recordings, rows and segments.
        package static let medium = 8.0
        /// Buttons and cards.
        package static let large = 12.0
    }

    package enum Height: Double {
        /// Buttons in a row of many.
        case small = 32
        /// Buttons in a panel.
        case medium = 36
        /// Everything that you press while you play.
        case large = 44
        /// What you hit without looking.
        case huge = 64
    }

    package enum TextSize: Double {
        /// The labels of the knobs on a drawn device.
        case engraving = 10
        /// Numbers on a scale, and the smallest labels.
        case caption = 12
        /// Hints.
        case small = 13
        /// Everything else.
        case body = 14
        /// The name of a panel or a popover.
        case title = 17
        /// What you read from a chair.
        case heading = 22
        /// The bar, and advice while you play.
        case readout = 30

        var weight: Font.Weight {
            switch self {
            case .engraving: .regular
            case .caption: .regular
            case .small: .regular
            case .body: .regular
            case .title: .semibold
            case .heading: .bold
            case .readout: .bold
            }
        }
    }
}
