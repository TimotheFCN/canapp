import SwiftUI

/// Why a password was not accepted, in words.
func refusal(_ error: any Error, wrong: String, _ t: Words) -> String {
    switch error as? Refused {
    case .some(let no) where no.status == 403: wrong
    case .some(let no) where no.status == 422: t(.tooShort)
    case .some(let no) where no.status == 429: t(.waitFor(no.retryAfter ?? 5))
    default: "\(t(.wrong)). \(t(.wrongHint))"
    }
}

/// What comes before the pages: the question, and its answer. Side by side on a television.
struct EntryLayout<Content: View>: View {
    let title: String
    var hint: String?
    @ViewBuilder let content: Content

    var body: some View {
        SwiftUI.Group {
            #if os(tvOS)
                HStack(spacing: 140) {
                    question.frame(maxWidth: .infinity, alignment: .leading)
                    VStack(alignment: .leading, spacing: 30) { content }.frame(width: 760)
                }
            #else
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        question.padding(.bottom, 16)
                        content
                    }
                    .frame(maxWidth: 440, alignment: .leading)
                    .padding(24)
                    .padding(.top, 40)
                    .frame(maxWidth: .infinity)
                }
                .scrollBounceBehavior(.basedOnSize)
            #endif
        }
        .room(.lamp(Tint.door))
    }

    private var question: some View {
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 24 : 12) {
            Image(.sofa).resizable().scaledToFit().frame(height: ThisDevice.isTV ? 68 : 36)
                .foregroundStyle(Tint.lamp).padding(.bottom, 8).accessibilityHidden(true)
            Text(title).font(.page).accessibilityAddTraits(.isHeader)
            if let hint { Text(hint).foregroundStyle(Tint.quiet) }
        }
    }
}

struct Problem: View {
    let text: String?

    var body: some View {
        if let text { Text(text).font(.name).foregroundStyle(Tint.alert) }
    }
}

extension View {
    /// Of something typed.
    func field() -> some View {
        #if os(tvOS)
            self
        #else
            self
                .font(.plain)
                .padding(.horizontal, 16)
                .frame(minHeight: 50)
                .background(Tint.fillMore, in: .rect(cornerRadius: 14))
        #endif
    }
}

/// Waits for an answer, and says what was wrong with it.
@Observable
final class Asker {
    private(set) var asking = false
    private(set) var problem: String?

    /// `typed`: a secret, to type again when it is refused.
    func ask(
        _ why: @escaping (any Error) -> String, typed: Binding<String>? = nil, _ ask: @escaping () async throws -> Void
    ) {
        guard !asking else { return }
        asking = true
        problem = nil
        Task {
            do { try await ask() } catch {
                problem = why(error)
                if (error as? Refused).map({ [403, 404].contains($0.status) }) == true { typed?.wrappedValue = "" }
            }
            asking = false
        }
    }
}

/// Which server this device watches.
struct FindServer: View {
    @Environment(Canapp.self) private var canapp
    @Environment(\.words) private var t
    @State private var address = ""
    @State private var asker = Asker()
    @FocusState private var typing: Bool

    private struct NoServer: Error {}

    var body: some View {
        EntryLayout(title: t(.welcome)) {
            TextField(t(.address), text: $address, prompt: Text(ThisDevice.isTV ? t(.address) : t(.addressExample)))
                .keyboardType(.URL)
                .textContentType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.continue)
                .focused($typing)
                .onSubmit(go)
                .field()
            if ThisDevice.isTV { Text(t(.addressExample)).font(.small).foregroundStyle(Tint.quiet) }
            Problem(text: asker.problem)
            Button(action: go) { Act(t(.continueSetup), main: true) }.main().disabled(asker.asking || address.isEmpty)
        }
        .onAppear { typing = !ThisDevice.isTV }
    }

    private func go() {
        guard !address.isEmpty else { return }
        asker.ask({ _ in t(.noServer) }) { if await !canapp.connect(address) { throw NoServer() } }
    }
}

/// `new`: nobody has an account on this server yet.
struct SignInPage: View {
    let new: Bool
    @State private var password = !ThisDevice.isTV

    var body: some View {
        if new || password { Enter(new: new) { password = false } } else { ByCode { password = true } }
    }
}

private struct Enter: View {
    let new: Bool
    let useCode: () -> Void
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @Environment(\.words) private var t
    @State private var name = ""
    @State private var password = ""
    @State private var asker = Asker()
    @FocusState private var typing: Typed?

    private enum Typed { case name, password }

    var body: some View {
        EntryLayout(title: new ? t(.welcome) : t(.signIn), hint: new ? t(.setupHint) : nil) {
            TextField(t(.username), text: $name)
                .textContentType(.username)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.next)
                .focused($typing, equals: .name)
                .onSubmit { typing = .password }
                .field()
            SecureField(t(.password), text: $password, prompt: Text(new ? t(.passwordHint) : t(.password)))
                .textContentType(new ? .newPassword : .password)
                .submitLabel(.go)
                .focused($typing, equals: .password)
                .onSubmit(enter)
                .field()
            Problem(text: asker.problem)
            Button(action: enter) { Act(new ? t(.createMine) : t(.signIn), main: true) }.main()
                .disabled(asker.asking || name.isEmpty || password.isEmpty)
            Flow(spacing: ThisDevice.isTV ? 24 : 10) {
                if !new { Button(action: useCode) { Act(t(.withCode)) } }
                Button(action: canapp.disconnect) { Act(t(.changeServer)) }
            }
            .buttonStyle(.glass)
            .padding(.top, 12)
        }
    }

    private func enter() {
        guard let server = canapp.connection?.server, !name.isEmpty, !password.isEmpty else { return }
        asker.ask({ refusal($0, wrong: t(.wrongPassword), t) }, typed: $password) {
            let login = SignIn(name: name.trimmingCharacters(in: .whitespaces), password: password)
            try await server.send(.enter(login))
            cache.changed(.door)
        }
    }
}

/// Shows a code until someone types it on a device that is already in.
private struct ByCode: View {
    let usePassword: () -> Void
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @Environment(\.words) private var t
    @State private var code: String?

    var body: some View {
        EntryLayout(title: t(.signIn)) {
            Text(code.map { "\($0.prefix(3)) \($0.dropFirst(3))" } ?? " ")
                .font(.custom("Onest", size: ThisDevice.isTV ? 110 : 54, relativeTo: .largeTitle).weight(.bold))
                .monospacedDigit()
            VStack(alignment: .leading, spacing: ThisDevice.isTV ? 16 : 8) {
                ForEach(Array([t(.codeStep1), t(.codeStep2), t(.codeStep3)].enumerated()), id: \.offset) { i, step in
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Text("\(i + 1).").monospacedDigit()
                        Text(step)
                    }
                }
            }
            .foregroundStyle(Tint.quiet)
            Flow(spacing: ThisDevice.isTV ? 24 : 10) {
                Button(action: usePassword) { Act(t(.withPassword)) }
                Button(action: canapp.disconnect) { Act(t(.changeServer)) }
            }
            .buttonStyle(.glass)
            .padding(.top, 12)
        }
        .task { await wait() }
    }

    private func wait() async {
        guard let server = canapp.connection?.server else { return }
        var secret: String?
        while !Task.isCancelled {
            do {
                if let secret {
                    if try await server.send(.collectCode(secret: secret)) == 204 { return cache.changed(.door) }
                } else {
                    let asked = try await server.ask(.askCode())
                    (code, secret) = (asked.code, asked.secret)
                }
            } catch let no as Refused where no.status == 404 {
                // Too old: another one.
                secret = nil
                continue
            } catch {
                // The server does not answer: it is asked again.
            }
            try? await Task.sleep(for: .seconds(2))
        }
    }
}
