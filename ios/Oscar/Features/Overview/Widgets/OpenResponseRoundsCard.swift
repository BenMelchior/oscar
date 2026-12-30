import SwiftUI

/// "Offene Rückmeldungen" — pinned above the widgets, not one of them. Every open round the
/// user is asked in, with the counts and the three answers (the current one highlighted).
/// Hides itself while loading, on a failed load and when nothing is open; a round drops out
/// on its own at `respondUntil`.
struct OpenResponseRoundsCard: View {
    let state: Loadable<[PendingAlarmResponse]>
    let pendingId: String?
    let errorMessage: String?
    let onRespond: (String, AlarmResponseAnswer) -> Void

    var body: some View {
        if let items = state.value, !items.isEmpty {
            // Re-renders exactly when a round ends; there is no server event for it.
            TimelineView(.explicit(items.map(\.respondUntil))) { context in
                let open = Self.open(items, now: context.date)
                if !open.isEmpty {
                    card(open)
                }
            }
        }
    }

    private func card(_ items: [PendingAlarmResponse]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            VStack(spacing: 0) {
                ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                    row(item)
                    if index < items.count - 1 {
                        Divider()
                    }
                }
            }
            if let errorMessage {
                InlineError(message: errorMessage)
            }
        }
        .dashboardSection("Offene Rückmeldungen")
    }

    private func row(_ item: PendingAlarmResponse) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(AlarmResponseOverlayView.keyword(item))
                        .font(.body.weight(.semibold))
                    Text(AlarmResponseOverlayView.subtitle(item))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Text("bis \(Formatters.time(item.respondUntil))")
                    .font(.caption)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
            ResponseCountBoxes(counts: item.counts)
            HStack(spacing: 8) {
                ForEach(AlarmResponseAnswer.selectable, id: \.self) { answer in
                    answerButton(answer, item: item)
                }
            }
        }
        .padding(.vertical, 8)
    }

    private func answerButton(_ answer: AlarmResponseAnswer, item: PendingAlarmResponse) -> some View {
        let selected = item.myAnswer == answer
        return Button {
            onRespond(item.alarmId, answer)
        } label: {
            Text(answer.buttonTitle)
                .font(.subheadline.weight(selected ? .semibold : .regular))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .tint(selected ? answer.color : .gray)
        .disabled(pendingId == item.alarmId)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    nonisolated static func open(_ items: [PendingAlarmResponse], now: Date) -> [PendingAlarmResponse] {
        items.filter { $0.respondUntil > now }
    }
}
