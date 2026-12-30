import Foundation

/// Mirrors the split in `mobile/app.config.js`: the local backend in a debug
/// build, the production API otherwise. Override at launch with the
/// `OSCAR_API_BASE_URL` environment variable (Scheme → Run → Arguments).
///
/// Only the **default** server since several servers can be signed in at once:
/// it prefills the server step of the login and is never used for a request on
/// its own — every `APIClient` belongs to a `ServerAccount` with its own URL.
enum AppConfig {
    static let defaultServerURL: URL = {
        if let override = ProcessInfo.processInfo.environment["OSCAR_API_BASE_URL"],
           let url = URL(string: override) {
            return url
        }
        #if DEBUG
            return URL(string: "http://127.0.0.1:8080") ?? productionFallback
        #else
            return releaseServerURL ?? productionFallback
        #endif
    }()

    /// Offered in Settings as AGPL-3.0 §13 requires.
    static let sourceCodeURL = URL(string: "https://github.com/BenMelchior/oscar")

    /// Release builds prefill the server in `Info.plist` (`OscarAPIHost`, from the
    /// `OSCAR_API_HOST` build setting in `project.yml`). Pass your own host as
    /// `OSCAR_API_HOST=api.example.org` to `xcodebuild` (host only, no scheme).
    private static var releaseServerURL: URL? {
        let host = Bundle.main.object(forInfoDictionaryKey: "OscarAPIHost") as? String
        return host.flatMap { URL(string: "https://\($0)") }
    }

    private static let productionFallback = URL(fileURLWithPath: "/")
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
    /// is lowercased, a default port and a trailing slash are dropped.
    static func normalize(_ raw: String, allowCleartextLoopback: Bool = allowsCleartextLoopback) -> URL? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              let components = URLComponents(string: trimmed),
              let scheme = components.scheme?.lowercased(),
              let host = components.host?.lowercased(), !host.isEmpty
        else { return nil }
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
