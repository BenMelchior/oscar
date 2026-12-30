import Foundation
import Observation

/// Paged intervention list: 25 per page, de-duplicated, grouped by UTC day.
@MainActor
@Observable
final class InterventionListModel {
    private(set) var items: [InterventionListItem] = []
    private(set) var total = 0
    private(set) var isLoading = false
    private(set) var isLoadingMore = false
    private(set) var errorMessage: String?
    private(set) var hasLoaded = false
    private(set) var isTriggeringDemoAlarm = false
    /// The outcome of "Demo-Alarm auslösen", shown as an alert.
    var demoAlarmAlert: AlertMessage?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }
    /// Bumped by `reload`; a page that was requested for an older generation is dropped.
    private var generation = 0

    var sections: [InterventionSection] {
        InterventionGrouping.sections(items)
    }

    var canLoadMore: Bool {
        InterventionGrouping.hasMore(loaded: items.count, total: total)
    }

    func loadIfNeeded() async {
        guard !hasLoaded, !isLoading else { return }
        await reload()
    }

    /// First page; replaces everything.
    func reload() async {
        generation += 1
        let current = generation
        isLoading = true
        defer { isLoading = false }
        do {
            let page = try await client.searchInterventions(limit: InterventionGrouping.pageSize, offset: 0)
            guard current == generation else { return }
            items = InterventionGrouping.dedupe(page.interventions)
            total = page.total
            errorMessage = nil
            hasLoaded = true
        } catch {
            guard !APIError.isCancellation(error) else { return }
            errorMessage = APIError.describe(error)
        }
    }

    /// Demo servers only: fires a synthetic alarm through the real ingest, then reloads so it
    /// shows without waiting for a pull to refresh.
    func triggerDemoAlarm() async {
        guard !isTriggeringDemoAlarm else { return }
        isTriggeringDemoAlarm = true
        defer { isTriggeringDemoAlarm = false }
        do {
            let result = try await client.triggerDemoAlarm()
            demoAlarmAlert = AlertMessage(title: "Demo-Alarm ausgelöst", message: result.keyword)
            await reload()
        } catch {
            guard !APIError.isCancellation(error) else { return }
            demoAlarmAlert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    func loadMore() async {
        guard canLoadMore, !isLoadingMore, !isLoading else { return }
        let current = generation
        isLoadingMore = true
        defer { isLoadingMore = false }
        do {
            let page = try await client.searchInterventions(limit: InterventionGrouping.pageSize, offset: items.count)
            guard current == generation else { return }
            items = InterventionGrouping.dedupe(items + page.interventions)
            total = page.total
        } catch {
            guard !APIError.isCancellation(error), current == generation else { return }
            errorMessage = APIError.describe(error)
        }
    }
}
