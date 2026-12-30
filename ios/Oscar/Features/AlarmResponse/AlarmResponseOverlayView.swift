import SwiftUI

/// Full-screen "Rückmeldung" prompt over every tab: the alarm, a live countdown and three big
/// buttons. There is no close button and no swipe to dismiss — only an answer or the end of the
/// window closes it. `AlarmResponseOverlay.tsx`.
struct AlarmResponseOverlayView: View {
    let item: PendingAlarmResponse
    let isPending: Bool
    let errorMessage: String?
    let onRespond: (AlarmResponseAnswer) -> Void

    var body: some View {
        VStack(spacing: 24) {
            header
            Spacer(minLength: 0)
            VStack(spacing: 12) {
                ForEach(AlarmResponseAnswer.selectable, id: \.self) { answer in
                    answerButton(answer)
                }
            }
            if let errorMessage {
                InlineError(message: errorMessage)
                    .multilineTextAlignment(.center)
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.brandBackground.ignoresSafeArea())
        .interactiveDismissDisabled()
    }

    private var header: some View {
        VStack(spacing: 8) {
            Text("Rückmeldung angefragt")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            Text(Self.keyword(item))
                .font(.system(size: 28, weight: .bold))
                .multilineTextAlignment(.center)
            Text(Self.subtitle(item))
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
            if let alarmDatetime = item.alarmDatetime {
                Text("Alarmiert \(Formatters.dateTime(alarmDatetime))")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            TimelineView(.periodic(from: .now, by: 1)) { context in
                Text(AlarmResponseOverlayModel.countdown(until: item.respondUntil, now: context.date))
                    .font(.title3.weight(.semibold))
                    .monospacedDigit()
                    .foregroundStyle(.red)
            }
            .padding(.top, 4)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 24)
    }

    private func answerButton(_ answer: AlarmResponseAnswer) -> some View {
        Button {
            onRespond(answer)
        } label: {
            HStack(spacing: 12) {
                if isPending {
                    ProgressView()
                } else {
                    Image(systemName: answer.symbol)
                }
                Text(answer.buttonTitle)
            }
            .font(.title3.weight(.semibold))
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
        }
        .buttonStyle(.borderedProminent)
        .tint(answer.color)
        .disabled(isPending)
    }

    static func keyword(_ item: PendingAlarmResponse) -> String {
        let trimmed = item.keyword?.trimmingCharacters(in: .whitespaces) ?? ""
        return trimmed.isEmpty ? "Einsatz" : trimmed
    }

    /// "2026-0001 · HLF 1" — the unit only when known.
    static func subtitle(_ item: PendingAlarmResponse) -> String {
        let unit = item.unitName?.trimmingCharacters(in: .whitespaces) ?? ""
        return unit.isEmpty ? item.incidentNumber : "\(item.incidentNumber) · \(unit)"
    }
}

/// The cover's content, read from the shared model so `MainTabView` stays a plain tab host.
struct AlarmResponseOverlay: View {
    @Environment(AlarmResponseOverlayModel.self) private var model
    @Environment(SessionModel.self) private var session

    var body: some View {
        if let item = model.presented {
            AlarmResponseOverlayView(
                item: item,
                isPending: model.isPending,
                errorMessage: model.errorMessage
            ) { answer in
                Task { await model.respond(answer, permissions: session.user?.permissions) }
            }
        } else {
            Color.brandBackground.ignoresSafeArea()
                .interactiveDismissDisabled()
        }
    }
}
