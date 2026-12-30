@testable import Oscar
import XCTest

/// `AlarmDetailResponse.calledShifts`, and the fallback to `calledShift` for an old backend.
final class CalledShiftsDecodingTests: XCTestCase {
    private func decode<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
        try APIClient.decoder.decode(type, from: Data(json.utf8))
    }

    private func shift(_ id: String) -> String {
        #"{"id":"\#(id)","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00Z","#
            + #""status":"complete","assignments":[]}"#
    }

    func testDecodesEveryCalledShiftInOrder() throws {
        let detail = try decode(InterventionDetail.self, """
        {"id":"a1","incidentNumber":"2026-0001","resourceCalled":"HLF 1, RTW 2",
         "calledShift":\(shift("s1")),
         "calledShifts":[{"unitId":"u1","unitName":"HLF 1","shift":\(shift("s1"))},
                         {"unitId":"u2","unitName":"RTW 2","shift":\(shift("s2"))}]}
        """)
        XCTAssertEqual(detail.calledShifts.map(\.unitName), ["HLF 1", "RTW 2"])
        XCTAssertEqual(detail.calledShifts.map(\.shift.id), ["s1", "s2"])
        XCTAssertEqual(detail.calledShift?.id, "s1")
    }

    /// An old backend sends only `calledShift`: it becomes the one entry, without a unit name.
    func testOldBackendCalledShiftBecomesTheOnlyEntry() throws {
        let detail = try decode(InterventionDetail.self, """
        {"id":"a1","incidentNumber":"2026-0001","calledShift":\(shift("s1"))}
        """)
        XCTAssertEqual(detail.calledShifts.map(\.shift.id), ["s1"])
        XCTAssertEqual(detail.calledShifts.first?.unitName, "")
    }

    func testNoCalledShifts() throws {
        let detail = try decode(InterventionDetail.self, """
        {"id":"a1","incidentNumber":"2026-0001","calledShifts":[]}
        """)
        XCTAssertTrue(detail.calledShifts.isEmpty)
        XCTAssertNil(detail.calledShift)
    }
}
