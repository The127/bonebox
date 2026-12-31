// `just look` writes this from `app/look/tokens.json`.

import SwiftUI

/// The colours and sizes of the app.
package enum Look {
    /// The window behind everything.
    package static let ground = Color(red: 0.0902, green: 0.0863, blue: 0.1059)
    /// Bars and panels.
    package static let panel = Color(red: 0.1216, green: 0.1176, blue: 0.1451)
    /// Buttons, and the row that you are on.
    package static let raised = Color(red: 0.1686, green: 0.1608, blue: 0.2000)
    /// Thin lines, and the used part of a choice.
    package static let line = Color(red: 0.2235, green: 0.2118, blue: 0.2588)
    /// Text, and the ring around what is chosen.
    package static let ink = Color(red: 0.9451, green: 0.9255, blue: 0.8824)
    /// Text that is less important.
    package static let soft = Color(red: 0.7020, green: 0.6784, blue: 0.7294)
    /// What is switched on, and the one thing that the app suggests.
    package static let bone = Color(red: 0.9137, green: 0.8745, blue: 0.7843)
    /// Text on bone, red and the instruments.
    package static let onBright = Color(red: 0.0902, green: 0.0863, blue: 0.1059)
    /// Recording, and sound that is too loud.
    package static let record = Color(red: 1.0000, green: 0.3529, blue: 0.3020)
    /// A problem, or something close to one.
    package static let warning = Color(red: 1.0000, green: 0.7059, blue: 0.3294)
    /// In tune, or a good level.
    package static let good = Color(red: 0.4745, green: 0.8118, blue: 0.6275)

    /// Each instrument has a colour, which is only for its music.
    package static let guitar = Color(red: 1.0000, green: 0.6235, blue: 0.3882)
    package static let bass = Color(red: 0.9373, green: 0.8039, blue: 0.3843)
    package static let violin = Color(red: 0.7765, green: 0.6275, blue: 1.0000)
    package static let voice = Color(red: 0.4549, green: 0.7255, blue: 1.0000)
    package static let drums = Color(red: 1.0000, green: 0.5804, blue: 0.7216)
    package static let keys = Color(red: 0.4549, green: 0.8314, blue: 0.8118)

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
