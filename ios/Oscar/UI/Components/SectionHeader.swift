import SwiftUI

/// Uppercase footnote heading inside a card — `components/ui/SectionHeader.tsx`.
struct SectionHeader: View {
    let title: String

    var body: some View {
        Text(title.uppercased())
            .font(.footnote)
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Title plus optional description above a settings page — `SettingsPageIntro.tsx`.
struct PageIntro: View {
    let title: String
    var description: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.title2.weight(.bold))
            if let description {
                Text(description).font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
