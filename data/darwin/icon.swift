import AppKit

// Draw at each native icon size in a shared 1024-point coordinate system.
func color(_ hex: Int) -> NSColor {
    NSColor(srgbRed: CGFloat(hex >> 16) / 255,
            green: CGFloat(hex >> 8 & 255) / 255,
            blue: CGFloat(hex & 255) / 255, alpha: 1)
}

func face(_ points: [(Int, Int)], _ tint: Int) {
    let path = NSBezierPath()
    for (index, pair) in points.enumerated() {
        let p = NSPoint(x: pair.0, y: pair.1)
        if index == 0 { path.move(to: p) } else { path.line(to: p) }
    }
    path.close()
    color(tint).setFill()
    path.fill()
}

func render(_ pixels: Int, to url: URL) throws {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels,
        pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
        isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.current = context
    let scale = CGFloat(pixels) / 1024
    context.cgContext.scaleBy(x: scale, y: scale)
    let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824),
                            xRadius: 185, yRadius: 185)
    NSGradient(starting: color(0x10172d), ending: color(0x32476b))!.draw(in: tile, angle: 90)
    face([(512,823),(788,674),(512,525),(236,674)], 0xaaffed)
    face([(224,650),(499,501),(499,194),(224,343)], 0x49dfc2)
    face([(525,501),(800,650),(800,343),(525,194)], 0x26a2ac)
    // Recessed contacts on the front face.
    for i in 0..<3 {
        let x = 278 + 64 * i
        let y = 563 - 35 * i
        face([(x,y),(x+40,y-22),(x+40,y-124),(x,y-102)], 0x152941)
    }
    NSGraphicsContext.restoreGraphicsState()
    try bitmap.representation(using: .png, properties: [:])!.write(to: url)
}

let directory = URL(fileURLWithPath: CommandLine.arguments[1])
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let suffix = scale == 1 ? "" : "@2x"
        try render(size * scale, to: directory.appendingPathComponent("icon_\(size)x\(size)\(suffix).png"))
    }
}
