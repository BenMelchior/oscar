import SwiftUI

/// Survey screen reached from the dashboard widget, a push or `oscar://activities/{id}`.
struct ActivitySurveyView: View {
    let activityId: String
    let user: User

    @State private var model: ActivitySurveyModel

    init(activityId: String, user: User, client: APIClient) {
        self.activityId = activityId
        self.user = user
        _model = State(initialValue: ActivitySurveyModel(activityId: activityId, client: client))
    }

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
        }
        .screenBackground()
        .navigationTitle("Umfrage")
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await model.load() }
        .task { await model.loadIfNeeded() }
    }

    @ViewBuilder
    private var content: some View {
        switch model.detail {
        case .idle, .loading:
            LoadingView()
        case let .failed(message):
            ErrorView(message: message) { Task { await model.load() } }
        case let .loaded(detail):
            VStack(spacing: 12) {
                infoCard(detail)
                answerCard(detail)
            }
        }
    }

    private func infoCard(_ detail: ActivityDetail) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(detail.label)
                .font(.title3.weight(.semibold))
            Text(detail.groupName)
                .font(.subheadline)
                .foregroundStyle(.secondary)
            Text("\(Formatters.weekdayDateTime(detail.startAt)) – \(Formatters.time(detail.endAt))")
                .font(.subheadline)
            if let description = detail.description?.trimmingCharacters(in: .whitespacesAndNewlines),
               !description.isEmpty {
                Text(description)
                    .font(.body)
                    .padding(.top, 4)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }

    private func answerCard(_ detail: ActivityDetail) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeader(title: "Meine Antwort")
            HStack(spacing: 8) {
                Text(detail.myState?.label ?? "Keine Antwort")
                    .font(.body.weight(.semibold))
                    .foregroundStyle(Self.stateColor(detail.myState))
                Spacer()
            }
            if !detail.isMember {
                Text("Du bist kein Mitglied dieser Gruppe.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            } else if detail.isSurveyOpen {
                if let closesAt = detail.surveyClosesAt {
                    Text("Antwort möglich bis \(Formatters.weekdayDateTime(closesAt))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                HStack(spacing: 12) {
                    answerButton("Anmelden", answer: .present, selected: detail.myState == .present)
                    answerButton("Abmelden", answer: .excused, selected: detail.myState == .excused)
                }
            } else {
                Text(Self.closedMessage(detail))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            if let error = model.errorMessage {
                InlineError(message: error)
            }
        }
        .card()
    }

    private func answerButton(_ title: String, answer: SurveyAnswer, selected: Bool) -> some View {
        Button {
            Task { await model.respond(answer) }
        } label: {
            HStack {
                if model.isPending {
                    ProgressView()
                } else {
                    Image(systemName: answer == .present ? "checkmark" : "xmark")
                }
                Text(title)
            }
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .tint(selected ? Self.answerColor(answer) : .gray)
        .disabled(model.isPending)
    }

    static func closedMessage(_ detail: ActivityDetail) -> String {
        if detail.closedAt != nil {
            return "Aktivität abgeschlossen"
        }
        return detail.surveyState == .notStarted ? "Die Umfrage wurde noch nicht gestartet." : "Umfrage beendet"
    }

    static func stateColor(_ state: ParticipantState?) -> Color {
        switch state {
        case .present: .green
        case .excused: .orange
        case .absent: .red
        case nil: .secondary
        }
    }

    static func answerColor(_ answer: SurveyAnswer) -> Color {
        switch answer {
        case .present: .green
        case .excused: .orange
        }
    }
}
