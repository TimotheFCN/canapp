import AVFoundation
import SwiftUI

/// Where the player draws.
final class PictureView: UIView {
    override static var layerClass: AnyClass { AVPlayerLayer.self }
    var picture: AVPlayerLayer { layer as! AVPlayerLayer }

    init(player: AVPlayer) {
        super.init(frame: .zero)
        picture.player = player
        backgroundColor = .black
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) { nil }
}

/// The same view all the time: another one would start with nothing in it.
struct Screen: UIViewRepresentable {
    let theatre: Theatre

    func makeUIView(context: Context) -> UIView {
        let place = UIView()
        place.isUserInteractionEnabled = false
        return place
    }

    func updateUIView(_ place: UIView, context: Context) {
        guard theatre.picture.superview !== place else { return }
        theatre.picture.frame = place.bounds
        theatre.picture.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        place.addSubview(theatre.picture)
    }
}
