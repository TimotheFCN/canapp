import SwiftUI

/// One channel, and its programmes.
struct ChannelPage: View {
    let channel: Title
    @Environment(Navigator.self) private var navigator
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @State private var asked: Programme?

    var body: some View {
        let profile = session.profile.id
        let favourite = cache[.title(profile, channel.id)].value?.favourite == true
        let days = cache[.schedule(profile, channel.id)].value?.replayDays ?? 0
        let keep = { session.favourite(channel.id, !favourite) }
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 36 : 14) {
            HStack(spacing: ThisDevice.isTV ? 36 : 14) {
                ChannelLogo(channel: channel, small: true)
                    .frame(width: ThisDevice.isTV ? 190 : 88, height: ThisDevice.isTV ? 114 : 54)
                Text(channel.name).font(ThisDevice.isTV ? .page : .heading).lineLimit(2)
                Spacer()
                Button {
                    navigator.open(channel)
                } label: {
                    Act(t(.watchLive), "play.fill", main: true)
                }.main()
                if ThisDevice.isTV {
                    Button(action: keep) { Act(t(.favourites), favourite ? "star.fill" : "star") }.buttonStyle(.glass)
                }
            }
            .padding(.horizontal, Space.edge)
            #if os(tvOS)
                .focusSection()
            #endif
            Programmes(channel: channel.id) { programme in
                if programme.when(Clock.present) == .over, programme.kept(days: days, Clock.present) {
                    navigator.watch(Watching(title: channel, at: programme.start + 1))
                } else {
                    asked = programme
                }
            }
        }
        .room(session.server.logo(channel, for: profile), or: session.profile.colour)
        #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                Button(
                    favourite ? t(.removeFavourite) : t(.addFavourite), systemImage: favourite ? "star.fill" : "star",
                    action: keep)
            }
        #endif
        .looks(at: .title(profile, channel.id))
        .sheet(item: $asked) { ProgrammeSheet(channel: channel, programme: $0, replayDays: days) }
    }
}

/// What a channel showed and will show, by day. It opens at a moment, or on what is on now.
struct Programmes<Other: View>: View {
    let channel: String
    var at: Double?
    /// From the start of what is on, by a button of its own.
    var again: ((Programme) -> Void)?
    /// What can be there instead of the programmes, and its name.
    var other: String?
    var showsOther: Binding<Bool> = .constant(false)
    let open: (Programme) -> Void
    @ViewBuilder let instead: Other
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @State private var chosen: Date?
    @FocusState private var spot: String?

    var body: some View {
        let asked = cache[.schedule(session.profile.id, channel)]
        SwiftUI.Group {
            if asked.failed {
                Failed { cache.changed(.schedule) }
            } else if let schedule = asked.value {
                if schedule.programmes.isEmpty {
                    if other == nil { Message(t(.noGuide), icon: "calendar") } else { instead }
                } else {
                    TimelineView(.periodic(from: .now, by: 30)) { _ in days(schedule, now: Clock.present) }
                }
            } else {
                Color.clear
            }
        }
        .looks(at: .schedule(session.profile.id, channel))
    }

    private func day(of seconds: Int) -> Date {
        Calendar.current.startOfDay(for: Date(timeIntervalSince1970: Double(seconds)))
    }

    private func days(_ schedule: Schedule, now: Double) -> some View {
        let days = Dictionary(grouping: schedule.programmes) { day(of: $0.start) }
        let all = days.keys.sorted()
        let opened = at ?? now
        // After midnight, it can still be a programme of the evening before. When two overlap, the player names the
        // last one.
        let current = schedule.programmes.last { opened >= Double($0.start) && opened < Double($0.stop) }
        let here = day(of: current?.start ?? Int(opened))
        let day = [chosen, here].compactMap(\.self).first(where: all.contains) ?? all[0]
        let which = all.map { Choice<Date?>(id: $0, text: t.day($0)) }
        let first = other.map { [Choice<Date?>(id: nil, text: $0)] } ?? []
        return VStack(spacing: ThisDevice.isTV ? 24 : 8) {
            Chips(choices: first + which, chosen: showsOther.wrappedValue ? .some(nil) : day) {
                showsOther.wrappedValue = $0 == nil
                if let day = $0 { chosen = day }
            }
            if showsOther.wrappedValue {
                instead
            } else {
                list(days[day]!, current: current, now: now, replayDays: schedule.replayDays).id(day)
            }
        }
    }

    private func list(_ shown: [Programme], current: Programme?, now: Double, replayDays: Int) -> some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: ThisDevice.isTV ? 6 : 2) {
                    ForEach(shown) { programme in
                        ProgrammeButton(
                            programme: programme, current: programme == current, when: programme.when(now),
                            kept: programme.kept(days: replayDays, now), again: again
                        ) { open(programme) }
                        .focused($spot, equals: programme.id)
                        .id(programme.id)
                    }
                }
                .padding(.horizontal, ThisDevice.isTV ? 0 : Space.edge - 14)
                .padding(.vertical, 8)
            }
            .scrollIndicators(.hidden)
            .onAppear {
                // With one before it, to see that there are.
                if let i = shown.firstIndex(where: { $0 == current }) {
                    scroll.scrollTo(shown[max(i - 1, 0)].id, anchor: .top)
                    // Over the picture, one starts from what is on it. Elsewhere, the keys are still on the channels.
                    if at != nil, chosen == nil { spot = current?.id }
                }
            }
            #if os(tvOS)
                .focusSection()
                .defaultFocus($spot, current?.id, priority: .userInitiated)
            #endif
        }
    }
}

extension Programmes where Other == EmptyView {
    init(channel: String, at: Double? = nil, open: @escaping (Programme) -> Void) {
        self.init(channel: channel, at: at, open: open) {}
    }
}

private struct ProgrammeButton: View {
    let programme: Programme
    let current: Bool
    let when: Programme.When
    let kept: Bool
    let again: ((Programme) -> Void)?
    let open: () -> Void
    @Environment(\.words) private var t

    var body: some View {
        let able = when == .on || kept
        Button(action: open) {
            HStack(alignment: .top, spacing: ThisDevice.isTV ? 28 : 14) {
                Text(t.time(programme.start)).font(.name).monospacedDigit().opacity(able ? 1 : 0.6)
                VStack(alignment: .leading, spacing: 4) {
                    Text(programme.title).font(.name).lineLimit(1).opacity(able ? 1 : 0.6)
                    if let more = programme.subtitle ?? programme.description {
                        Text(more).font(.small).quiet().lineLimit(again != nil && current ? 3 : 1)
                    }
                    if when == .on, let again, kept {
                        Button {
                            again(programme)
                        } label: {
                            Act(t(.fromStart), "arrow.counterclockwise")
                        }
                        .buttonStyle(.glass).padding(.top, 6)
                    } else if when == .on {
                        OnAir(programme: programme).padding(.top, 6)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if when == .over, kept { Image(systemName: "play.fill").imageScale(.small).quiet() }
            }
            .multilineTextAlignment(.leading)
            .padding(.horizontal, ThisDevice.isTV ? 24 : 14)
            .padding(.vertical, ThisDevice.isTV ? 18 : 11)
        }
        .buttonStyle(LineStyle(chosen: current))
    }
}

/// One programme, and what can be done with it now.
struct ProgrammeSheet: View {
    let channel: Title
    let programme: Programme
    let replayDays: Int
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let now = Clock.present
        let when = programme.when(now)
        let kept = programme.kept(days: replayDays, now)
        let day = t.day(Date(timeIntervalSince1970: Double(programme.start))).lowercased(with: t.locale)
        let hours = "\(t.time(programme.start)) – \(t.time(programme.stop))"
        Panel(title: programme.title) {
            VStack(alignment: .leading, spacing: ThisDevice.isTV ? 24 : 14) {
                Text("\(channel.name), \(day), \(hours)").font(.small).quiet()
                if when == .on { OnAir(programme: programme) }
                if let subtitle = programme.subtitle { Text(subtitle).font(.name) }
                if let text = programme.description { Text(text).font(.plain).quiet().lineLimit(12) }
                VStack(spacing: ThisDevice.isTV ? 24 : 10) {
                    if when == .on {
                        Button {
                            watch(nil)
                        } label: {
                            wide(Act(t(.watchLive), "play.fill", main: true))
                        }.main()
                        if kept {
                            Button {
                                watch(programme.start + 1)
                            } label: {
                                wide(Act(t(.fromStart), "arrow.counterclockwise"))
                            }
                            .buttonStyle(.glass)
                        }
                    } else if kept {
                        Button {
                            watch(programme.start + 1)
                        } label: {
                            wide(Act(t(.watch), "play.fill", main: true))
                        }
                        .main()
                    } else if ThisDevice.isTV {
                        Button {
                            dismiss()
                        } label: {
                            wide(Act(t(.close)))
                        }.buttonStyle(.glass)
                    }
                }
                .padding(.top, 6)
            }
            .padding(.horizontal, 24)
        }
    }

    private func wide(_ act: Act) -> some View { act.frame(maxWidth: .infinity) }

    private func watch(_ at: Int?) {
        dismiss()
        navigator.watch(Watching(title: channel, at: at))
    }
}
