import Foundation

enum APIError: Error, LocalizedError {
    case notAuthenticated
    case http(status: Int, message: String?)
    case decoding(underlying: Error)
    case transport(underlying: Error)

    var errorDescription: String? {
        switch self {
        case .notAuthenticated:
            "Nicht angemeldet."
        case let .http(status, message):
            message ?? "Serverfehler (\(status))."
        case .decoding:
            "Unerwartete Antwort vom Server."
        case let .transport(underlying):
            underlying.localizedDescription
        }
    }

    /// The one place that turns any thrown error into user-facing text.
    static func describe(_ error: any Error) -> String {
        (error as? APIError)?.errorDescription ?? error.localizedDescription
    }

    /// A superseded or cancelled request — not something to show the user. URLSession
    /// reports cancellation as `URLError.cancelled`, which the client wraps in `.transport`.
    static func isCancellation(_ error: any Error) -> Bool {
        if error is CancellationError {
            return true
        }
        if let urlError = error as? URLError {
            return urlError.code == .cancelled
        }
        if case let .transport(underlying) = error as? APIError {
            return (underlying as? URLError)?.code == .cancelled
        }
        return false
    }
}
