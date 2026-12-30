import Foundation
import Observation

/// The member's own audit trail — `components/OwnAuditLogCard.tsx` on the web.
@MainActor
@Observable
final class OwnAuditLogModel {
    static let pageSize = 25

    private(set) var entries: Loadable<[OwnAuditLogEntry]> = .idle
    private(set) var total = 0
    private(set) var isLoadingMore = false
    private(set) var loadMoreError: String?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    var canLoadMore: Bool {
        guard let loaded = entries.value else { return false }
        return loaded.count < total
    }

    func loadIfNeeded() async {
        guard entries.isIdle else { return }
        await load()
    }

    func load() async {
        if entries.value == nil {
            entries = .loading
        }
        do {
            let page = try await client.ownAuditLog(limit: Self.pageSize, offset: 0)
            entries = .loaded(page.items)
            total = page.total
        } catch {
            guard !APIError.isCancellation(error) else { return }
            entries = .failed(APIError.describe(error))
        }
    }

    func loadMore() async {
        guard let loaded = entries.value, canLoadMore, !isLoadingMore else { return }
        isLoadingMore = true
        loadMoreError = nil
        defer { isLoadingMore = false }
        do {
            let page = try await client.ownAuditLog(limit: Self.pageSize, offset: loaded.count)
            // New entries may have been recorded meanwhile and shift the offsets: drop repeats.
            let known = Set(loaded.map(\.id))
            entries = .loaded(loaded + page.items.filter { !known.contains($0.id) })
            total = page.total
        } catch {
            guard !APIError.isCancellation(error) else { return }
            loadMoreError = APIError.describe(error)
        }
    }
}
