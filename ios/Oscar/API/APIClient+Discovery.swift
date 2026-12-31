import Foundation

extension APIClient {
    /// The web app's `/.well-known/oscar.json` (see `ServerResolver`). Redirects are not
    /// followed, the body is small JSON or it does not count; every failure reads as "absent".
    static func discovery(at webURL: URL, session: URLSession = APIClient.noCacheSession) async -> ServerDiscovery {
        var request = URLRequest(url: webURL.appendingPathComponent(".well-known/oscar.json"))
        request.timeoutInterval = 10
        guard let (data, response) = try? await session.data(for: request, delegate: RedirectRefuser()),
              (response as? HTTPURLResponse)?.statusCode == 200,
              data.count <= 4096,
              let body = try? JSONDecoder().decode(DiscoveryBody.self, from: data)
        else { return .absent }
        return .found(apiUrl: body.apiUrl)
    }
}

private struct DiscoveryBody: Decodable {
    let apiUrl: String?

    enum CodingKeys: String, CodingKey {
        case apiUrl
    }
}

/// Keeps a request on the host it was sent to: the 3xx itself comes back as the response.
private final class RedirectRefuser: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _: URLSession,
        task _: URLSessionTask,
        willPerformHTTPRedirection _: HTTPURLResponse,
        newRequest _: URLRequest
    ) async -> URLRequest? {
        nil
    }
}
