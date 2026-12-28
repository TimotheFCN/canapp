import SwiftUI

/// What lights a page.
enum Light: Hashable {
    /// Of a person, or of the lamp by the door.
    case lamp(Color)
    case picture(URL)
}

/// The wall behind a page. What is on the screen lights it: softly, and less towards the bottom, where there is more to
/// read.
struct Room: View {
    let light: Light
    @State private var colours: [Color]

    init(_ light: Light) {
        self.light = light
        _colours = State(initialValue: Self.painted[light] ?? Self.dark)
    }

    var body: some View {
        MeshGradient(width: 3, height: 3, points: Self.points, colors: colours, smoothsColors: true)
            .overlay {
                LinearGradient(
                    stops: [
                        .init(color: Tint.wall.opacity(0.35), location: 0),
                        .init(color: Tint.wall.opacity(0.68), location: 0.55),
                        .init(color: Tint.wall.opacity(0.85), location: 1),
                    ], startPoint: .top, endPoint: .bottom)
            }
            .ignoresSafeArea()
            .task(id: light) {
                // Who only passes over a picture does not change the room.
                if colours != Self.dark { try? await Task.sleep(for: .milliseconds(150)) }
                guard !Task.isCancelled, let new = await Self.paint(light), !Task.isCancelled else { return }
                withAnimation(.easeOut(duration: 0.5)) { colours = new }
            }
    }

    private static let points: [SIMD2<Float>] = (0..<9).map { [Float($0 % 3) / 2, Float($0 / 3) / 2] }
    private static let dark = [Color](repeating: Tint.wall, count: 9)
    private static var painted: [Light: [Color]] = [:]

    private static func paint(_ light: Light) async -> [Color]? {
        if let known = painted[light] { return known }
        let new: [Color]?
        switch light {
        case .lamp(let colour):
            // One lamp on the left above the screen, one on its right.
            new = [0.62, 0.3, 0.2, 0.3, 0.06, 0.3, 0, 0, 0.1].map { Tint.wall.mix(with: colour, by: $0) }
        case .picture(let url):
            new = await Pictures.all.get(url, size: 64).flatMap(sample)
        }
        if painted.count > 60 { painted = [:] }
        painted[light] = new
        return new
    }

    /// Nine points of a picture, with stronger colours than it has.
    private static func sample(_ picture: UIImage) -> [Color]? {
        guard let image = picture.cgImage,
            let canvas = CGContext(
                data: nil, width: 3, height: 3, bitsPerComponent: 8, bytesPerRow: 12,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        canvas.interpolationQuality = .high
        canvas.draw(image, in: CGRect(x: 0, y: 0, width: 3, height: 3))
        guard let bytes = canvas.data?.assumingMemoryBound(to: UInt8.self) else { return nil }
        return (0..<9).map { i in
            let rgb = (0..<3).map { Double(bytes[i * 4 + $0]) / 255 }
            let grey = rgb[0] * 0.213 + rgb[1] * 0.715 + rgb[2] * 0.072
            let strong = rgb.map { min(max(grey + ($0 - grey) * 2.2, 0), 1) * 0.75 }
            return Color(red: strong[0], green: strong[1], blue: strong[2])
        }
    }
}

extension View {
    /// The background of a page.
    func room(_ light: Light) -> some View {
        frame(maxWidth: .infinity, maxHeight: .infinity).background { Room(light) }
    }

    /// Lit by this picture, or by who watches when there is none.
    func room(_ picture: URL?, or colour: Int) -> some View {
        room(picture.map(Light.picture) ?? .lamp(Tint.of(colour)))
    }
}
