import Foundation
import Observation

/// One activity's survey as a member sees it: current answer plus Anmelden / Abmelden.
@MainActor
@Observable
final class ActivitySurveyModel {
    let activityId: String

    private(set) var detail: Loadable<ActivityDetail> = .idle
    private(set) var isPending = false
    private(set) var errorMessage: String?

    private let client: APIClient

    init(activityId: String, client: APIClient) {
        self.activityId = activityId
        self.client = client
    }

    func loadIfNeeded() async {
        guard detail.isIdle else { return }
        await load()
    }

    func load() async {
        if detail.value == nil {
            detail = .loading
        }
        if let next = await Loadable.load({ try await client.activity(id: activityId) }) {
            detail = next
        }
    }

    func respond(_ answer: SurveyAnswer) async {
        errorMessage = nil
        isPending = true
        defer { isPending = false }
        do {
            _ = try await client.respondToActivitySurvey(id: activityId, answer: answer)
            await load()
        } catch {
            guard !APIError.isCancellation(error) else { return }
            errorMessage = APIError.describe(error)
        }
    }
}
