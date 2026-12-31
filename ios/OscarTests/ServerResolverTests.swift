@testable import Oscar
import XCTest

final class ServerResolverTests: XCTestCase {
    private static let instanceId = UUID()

    private static func info(webUrl: String?, id: UUID = instanceId) -> InstanceInfo {
        InstanceInfo(id: id, webUrl: webUrl, name: "CIS Nord", privacyUrl: "", imprintUrl: "", demo: nil)
    }

    /// A network of fixed answers: discovery files by web origin, instance infos by API origin.
    private static func network(
        discovery: [String: ServerDiscovery] = [:],
        instances: [String: InstanceInfo] = [:]
    ) -> ServerResolver.Network {
        ServerResolver.Network(
            discovery: { discovery[$0.absoluteString] ?? .absent },
            instanceInfo: { url in
                guard let info = instances[url.absoluteString] else {
                    throw APIError.http(status: 404, message: nil)
                }
                return info
            }
        )
    }

    func testWebAddressResolvesToTheApiThatNamesItBack() async throws {
        let network = Self.network(
            discovery: ["https://oscar.example": .found(apiUrl: "https://api.oscar.example/")],
            instances: ["https://api.oscar.example": Self.info(webUrl: "https://oscar.example")]
        )
        let server = try await ServerResolver.resolve("Oscar.Example", network: network)
        XCTAssertEqual(server.webURL?.absoluteString, "https://oscar.example")
        XCTAssertEqual(server.apiURL.absoluteString, "https://api.oscar.example")
        XCTAssertEqual(server.info.id, Self.instanceId)
    }

    func testEmptyApiUrlMeansTheWebOrigin() async throws {
        for apiUrl in [nil, "", "  "] as [String?] {
            let network = Self.network(
                discovery: ["https://oscar.example": .found(apiUrl: apiUrl)],
                instances: ["https://oscar.example": Self.info(webUrl: "https://oscar.example")]
            )
            let server = try await ServerResolver.resolve("https://oscar.example", network: network)
            XCTAssertEqual(server.apiURL, server.webURL)
        }
    }

    func testApiNamingAnotherWebAppOrNoneIsRefused() async {
        for webUrl in ["https://other.example", nil, "not a url"] as [String?] {
            let network = Self.network(
                discovery: ["https://oscar.example": .found(apiUrl: "https://api.oscar.example")],
                instances: ["https://api.oscar.example": Self.info(webUrl: webUrl)]
            )
            await assertFailure(.notConfirmed, "oscar.example", network)
        }
    }

    func testUnusableApiUrlIsRefused() async {
        let network = Self.network(discovery: ["https://oscar.example": .found(apiUrl: "http://api.oscar.example")])
        await assertFailure(.notConfirmed, "oscar.example", network)
    }

    func testWithoutDiscoveryTheAddressIsTheApi() async throws {
        let network = Self.network(
            instances: ["https://api.oscar.example": Self.info(webUrl: "https://oscar.example/")]
        )
        let server = try await ServerResolver.resolve("api.oscar.example", network: network)
        XCTAssertEqual(server.apiURL.absoluteString, "https://api.oscar.example")
        XCTAssertEqual(server.webURL?.absoluteString, "https://oscar.example")

        let old = Self.network(instances: ["https://api.oscar.example": Self.info(webUrl: nil)])
        let oldServer = try await ServerResolver.resolve("api.oscar.example", network: old)
        XCTAssertNil(oldServer.webURL)
    }

    func testNeitherWebAppNorApiThrowsTheApisError() async {
        do {
            _ = try await ServerResolver.resolve("oscar.example", network: Self.network())
            XCTFail("expected a 404")
        } catch APIError.http(404, _) {
        } catch {
            XCTFail("unexpected error \(error)")
        }
    }

    func testInvalidAddress() async {
        await assertFailure(.invalidAddress, "https://oscar.example/path", Self.network())
        await assertFailure(.invalidAddress, "", Self.network())
    }

    // MARK: - A moved API

    private static let account = TestSupport.account(
        "https://api.oscar.example", instanceId: instanceId, webURL: "https://oscar.example"
    )

    func testFollowsTheSameInstanceToItsNewApi() async {
        let network = Self.network(
            discovery: ["https://oscar.example": .found(apiUrl: "https://api2.oscar.example")],
            instances: ["https://api2.oscar.example": Self.info(webUrl: "https://oscar.example")]
        )
        let moved = await ServerResolver.relocatedAPI(of: Self.account, network: network)
        XCTAssertEqual(moved?.absoluteString, "https://api2.oscar.example")
    }

    func testDoesNotFollowAnotherInstanceOrAnUnconfirmedApi() async {
        let other = Self.network(
            discovery: ["https://oscar.example": .found(apiUrl: "https://api2.oscar.example")],
            instances: ["https://api2.oscar.example": Self.info(webUrl: "https://oscar.example", id: UUID())]
        )
        let unconfirmed = Self.network(
            discovery: ["https://oscar.example": .found(apiUrl: "https://api2.oscar.example")],
            instances: ["https://api2.oscar.example": Self.info(webUrl: "https://evil.example")]
        )
        let otherResult = await ServerResolver.relocatedAPI(of: Self.account, network: other)
        let unconfirmedResult = await ServerResolver.relocatedAPI(of: Self.account, network: unconfirmed)
        XCTAssertNil(otherResult)
        XCTAssertNil(unconfirmedResult)
    }

    func testNothingToFollowWhenUnchangedUnreachableOrWithoutWebAddress() async {
        let unchanged = Self.network(
            discovery: ["https://oscar.example": .found(apiUrl: "https://api.oscar.example")],
            instances: ["https://api.oscar.example": Self.info(webUrl: "https://oscar.example")]
        )
        let unchangedResult = await ServerResolver.relocatedAPI(of: Self.account, network: unchanged)
        let absentResult = await ServerResolver.relocatedAPI(of: Self.account, network: Self.network())
        let noWeb = TestSupport.account("https://api.oscar.example", instanceId: Self.instanceId)
        let noWebResult = await ServerResolver.relocatedAPI(of: noWeb, network: unchanged)
        XCTAssertNil(unchangedResult)
        XCTAssertNil(absentResult)
        XCTAssertNil(noWebResult)
    }

    // MARK: - The link from the web app

    func testAddServerLink() {
        XCTAssertEqual(
            DeepLink.parse(TestSupport.url("oscar://add-server?url=https%3A%2F%2Foscar.example")),
            .addServer(address: "https://oscar.example")
        )
        XCTAssertNil(DeepLink.parse(TestSupport.url("oscar://add-server")))
        XCTAssertNil(DeepLink.parse(TestSupport.url("oscar://add-server?url=")))
    }

    private func assertFailure(
        _ expected: ServerResolver.Failure,
        _ raw: String,
        _ network: ServerResolver.Network,
        file: StaticString = #filePath,
        line: UInt = #line
    ) async {
        do {
            _ = try await ServerResolver.resolve(raw, network: network)
            XCTFail("expected \(expected)", file: file, line: line)
        } catch let failure as ServerResolver.Failure {
            XCTAssertEqual(failure, expected, file: file, line: line)
        } catch {
            XCTFail("unexpected error \(error)", file: file, line: line)
        }
    }
}
