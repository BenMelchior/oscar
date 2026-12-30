@testable import Oscar
import XCTest

final class ShiftBlocksTests: XCTestCase {
    private let cal = TestSupport.calendar

    private func item(
        _ id: String,
        unit: String,
        start: Date,
        end: Date,
        team: [RosterAssignment] = []
    ) -> ShiftListItem {
        ShiftListItem(
            unit: TestSupport.unit(unit),
            shift: TestSupport.shift(id, start: start, end: end, assignments: team)
        )
    }

    func testContiguousShiftsOfOneUnitFormOneBlock() {
        let items = [
            item("b", unit: "u1", start: lux(2026, 10, 6, 14), end: lux(2026, 10, 6, 20)),
            item("a", unit: "u1", start: lux(2026, 10, 6, 8), end: lux(2026, 10, 6, 14)),
            item("c", unit: "u2", start: lux(2026, 10, 7, 8), end: lux(2026, 10, 7, 14)),
            item("d", unit: "u1", start: lux(2026, 10, 8, 8), end: lux(2026, 10, 8, 14))
        ]
        let blocks = ShiftBlocks.groupContiguous(items)
        XCTAssertEqual(blocks.map(\.id), ["a-b", "c", "d"])
        XCTAssertEqual(blocks[0].anchor, lux(2026, 10, 6, 8))
    }

    /// Like `groupContiguousShiftBlocks` in the Expo app, only neighbours in start order
    /// merge: another unit's shift starting in between splits the block. Ties keep input
    /// order (JavaScript's sort is stable).
    func testInterleavedUnitSplitsBlockLikeTheExpoApp() {
        let items = [
            item("b", unit: "u1", start: lux(2026, 10, 6, 14), end: lux(2026, 10, 6, 20)),
            item("a", unit: "u1", start: lux(2026, 10, 6, 8), end: lux(2026, 10, 6, 14)),
            item("c", unit: "u2", start: lux(2026, 10, 6, 8), end: lux(2026, 10, 6, 14))
        ]
        XCTAssertEqual(ShiftBlocks.groupContiguous(items).map(\.id), ["a", "c", "b"])
    }

    func testSameTeamSegmentsMergeIntoOneRow() {
        let team = [TestSupport.assignment("CE", "max"), TestSupport.assignment("MA", "erika", order: 1)]
        let other = [TestSupport.assignment("CE", "max"), TestSupport.assignment("MA", "paul", order: 1)]
        let now = lux(2026, 10, 6, 15)
        let segments = [
            item("a", unit: "u1", start: lux(2026, 10, 6, 8), end: lux(2026, 10, 6, 14), team: team),
            item("b", unit: "u1", start: lux(2026, 10, 6, 14), end: lux(2026, 10, 6, 20), team: team),
            item("c", unit: "u1", start: lux(2026, 10, 6, 20), end: lux(2026, 10, 7, 8), team: other)
        ]
        let rows = ShiftBlocks.mergeSameTeamRows(segments, now: now)
        XCTAssertEqual(rows.map(\.rowKey), ["a-b", "c"])
        XCTAssertEqual(rows[0].endAt, lux(2026, 10, 6, 20))
    }

    func testMergedRowTakesStatusOfSegmentCoveringNow() {
        let team = [TestSupport.assignment("CE", "max")]
        let now = lux(2026, 10, 6, 15)
        let first = TestSupport.shift(
            "a",
            start: lux(2026, 10, 6, 8),
            end: lux(2026, 10, 6, 14),
            status: "COMPLETE",
            assignments: team
        )
        let second = TestSupport.shift(
            "b",
            start: lux(2026, 10, 6, 14),
            end: lux(2026, 10, 6, 20),
            status: "PARTIAL",
            assignments: team
        )
        let rows = ShiftBlocks.mergeSameTeamRows(
            [
                ShiftListItem(unit: TestSupport.unit(), shift: first),
                ShiftListItem(unit: TestSupport.unit(), shift: second)
            ],
            now: now
        )
        XCTAssertEqual(rows.count, 1)
        XCTAssertEqual(rows[0].status, "PARTIAL")
    }

    func testTeamFingerprintIsOrderIndependent() {
        let one = [TestSupport.assignment("CE", "max"), TestSupport.assignment("MA", "erika")]
        let two = [TestSupport.assignment("MA", "erika"), TestSupport.assignment("CE", "max")]
        XCTAssertEqual(ShiftBlocks.teamFingerprint(one), ShiftBlocks.teamFingerprint(two))
        XCTAssertNotEqual(ShiftBlocks.teamFingerprint(one), ShiftBlocks.teamFingerprint([one[0]]))
    }

    func testSameLocalCalendarDay() {
        XCTAssertTrue(ShiftBlocks.sameLocalCalendarDay(
            lux(2026, 10, 6, 0, 30),
            lux(2026, 10, 6, 23, 30),
            calendar: cal
        ))
        XCTAssertFalse(ShiftBlocks.sameLocalCalendarDay(
            lux(2026, 10, 6, 23, 30),
            lux(2026, 10, 7, 0, 30),
            calendar: cal
        ))
    }
}
