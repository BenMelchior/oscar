import SwiftUI

/// Full-width error state with a retry button.
struct ErrorView: View {
    let message: String
    var retry: (() -> Void)?

    var body: some View {
        ContentUnavailableView {
            Label("Fehler", systemImage: "exclamationmark.triangle")
        } description: {
            Text(message)
        } actions: {
            if let retry {
                Button("Erneut versuchen", action: retry)
                    .buttonStyle(.bordered)
            }
        }
    }
}

/// Small red text inside a card, like the Expo `errorText` style.
struct InlineError: View {
    let message: String

    var body: some View {
        Text(message)
            .font(.subheadline)
            .foregroundStyle(.red)
            .padding(.vertical, 8)
    }
}

/// Renders the three states of a `Loadable` around a content closure.
struct LoadableView<Value: Sendable & Equatable, Content: View>: View {
    let state: Loadable<Value>
    var retry: (() -> Void)?
    @ViewBuilder let content: (Value) -> Content

    var body: some View {
        switch state {
        case .idle, .loading:
            LoadingView()
        case let .failed(message):
            ErrorView(message: message, retry: retry)
        case let .loaded(value):
            content(value)
        }
    }
}
