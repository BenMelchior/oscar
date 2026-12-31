import Foundation

/// What the login's address field leads to: the API to talk to, who it says it is, and the web
/// address it belongs to.
struct ResolvedServer: Equatable, Sendable {
    /// `nil` when an API address was entered and the backend does not report its web app.
    let webURL: URL?
    let apiURL: URL
    let info: InstanceInfo
}

/// The web app's `/.well-known/oscar.json`.
enum ServerDiscovery: Equatable, Sendable {
    /// No such file: not a web app, or one from before it existed (a 404, a redirect, or the
    /// single-page app answering with its HTML).
    case absent
    /// `apiUrl` as written; `nil` or empty means the API shares the web app's origin.
    case found(apiUrl: String?)
}

/// From the address people know — the web app's — to the API. The web app publishes the API's
/// origin in `/.well-known/oscar.json`; the API names its web app in `/api/public/instance`.
/// Both have to point at each other, so a web page cannot send the app to someone else's API.
/// An address without that file is taken as the API itself, which is how local development and
/// older instances keep working.
enum ServerResolver {
    enum Failure: Error, Equatable {
        case invalidAddress
        /// The web app names an API that does not name this web app back (or names none).
        case notConfirmed
    }

    /// The two requests a resolution makes; replaced in tests.
    struct Network: Sendable {
        var discovery: @Sendable (URL) async -> ServerDiscovery
        var instanceInfo: @Sendable (URL) async throws -> InstanceInfo

        static let live = Network(
            discovery: { await APIClient.discovery(at: $0) },
            instanceInfo: { try await APIClient.instanceInfo(at: $0) }
        )
    }

    static func resolve(_ raw: String, network: Network = .live) async throws -> ResolvedServer {
        guard let entered = ServerURL.normalize(raw) else { throw Failure.invalidAddress }
        guard case let .found(apiUrl) = await network.discovery(entered) else {
            // No discovery file: the address is the API's.
            let info = try await network.instanceInfo(entered)
            return ResolvedServer(webURL: info.webUrl.flatMap { ServerURL.normalize($0) }, apiURL: entered, info: info)
        }
        guard let api = apiOrigin(apiUrl, web: entered) else { throw Failure.notConfirmed }
        let info = try await network.instanceInfo(api)
        guard confirms(info, web: entered) else { throw Failure.notConfirmed }
        return ResolvedServer(webURL: entered, apiURL: api, info: info)
    }

    /// Where the API of `account` lives now, when its web app names another origin than the
    /// stored one and that origin is the same instance. `nil` in every other case: no web
    /// address stored, nothing changed, web app unreachable, another instance.
    static func relocatedAPI(of account: ServerAccount, network: Network = .live) async -> URL? {
        guard let web = account.webURL,
              case let .found(apiUrl) = await network.discovery(web),
              let api = apiOrigin(apiUrl, web: web),
              api != account.baseURL,
              let info = try? await network.instanceInfo(api),
              info.id == account.instanceId,
              confirms(info, web: web)
        else { return nil }
        return api
    }

    private static func apiOrigin(_ apiUrl: String?, web: URL) -> URL? {
        guard let apiUrl, !apiUrl.trimmingCharacters(in: .whitespaces).isEmpty else { return web }
        return ServerURL.normalize(apiUrl)
    }

    private static func confirms(_ info: InstanceInfo, web: URL) -> Bool {
        info.webUrl.flatMap { ServerURL.normalize($0) } == web
    }
}
