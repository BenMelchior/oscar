import SwiftUI

/// "Offene Umfragen" — open attendance surveys of the user's groups with inline answers.
struct OpenSurveysCard: View {
    let state: Loadable<[OpenSurveyItem]>
    let pendingId: String?
    let errorMessage: String?
    let onOpen: (String) -> Void
    let onRespond: (String, SurveyAnswer) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            switch state {
            case .idle, .loading:
                InlineLoading()
            case let .failed(message):
                InlineError(message: message)
            case let .loaded(items):
                if items.isEmpty {
                    Text("Keine offenen Umfragen")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .padding(.vertical, 8)
                } else {
                    VStack(spacing: 0) {
                        ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                            row(item)
                            if index < items.count - 1 {
                                Divider()
                            }
                        }
                    }
                }
            }
            if let errorMessage {
                InlineError(message: errorMessage)
            }
        }
        .dashboardSection(OverviewDashboard.label(.activitySurveys))
    }

    private func row(_ item: OpenSurveyItem) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Button {
                onOpen(item.id)
            } label: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(item.categoryName)
                        .font(.body.weight(.semibold))
                        .foregroundStyle(.primary)
                    detailLine("clock", Formatters.activityTimeRange(item.startAt, item.endAt))
                    detailLine("person.2", item.groupName)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            HStack(spacing: 8) {
                answerButton("Anmelden", systemImage: "checkmark", item: item, answer: .present)
                answerButton("Abmelden", systemImage: "xmark", item: item, answer: .excused)
            }
        }
        .padding(.vertical, 8)
    }

    private func detailLine(_ systemImage: String, _ text: String) -> some View {
        Label {
            Text(text).lineLimit(1)
        } icon: {
            Image(systemName: systemImage)
        }
        .font(.subheadline)
        .foregroundStyle(.secondary)
    }

    /// Green Anmelden / red Abmelden, same tones as the web dashboard: the current answer is filled
    /// with white text, the other outlined in its colour (lighter shade in dark mode, ≥ 4.5:1).
    private func answerButton(
        _ title: String,
        systemImage: String,
        item: OpenSurveyItem,
        answer: SurveyAnswer
    ) -> some View {
        let selected = item.myState == answer.state
        let colors = Self.answerColors(answer)
        return Button {
            onRespond(item.id, answer)
        } label: {
            Label(title, systemImage: systemImage)
                .font(.subheadline.weight(.semibold))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 8)
                .foregroundStyle(selected ? Color.white : colors.outline)
                .background(
                    RoundedRectangle(cornerRadius: 10)
                        .fill(selected ? colors.fill : Color.clear)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10)
                        .strokeBorder(selected ? Color.clear : colors.outline.opacity(0.6), lineWidth: 1)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
        .disabled(pendingId == item.id)
        .opacity(pendingId == item.id ? 0.5 : 1)
    }

    // Tailwind emerald/red shades the web uses for these buttons.
    private static let emerald700 = Color(red: 0x04 / 255, green: 0x78 / 255, blue: 0x57 / 255)
    private static let emerald400 = Color(red: 0x34 / 255, green: 0xD3 / 255, blue: 0x99 / 255)
    private static let red700 = Color(red: 0xB9 / 255, green: 0x1C / 255, blue: 0x1C / 255)
    private static let red400 = Color(red: 0xF8 / 255, green: 0x71 / 255, blue: 0x71 / 255)

    private static func answerColors(_ answer: SurveyAnswer) -> (fill: Color, outline: Color) {
        switch answer {
        case .present: (emerald700, adaptive(light: emerald700, dark: emerald400))
        case .excused: (red700, adaptive(light: red700, dark: red400))
        }
    }

    private static func adaptive(light: Color, dark: Color) -> Color {
        Color(UIColor { $0.userInterfaceStyle == .dark ? UIColor(dark) : UIColor(light) })
    }
}

extension SurveyAnswer {
    var state: ParticipantState {
        switch self {
        case .present: .present
        case .excused: .excused
        }
    }
}
