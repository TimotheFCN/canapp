import SwiftUI

/// What happened, and what to do next.
struct Message<Actions: View>: View {
    let title: String
    var hint: String?
    var icon: String?
    @ViewBuilder var actions: Actions

    var body: some View {
        VStack(spacing: ThisDevice.isTV ? 20 : 10) {
            if let icon {
                Image(systemName: icon).font(.big).foregroundStyle(Tint.quiet).padding(.bottom, 4)
            }
            Text(title).font(.heading)
            if let hint { Text(hint).font(.plain).foregroundStyle(Tint.quiet) }
            HStack(spacing: ThisDevice.isTV ? 30 : 12) { actions }.padding(.top, 10)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: ThisDevice.isTV ? 900 : 440)
        .padding(Space.edge)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

extension Message where Actions == EmptyView {
    init(_ title: String, hint: String? = nil, icon: String? = nil) {
        self.init(title: title, hint: hint, icon: icon) {}
    }
}

struct Failed: View {
    var title: String?
    let retry: () -> Void
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        Message(title: title ?? t(.wrong), hint: t(.wrongHint)) {
            Button(action: retry) { Act(t(.retry), main: true) }.main()
            if session.isAway, !session.downloads.ready(session.profile.id).isEmpty {
                Button {
                    navigator.open(.downloads)
                } label: {
                    Act(t(.downloads), "arrow.down.circle")
                }
                .buttonStyle(.glass)
            }
        }
    }
}

/// Where a line of cards is on its way.
struct ShelfWaiting: View {
    var body: some View {
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 26 : 14) {
            Tint.fill.frame(width: Space.poster * 1.6, height: ThisDevice.isTV ? 38 : 22).rounded()
            HStack(spacing: Space.cards) {
                ForEach(0..<8, id: \.self) { _ in
                    Tint.fill.frame(width: Space.poster, height: Space.poster * 1.5).rounded()
                }
            }
        }
        .padding(.horizontal, Space.edge)
        .frame(maxWidth: .infinity, alignment: .leading)
        .clipped()
        .accessibilityHidden(true)
    }
}
