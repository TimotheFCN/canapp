import SwiftUI

extension Hdr {
    fileprivate var name: String {
        switch self {
        case .hdr10: "HDR10"
        case .hdr10Plus: "HDR10+"
        case .dolbyVision: "Dolby Vision"
        }
    }

    fileprivate var rank: Int { Self.allCases.firstIndex(of: self)! }
}

private let codecs = [
    "h264": "H.264", "hevc": "HEVC", "av1": "AV1", "vp9": "VP9", "mpeg4": "MPEG-4", "mpeg2video": "MPEG-2",
]

private func channels(_ n: Int, _ t: Words) -> String { n > 2 ? "\(n - 1).1" : t(.stereo) }

/// Those that were not found to be something else.
private func sure(of versions: [Version]) -> [Version] {
    let sure = versions.filter { $0.doubt == nil }
    return sure.isEmpty ? versions : sure
}

/// The best picture and sound there is, in the language of the person if possible.
func marks(of versions: [Version], home: String, _ t: Words) -> [String] {
    let known = sure(of: versions).filter { $0.quality != nil }
    let mine = known.filter { $0.market == home || $0.multiAudio }
    let all = mine.isEmpty ? known : mine
    guard let quality = Quality.allCases.last(where: { one in all.contains { $0.quality == one } }) else { return [] }
    let best = all.filter { $0.quality == quality }
    let sound = best.compactMap(\.audioChannels).max() ?? 0
    return [
        t.quality(quality), best.compactMap(\.hdr).max { $0.rank < $1.rank }?.name,
        sound > 0 ? channels(sound, t) : nil,
    ].compactMap(\.self)
}

/// What a person hears in it, in one word.
private func heard(in version: Version, home: String, _ t: Words) -> String {
    if let first = version.languages.first {
        return t.spoken(version.languages.contains(t.language) ? t.language : first)
    }
    if version.multiAudio { return t.tongue(home) }
    if version.subtitled, version.market == home { return t(.original) }
    return version.market.map(t.tongue) ?? t(.otherVersion)
}

/// Two questions that anyone can answer: which language, then which quality. A film often has several files for the same
/// answer: the best one stands for them, and the others are there for when it does not work.
struct VersionSheet: View {
    let title: Title
    let versions: [Version]
    let at: Int?
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: String?
    /// Whose other versions are shown.
    @State private var open: Quality??

    var body: some View {
        let home = session.profile.market
        let alone = Set(versions.map(\.source)).count == 1
        let sure = sure(of: versions)
        let languages = languages(of: sure, home)
        let language = chosen ?? languages.first ?? ""
        let mine = sure.filter { heard(in: $0, home: home, t) == language }
        let qualities = mine.map(\.quality).reduce(into: [Quality?]()) { if !$0.contains($1) { $0.append($1) } }
        Panel(title: t(.languageAndQuality)) {
            if languages.count > 1 {
                Chips(choices: languages.map { Choice(id: $0, text: $0) }, chosen: language) {
                    chosen = $0
                    open = nil
                }
                .padding(.bottom, 8)
            }
            ForEach(qualities, id: \.self) { quality in
                let same = mine.filter { $0.quality == quality }
                let opened = open == .some(quality)
                let name = quality.map(t.quality) ?? (qualities.count > 1 ? t(.otherVersion) : t(.watch))
                ForEach(Array(same.prefix(opened ? same.count : 1).enumerated()), id: \.element.id) { i, version in
                    Line(
                        text: i > 0 ? "\(name), \(t(.nthVersion(i + 1)))" : name,
                        more: detail(version, alone: alone)
                    ) {
                        dismiss()
                        navigator.watch(Watching(title: title, at: at, version: version.id))
                    }
                }
                if same.count > 1, !opened {
                    Line(text: t(.others(same.count - 1)), icon: "chevron.down") { open = .some(quality) }
                }
            }
        }
    }

    private func languages(of versions: [Version], _ home: String) -> [String] {
        let all = versions.map { heard(in: $0, home: home, t) }.reduce(into: [String]()) {
            if !$0.contains($1) { $0.append($1) }
        }
        let first = [t.tongue(home), t(.original)]
        return first.filter(all.contains) + all.filter { !first.contains($0) }
    }

    /// For who asks what is behind a name.
    private func detail(_ v: Version, alone: Bool) -> String {
        [
            v.hdr?.name, v.multiAudio || v.languages.count > 1 ? t(.severalLanguages) : nil,
            v.audioChannels.map { channels($0, t) }, v.videoCodec.map { codecs[$0] ?? $0.uppercased() },
            v.kbps.map(t.rate), alone ? nil : v.source,
        ].compactMap(\.self).joined(separator: ", ")
    }
}

/// What opens over a page.
struct Panel<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: ThisDevice.isTV ? 8 : 2) {
                    #if os(tvOS)
                        Text(title).font(.heading).padding(.horizontal, 24).padding(.bottom, 20)
                    #endif
                    content
                }
                .padding(.bottom, 20)
                .padding(ThisDevice.isTV ? 40 : 0)
                .frame(maxWidth: ThisDevice.isTV ? 900 : .infinity)
            }
            #if os(iOS)
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Close { dismiss() }
                    }
                }
            #endif
        }
        .presentationDetents([.medium, .large])
    }
}

/// Not in the colour of what there is to do.
struct Close: View {
    let press: () -> Void
    @Environment(\.words) private var t

    var body: some View {
        Button(t(.close), systemImage: "xmark", action: press).tint(.white)
    }
}

/// One thing to do or to choose, in what opens.
struct Line: View {
    let text: String
    var more: String?
    var icon: String?
    var chosen = false
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: ThisDevice.isTV ? 24 : 14) {
                if let icon { Image(systemName: icon).frame(width: ThisDevice.isTV ? 40 : 24).quiet() }
                VStack(alignment: .leading, spacing: 3) {
                    Text(text).font(.button)
                    if let more, !more.isEmpty { Text(more).font(.small).quiet() }
                }
                Spacer(minLength: 0)
                if chosen { Image(systemName: "checkmark").fontWeight(.semibold) }
            }
            .multilineTextAlignment(.leading)
            .padding(.horizontal, ThisDevice.isTV ? 24 : 20)
            .padding(.vertical, ThisDevice.isTV ? 18 : 12)
        }
        .buttonStyle(LineStyle())
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}
