import CBonebox
import Foundation

/// The commands of `crates/studio`.
enum Command: Encodable {
    case start
    case stop
    case setGain(Float)
    case setVolume(Float)
    case setInput(Socket)

    private enum Key: String, CodingKey {
        case command, value, input
    }

    func encode(to encoder: any Encoder) throws {
        var json = encoder.container(keyedBy: Key.self)
        switch self {
        case .start:
            try json.encode("start", forKey: .command)
        case .stop:
            try json.encode("stop", forKey: .command)
        case .setGain(let value):
            try json.encode("set_gain", forKey: .command)
            try json.encode(value, forKey: .value)
        case .setVolume(let value):
            try json.encode("set_volume", forKey: .command)
            try json.encode(value, forKey: .value)
        case .setInput(let input):
            try json.encode("set_input", forKey: .command)
            try json.encode(input, forKey: .input)
        }
    }
}

enum Socket: String, Codable {
    case one, two
}

struct Status: Decodable, Equatable {
    var gain: Float
    var volume: Float
    var input: Socket
    var playing: Playing?
    var problem: String?

    struct Playing: Decodable, Equatable {
        var interface: String
        var output: String
        var inputLevels: [Float]
        var outputLevel: Float
        var delay: Delay?
    }

    struct Delay: Decodable, Equatable {
        var processingMs: Double
        var hardwareMs: Double
        var totalMs: Double
    }
}

/// The Rust side of the app.
@MainActor
final class Studio {
    private let studio = bonebox_new()
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    init() {
        decoder.keyDecodingStrategy = .convertFromSnakeCase
    }

    isolated deinit {
        bonebox_free(studio)
    }

    /// Runs a command. If it's refused, the status says why.
    func execute(_ command: Command) throws {
        let json = String(decoding: try encoder.encode(command), as: UTF8.self)
        bonebox_free_text(bonebox_execute(studio, json))
    }

    func status() throws -> Status {
        let json = bonebox_status(studio)
        defer { bonebox_free_text(json) }
        return try decoder.decode(Status.self, from: Data(String(cString: json).utf8))
    }
}
