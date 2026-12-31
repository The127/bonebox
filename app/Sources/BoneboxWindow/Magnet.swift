import Foundation

/// The force between the view and the playhead while the song plays.
///
/// While they hold together, the view follows the song. If you drag it away, it gives way
/// less and less, like something that is held by a magnet, until it comes loose with a
/// snap. If you drag it back and come close, it jumps to the playhead.
struct Magnet {
    enum Change {
        case caught, cameLoose
    }

    /// How far you have to drag until it comes loose, in points.
    static let strength = 140.0
    /// How close you have to come to be caught.
    static let reach = 70.0
    /// How far it gives way at most.
    private static let give = 46.0

    /// How far somebody has dragged against the force.
    private(set) var pull = 0.0

    /// Where the view is while it's held, from its place at the playhead. It moves easily
    /// at first and then resists.
    var offset: Double {
        let part = min(abs(pull) / Self.strength, 1)
        return (pull < 0 ? -1 : 1) * Self.give * (1 - pow(1 - part, 2.2))
    }

    /// Takes one step of a drag. `distance` is how far the view is from its place at the
    /// playhead before the step. After a flick the view goes on by itself, and that can
    /// catch it but never tear it loose.
    mutating func drag(by step: Double, distance: Double, isHeld: Bool, isFlick: Bool) -> Change? {
        if isHeld {
            guard !isFlick else { return nil }
            pull += step
            guard abs(pull) >= Self.strength else { return nil }
            pull = 0
            return .cameLoose
        }
        let next = distance + step
        let isCloser = abs(next) < abs(distance)
        let isPast = next * distance < 0
        guard isPast || (isCloser && abs(next) < Self.reach) else { return nil }
        pull = 0
        return .caught
    }

    /// The fingers are gone, so it goes back to its place.
    mutating func release() {
        pull = 0
    }
}
