// Draws the icon of the app. Run it with `just icon`.

import AppKit

/// A sound wave made of bones. Everything is drawn on a square of 1024.
struct Icon {
    let size: Int
    let heights: [CGFloat]
    let spacing: CGFloat
    /// How thick the bones are.
    let weight: CGFloat

    /// Five bones melt into each other when they are tiny, so there are three then.
    init(size: Int) {
        self.size = size
        let isTiny = size <= 32
        heights = isTiny ? [360, 600, 300] : [250, 430, 590, 380, 210]
        spacing = isTiny ? 220 : 134
        weight = isTiny ? 1.75 : 1
    }

    /// Shadows ignore the scale of the drawing.
    func setShadow(down: CGFloat, blur: CGFloat, alpha: CGFloat, in context: CGContext) {
        let scale = CGFloat(size) / 1024
        context.setShadow(
            offset: CGSize(width: 0, height: -down * scale), blur: blur * scale,
            color: CGColor(gray: 0, alpha: alpha))
    }

    static func color(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat) -> CGColor {
        CGColor(srgbRed: red, green: green, blue: blue, alpha: 1)
    }

    /// Two knobs at each end and a shaft that gets thinner towards the middle.
    func bone(at x: CGFloat, height: CGFloat) -> CGPath {
        let knob = 31 * weight
        let spread = 25 * weight
        let shaft = 23 * weight
        let waist = 18 * weight
        let end = height / 2 - knob
        let middle: CGFloat = 512

        let body = CGMutablePath()
        body.move(to: CGPoint(x: x - shaft - 6, y: middle - end))
        body.addQuadCurve(
            to: CGPoint(x: x - shaft - 6, y: middle + end),
            control: CGPoint(x: x - waist + 4, y: middle))
        body.addLine(to: CGPoint(x: x + shaft + 6, y: middle + end))
        body.addQuadCurve(
            to: CGPoint(x: x + shaft + 6, y: middle - end),
            control: CGPoint(x: x + waist - 4, y: middle))
        body.closeSubpath()

        return [-1, 1].reduce(body as CGPath) { path, side in
            [-1, 1].reduce(path) { path, edge in
                let center = CGPoint(x: x + side * spread, y: middle + edge * end)
                let circle = CGPath(
                    ellipseIn: CGRect(
                        x: center.x - knob, y: center.y - knob, width: knob * 2, height: knob * 2),
                    transform: nil)
                return path.union(circle)
            }
        }
    }

    static func fill(_ path: CGPath, from top: CGColor, to bottom: CGColor, in context: CGContext) {
        let box = path.boundingBox
        let gradient = CGGradient(
            colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [top, bottom] as CFArray,
            locations: [0, 1])
        context.saveGState()
        context.addPath(path)
        context.clip()
        context.drawLinearGradient(
            gradient!, start: CGPoint(x: box.midX, y: box.maxY),
            end: CGPoint(x: box.midX, y: box.minY), options: [])
        context.restoreGState()
    }

    func draw(in context: CGContext) {
        // The size and the corners that macOS expects.
        let frame = CGRect(x: 100, y: 100, width: 824, height: 824)
        let box = CGPath(
            roundedRect: frame, cornerWidth: 186, cornerHeight: 186, transform: nil)
        context.saveGState()
        setShadow(down: 12, blur: 28, alpha: 0.45, in: context)
        context.addPath(box)
        context.setFillColor(Self.color(0.09, 0.086, 0.106))
        context.fillPath()
        context.restoreGState()
        Self.fill(
            box, from: Self.color(0.235, 0.220, 0.278), to: Self.color(0.075, 0.071, 0.090),
            in: context)

        // A thin light edge at the top, like on the box of an amp.
        context.saveGState()
        context.addPath(box)
        context.clip()
        context.addPath(
            box.copy(strokingWithWidth: 8, lineCap: .round, lineJoin: .round, miterLimit: 1))
        context.clip()
        let light = CGGradient(
            colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
            colors: [CGColor(gray: 1, alpha: 0.28), CGColor(gray: 1, alpha: 0.02)] as CFArray,
            locations: [0, 1])
        context.drawLinearGradient(
            light!, start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 420), options: [])
        context.restoreGState()

        for (index, height) in heights.enumerated() {
            let x = 512 + (CGFloat(index) - CGFloat(heights.count / 2)) * spacing
            let path = bone(at: x, height: height)
            context.saveGState()
            setShadow(down: 10, blur: 22, alpha: 0.55, in: context)
            context.addPath(path)
            context.setFillColor(Self.color(0.9, 0.86, 0.78))
            context.fillPath()
            context.restoreGState()
            if index == heights.count / 2 {
                Self.fill(
                    path, from: Self.color(1.0, 0.47, 0.41), to: Self.color(0.90, 0.24, 0.20),
                    in: context)
            } else {
                Self.fill(
                    path, from: Self.color(0.98, 0.96, 0.91), to: Self.color(0.84, 0.79, 0.68),
                    in: context)
            }
        }
    }

    func png() -> Data {
        let context = CGContext(
            data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.interpolationQuality = .high
        context.scaleBy(x: CGFloat(size) / 1024, y: CGFloat(size) / 1024)
        draw(in: context)
        let image = NSBitmapImageRep(cgImage: context.makeImage()!)
        return image.representation(using: .png, properties: [:])!
    }
}

let folder = URL(filePath: CommandLine.arguments[1])
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
for size in [16, 32, 128, 256, 512] {
    try Icon(size: size).png().write(to: folder.appending(path: "icon_\(size)x\(size).png"))
    try Icon(size: size * 2).png().write(to: folder.appending(path: "icon_\(size)x\(size)@2x.png"))
}
