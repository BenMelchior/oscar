import SwiftUI

/// The active account's `APIClient`, set by `RootView` for the whole signed-in subtree, which
/// is rebuilt (`.id`) on every switch. The default is a placeholder for a non-existent
/// account against the default server; nothing inside `MainTabView` ever sees it.
private struct APIClientKey: EnvironmentKey {
    static let defaultValue = APIClient(accountId: UUID(), baseURL: AppConfig.defaultServerURL)
}

extension EnvironmentValues {
    var apiClient: APIClient {
        get { self[APIClientKey.self] }
        set { self[APIClientKey.self] = newValue }
    }
}
