import SwiftUI

/// Plays until someone leaves.
struct PlayerPage: View {
    let theatre: Theatre
    #if os(iOS)
        @State private var pull = Pull()
    #endif

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if let playback = theatre.playback, let around = theatre.around {
                #if os(tvOS)
                    Television(theatre: theatre, playback: playback, around: around)
                #else
                    Touch(theatre: theatre, playback: playback, around: around, pull: pull)
                #endif
            }
        }
        #if os(iOS)
            .pulled(by: pull)
        #endif
        .foregroundStyle(Tint.text)
        .font(.plain)
        .tint(Tint.act)
    }
}

extension View {
    /// Above what lies over this share of the picture.
    func liftSubtitles(of playback: Playback, by share: Double) -> some View {
        onChange(of: share, initial: true) { playback.lift = share }
            .onChange(of: ObjectIdentifier(playback)) { playback.lift = share }
    }
}

/// Until there is a first picture, that of the title. Then only a ring, when nothing comes.
struct Waiting: View {
    let theatre: Theatre
    let playback: Playback
    @Environment(\.words) private var t

    var body: some View {
        let title = theatre.passing?.title ?? playback.wanted.title
        let cover = theatre.passing != nil || !playback.begun
        let tv = ThisDevice.isTV
        ZStack {
            if cover {
                Color.black
                if !playback.channel {
                    let details = theatre.session.cache[.title(theatre.session.profile.id, title.id)].value?.details
                    if let backdrop = details?.backdrop {
                        Picture(backdrop, .large, name: "").opacity(0.4)
                    }
                }
            }
            if cover || playback.waiting {
                VStack(spacing: tv ? 50 : 24) {
                    if cover, playback.channel {
                        ChannelLogo(channel: title).frame(width: tv ? 340 : 160, height: tv ? 204 : 96)
                    }
                    Ring()
                }
            }
        }
        .allowsHitTesting(false)
    }

    private struct Ring: View {
        @Environment(\.words) private var t
        @State private var there = false

        var body: some View {
            ProgressView().controlSize(.large).tint(.white).opacity(there ? 1 : 0)
                .accessibilityLabel(t(.loading))
                .task {
                    // What takes only a moment is not said.
                    try? await Task.sleep(for: .milliseconds(350))
                    there = true
                }
        }
    }
}

/// Why nothing plays, and what can be done. `small`: in a low picture.
struct Sorry: View {
    let playback: Playback
    let trouble: Trouble
    var small = false
    let leave: () -> Void
    @Environment(\.words) private var t

    var body: some View {
        let (title, hint) = words
        let past = playback.channel && !playback.live
        let icon = if case .busy = trouble.why { "play.tv" } else { "exclamationmark.triangle" }
        Message(title: title, hint: hint, icon: small ? nil : icon) {
            if past { Button(action: playback.toLive) { Act(t(.toLive), main: true) }.main() }
            if trouble.why == .notPlayable {
                Button(action: leave) { Act(t(.back), main: true) }.main()
            } else if past {
                Button(action: playback.retry) { Act(t(.retry)) }.buttonStyle(.glass)
            } else {
                Button(action: playback.retry) { Act(t(.retry), main: true) }.main()
            }
        }
        .background(.black.opacity(0.8))
    }

    private var words: (String, String?) {
        switch trouble.why {
        // Nobody of this account: who else is watching stays unsaid.
        case .busy(let watching) where watching.isEmpty: (t(.allBusy), t(.unreachableHint))
        case .busy(let watching): (t(.busy), t(.busyBy(watching.formatted(.list(type: .and).locale(t.locale)))))
        case .unreachable: (t(.unreachable), t(.unreachableHint))
        case .unsupported: (t(.unsupported), t(.unsupportedHint))
        case .notPlayable: (t(.notPlayable), t(.notPlayableHint))
        case .noReplay: (t(.noReplay), nil)
        case .replaced, nil: (t(.wrong), t(.wrongHint))
        }
    }
}

/// The quality, and the way out when a source shows something else than the programme.
struct QualityMenu<Label: View>: View {
    let playback: Playback
    @ViewBuilder let label: (String) -> Label
    @Environment(\.words) private var t

    var body: some View {
        if let playing = playback.playing, playing.qualities.count > 1 || hasOther(playing) {
            let mine = playback.quality.flatMap { playing.qualities.contains($0) ? $0 : nil }
            let name = t.quality(playing.quality)
            Menu {
                Picker(
                    t(.quality),
                    selection: Binding {
                        mine
                    } set: {
                        playback.choose(quality: $0)
                    }
                ) {
                    Text(mine == nil ? "\(t(.automatic)) (\(name))" : t(.automatic)).tag(Quality?.none)
                    ForEach(playing.qualities, id: \.self) { Text(t.quality($0)).tag(Quality?.some($0)) }
                }
                .pickerStyle(.inline)
                if hasOther(playing) {
                    let index = playing.versions.firstIndex(of: playing.version) ?? 0
                    Button(
                        "\(t(.otherVersion)) \(index + 1)/\(playing.versions.count)",
                        systemImage: "arrow.trianglehead.2.clockwise", action: playback.chooseOther)
                }
            } label: {
                label(name)
            }
            .accessibilityLabel(t(.quality))
            .accessibilityValue(name)
        }
    }

    private func hasOther(_ playing: Playing) -> Bool { playback.channel && playing.versions.count > 1 }
}

/// What is heard and what is read.
struct TracksMenu<Label: View>: View {
    let playback: Playback
    @ViewBuilder let label: (String) -> Label
    @Environment(\.words) private var t

    var body: some View {
        if let playing = playback.playing, playing.hasTracks {
            let sounds = playing.audio.count > 1
            let name =
                !sounds ? t(.subtitles) : playing.hasSubtitles ? t(.soundAndSubtitles) : t(.sound)
            Menu {
                // Not pickers: these would hide the titles.
                if sounds {
                    Section(t(.sound)) {
                        ForEach(named(playing.audio, t)) { one in
                            row(one, chosen: one.id == playing.audioPlaying) {
                                if let index = one.id { playback.choose(sound: index) }
                            }
                        }
                    }
                }
                if playing.hasSubtitles {
                    Section(t(.subtitles)) {
                        row(Choice(id: nil, text: t(.off)), chosen: playback.subtitles == nil) {
                            playback.choose(subtitles: nil)
                        }
                        if let quality = playing.subtitlesIn {
                            let more = t(.availableIn(t.quality(quality)))
                            row(Choice(id: nil, text: t.spoken(t.language), more: more), chosen: false) {
                                playback.chooseSubtitles(in: quality)
                            }
                        }
                        ForEach(named(playing.subtitles, t)) { one in
                            row(one, chosen: one.id == playback.subtitles) { playback.choose(subtitles: one.id) }
                        }
                    }
                }
            } label: {
                label(name)
            }
            .accessibilityLabel(name)
        }
    }

    private func row(_ one: Choice<Int?>, chosen: Bool, choose: @escaping () -> Void) -> some View {
        Toggle(
            isOn: Binding {
                chosen
            } set: { _ in
                choose()
            }
        ) {
            Text(one.text)
            if let more = one.more { Text(more) }
        }
    }
}

/// The days of the channel. Pressed, a programme plays.
struct PlayedProgrammes<Other: View>: View {
    let playback: Playback
    let at: Double
    var other: String?
    var showsOther: Binding<Bool> = .constant(false)
    var leave: () -> Void = {}
    @ViewBuilder let instead: Other

    var body: some View {
        Programmes(
            channel: playback.wanted.title.id, at: at, again: touch ? { again($0) } : nil, other: other,
            showsOther: showsOther, open: { open($0) }, instead: { instead })
    }

    /// With a remote, the one that is on starts again. Under a finger, it has a button for that.
    private var touch: Bool { !ThisDevice.isTV }

    private func open(_ programme: Programme) {
        let now = Clock.present
        let when = programme.when(now)
        if when == .coming { return }
        if programme.kept(days: playback.kept, now), !(when == .on && touch) {
            again(programme)
        } else if when == .on {
            playback.toLive()
            leave()
        }
    }

    private func again(_ programme: Programme) {
        playback.seek(to: Double(programme.start) + 1)
        leave()
    }
}

/// Over the picture, for who does not see the days of the channel under it.
struct GuidePanel: View {
    let playback: Playback
    @State private var at: Double
    @Environment(\.dismiss) private var dismiss
    @Environment(\.words) private var t

    init(playback: Playback) {
        self.playback = playback
        _at = State(initialValue: playback.time)
    }

    var body: some View {
        NavigationStack {
            PlayedProgrammes(playback: playback, at: at, leave: { dismiss() }) { EmptyView() }
                #if os(iOS)
                    .navigationTitle(t(.guide))
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Close { dismiss() }
                        }
                    }
                #else
                    .padding(40)
                #endif
        }
    }
}
