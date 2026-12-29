import ImageIO
import SwiftUI

/// Gets pictures, as large as they are shown. The files stay on the disk for as long as their servers allow, and the
/// last pictures in memory.
nonisolated final class Pictures: Sendable {
    static let all = Pictures()

    private let http: URLSession
    /// It is safe to use from anywhere, but does not say so.
    private nonisolated(unsafe) let kept = NSCache<NSString, UIImage>()

    private init() {
        let settings = URLSessionConfiguration.default
        settings.urlCache = URLCache(memoryCapacity: 0, diskCapacity: 300_000_000)
        settings.httpMaximumConnectionsPerHost = 8
        http = URLSession(configuration: settings)
        kept.totalCostLimit = 120_000_000
    }

    private func key(_ url: URL, _ size: Int) -> NSString { "\(size) \(url.absoluteString)" as NSString }

    /// At once, if it is there.
    func known(_ url: URL, size: Int) -> UIImage? { kept.object(forKey: key(url, size)) }

    /// `size`: of its longest side, in pixels.
    @concurrent
    func get(_ url: URL, size: Int) async -> UIImage? {
        if let known = known(url, size: size) { return known }
        guard let (data, response) = try? await http.data(from: url),
            url.isFileURL || (response as? HTTPURLResponse)?.statusCode == 200,
            let source = CGImageSourceCreateWithData(data as CFData, nil)
        else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: size,
            kCGImageSourceShouldCacheImmediately: true, kCGImageSourceCreateThumbnailWithTransform: true,
        ]
        guard let small = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
        let image = UIImage(cgImage: small)
        kept.setObject(image, forKey: key(url, size), cost: small.bytesPerRow * small.height)
        return image
    }
}

/// Large pictures come from a service that offers several sizes.
enum Width: String {
    case small = "w342"
    case middle = "w500"
    case large = "w1280"

    /// Of the longest side, in pixels.
    var size: Int { self == .small ? 513 : self == .middle ? 780 : 1280 }

    func of(_ url: String?) -> URL? {
        guard let url else { return nil }
        let service = "image.tmdb.org/t/p/"
        guard let at = url.range(of: service), let end = url[at.upperBound...].firstIndex(of: "/")
        else { return URL(string: url) }
        return URL(string: "https://\(service)\(rawValue)\(url[end...])")
    }
}

/// `name` is there instead when there is no picture.
struct Picture: View {
    let url: URL?
    var width = Width.middle
    var name: String?
    var fill = true
    var behind = Tint.fill
    @State private var image: UIImage?
    @State private var missing = false

    init(_ url: String?, _ width: Width, name: String? = nil) {
        self.url = width.of(url)
        self.width = width
        self.name = name
        _image = State(initialValue: self.url.flatMap { Pictures.all.known($0, size: width.size) })
    }

    init(logo: URL?, name: String?) {
        url = logo
        width = .small
        self.name = name
        fill = false
        behind = .clear
        _image = State(initialValue: url.flatMap { Pictures.all.known($0, size: Width.small.size) })
    }

    var body: some View {
        // Its size is that of where it is, never its own.
        behind
            .overlay {
                if let image {
                    Image(uiImage: image).resizable().aspectRatio(contentMode: fill ? .fill : .fit)
                        .transition(.opacity)
                } else if missing || url == nil {
                    if let name {
                        Text(name).font(.name).multilineTextAlignment(.center).lineLimit(3).minimumScaleFactor(0.6)
                            .foregroundStyle(Tint.text).padding(6)
                    } else {
                        Image(.sofa).foregroundStyle(Tint.lamp).opacity(0.4)
                    }
                }
            }
            .clipped()
            .accessibilityHidden(true)
            .task(id: url) {
                guard let url else { return image = nil }
                if let known = Pictures.all.known(url, size: width.size) { return image = known }
                image = nil
                missing = false
                let got = await Pictures.all.get(url, size: width.size)
                if Task.isCancelled { return }
                withAnimation(.easeOut(duration: 0.2)) { (image, missing) = (got, got == nil) }
            }
    }
}

/// `small`: in a line, where its name is beside it.
struct ChannelLogo: View {
    let channel: Title
    var small = false
    @Environment(Session.self) private var session

    var body: some View {
        let url = session.server.logo(channel, for: session.profile.id)
        let inside: CGFloat = small ? 6 : 12
        Picture(logo: url, name: small ? String(channel.name.prefix(1)) : channel.name)
            .padding(ThisDevice.isTV ? inside * 1.6 : inside)
            .background(Tint.panel)
            .rounded()
    }
}

/// The square picture that people know a platform by.
struct PlatformLogo: View {
    let platform: Platform
    let size: CGFloat

    var body: some View {
        // Its name instead of a missing logo is light, and must stay so on a white button.
        Picture(platform.logo, .small, name: platform.name).frame(width: size, height: size).background(Tint.panel)
            .clipShape(.rect(cornerRadius: size / 5))
    }
}

/// The sofa and the name, as in the web app.
struct Brand: View {
    var body: some View {
        HStack(spacing: 10) {
            // A bar only says the name of the picture, whatever else is said here.
            Image("Sofa", label: Text(verbatim: "Canapp")).resizable().scaledToFit().frame(height: 22)
                .foregroundStyle(Tint.lamp)
            Text(verbatim: "Canapp").font(.custom("Onest", fixedSize: 25).weight(.heavy)).tracking(-1)
                .foregroundStyle(Tint.text).accessibilityHidden(true)
        }
        .fixedSize()
    }
}

struct Avatar: View {
    let name: String
    let colour: Int
    let size: CGFloat

    var body: some View {
        Text(name.trimmingCharacters(in: .whitespaces).prefix(1).uppercased())
            .font(.custom("Onest", fixedSize: size * 0.44).weight(.semibold))
            .foregroundStyle(Tint.ink)
            .frame(width: size, height: size)
            .background(Tint.of(colour), in: .circle)
    }
}

/// How far something is.
struct Bar: View {
    let share: Double
    @Environment(\.focusedLine) private var focused

    var body: some View {
        (focused ? Tint.ink.opacity(0.2) : Tint.fillMost)
            .overlay {
                GeometryReader { Tint.lamp.frame(width: $0.size.width * min(max(share, 0), 1)) }
            }
            .frame(height: ThisDevice.isTV ? 6 : 4)
            .clipShape(.capsule)
            .accessibilityHidden(true)
    }
}
