@testable import Oscar
import XCTest

/// `mobileTabBar` on the wire: backend `MobileTabId`s, read leniently like the server.
final class TabBarTests: XCTestCase {
    private func decode<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
        try APIClient.decoder.decode(type, from: Data(json.utf8))
    }

    func testUserDecodesMobileTabBarDroppingUnknownIds() throws {
        let user = try decode(User.self, #"{"id":"u3","mobileTabBar":["rosters","map","overview","rosters"]}"#)
        XCTAssertEqual(user.mobileTabBar, [.rosters, .overview])
    }

    func testMissingMobileTabBarIsTheDefault() throws {
        XCTAssertEqual(try decode(User.self, #"{"id":"u2"}"#).mobileTabBar, AppTab.allCases)
    }

    func testMobileTabBarFallsBackWithoutARequiredTab() throws {
        let noRosters = try decode(User.self, #"{"id":"u4","mobileTabBar":["overview","calendar"]}"#)
        XCTAssertEqual(noRosters.mobileTabBar, AppTab.allCases)
        // Only an unknown id stood in for Übersicht: dropped, then the default.
        let unknown = try decode(User.self, #"{"id":"u5","mobileTabBar":["news","rosters"]}"#)
        XCTAssertEqual(unknown.mobileTabBar, AppTab.allCases)
        let garbage = try decode(User.self, #"{"id":"u6","mobileTabBar":"overview"}"#)
        XCTAssertEqual(garbage.mobileTabBar, AppTab.allCases)
    }

    func testPatchPreferencesEncodesMobileTabBarAsIds() throws {
        let body = PatchUserPreferencesRequest(mobileTabBar: [.interventions, .overview, .rosters])
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: APIClient.encoder.encode(body)) as? [String: Any])
        XCTAssertEqual(object["mobileTabBar"] as? [String], ["interventions", "overview", "rosters"])
    }
}
