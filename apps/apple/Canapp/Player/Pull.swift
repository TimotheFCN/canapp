#if os(iOS)
    import SwiftUI

    /// How far down a finger holds the page of the player. Only what moves reads it: nothing in the page is laid out
    /// again while it does.
    @Observable
    final class Pull {
        fileprivate(set) var by = 0.0
        /// Of the page.
        @ObservationIgnored fileprivate var height = 0.0
        /// Where the finger was when it was understood. The page starts from there, without a jump.
        @ObservationIgnored private var from: Double?
        @ObservationIgnored private var leaving = false

        /// Let go of further down than this share of the page, it leaves.
        private static let enough = 0.3

        func follow(_ drag: DragGesture.Value) {
            guard !leaving else { return }
            let (x, y) = (drag.translation.width, drag.translation.height)
            if from == nil {
                // Not down: this finger wants something else.
                from = y > abs(x) ? y : .infinity
            }
            by = max(y - (from ?? y), 0)
        }

        func end(_ drag: DragGesture.Value, leave: @escaping () -> Void) {
            guard !leaving, by > 0 else { return back() }
            let speed = drag.velocity.height
            // Where it would come to rest.
            guard by + speed * 0.2 > height * Self.enough, speed > -100 else { return back(at: speed) }
            leaving = true
            let left = max(height - by, 1)
            withAnimation(.interpolatingSpring(duration: 0.32, bounce: 0, initialVelocity: max(speed, 0) / left)) {
                by = height
            } completion: {
                // It is out of sight already.
                var still = Transaction()
                still.disablesAnimations = true
                withTransaction(still, leave)
            }
        }

        func back(at speed: Double = 0) {
            from = nil
            guard !leaving, by > 0 else { return }
            withAnimation(.interpolatingSpring(duration: 0.3, bounce: 0, initialVelocity: -speed / by)) { by = 0 }
        }
    }

    /// The page, where the finger holds it, over the one it was opened from.
    private struct Pulled: ViewModifier {
        let pull: Pull

        func body(content: Content) -> some View {
            GeometryReader { place in
                let edges = place.safeAreaInsets
                // The page keeps the edges it has at rest. Its own would change with every step away from those of the
                // screen, and all of it would be laid out again each time.
                content
                    .safeAreaPadding(edges)
                    .modifier(Moved(pull: pull))
                    .frame(
                        width: place.size.width + edges.leading + edges.trailing,
                        height: place.size.height + edges.top + edges.bottom
                    )
                    .ignoresSafeArea()
                    .onChange(of: place.size.height + edges.top + edges.bottom, initial: true) { pull.height = $1 }
            }
            .presentationBackground(.clear)
            // What can be seen under it is not there for who listens to the page. Without a container, each of its
            // buttons would be modal, and hide the others.
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
        }
    }

    private struct Moved: ViewModifier {
        let pull: Pull

        func body(content: Content) -> some View {
            content
                .clipShape(.rect(cornerRadius: pull.by > 0 ? 44 : 0, style: .continuous))
                .offset(y: pull.by)
                .background(.black.opacity(0.5 * (1 - pull.by / max(pull.height, 1))))
        }
    }

    extension View {
        func pulled(by pull: Pull) -> some View { modifier(Pulled(pull: pull)) }
    }
#endif
