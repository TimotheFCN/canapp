#if os(tvOS)
    import AVKit
    import SwiftUI

    /// With a remote: the picture takes all of the screen, and its keys do most things without any button.
    struct Television: View {
        let theatre: Theatre
        let playback: Playback
        let around: Around
        @State private var over = Over.info
        @State private var touched = 0
        @State private var guide = false
        @State private var onLine = false
        @State private var aim = Aim()
        /// A finger that slid on the remote rests: what it chose is played.
        @State private var landing: Task<Void, Never>?
        @FocusState private var spot: Spot?
        /// The keys move among the buttons.
        @FocusState private var among: Bool
        @Environment(\.words) private var t

        /// What lies over the picture.
        private enum Over {
            case nothing
            /// What is on, and where one is in it. The keys still move in the picture.
            case info
            /// The buttons too, and the keys move among them.
            case buttons
        }

        private enum Spot { case play, offer, sorry }

        private struct Awake: Equatable {
            let over: Over
            let touched: Int
            let waits: Bool
        }

        /// How long it stays after the last key.
        private static let staying = Duration.seconds(4)

        var body: some View {
            let trouble = playback.trouble
            let shown = over != .nothing && trouble == nil
            // With the buttons there, but the keys neither on them nor on the line, a menu is open.
            let choosing = over == .buttons && !among && !onLine
            let waits = playback.paused || !playback.begun || guide || aim.held != nil || choosing
            ZStack {
                Screen(theatre: theatre).ignoresSafeArea()
                if trouble == nil { Waiting(theatre: theatre, playback: playback).ignoresSafeArea() }
                if over != .buttons, trouble == nil, !offered {
                    Remote(press: press, slide: slide).ignoresSafeArea().accessibilityHidden(true)
                }
                if shown {
                    information.transition(.opacity).frame(maxHeight: .infinity, alignment: .bottom)
                }
                if offered, let following = around.following {
                    Button(action: following) { Act(t(.nextEpisode), "forward.end.fill", main: true) }.main()
                        .focused($spot, equals: .offer)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                        .padding(.bottom, shown ? 190 : 0)
                }
                if let trouble {
                    Sorry(playback: playback, trouble: trouble) { theatre.shown = false }
                        .focused($spot, equals: .sorry).ignoresSafeArea()
                        // From a channel that does not come, one goes to another. Only here: it takes the keys away
                        // from the picture.
                        .onMoveCommand { way in
                            if playback.channel, way == .up || way == .down { theatre.zap(way == .up ? 1 : -1) }
                        }
                }
            }
            .animation(.easeOut(duration: 0.2), value: over)
            .onExitCommand(perform: back)
            .onPlayPauseCommand(perform: toggle)
            .onChange(of: ObjectIdentifier(playback)) {
                aim.held = nil
                over = .info
            }
            // Whoever stops it, a picture that stands still says why.
            .onChange(of: playback.paused) { if playback.paused, over == .nothing { over = .info } }
            .onChange(of: over) { if over == .buttons { spot = .play } }
            .liftSubtitles(of: playback, by: over == .buttons ? 0.46 : over == .info ? 0.37 : 0)
            // To go from a button to another is no key of the player.
            .onReceive(NotificationCenter.default.publisher(for: UIFocusSystem.didUpdateNotification)) { _ in
                if among { touched += 1 }
            }
            .task(id: Awake(over: over, touched: touched, waits: waits)) {
                if waits { return }
                try? await Task.sleep(for: Self.staying)
                if !Task.isCancelled { over = .nothing }
            }
            .fullScreenCover(isPresented: $guide) {
                GuidePanel(playback: playback)
                    .background { Rectangle().fill(.ultraThinMaterial).overlay(.black.opacity(0.5)).ignoresSafeArea() }
            }
            .modifier(DisplayMatch(playback: playback, player: theatre.player))
        }

        private var offered: Bool {
            guard let length = playback.playing?.duration, playback.begun, !playback.channel, around.following != nil
            else { return false }
            return Double(length) - playback.time < nearEnd && over != .buttons
        }

        // MARK: - The keys

        private func back() {
            touched += 1
            if aim.held != nil {
                landing?.cancel()
                aim.held = nil
            } else if over == .buttons, playback.trouble == nil {
                over = .nothing
            } else {
                theatre.shown = false
            }
        }

        private func toggle() {
            touched += 1
            playback.toggle()
            if over == .nothing { over = .info }
        }

        /// On the picture, or on its line. `held`: how many times it was repeated.
        private func press(_ key: Remote.Key, _ held: Int) {
            touched += 1
            switch key {
            case .left, .right:
                if over == .nothing { over = .info }
                let by: Double = held < 7 ? 10 : held < 20 ? 30 : 60
                playback.jump(key == .left ? -by : by, more: held > 0)
            case .up, .down:
                if playback.channel, over != .buttons {
                    over = .info
                    theatre.zap(key == .up ? 1 : -1)
                } else {
                    over = .buttons
                }
            case .select:
                if aim.held != nil { return land() }
                // A film stops. Of a channel, one more often wants to know what it is.
                if !playback.channel || playback.paused || onLine { playback.toggle() }
                over = .buttons
            case .playPause: toggle()
            case .menu: back()
            }
        }

        /// A finger on the remote moves in what stands still. It rests there too often to count while the picture moves.
        private func slide(_ slide: Remote.Slide) {
            touched += 1
            switch slide {
            case .by(let points):
                guard playback.paused || onLine || aim.held != nil else { return }
                landing?.cancel()
                let length = Double(playback.playing?.duration ?? 0)
                let scale = playback.channel ? 3.75 : max(length / 3000, 0.2)
                let to = aim.moment(playback) + points * scale
                aim.held = min(max(to, playback.oldest), playback.channel ? playback.now : max(length - 3, 0))
                if over == .nothing { over = .info }
            case .ended:
                guard aim.held != nil else { return }
                landing = Task {
                    try? await Task.sleep(for: .milliseconds(900))
                    if !Task.isCancelled { land() }
                }
            case .down: if over != .buttons { over = .buttons }
            }
        }

        private func land() {
            landing?.cancel()
            guard let to = aim.held else { return }
            aim.held = nil
            if playback.channel, to > playback.now - 1 { playback.toLive() } else { playback.seek(to: to) }
        }

        // MARK: - What it says

        private var information: some View {
            VStack(alignment: .leading, spacing: 20) {
                if let passing = theatre.passing {
                    heading(passing.title, passing.now?.title ?? passing.title.name, passing.title.name)
                    if let now = passing.now { OnAir(programme: now).padding(.vertical, 19) }
                } else {
                    heading(playback.wanted.title, around.name, around.more)
                    where_
                    if over == .buttons { buttons.transition(.move(edge: .bottom).combined(with: .opacity)) }
                }
            }
            .padding(.top, 160)
            .background {
                // So that words can be read on any picture.
                LinearGradient(
                    stops: [
                        .init(color: .clear, location: 0), .init(color: .black.opacity(0.7), location: 0.5),
                        .init(color: .black.opacity(0.9), location: 1),
                    ], startPoint: .top, endPoint: .bottom
                )
                .padding(.horizontal, -200)
                .ignoresSafeArea()
            }
        }

        private func heading(_ title: Title, _ name: String, _ more: String?) -> some View {
            HStack(spacing: 32) {
                if title.kind == .live { ChannelLogo(channel: title, small: true).frame(width: 160, height: 96) }
                VStack(alignment: .leading, spacing: 4) {
                    Text(name).font(.page)
                    if let more, more != name { Text(more).foregroundStyle(Tint.quiet) }
                }
                .lineLimit(1)
                Spacer()
                if playback.missed { Text(t(.noReplay)).font(.name) }
            }
        }

        /// The line, and the times at its ends.
        private var where_: some View {
            VStack(spacing: 6) {
                TimeLine(
                    playback: playback, programmes: around.programmes, aim: aim,
                    lively: onLine || over == .info || aim.held != nil
                )
                .background {
                    if over == .buttons {
                        Remote(line: true, press: press, slide: slide) { onLine = $0 }
                    }
                }
                .onChange(of: over) { if over != .buttons { onLine = false } }
                TimelineView(.periodic(from: .now, by: 1)) { _ in
                    let time = aim.moment(playback)
                    HStack(spacing: 24) {
                        if playback.channel {
                            Text(t.moment(time))
                            Text(playback.isLive(time) ? t(.isLive) : late(playback.now - time))
                                .foregroundStyle(Tint.quiet)
                            Spacer()
                            if let programme = around.programme {
                                Text("\(t.time(programme.start)) – \(t.time(programme.stop))")
                                    .foregroundStyle(Tint.quiet)
                            }
                        } else {
                            Text(Words.position(time))
                            Spacer()
                            if let length = playback.playing?.duration {
                                Text(Words.position(Double(length))).foregroundStyle(Tint.quiet)
                            }
                        }
                    }
                    .font(.small)
                    .monospacedDigit()
                }
            }
        }

        private var buttons: some View {
            HStack(spacing: 24) {
                Button {
                    playback.toggle()
                } label: {
                    Act(nil, playback.paused ? "play.fill" : "pause.fill")
                }
                .accessibilityLabel(playback.paused ? t(.play) : t(.pause))
                .focused($spot, equals: .play)
                if let restart = around.restart {
                    Button(action: restart) { Act(t(.fromStart), "backward.end.fill") }
                }
                if let following = around.following {
                    Button(action: following) {
                        if playback.channel {
                            Act(nil, "forward.end.fill")
                        } else {
                            Act(t(.nextEpisode), "forward.end.fill")
                        }
                    }
                    .accessibilityLabel(playback.channel ? t(.nextProgramme) : t(.nextEpisode))
                }
                if playback.channel, !playback.isLive(playback.time) {
                    Button(action: playback.toLive) { Act(t(.toLive), "forward.end") }
                }
                Spacer()
                if playback.channel, playback.wanted.title.guide != nil {
                    Button {
                        guide = true
                    } label: {
                        Act(t(.guide), "calendar")
                    }
                }
                QualityMenu(playback: playback) { Act($0) }
                // With all that a channel can have, there is only room for a short word.
                TracksMenu(playback: playback) { Act(playback.channel ? t(.sound) : $0, "captions.bubble") }
            }
            .buttonStyle(.glass)
            .padding(.top, 10)
            .focused($among)
            .focusSection()
        }
    }

    /// The keys of the remote, for as long as they are not for buttons.
    private struct Remote: UIViewRepresentable {
        enum Key { case left, right, up, down, select, playPause, menu }

        enum Slide {
            /// In points of the screen.
            case by(Double)
            case ended
            case down
        }

        /// Up and down lead away from it.
        var line = false
        let press: (Key, Int) -> Void
        let slide: (Slide) -> Void
        var focused: (Bool) -> Void = { _ in }

        func makeUIView(context: Context) -> Pad { Pad() }

        func updateUIView(_ pad: Pad, context: Context) { pad.remote = self }

        static func dismantleUIView(_ pad: Pad, coordinator: ()) { pad.release() }

        final class Pad: UIView {
            var remote: Remote?
            private var holding: Task<Void, Never>?

            init() {
                super.init(frame: .zero)
                let pan = UIPanGestureRecognizer(target: self, action: #selector(slid))
                pan.allowedTouchTypes = [UITouch.TouchType.indirect.rawValue as NSNumber]
                addGestureRecognizer(pan)
            }

            required init?(coder: NSCoder) { nil }

            override var canBecomeFocused: Bool { true }

            override func didUpdateFocus(
                in context: UIFocusUpdateContext, with coordinator: UIFocusAnimationCoordinator
            ) {
                remote?.focused(isFocused)
                if !isFocused { release() }
            }

            override func shouldUpdateFocus(in context: UIFocusUpdateContext) -> Bool {
                guard isFocused, remote?.line == true else { return super.shouldUpdateFocus(in: context) }
                return !context.focusHeading.contains(.left) && !context.focusHeading.contains(.right)
            }

            private func key(_ press: UIPress) -> Key? {
                switch press.type {
                case .leftArrow: .left
                case .rightArrow: .right
                case .upArrow: remote?.line == true ? nil : .up
                case .downArrow: remote?.line == true ? nil : .down
                case .select: .select
                case .playPause: .playPause
                case .menu: .menu
                default: nil
                }
            }

            override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
                guard let key = presses.lazy.compactMap(key).first else {
                    return super.pressesBegan(presses, with: event)
                }
                release()
                guard key == .left || key == .right else { return }
                remote?.press(key, 0)
                // Held, it goes on, and faster.
                holding = Task { [weak self] in
                    try? await Task.sleep(for: .milliseconds(450))
                    var count = 0
                    while !Task.isCancelled {
                        count += 1
                        self?.remote?.press(key, count)
                        try? await Task.sleep(for: .milliseconds(150))
                    }
                }
            }

            override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
                release()
                guard let key = presses.lazy.compactMap(key).first else {
                    return super.pressesEnded(presses, with: event)
                }
                // These count once they are over: a button may be there by then.
                if key != .left, key != .right { remote?.press(key, 0) }
            }

            override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
                release()
                super.pressesCancelled(presses, with: event)
            }

            func release() {
                holding?.cancel()
                holding = nil
            }

            private var sideways = false

            @objc private func slid(_ pan: UIPanGestureRecognizer) {
                let by = pan.translation(in: self)
                switch pan.state {
                case .began: sideways = abs(by.x) > abs(by.y)
                case .changed where sideways:
                    remote?.slide(.by(by.x))
                    pan.setTranslation(.zero, in: self)
                case .ended, .cancelled:
                    if sideways { remote?.slide(.ended) } else if by.y > 150 { remote?.slide(.down) }
                default: break
                }
            }
        }
    }

    /// Lets the television follow the film, for who chose that in its settings: 24 or 25 pictures a second move unevenly
    /// on a screen that shows 60, and HDR needs its own mode.
    private struct DisplayMatch: ViewModifier {
        let playback: Playback
        let player: AVPlayer

        /// What films and channels are made of.
        private static let rates: [Float] = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60]

        func body(content: Content) -> some View {
            content
                .task(id: playback.playing?.id) { await match() }
                .onDisappear { Self.manager?.preferredDisplayCriteria = nil }
        }

        private static var manager: AVDisplayManager? {
            UIApplication.shared.connectedScenes.lazy.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?
                .avDisplayManager
        }

        private func match() async {
            guard let manager = Self.manager, manager.isDisplayCriteriaMatchingEnabled else { return }
            // The player only knows how many pictures there are once it showed some.
            for _ in 0..<20 {
                try? await Task.sleep(for: .milliseconds(500))
                if Task.isCancelled { return }
                guard
                    let track = player.currentItem?.tracks.first(where: { $0.assetTrack?.mediaType == .video }),
                    let format = try? await track.assetTrack?.load(.formatDescriptions).first,
                    let rate = Self.rates.min(by: {
                        abs($0 - track.currentVideoFrameRate) < abs($1 - track.currentVideoFrameRate)
                    }), abs(rate - track.currentVideoFrameRate) < 0.6
                else { continue }
                manager.preferredDisplayCriteria = AVDisplayCriteria(refreshRate: rate, formatDescription: format)
                return
            }
        }
    }
#endif
