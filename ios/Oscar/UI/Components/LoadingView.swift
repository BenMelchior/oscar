import SwiftUI

struct LoadingView: View {
    var text: String?

    var body: some View {
        VStack(spacing: 8) {
            ProgressView()
            if let text {
                Text(text).font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 24)
    }
}

/// Inline loading row for a card body.
struct InlineLoading: View {
    var body: some View {
        ProgressView()
            .frame(maxWidth: .infinity)
            .padding(.top, 12)
    }
}
