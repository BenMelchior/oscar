import Foundation

/// Nothing here names a server for a release build: the login's address field starts empty
/// and every `APIClient` belongs to a `ServerAccount` with its own URL.
enum AppConfig {
    /// What the login's address field starts with: the local backend in a debug build
    /// (override at launch with the `OSCAR_API_BASE_URL` environment variable, Scheme → Run →
    /// Arguments), nothing in a release build.
    static let defaultServerInput: String = {
        #if DEBUG
            ProcessInfo.processInfo.environment["OSCAR_API_BASE_URL"] ?? "http://127.0.0.1:8080"
        #else
            ""
        #endif
    }()

    /// Offered in Settings as AGPL-3.0 §13 requires.
    static let sourceCodeURL = URL(string: "https://github.com/BenMelchior/oscar")
}

/// The one form a server URL is stored in: `scheme://host[:port]`, lowercased, nothing else.
/// One account per server URL, so two spellings of one server must normalise to one value.
enum ServerURL {
    /// Debug builds talk to a local backend over plain http; release builds never do.
    static let allowsCleartextLoopback: Bool = {
        #if DEBUG
            true
        #else
            false
        #endif
    }()

    static let loopbackHosts: Set<String> = ["localhost", "127.0.0.1"]

    /// `nil` for anything that is not `https` (or, when `allowCleartextLoopback`, `http` to
    /// `localhost` / `127.0.0.1`), carries credentials, a path, a query or a fragment. The host
    /// is lowercased, a default port and a trailing slash are dropped. An address typed without
    /// a scheme (`oscar.example.org`) is read as `https` — or as `http` where cleartext to that
    /// loopback host is allowed, so `127.0.0.1:8080` reaches a local backend in a debug build.
    static func normalize(_ raw: String, allowCleartextLoopback: Bool = allowsCleartextLoopback) -> URL? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !trimmed.contains(where: \.isWhitespace) else { return nil }
        let hasScheme = trimmed.contains("://")
        guard var components = URLComponents(string: hasScheme ? trimmed : "https://\(trimmed)"),
              let host = components.host?.lowercased(), !host.isEmpty
        else { return nil }
        if !hasScheme, allowCleartextLoopback, loopbackHosts.contains(host) {
            components.scheme = "http"
        }
        guard let scheme = components.scheme?.lowercased() else { return nil }
        switch scheme {
        case "https":
            break
        case "http" where allowCleartextLoopback && loopbackHosts.contains(host):
            break
        default:
            return nil
        }
        guard components.user == nil, components.password == nil,
              components.path.isEmpty || components.path == "/",
              components.query == nil, components.fragment == nil
        else { return nil }

        var out = URLComponents()
        out.scheme = scheme
        out.host = host
        if let port = components.port, port != defaultPort(for: scheme) {
            out.port = port
        }
        return out.url
    }

    private static func defaultPort(for scheme: String) -> Int {
        scheme == "https" ? 443 : 80
    }
}
