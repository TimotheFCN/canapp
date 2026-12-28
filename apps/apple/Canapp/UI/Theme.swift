import SwiftUI

/// The living room at night, as in the web app: surfaces are quiet, the pictures are what shines. The colour of the lamp
/// means "act here" and where one is in time. What is chosen is white.
nonisolated enum Tint {
    static let wall = Color(hex: 0x090B11)
    static let text = Color(hex: 0xF9FAFC)
    static let quiet = Color(hex: 0xC1C4CD)
    static let ink = Color(hex: 0x13151F)
    static let lamp = Color(hex: 0xFFD030)
    static let onLamp = Color(hex: 0x311D00)
    /// Of all that can be pressed. Under a remote, it is white for what has the focus, as in the rest of a television.
    static let act: Color? = ThisDevice.isTV ? nil : lamp
    static let alert = Color(hex: 0xFF8E8B)
    /// Behind the logo of a channel, which is made for a dark or a light one.
    static let panel = Color(hex: 0x20222B)
    /// Of the light in the room, while nobody is there.
    static let door = Color(hex: 0xE49E22)

    /// Light on a surface: what is under it stays visible.
    static let fill = Color.white.opacity(0.08)
    static let fillMore = Color.white.opacity(0.14)
    static let fillMost = Color.white.opacity(0.22)

    /// What a person chooses among. It lights their pages.
    static let people = [0xFA695E, 0xFE973B, 0x4BD27C, 0x28CBDA, 0x6398FD, 0xE86EC4].map(Color.init(hex:))

    static func of(_ colour: Int) -> Color { people[((colour % people.count) + people.count) % people.count] }
}

extension Color {
    fileprivate nonisolated init(hex: Int) {
        self.init(
            red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
    }
}

extension Font {
    private static func onest(_ size: CGFloat, tv: CGFloat, _ weight: Weight, _ like: TextStyle) -> Font {
        .custom("Onest", size: ThisDevice.isTV ? tv : size, relativeTo: like).weight(weight)
    }

    static let small = onest(13, tv: 25, .regular, .footnote)
    static let plain = onest(16, tv: 29, .regular, .body)
    static let name = onest(15, tv: 27, .semibold, .subheadline)
    static let button = onest(16, tv: 29, .semibold, .body)
    static let heading = onest(20, tv: 36, .semibold, .title3)
    static let page = onest(28, tv: 54, .bold, .title)
    static let big = onest(34, tv: 72, .bold, .largeTitle)
}

/// How things are placed on this kind of screen.
enum Space {
    private static let tv = ThisDevice.isTV
    private static let phone = UIDevice.current.userInterfaceIdiom == .phone
    /// Free left and right of everything, as much as the system leaves beside its titles. A television adds its own.
    static let edge: CGFloat = tv ? 0 : phone ? 16 : 20
    /// Between the sections of a page.
    static let sections: CGFloat = tv ? 56 : 30
    static let cards: CGFloat = tv ? 40 : phone ? 12 : 16
    static let poster: CGFloat = tv ? 220 : phone ? 116 : 144
    static let still: CGFloat = tv ? 400 : phone ? 232 : 272
    static let round: CGFloat = tv ? 14 : 10
}

extension View {
    /// The one thing to do here.
    func main() -> some View {
        buttonStyle(.glassProminent).tint(Tint.lamp)
    }

    func rounded() -> some View { clipShape(.rect(cornerRadius: Space.round)) }
}

/// The label of a button, readable on the lamp, on glass, and on the white of what has the focus.
struct Act: View {
    let text: String?
    var icon: String?
    var main = false
    /// A menu.
    var opens = false
    var font = Font.button
    @Environment(\.isEnabled) private var enabled
    @Environment(\.isFocused) private var focused

    init(_ text: String?, _ icon: String? = nil, main: Bool = false, opens: Bool = false, font: Font = .button) {
        self.text = text
        self.icon = icon
        self.main = main
        self.opens = opens
        self.font = font
    }

    var body: some View {
        HStack(spacing: ThisDevice.isTV ? 14 : 8) {
            if let icon { Image(systemName: icon).imageScale(.medium) }
            if let text { Text(text).lineLimit(1) }
            if opens { Image(systemName: "chevron.down").imageScale(.small).opacity(0.6) }
        }
        .font(font)
        .foregroundStyle(
            // A television leaves the lamp on in a button that cannot be pressed.
            main && (enabled || ThisDevice.isTV)
                ? AnyShapeStyle(Tint.onLamp.opacity(enabled ? 1 : 0.5))
                : focused && ThisDevice.isTV ? AnyShapeStyle(Tint.ink) : AnyShapeStyle(.primary)
        )
        .padding(.horizontal, ThisDevice.isTV ? 0 : 6)
        .padding(.vertical, ThisDevice.isTV ? 0 : 5)
    }
}

/// A line that can be pressed: a channel, a programme, an episode. Under a remote it turns white, and what it shows
/// turns dark.
struct LineStyle: ButtonStyle {
    var chosen = false

    func makeBody(configuration: Configuration) -> some View {
        Look(configuration: configuration, chosen: chosen)
    }

    private struct Look: View {
        let configuration: Configuration
        let chosen: Bool
        @Environment(\.isFocused) private var focused

        var body: some View {
            configuration.label
                .foregroundStyle(focused ? Tint.ink : Tint.text)
                .environment(\.focusedLine, focused)
                .background(
                    focused ? .white : configuration.isPressed ? Tint.fillMore : chosen ? Tint.fill : .clear,
                    in: .rect(cornerRadius: ThisDevice.isTV ? 20 : 14)
                )
                .contentShape(.rect)
                .animation(.easeOut(duration: 0.12), value: focused)
        }
    }
}

extension EnvironmentValues {
    @Entry var focusedLine = false
}

/// Less important than what is beside it, on the wall as on a line with the focus.
private struct Quiet: ViewModifier {
    @Environment(\.focusedLine) private var focused

    func body(content: Content) -> some View {
        content.foregroundStyle(focused ? Tint.ink.opacity(0.7) : Tint.quiet)
    }
}

extension View {
    func quiet() -> some View { modifier(Quiet()) }
}

/// One of a few things to choose among, all in sight.
struct ChipStyle: ButtonStyle {
    let chosen: Bool

    func makeBody(configuration: Configuration) -> some View { Look(configuration: configuration, chosen: chosen) }

    private struct Look: View {
        let configuration: Configuration
        let chosen: Bool
        @Environment(\.isFocused) private var focused

        var body: some View {
            let tv = ThisDevice.isTV
            configuration.label
                .font(.button)
                .lineLimit(1)
                .foregroundStyle(focused || (chosen && !tv) ? Tint.ink : Tint.text)
                .environment(\.focusedLine, focused)
                .padding(.horizontal, tv ? 30 : 15)
                .frame(minHeight: tv ? 66 : 38)
                .background(
                    focused ? .white : chosen ? (tv ? Tint.fillMost : Tint.text) : tv ? .clear : Tint.fillMore,
                    in: .capsule
                )
                .opacity(configuration.isPressed ? 0.7 : 1)
                .scaleEffect(focused ? 1.05 : 1)
                .animation(.easeOut(duration: 0.15), value: focused)
        }
    }
}

/// Choices in a line, the chosen one in sight.
struct Chips<ID: Hashable>: View {
    let choices: [Choice<ID>]
    let chosen: ID?
    let choose: (ID) -> Void

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView(.horizontal) {
                HStack(spacing: ThisDevice.isTV ? 12 : 8) {
                    ForEach(choices) { one in
                        Button(one.text) { choose(one.id) }
                            .buttonStyle(ChipStyle(chosen: one.id == chosen))
                            .accessibilityAddTraits(one.id == chosen ? .isSelected : [])
                            .id(one.id)
                    }
                }
            }
            .contentMargins(.horizontal, Space.edge, for: .scrollContent)
            .scrollIndicators(.hidden)
            .scrollClipDisabled(ThisDevice.isTV)
            .onAppear { scroll.scrollTo(chosen, anchor: .center) }
            .onChange(of: chosen) { withAnimation { scroll.scrollTo(chosen, anchor: .center) } }
        }
        #if os(tvOS)
            .focusSection()
        #endif
    }
}
