import Foundation

/// Screen state for one remote value. Every screen renders loading, error-with-retry
/// and loaded from this, so no model re-implements the three branches.
enum Loadable<Value: Sendable & Equatable>: Sendable, Equatable {
    case idle
    case loading
    case loaded(Value)
    case failed(String)

    var value: Value? {
        if case let .loaded(value) = self {
            return value
        }
        return nil
    }

    var isLoading: Bool {
        if case .loading = self {
            return true
        }
        return false
    }

    var isIdle: Bool {
        if case .idle = self {
            return true
        }
        return false
    }

    var errorMessage: String? {
        if case let .failed(message) = self {
            return message
        }
        return nil
    }

    /// Runs `operation` and folds its result. A cancelled task leaves the previous
    /// state untouched, so a superseded load does not flash an error. Inherits the
    /// caller's isolation (SE-0420), so a `@MainActor` model can pass a plain closure.
    static func load(
        isolation: isolated (any Actor)? = #isolation,
        _ operation: () async throws -> Value
    ) async -> Loadable<Value>? {
        do {
            return try .loaded(await operation())
        } catch is CancellationError {
            return nil
        } catch let urlError as URLError where urlError.code == .cancelled {
            return nil
        } catch let APIError.transport(underlying) where (underlying as? URLError)?.code == .cancelled {
            return nil
        } catch {
            return .failed(APIError.describe(error))
        }
    }
}
