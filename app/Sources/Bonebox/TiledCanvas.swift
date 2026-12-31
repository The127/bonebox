import SwiftUI

/// A canvas for a whole song. A single one gets wider than the graphics chip can
/// draw, so this puts several next to each other.
struct TiledCanvas: View {
    let width: Double
    /// Draws the whole picture. The range says which part of it is needed.
    let draw: (inout GraphicsContext, CGSize, ClosedRange<Double>) -> Void

    private static let tile = 1_000.0

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<max(Int((width / Self.tile).rounded(.up)), 1), id: \.self) { index in
                let start = Double(index) * Self.tile
                Canvas { context, size in
                    context.translateBy(x: -start, y: 0)
                    // A little more on both sides, for what reaches in from there.
                    let part = (start - 50)...(start + size.width + 50)
                    draw(&context, CGSize(width: width, height: size.height), part)
                }
                .frame(width: min(Self.tile, width - start))
            }
        }
        .frame(width: width, alignment: .leading)
    }
}
