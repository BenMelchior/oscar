import Foundation

/// Mirrors `mobile/src/api/client.ts`: one client per account (owned by `ClientRegistry`),
/// holding the access token in memory and refreshing it once — never concurrently — when
/// a request comes back 401.
///
/// Views and models never touch `URLSession` directly.
actor APIClient {
    /// API responses hold alarm and member data: nothing is written to the on-disk URL cache
    /// (which sits in the app container and is included in backups), and nothing is read back.
    static let noCacheSession: URLSession = {
        let configuration = URLSessionConfiguration.default
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: configuration)
    }()

    /// The `ServerAccount` this client belongs to; also the Keychain slot of its refresh token.
    nonisolated let accountId: UUID
    nonisolated let baseURL: URL
    private let session: URLSession
    private let tokens: TokenStore

    private var accessToken: String?
    private var refreshTask: Task<RefreshOutcome, Never>?
    /// Told, with the account id, when a refresh fails while a session existed —
    /// `SessionModel` marks the account as needing a new login.
    private var forcedSignOutHandler: (@Sendable (UUID) -> Void)?
    /// Told, with the account id, when a request did not reach the server at all (no route,
    /// no such host, TLS). `SessionModel` then asks the web app whether the API moved.
    private var unreachableHandler: (@Sendable (UUID) -> Void)?

    /// `accessToken` seeds the session of a client that takes over a login just completed, so
    /// its first request needs no refresh round trip.
    init(
        accountId: UUID,
        baseURL: URL,
        session: URLSession = APIClient.noCacheSession,
        accessToken: String? = nil,
        forcedSignOutHandler: (@Sendable (UUID) -> Void)? = nil,
        unreachableHandler: (@Sendable (UUID) -> Void)? = nil
    ) {
        self.accountId = accountId
        self.baseURL = baseURL
        self.session = session
        self.accessToken = accessToken
        self.forcedSignOutHandler = forcedSignOutHandler
        self.unreachableHandler = unreachableHandler
        tokens = TokenStore(account: accountId.uuidString)
    }

    /// The access token in memory, for handing a completed login over to the account's client.
    func currentAccessToken() -> String? {
        accessToken
    }

    /// The server step of the login: identity of the backend at `baseURL`, no account needed.
    static func instanceInfo(at baseURL: URL) async throws -> InstanceInfo {
        try await APIClient(accountId: UUID(), baseURL: baseURL).instanceInfo()
    }

    /// The API emits RFC3339 timestamps, some with fractional seconds.
    static let decoder: JSONDecoder = {
        let decoder = JSONDecoder()
        // Deliberately NOT `.convertFromSnakeCase`: the wire format is mixed and
        // every model spells its keys out. See API/Models/.
        decoder.dateDecodingStrategy = .custom { decoder in
            let container = try decoder.singleValueContainer()
            let raw = try container.decode(String.self)
            guard let date = Timestamp.parse(raw) else {
                throw DecodingError.dataCorruptedError(
                    in: container,
                    debugDescription: "Unparseable timestamp: \(raw)"
                )
            }
            return date
        }
        return decoder
    }()

    /// `DateTime<Utc>` on the server parses plain RFC3339; fractional seconds are not needed.
    static let encoder: JSONEncoder = {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        return encoder
    }()

    // MARK: - Auth

    func login(email: String) async throws {
        _ = try await sendPublic("/api/auth/login", body: ["email": email])
    }

    func verify(email: String, code: String) async throws -> User {
        let data = try await sendPublic("/api/auth/verify", body: ["email": email, "code": code])
        return try await consume(data)
    }

    func logout() async {
        _ = try? await requestVoid("/api/auth/logout", method: "POST")
        await clearSession()
    }

    /// Drops the local session without calling the server — used when the server
    /// already revoked every session (email change).
    func clearSession() async {
        accessToken = nil
        await tokens.clear()
    }

    func restoreSession() async -> Bool {
        await refreshAccessToken() != nil
    }

    private func consume(_ data: Data) async throws -> User {
        let auth: AuthResponse
        do {
            auth = try Self.decoder.decode(AuthResponse.self, from: data)
        } catch {
            throw APIError.decoding(underlying: error)
        }
        accessToken = auth.token
        await tokens.setRefreshToken(auth.refreshToken)
        return auth.user
    }

    // MARK: - Transport

    private nonisolated func url(_ path: String, query: [URLQueryItem] = []) -> URL {
        guard var components = URLComponents(url: baseURL, resolvingAgainstBaseURL: false) else { return baseURL }
        // Paths arrive already percent-encoded (`pathComponent` for every dynamic segment);
        // `.path =` would encode the `%` a second time.
        components.percentEncodedPath = path
        components.queryItems = query.isEmpty ? nil : query
        // `URLQueryItem` leaves `+` alone, which the server's form decoding reads as a space.
        components.percentEncodedQuery = components.percentEncodedQuery?
            .replacingOccurrences(of: "+", with: "%2B")
        return components.url ?? baseURL
    }

    private func sendPublic(_ path: String, body: [String: String]) async throws -> Data {
        var request = URLRequest(url: url(path))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try Self.encoder.encode(body)
        return try await perform(request)
    }

    /// Unauthenticated GET — no bearer, no refresh, no retry (`/api/public/…`).
    func getPublic<T: Decodable>(_ path: String) async throws -> T {
        let data = try await perform(URLRequest(url: url(path)))
        do {
            return try Self.decoder.decode(T.self, from: data)
        } catch {
            throw APIError.decoding(underlying: error)
        }
    }

    func request<T: Decodable>(
        _ path: String,
        method: String = "GET",
        query: [URLQueryItem] = [],
        body: (any Encodable)? = nil
    ) async throws -> T {
        let data = try await requestData(path, method: method, query: query, body: body)
        do {
            return try Self.decoder.decode(T.self, from: data)
        } catch {
            throw APIError.decoding(underlying: error)
        }
    }

    func requestVoid(
        _ path: String,
        method: String,
        query: [URLQueryItem] = [],
        body: (any Encodable)? = nil
    ) async throws {
        _ = try await requestData(path, method: method, query: query, body: body)
    }

    /// Bearer-authenticated raw bytes (the avatar image).
    func requestData(
        _ path: String,
        method: String = "GET",
        query: [URLQueryItem] = [],
        body: (any Encodable)? = nil
    ) async throws -> Data {
        let payload: Data? = try body.map { try Self.encoder.encode(AnyEncodable($0)) }
        return try await authorized { token in
            var request = URLRequest(url: self.url(path, query: query))
            request.httpMethod = method
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            if let payload {
                request.setValue("application/json", forHTTPHeaderField: "Content-Type")
                request.httpBody = payload
            }
            return request
        }
    }

    /// `multipart/form-data` upload of one file field.
    func upload(
        path: String,
        fileField: String = "file",
        data: Data,
        mimeType: String,
        fileName: String
    ) async throws -> Data {
        let boundary = "oscar-\(UUID().uuidString)"
        var body = Data()
        body.append(Data("--\(boundary)\r\n".utf8))
        body.append(Data("Content-Disposition: form-data; name=\"\(fileField)\"; filename=\"\(fileName)\"\r\n".utf8))
        body.append(Data("Content-Type: \(mimeType)\r\n\r\n".utf8))
        body.append(data)
        body.append(Data("\r\n--\(boundary)--\r\n".utf8))
        let httpBody = body
        return try await authorized { token in
            var request = URLRequest(url: self.url(path))
            request.httpMethod = "POST"
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            request.setValue("multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
            request.httpBody = httpBody
            return request
        }
    }

    private func authorized(_ build: (String) -> URLRequest) async throws -> Data {
        guard let token = await ensureToken() else { throw APIError.notAuthenticated }
        do {
            return try await perform(build(token))
        } catch APIError.http(401, _) {
            guard let retryToken = await refreshAccessToken() else { throw APIError.notAuthenticated }
            return try await perform(build(retryToken))
        }
    }

    private func perform(_ request: URLRequest) async throws -> Data {
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(for: request)
        } catch {
            if !APIError.isCancellation(error) {
                unreachableHandler?(accountId)
            }
            throw APIError.transport(underlying: error)
        }

        guard let http = response as? HTTPURLResponse else {
            throw APIError.http(status: -1, message: nil)
        }
        guard (200 ..< 300).contains(http.statusCode) else {
            throw APIError.http(status: http.statusCode, message: Self.errorMessage(from: data))
        }
        return data
    }

    private static func errorMessage(from data: Data) -> String? {
        guard let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return nil
        }
        return object["error"] as? String ?? object["message"] as? String
    }

    // MARK: - Token refresh

    private func ensureToken() async -> String? {
        if let accessToken {
            return accessToken
        }
        return await refreshAccessToken()
    }

    /// `refused`: the server answered no, the session is gone. `unreachable`: no answer
    /// (offline, timeout, 5xx), the stored token may well still be valid.
    private enum RefreshOutcome {
        case token(String), refused, unreachable
    }

    /// Coalesces concurrent refreshes into one in-flight request, the way
    /// `refreshInFlight` does in the TypeScript client. Only a server that answers and
    /// refuses ends the session; a transport error keeps the stored token, so a background
    /// account is not marked "Anmeldung erneuern" by a connection blip.
    private func refreshAccessToken() async -> String? {
        if let refreshTask {
            if case let .token(token) = await refreshTask.value {
                return token
            }
            return nil
        }

        let task = Task<RefreshOutcome, Never> { [tokens, session, baseURL] in
            guard let refreshToken = await tokens.refreshToken() else { return .refused }

            var request = URLRequest(url: URL(string: "/api/auth/refresh", relativeTo: baseURL) ?? baseURL)
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try? JSONEncoder().encode(["refreshToken": refreshToken])

            guard let (data, response) = try? await session.data(for: request),
                  let http = response as? HTTPURLResponse
            else { return .unreachable }
            guard (200 ..< 300).contains(http.statusCode),
                  let auth = try? Self.decoder.decode(AuthResponse.self, from: data)
            else {
                if (500 ..< 600).contains(http.statusCode) {
                    return .unreachable
                }
                await tokens.clear()
                return .refused
            }
            await tokens.setRefreshToken(auth.refreshToken)
            return .token(auth.token)
        }

        refreshTask = task
        let hadSession = accessToken != nil
        let outcome = await task.value
        refreshTask = nil
        switch outcome {
        case let .token(token):
            accessToken = token
            return token
        case .refused:
            accessToken = nil
            if hadSession {
                forcedSignOutHandler?(accountId)
            }
            return nil
        case .unreachable:
            accessToken = nil
            return nil
        }
    }
}

/// Lets `request(body:)` take any `Encodable` without a generic parameter.
private struct AnyEncodable: Encodable {
    let value: any Encodable

    init(_ value: any Encodable) {
        self.value = value
    }

    func encode(to encoder: Encoder) throws {
        try value.encode(to: encoder)
    }
}

/// The API emits RFC3339 timestamps, sometimes with fractional seconds and
/// sometimes with a numeric UTC offset instead of `Z`.
///
/// `Date.ISO8601FormatStyle` is a Sendable value type. `ISO8601DateFormatter` is
/// a non-Sendable class and cannot be held in a shared `static let` under Swift 6
/// strict concurrency — and silencing that with `@unchecked Sendable` would be
/// hiding a real data race, not fixing one.
enum Timestamp {
    static func parse(_ raw: String) -> Date? {
        if let date = try? Date.ISO8601FormatStyle(includingFractionalSeconds: true).parse(raw) {
            return date
        }
        return try? Date.ISO8601FormatStyle().parse(raw)
    }

    /// RFC3339 with `Z`, the form the backend's `DateTime<Utc>` parses.
    static func format(_ date: Date) -> String {
        date.formatted(Date.ISO8601FormatStyle())
    }
}
