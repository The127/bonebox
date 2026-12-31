import BoneboxLook
import SwiftUI

extension Look {
    static func color(of instrument: Instrument?) -> Color {
        switch instrument {
        case .bass: bass
        case .violin: violin
        case .voice: voice
        case .drums: drums
        case .keys: keys
        case .guitar, nil: guitar
        }
    }
}
