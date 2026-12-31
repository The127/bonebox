import AVFoundation

/// Turns any sound file that macOS can read into a WAV file, which is the only
/// format that the studio reads.
enum SampleImport {
    private static let longestSeconds = 10.0

    /// Returns a temporary file with the same name.
    static func wav(from original: URL) throws -> URL {
        let input = try AVAudioFile(forReading: original)
        let format = input.processingFormat
        let frames = min(input.length, AVAudioFramePosition(longestSeconds * format.sampleRate))
        guard frames > 0,
            let buffer = AVAudioPCMBuffer(
                pcmFormat: format, frameCapacity: AVAudioFrameCount(frames))
        else { throw CocoaError(.fileReadCorruptFile) }
        try input.read(into: buffer, frameCount: AVAudioFrameCount(frames))

        let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let name = original.deletingPathExtension().lastPathComponent
        let wav = folder.appending(path: name).appendingPathExtension("wav")
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVSampleRateKey: format.sampleRate,
            AVNumberOfChannelsKey: format.channelCount,
            AVLinearPCMBitDepthKey: 32,
            AVLinearPCMIsFloatKey: true,
        ]
        let output = try AVAudioFile(
            forWriting: wav, settings: settings, commonFormat: format.commonFormat,
            interleaved: format.isInterleaved)
        try output.write(from: buffer)
        return wav
    }
}
