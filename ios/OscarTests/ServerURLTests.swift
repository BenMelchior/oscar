@testable import Oscar
import XCTest

final class ServerURLTests: XCTestCase {
    private func normalize(_ raw: String, loopback: Bool = false) -> String? {
        ServerURL.normalize(raw, allowCleartextLoopback: loopback)?.absoluteString
    }

    func testAcceptsHttpsOrigins() {
        XCTAssertEqual(normalize("https://oscar.example"), "https://oscar.example")
        XCTAssertEqual(normalize("https://oscar.example:8443"), "https://oscar.example:8443")
        XCTAssertEqual(normalize("https://192.168.1.10:8443"), "https://192.168.1.10:8443")
    }

    func testLowercasesSchemeAndHostAndTrimsWhitespace() {
        XCTAssertEqual(normalize("  HTTPS://Oscar.Example.ORG \n"), "https://oscar.example.org")
    }

    func testDropsTrailingSlashAndDefaultPort() {
        XCTAssertEqual(normalize("https://oscar.example/"), "https://oscar.example")
        XCTAssertEqual(normalize("https://oscar.example:443"), "https://oscar.example")
        XCTAssertEqual(normalize("https://oscar.example:443/"), "https://oscar.example")
        XCTAssertEqual(normalize("http://localhost:80", loopback: true), "http://localhost")
    }

    func testRejectsPathQueryFragmentAndCredentials() {
        XCTAssertNil(normalize("https://oscar.example/oscar"))
        XCTAssertNil(normalize("https://oscar.example/api/public/instance"))
        XCTAssertNil(normalize("https://oscar.example?x=1"))
        XCTAssertNil(normalize("https://oscar.example#top"))
        XCTAssertNil(normalize("https://user:pw@oscar.example"))
        XCTAssertNil(normalize("https://user@oscar.example"))
    }

    func testRejectsNonHttpsAndMalformedInput() {
        XCTAssertNil(normalize("http://oscar.example"))
        XCTAssertNil(normalize("ftp://oscar.example"))
        XCTAssertNil(normalize("oscar example"))
        XCTAssertNil(normalize("https://"))
        XCTAssertNil(normalize(""))
        XCTAssertNil(normalize("   "))
        XCTAssertNil(normalize("not a url"))
    }

    func testAddressWithoutSchemeIsHttps() {
        XCTAssertEqual(normalize("oscar.example"), "https://oscar.example")
        XCTAssertEqual(normalize(" Oscar.Example:8443/ "), "https://oscar.example:8443")
        XCTAssertNil(normalize("oscar.example/login"))
        XCTAssertNil(normalize("user@oscar.example"))
        // A loopback host without a scheme is the local backend where cleartext is allowed.
        XCTAssertEqual(normalize("127.0.0.1:8080", loopback: true), "http://127.0.0.1:8080")
        XCTAssertEqual(normalize("localhost:5173", loopback: true), "http://localhost:5173")
        XCTAssertEqual(normalize("localhost:5173"), "https://localhost:5173")
    }

    func testCleartextOnlyToLoopbackAndOnlyWhenAllowed() {
        XCTAssertEqual(normalize("http://localhost:8081", loopback: true), "http://localhost:8081")
        XCTAssertEqual(normalize("http://127.0.0.1:8081", loopback: true), "http://127.0.0.1:8081")
        XCTAssertEqual(normalize("http://LOCALHOST:8081", loopback: true), "http://localhost:8081")
        XCTAssertNil(normalize("http://localhost:8081"))
        XCTAssertNil(normalize("http://127.0.0.1:8081"))
        // The Android emulator host is not loopback here.
        XCTAssertNil(normalize("http://10.0.2.2:8081", loopback: true))
        XCTAssertNil(normalize("http://oscar.example", loopback: true))
        // https to loopback is fine either way.
        XCTAssertEqual(normalize("https://localhost:8443"), "https://localhost:8443")
    }

    /// The default rule of this build: debug allows cleartext loopback, release does not.
    func testDefaultFollowsBuildConfiguration() {
        #if DEBUG
            XCTAssertEqual(ServerURL.normalize("http://127.0.0.1:8080")?.absoluteString, "http://127.0.0.1:8080")
            XCTAssertTrue(ServerURL.allowsCleartextLoopback)
        #else
            XCTAssertNil(ServerURL.normalize("http://127.0.0.1:8080"))
            XCTAssertFalse(ServerURL.allowsCleartextLoopback)
        #endif
        #if DEBUG
            XCTAssertNotNil(ServerURL.normalize(AppConfig.defaultServerInput))
        #else
            XCTAssertTrue(AppConfig.defaultServerInput.isEmpty)
        #endif
    }
}
