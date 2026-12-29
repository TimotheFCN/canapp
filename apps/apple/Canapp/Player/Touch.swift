#if os(iOS)
    import AVKit
    import SwiftUI

    /// Held upright, the buttons are under the picture and always there, and under them what else there is to watch. On
    /// its side, they are over it and leave.
    struct Touch: View {
        let theatre: Theatre
        let playback: Playback
        let around: Around
        let pull: Pull
        @State private var awake = true
        @State private var rest = Rest()
        @State private var aim = Aim()
        @State private var guide = false
        @State private var full = FullScreen()
        @GestureState private var pulling = false
        /// On the way to the page of what is watched, once the phone is upright.
        @State private var leads = false
        /// A double tap that just moved the picture.
        @State private var leap: Leap?
        @Environment(Navigator.self) private var navigator
        @Environment(\.words) private var t

        /// How long the buttons stay after the last touch.
        private static let staying = Duration.seconds(4)
        /// Of what is under the picture, on an iPad.
        private static let widest = 700.0

        private struct Leap: Equatable {
            let way: Double
            var id = UUID()
        }

        /// Whoever touches anything is still there. Nothing is drawn again for it: a finger that moves does it all the
        /// time.
        private final class Rest {
            var since = ContinuousClock.now
        }

        var body: some View {
            GeometryReader { place in
                let tall = place.size.height > place.size.width
                VStack(spacing: 0) {
                    if tall { head }
                    screen(tall).frame(maxHeight: tall ? place.size.width * 9 / 16 : .infinity)
                    if tall {
                        controls
                        Below(theatre: theatre, playback: playback, start: around.programme?.start)
                            .frame(maxWidth: Self.widest, maxHeight: .infinity)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .persistentSystemOverlays(tall ? .automatic : .hidden)
                .statusBarHidden(!tall)
                .onChange(of: tall) {
                    awake = true
                    rest.since = .now
                    if tall, leads { navigator.open(playback.wanted.title) }
                    leads = false
                }
                .task(id: tall || waits) { if !tall, !waits { await fall() } }
            }
            .room(Width.small.of(playback.wanted.title.wide ?? playback.wanted.title.image), or: colour)
            .simultaneousGesture(DragGesture(minimumDistance: 0).onChanged { _ in rest.since = .now })
            // Also when the system takes the finger away.
            .onChange(of: pulling) { if !pulling { pull.back() } }
            .sheet(isPresented: $guide) { GuidePanel(playback: playback) }
            .onAppear { full.start() }
            .onDisappear { full.stop() }
        }

        private var waits: Bool { !awake || playback.paused || !playback.begun || guide }

        /// The buttons leave once nothing was touched for a while.
        private func fall() async {
            rest.since = .now
            while !Task.isCancelled {
                let left = Self.staying - rest.since.duration(to: .now)
                if left <= .zero { return withAnimation(.easeOut(duration: 0.26)) { awake = false } }
                try? await Task.sleep(for: left)
            }
        }

        private var colour: Int { theatre.session.profile.colour }

        private func leave() { theatre.shown = false }

        // MARK: - The picture

        private func screen(_ tall: Bool) -> some View {
            let trouble = playback.trouble
            let shown = !tall && (awake || playback.paused) && trouble == nil
            return ZStack {
                Color.black
                Screen(theatre: theatre)
                if trouble == nil { Waiting(theatre: theatre, playback: playback) }
                Color.clear.contentShape(.rect).gesture(taps(tall)).simultaneousGesture(pulls(tall))
                    .accessibilityHidden(true)
                if let leap { LeapMark(way: leap.way).id(leap.id) }
                if !tall {
                    // It stays when it does not show, for a menu that is open.
                    overlay.opacity(shown ? 1 : 0).allowsHitTesting(shown).accessibilityHidden(!shown)
                    if !shown, trouble == nil { offer.padding(24).frame(maxHeight: .infinity, alignment: .bottom) }
                }
                if let trouble {
                    Sorry(playback: playback, trouble: trouble, small: tall, leave: leave)
                    if !tall {
                        round("chevron.down", t(.back), leave).padding(12)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    }
                }
            }
            .clipped()
            .ignoresSafeArea(edges: tall ? [] : .all)
            .liftSubtitles(of: playback, by: shown ? 0.3 : 0)
        }

        private func taps(_ tall: Bool) -> some Gesture {
            SpatialTapGesture(count: 2)
                .onEnded { tap in
                    let half = (theatre.picture.bounds.width) / 2
                    let way = tap.location.x < half ? -10.0 : 10
                    if way > 0, playback.isLive(playback.time) { return }
                    leap = Leap(way: way)
                    playback.jump(way)
                }
                .exclusively(
                    before: TapGesture().onEnded {
                        withAnimation(.easeOut(duration: 0.14)) { awake.toggle() }
                    })
        }

        /// Upright, the page follows the finger down, and leaves. On its side, the picture gets smaller first.
        private func pulls(_ tall: Bool) -> some Gesture {
            DragGesture(minimumDistance: 10, coordinateSpace: .global)
                .updating($pulling) { _, pulling, _ in pulling = true }
                .onChanged { if tall { pull.follow($0) } }
                .onEnded { drag in
                    if tall { return pull.end(drag, leave: leave) }
                    let down = drag.predictedEndTranslation.height
                    if down > 200, down > abs(drag.predictedEndTranslation.width) {
                        if full.isPossible { full.change(false) } else { leave() }
                    }
                }
        }

        // MARK: - Upright

        /// Over the picture and not on it: the way back, and what is watched.
        private var head: some View {
            HStack(spacing: 4) {
                round("chevron.down", t(.back), leave)
                names(.button) { navigator.open(playback.wanted.title) }
                extras
                if full.isPossible {
                    round("arrow.up.left.and.arrow.down.right", t(.fullscreen)) { full.change(true) }
                }
            }
            .padding(.horizontal, 8)
            .frame(height: 56)
            .contentShape(.rect)
            // Before the buttons: one that moves with the finger is not pressed.
            .highPriorityGesture(pulls(true))
        }

        /// What is watched, which leads to its page. A channel has all of its own under the picture.
        @ViewBuilder private func names(_ font: Font, open: @escaping () -> Void) -> some View {
            if playback.channel || theatre.session.isAway {
                named(font, opens: false)
            } else {
                Button(action: open) { named(font, opens: true) }
                    .buttonStyle(RoundStyle())
                    .accessibilityHint(t(.more))
            }
        }

        private func named(_ font: Font, opens: Bool) -> some View {
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                    Text(theatre.passing?.title.name ?? around.name).font(font).lineLimit(1)
                    if opens {
                        Image(systemName: "chevron.right").font(.small.weight(.semibold))
                            .foregroundStyle(Tint.quiet)
                    }
                }
                if theatre.passing == nil, let more = around.more {
                    Text(more).font(.small).foregroundStyle(Tint.quiet).lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .contentShape(.rect)
            .accessibilityElement(children: .combine)
        }

        /// To another screen, or in a corner of this one.
        @ViewBuilder private var extras: some View {
            RoutePicker().frame(width: 44, height: 44)
            if theatre.small.isPossible { round("pip.enter", t(.pip), theatre.small.start) }
        }

        /// Under the picture, on as few lines as possible.
        @ViewBuilder private var controls: some View {
            let usable = playback.trouble == nil
            VStack(spacing: 6) {
                // From a channel that does not come, one goes to another.
                if playback.channel { moment }
                if usable {
                    if playback.channel {
                        line
                    } else {
                        HStack(spacing: 14) {
                            time(aim.moment(playback))
                            line
                            time(Double(playback.playing?.duration ?? 0))
                        }
                    }
                    ZStack {
                        HStack {
                            QualityMenu(playback: playback) {
                                Text($0).font(.button).frame(minWidth: 44, minHeight: 44)
                            }
                            Spacer()
                            TracksMenu(playback: playback) { _ in
                                Image(systemName: "captions.bubble").font(.title3).frame(width: 44, height: 44)
                            }
                        }
                        .buttonStyle(.plain)
                        moves(large: false)
                    }
                    offer.padding(.top, 6)
                }
            }
            .padding(.horizontal, Space.edge)
            .padding(.vertical, 8)
            .frame(maxWidth: Self.widest)
        }

        private func time(_ seconds: Double) -> some View {
            Text(Words.position(seconds)).font(.name).monospacedDigit().accessibilityHidden(true)
        }

        private var line: some View { TimeLine(playback: playback, programmes: around.programmes, aim: aim) }

        // MARK: - On its side

        private var overlay: some View {
            ZStack {
                Color.black.opacity(0.5).allowsHitTesting(false)
                if !playback.waiting { moves(large: true) }
                VStack(spacing: 0) {
                    HStack(spacing: 6) {
                        round(full.isPossible ? "arrow.down.right.and.arrow.up.left" : "chevron.down", t(.back)) {
                            if full.isPossible { full.change(false) } else { leave() }
                        }
                        names(.heading) {
                            // The pages of a phone are only made to be held upright.
                            if full.isPossible {
                                leads = true
                                full.change(false)
                            } else {
                                navigator.open(playback.wanted.title)
                            }
                        }
                        if playback.channel, playback.wanted.title.guide != nil {
                            round("calendar", t(.guide)) { guide = true }
                        }
                        SwiftUI.Group {
                            QualityMenu(playback: playback) {
                                Text($0).font(.button).frame(minWidth: 44, minHeight: 44)
                            }
                            TracksMenu(playback: playback) { _ in
                                Image(systemName: "captions.bubble").font(.title3).frame(width: 44, height: 44)
                            }
                        }
                        .buttonStyle(.plain)
                        extras
                    }
                    Spacer()
                    if !playback.channel { offer }
                    moment
                    line
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .safeAreaPadding(.horizontal)
                .safeAreaPadding(.bottom)
            }
        }

        /// The time, and beside it the way to live, or to another channel.
        private var moment: some View {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let time = aim.moment(playback)
                HStack(spacing: 10) {
                    if playback.channel {
                        // What does not come does not get late.
                        let live = playback.trouble == nil ? playback.isLive(time) : playback.live
                        Text(t.moment(time)).font(.name).monospacedDigit()
                        Text(playback.missed ? t(.noReplay) : live ? t(.isLive) : late(playback.now - time))
                            .font(.small).monospacedDigit().foregroundStyle(Tint.quiet)
                        Spacer()
                        if live {
                            round("chevron.down", t(.previousChannel)) { theatre.zap(-1) }.background(
                                Tint.fill, in: .circle)
                            round("chevron.up", t(.nextChannel)) { theatre.zap(1) }.background(Tint.fill, in: .circle)
                        } else {
                            Button(action: playback.toLive) { Act(t(.toLive), "forward.end") }.buttonStyle(.glass)
                        }
                    } else {
                        Text(Words.position(time)).font(.name).monospacedDigit()
                        Spacer()
                        if let length = playback.playing?.duration {
                            Text(Words.position(Double(length))).font(.name).monospacedDigit()
                        }
                    }
                }
                .lineLimit(1)
                .frame(minHeight: 44)
            }
        }

        /// The next episode, near the end.
        @ViewBuilder private var offer: some View {
            if !playback.channel, let length = playback.playing?.duration, playback.begun,
                Double(length) - playback.time < nearEnd, let following = around.following
            {
                Button(action: following) { Act(t(.nextEpisode), "forward.end.fill", main: true) }.main()
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }

        /// Back, on, and to what is around, unless there is a list of it.
        private func moves(large: Bool) -> some View {
            HStack(spacing: large ? 26 : 14) {
                let beside = large && (playback.channel || around.following != nil)
                if beside {
                    let again = around.restart ?? (playback.channel ? nil : { playback.seek(to: 0) })
                    round("backward.end.fill", t(.fromStart)) { again?() }.disabled(again == nil)
                }
                round("10.arrow.trianglehead.counterclockwise", t(.backTen), size: .title) { playback.jump(-10) }
                Button(action: playback.toggle) {
                    Image(systemName: playback.paused ? "play.fill" : "pause.fill").font(.title)
                        .contentTransition(.symbolEffect(.replace))
                        .foregroundStyle(large ? .white : Tint.ink)
                        .frame(width: 66, height: 66)
                        .background(large ? .clear : .white, in: .circle)
                        .contentShape(.circle)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(playback.paused ? t(.play) : t(.pause))
                round("10.arrow.trianglehead.clockwise", t(.forwardTen), size: .title) { playback.jump(10) }
                    .disabled(playback.isLive(playback.time))
                if beside {
                    round("forward.end.fill", playback.channel ? t(.nextProgramme) : t(.nextEpisode)) {
                        around.following?()
                    }
                    .disabled(around.following == nil)
                }
            }
        }

        private func round(
            _ icon: String, _ name: String, size: Font = .title3, _ press: @escaping () -> Void
        ) -> some View {
            Button(action: press) {
                Image(systemName: icon).font(size).frame(minWidth: 44, minHeight: 44).contentShape(.circle)
            }
            .buttonStyle(RoundStyle())
            .accessibilityLabel(name)
        }
    }

    private struct RoundStyle: ButtonStyle {
        @Environment(\.isEnabled) private var enabled

        func makeBody(configuration: Configuration) -> some View {
            configuration.label.opacity(!enabled ? 0.35 : configuration.isPressed ? 0.6 : 1)
                .scaleEffect(configuration.isPressed ? 0.9 : 1)
                .animation(.snappy(duration: 0.15), value: configuration.isPressed)
        }
    }

    /// Says for a moment which way the picture went.
    private struct LeapMark: View {
        let way: Double
        @State private var gone = false

        var body: some View {
            Image(
                systemName: way < 0
                    ? "10.arrow.trianglehead.counterclockwise" : "10.arrow.trianglehead.clockwise"
            )
            .font(.largeTitle)
            .padding(24)
            .background(.black.opacity(0.4), in: .circle)
            .frame(maxWidth: .infinity, alignment: way < 0 ? .leading : .trailing)
            .padding(.horizontal, 40)
            .opacity(gone ? 0 : 1)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .onAppear { withAnimation(.easeOut(duration: 0.3).delay(0.35)) { gone = true } }
        }
    }

    /// The other screens and speakers at home. Only the system can show them.
    private struct RoutePicker: UIViewRepresentable {
        func makeUIView(context: Context) -> AVRoutePickerView {
            let view = AVRoutePickerView()
            view.prioritizesVideoDevices = true
            view.tintColor = .white
            view.activeTintColor = UIColor(Tint.lamp)
            return view
        }

        func updateUIView(_ view: AVRoutePickerView, context: Context) {}
    }

    /// The picture on the whole of a phone, which is then held sideways. An iPad stays as it is held.
    @Observable
    private final class FullScreen {
        let isPossible = UIDevice.current.userInterfaceIdiom == .phone
        /// How the phone was asked to show the picture, until it is also held that way.
        @ObservationIgnored private var asked: UIInterfaceOrientationMask?
        @ObservationIgnored private var turns: Task<Void, Never>?

        func start() {
            Turning.allow(.allButUpsideDown)
            turns = Task { [weak self] in
                for await _ in NotificationCenter.default.notifications(
                    named: UIDevice.orientationDidChangeNotification
                ).map({ _ in }) { self?.turned() }
            }
        }

        func stop() {
            turns?.cancel()
            asked = nil
            Turning.allow(.portrait)
        }

        func change(_ on: Bool) {
            let wanted: UIInterfaceOrientationMask = on ? .landscape : .portrait
            asked = wanted
            Turning.allow(wanted)
        }

        private func turned() {
            let held = UIDevice.current.orientation
            guard let asked, asked == .landscape ? held.isLandscape : held == .portrait else { return }
            self.asked = nil
            Turning.allow(.allButUpsideDown)
        }
    }
#endif
