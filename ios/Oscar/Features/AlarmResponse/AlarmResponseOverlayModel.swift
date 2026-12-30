import Foundation
import Observation

/// The full-screen response prompt: the newest open round the caller has not answered yet,
/// one at a time. Refreshed on sign-in, on foreground and by an `AlarmResponse` push; hidden
/// by its own timer once `respondUntil` passes — the backend sends no event when a round ends.
@MainActor
@Observable
final class AlarmResponseOverlayModel {
    static let shared = AlarmResponseOverlayModel()

    /// How long the 409 text stays on screen before the overlay closes.
    static let expiredNoticeDuration: Duration = .seconds(2)

    /// Every open round of the caller, answered or not (`includeAnswered=true`), newest first.
    private(set) var items: [PendingAlarmResponse] = []
    /// Drives the `fullScreenCover`. Kept apart from `presented` so the cover keeps its content
    /// while it animates out.
    private(set) var isPresented = false
    private(set) var presented: PendingAlarmResponse?
    private(set) var isPending = false
    private(set) var errorMessage: String?
    /// Bumped after an answer or an expired round, so the dashboard box reloads too.
    private(set) var revision = 0

    /// Answered (or expired) here since the last fetch that started after it — hidden even if
    /// a fetch that was already running still lists them as unanswered.
    private var settledIds: Set<String> = []
    private var lastSettle: Date?
    private var refreshTask: Task<Void, Never>?
    private var expiryTask: Task<Void, Never>?

    /// The active account's client, set by `SessionModel` on every sign-in and switch.
    private var client: APIClient?
    private let router = AppRouter.shared

    func attach(client: APIClient?) {
        self.client = client
    }

    /// The round to ask about: unanswered, still open, not settled locally. The list is newest first.
    nonisolated static func next(
        in items: [PendingAlarmResponse],
        excluding settled: Set<String> = [],
        now: Date
    ) -> PendingAlarmResponse? {
        items.first { $0.myAnswer == nil && $0.respondUntil > now && !settled.contains($0.alarmId) }
    }

    /// "Noch 4:59" — minutes and seconds left, with hours once the window is that long.
    nonisolated static func countdown(until end: Date, now: Date) -> String {
        let total = max(0, Int(end.timeIntervalSince(now).rounded(.up)))
        let hours = total / 3600
        let minutes = total % 3600 / 60
        let seconds = total % 60
        if hours > 0 {
            return String(format: "Noch %d:%02d:%02d", hours, minutes, seconds)
        }
        return String(format: "Noch %d:%02d", minutes, seconds)
    }

    /// Best effort: a failed fetch keeps what is on screen and is retried on the next trigger.
    func refresh() {
        refreshTask?.cancel()
        guard let client else { return }
        let startedAt = Date()
        refreshTask = Task { [weak self] in
            guard let self,
                  let fetched = try? await client.pendingAlarmResponses(includeAnswered: true),
                  !Task.isCancelled else { return }
            items = fetched
            if lastSettle.map({ $0 < startedAt }) ?? true {
                settledIds = []
            }
            update()
        }
    }

    /// Where an answer leads: the intervention for coming / coming later (the answer grants
    /// detail access), the current screen for not coming with `alarms:view_details`, the
    /// overview for not coming without it. `nil` means stay.
    nonisolated static func destination(
        after answer: AlarmResponseAnswer,
        alarmId: String,
        permissions: [String]?
    ) -> Destination? {
        if answer.grantsDetailAccess {
            return .interventionDetail(alarmId: alarmId)
        }
        return AlarmPermissions.canViewAlarmDetails(permissions) ? nil : .overview
    }

    /// Sends the answer, then leads on per `destination(after:alarmId:permissions:)`. A detail
    /// already on screen reloads, as it may show the 403 state the answer just lifted. Any other
    /// failure stays inline with the buttons enabled: the overlay cannot be dismissed without an
    /// answer.
    func respond(_ answer: AlarmResponseAnswer, permissions: [String]?) async {
        guard let item = presented, isPresented, !isPending, let client else { return }
        errorMessage = nil
        isPending = true
        defer { isPending = false }
        do {
            let context = try await client.submitAlarmResponse(alarmId: item.alarmId, answer: answer)
            settle(item.alarmId)
            let effective = context.myAnswer ?? answer
            if let destination = Self.destination(after: effective, alarmId: item.alarmId, permissions: permissions) {
                router.navigate(to: destination)
            }
            if effective.grantsDetailAccess {
                router.reloadInterventionDetail()
            }
            refresh()
        } catch let APIError.http(status, message) where status == 409 {
            // The window closed before the answer arrived: say so, then let the round go.
            errorMessage = message ?? APIClient.alarmResponseMessage(for: 409)
            try? await Task.sleep(for: Self.expiredNoticeDuration)
            settle(item.alarmId)
        } catch {
            guard !APIError.isCancellation(error) else { return }
            errorMessage = APIError.describe(error)
        }
    }

    func reset() {
        refreshTask?.cancel()
        refreshTask = nil
        expiryTask?.cancel()
        expiryTask = nil
        items = []
        settledIds = []
        lastSettle = nil
        errorMessage = nil
        isPending = false
        isPresented = false
        presented = nil
    }

    private func settle(_ alarmId: String) {
        settledIds.insert(alarmId)
        lastSettle = Date()
        revision += 1
        update()
    }

    /// Picks the round to show and arms the timer that hides it at `respondUntil`.
    private func update() {
        let next = Self.next(in: items, excluding: settledIds, now: Date())
        if next?.alarmId != presented?.alarmId {
            errorMessage = nil
        }
        if let next {
            presented = next
        }
        isPresented = next != nil
        scheduleExpiry(for: next)
    }

    private func scheduleExpiry(for item: PendingAlarmResponse?) {
        expiryTask?.cancel()
        guard let item else { return }
        let remaining = max(0, item.respondUntil.timeIntervalSinceNow)
        expiryTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(remaining) + .milliseconds(50))
            guard !Task.isCancelled else { return }
            self?.update()
        }
    }
}
