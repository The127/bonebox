import Foundation

/// Tells where the song is at the moment of every picture.
///
/// The studio tells the beat about 30 times a second, and each time it's up to 2 ms off,
/// because the sound is made in blocks. Notes that jump to every new beat seem to shake, so
/// this goes on at the tempo of the song and only leans towards the beat that it hears.
struct SongClock {
    /// How much of the difference goes away with every beat that it hears.
    private static let lean = 0.05
    /// Further away than this, the song jumped. In seconds.
    private static let jump = 0.1
    /// It stops after this time without news, in seconds.
    private static let patience = 0.25

    private var date = Date.distantPast
    private var beat = 0.0
    private var tempo = 120.0

    func beat(at date: Date) -> Double {
        // Also a little back, because the time of a picture can be before the last news.
        let since = min(date.timeIntervalSince(self.date), Self.patience)
        return beat + max(since, -Self.patience) * tempo / 60
    }

    mutating func hear(_ heard: Double, at date: Date, tempo: Double) {
        let expected = beat(at: date)
        let difference = heard - expected
        let isJump = tempo != self.tempo || abs(difference) * 60 / tempo > Self.jump
        beat = isJump ? heard : expected + difference * Self.lean
        (self.date, self.tempo) = (date, tempo)
    }
}
