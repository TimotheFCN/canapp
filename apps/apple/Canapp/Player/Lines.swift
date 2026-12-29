import SwiftUI

/// Where one is, and where a finger wants to go meanwhile.
@Observable
final class Aim {
    var held: Double?

    func moment(_ playback: Playback) -> Double { held ?? playback.time }
}

/// The next episode is offered this many seconds before the end.
let nearEnd = 40.0

/// Of a channel, behind live: "−34:12". Days are said by the date.
func late(_ seconds: Double) -> String { "−\(Words.position(seconds))" }

/// The line of what is watched. `lively`: a remote is on it.
struct TimeLine: View {
    let playback: Playback
    let programmes: [Programme]
    let aim: Aim
    var lively = true
    @Environment(\.words) private var t

    var body: some View {
        SwiftUI.Group {
            if playback.channel {
                BroadcastLine(playback: playback, programmes: programmes, aim: aim, lively: lively)
            } else {
                FilmLine(playback: playback, aim: aim, lively: lively)
            }
        }
        .frame(height: ThisDevice.isTV ? 44 : 40)
        .accessibilityElement()
        .accessibilityLabel(t(.position))
        .accessibilityValue(playback.channel ? t.moment(playback.time) : Words.position(playback.time))
        .accessibilityAdjustableAction { playback.jump($0 == .increment ? 10 : -10) }
    }
}

// Both lines are made of shapes. A canvas would have a surface of its own, and the system waits for it when a phone is
// turned: a third of a second in which nothing moves, and then the picture jumps.

private func handle(_ x: Double, _ y: Double, _ near: Double) -> Path {
    let r = (ThisDevice.isTV ? 9 : 7) + 4 * near
    return Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r))
}

private func thick(_ near: Double) -> Double { (ThisDevice.isTV ? 7 : 4) + (ThisDevice.isTV ? 5 : 3) * near }

/// From the beginning of a film to its end.
private struct FilmLine: View {
    let playback: Playback
    let aim: Aim
    let lively: Bool

    var body: some View {
        let length = Double(playback.playing?.duration ?? 0)
        let share = length > 0 ? min(max(aim.moment(playback) / length, 0), 1) : 0
        GeometryReader { place in
            Drawn(size: place.size, share: share, near: lively ? 1 : 0)
                .animation(.snappy(duration: 0.16), value: lively)
                .contentShape(.rect)
                #if os(iOS)
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onChanged { aim.held = min(max($0.location.x / place.size.width, 0), 1) * length }
                            .onEnded { _ in
                                if let to = aim.held { playback.seek(to: to) }
                                aim.held = nil
                            }
                    )
                #endif
        }
    }

    private struct Drawn: View, Animatable {
        let size: CGSize
        let share: Double
        var near: Double
        var animatableData: Double {
            get { near }
            set { near = newValue }
        }

        var body: some View {
            let (y, h) = (size.height / 2, thick(near))
            ZStack {
                line(size.width, y, h).fill(.white.opacity(0.32))
                line(size.width * share, y, h).fill(Tint.lamp)
                handle(size.width * share, y, near).fill(.white)
            }
        }

        private func line(_ width: Double, _ y: Double, _ h: Double) -> Path {
            Path(roundedRect: CGRect(x: 0, y: y - h / 2, width: width, height: h), cornerRadius: h / 2)
        }
    }
}

/// The days of a channel, side by side, always at the same scale: a small move is the same few minutes whether a
/// programme is short or long, and nothing ends where a programme does.
private struct BroadcastLine: View {
    let playback: Playback
    let programmes: [Programme]
    let aim: Aim
    let lively: Bool
    /// The moment at the left end. It follows the picture, and glides back to it.
    @State private var left: Double?

    /// Close enough to the start of a programme, or to the present, to mean it. In points.
    private static let near = 10.0
    /// Where the picture stays while time goes by, as shares of the width.
    private static let leftmost = 0.12
    private static let rightmost = 0.8

    var body: some View {
        GeometryReader { place in
            let width = place.size.width
            // A phone shows an hour, a television almost two.
            let scale = ThisDevice.isTV ? 3.75 : width < 700 ? 10 : 7.5
            let span = width * scale
            let from = left ?? playback.time - span * 0.7
            Drawn(
                size: place.size, from: from, near: lively ? 1 : 0, scale: scale, moment: aim.moment(playback),
                oldest: playback.oldest,
                now: playback.now, programmes: programmes
            )
            .animation(.snappy(duration: 0.16), value: lively)
            .contentShape(.rect)
            #if os(iOS)
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { touch in
                            let moment = from + touch.location.x * scale
                            let close = Self.near * scale
                            aim.held =
                                if moment > playback.now - close {
                                    playback.now
                                } else {
                                    max(
                                        programmes.first { abs(Double($0.start) - moment) < close }
                                            .map { Double($0.start) } ?? moment,
                                        playback.oldest)
                                }
                        }
                        .onEnded { _ in
                            if let to = aim.held {
                                if to > playback.now - 1 { playback.toLive() } else { playback.seek(to: to) }
                            }
                            aim.held = nil
                        }
                )
            #endif
            .onChange(of: playback.time, initial: true) { _, time in
                guard aim.held == nil else { return }
                let here = left ?? time - span * 0.7
                let to = min(max(here, time - span * Self.rightmost), time - span * Self.leftmost)
                if left == nil || abs(to - here) < 4 * scale {
                    if left != to { left = to }
                } else {
                    withAnimation(.snappy(duration: 0.32)) { left = to }
                }
            }
            .onChange(of: width) { left = nil }
        }
    }

    private struct Drawn: View, Animatable {
        let size: CGSize
        var from: Double
        var near: Double
        let scale: Double
        let moment: Double
        let oldest: Double
        let now: Double
        let programmes: [Programme]
        var animatableData: AnimatablePair<Double, Double> {
            get { .init(from, near) }
            set { (from, near) = (newValue.first, newValue.second) }
        }

        private static let halfHour = 1800.0

        var body: some View {
            let (watched, received, rest) = parts
            ZStack {
                rest.fill(.white.opacity(0.2))
                received.fill(.white.opacity(0.5))
                watched.fill(Tint.lamp)
                handle((moment - from) / scale, size.height / 2, near).fill(.white)
            }
        }

        /// What was watched, what can be, and what cannot any more or not yet.
        private var parts: (watched: Path, received: Path, rest: Path) {
            var (watched, received, rest) = (Path(), Path(), Path())
            let h = thick(near)
            let gap = ThisDevice.isTV ? 5.0 : 3
            let span = size.width * scale
            func place(_ at: Double) -> Double { (at - from) / scale }
            func block(_ start: Double, _ stop: Double) {
                let end = min(place(stop) - gap, size.width)
                func part(_ a: Double, _ b: Double, of path: inout Path) {
                    let x = max(place(max(a, start)), 0)
                    let to = min(place(min(b, stop)), end)
                    guard to > x else { return }
                    path.addRect(CGRect(x: x, y: (size.height - h) / 2, width: to - x, height: h))
                }
                let seen = moment >= start && moment < stop ? moment : start
                part(start, seen, of: &watched)
                part(seen, oldest, of: &rest)
                part(max(oldest, seen), now, of: &received)
                part(max(now, seen), stop, of: &rest)
            }
            if programmes.isEmpty {
                // Without a guide, the hours themselves.
                var start = (from / Self.halfHour).rounded(.down) * Self.halfHour
                while start < from + span {
                    block(start, start + Self.halfHour)
                    start += Self.halfHour
                }
            } else {
                for one in programmes where Double(one.stop) > from && Double(one.start) < from + span {
                    block(Double(one.start), Double(one.stop))
                }
            }
            return (watched, received, rest)
        }
    }
}
