@testable import Oscar
import XCTest

/// `GET /api/public/instance` with and without `demo`, and the demo alarm's wire and error texts.
final class DemoInfoTests: XCTestCase {
    private func decode<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
        try APIClient.decoder.decode(type, from: Data(json.utf8))
    }

    func testInstanceInfoWithoutDemoDecodesAsBefore() throws {
        let json = """
        {"id":"6f1c2a4e-8a5d-4f3b-9c1e-2d7a0b4c5e6f","name":"CIS Nord",
         "privacyUrl":"https://oscar.example/privacy","imprintUrl":"https://oscar.example/imprint"}
        """
        let info = try decode(InstanceInfo.self, json)
        XCTAssertEqual(info.name, "CIS Nord")
        XCTAssertNil(info.demo)
    }

    func testInstanceInfoWithDemoDecodesCredentials() throws {
        let json = """
        {"id":"6f1c2a4e-8a5d-4f3b-9c1e-2d7a0b4c5e6f","name":"CIS Musterstadt (Demo)",
         "privacyUrl":"https://oscar.example/privacy","imprintUrl":"https://oscar.example/imprint",
         "demo":{"loginEmail":"demo@demo.invalid","loginCode":"123456","resetsAt":"03:00"}}
        """
        let demo = try XCTUnwrap(decode(InstanceInfo.self, json).demo)
        XCTAssertEqual(demo, DemoInfo(loginEmail: "demo@demo.invalid", loginCode: "123456", resetsAt: "03:00"))
        XCTAssertEqual(demo.bannerText, "Demo-Instanz — alle Daten werden täglich um 03:00 Uhr zurückgesetzt.")
    }

    func testDemoAlarmResponseDecodes() throws {
        let json = #"{"alarmId":"0b8f6d2c-1e3a-4c5b-9d7e-6f4a2b1c0d9e","keyword":"B2"}"#
        let response = try decode(DemoAlarmResponse.self, json)
        XCTAssertEqual(response.alarmId, "0b8f6d2c-1e3a-4c5b-9d7e-6f4a2b1c0d9e")
        XCTAssertEqual(response.keyword, "B2")
    }

    /// 429 → "Bitte kurz warten"; the guard's 403 keeps the server's "In der Demo deaktiviert".
    func testDemoErrorTexts() {
        XCTAssertEqual(APIClient.demoMessage(for: 429), "Bitte kurz warten")
        XCTAssertNotNil(APIClient.demoMessage(for: 404))
        XCTAssertNil(APIClient.demoMessage(for: 403))
        XCTAssertEqual(
            APIError.describe(APIError.http(status: 403, message: "In der Demo deaktiviert")),
            "In der Demo deaktiviert"
        )
    }
}

/// The guard's 403 must not turn into a screen's "Keine Berechtigung".
final class DemoGuardMessageTests: XCTestCase {
    func testGuardMessageWinsOverFixedTexts() {
        let guardText = APIClient.demoGuardMessage
        XCTAssertEqual(APIClient.errorText(403, guardText, APIClient.calDavMessage), guardText)
        XCTAssertEqual(APIClient.errorText(403, guardText, APIClient.calendarMessage), guardText)
        XCTAssertEqual(APIClient.errorText(403, "Forbidden", APIClient.calDavMessage), "Keine Berechtigung")
        XCTAssertEqual(APIClient.errorText(500, "Boom", APIClient.calDavMessage), "Boom")
    }
}
