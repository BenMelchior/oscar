@testable import Oscar
import XCTest

final class InterventionStatsChartTests: XCTestCase {
    private func unit(_ id: String, entity: String?, count: Int) -> InterventionStatsByUnitItem {
        InterventionStatsByUnitItem(unitId: id, unitName: "Unit \(id)", entityName: entity, count: count)
    }

    func testSlicesSkipZeroAndSweepTo360() {
        let slices = InterventionStatsChart.slices([
            unit("a", entity: "N", count: 3),
            unit("b", entity: "S", count: 0),
            unit("c", entity: "N", count: 1)
        ])
        XCTAssertEqual(slices.map(\.id), ["a", "c"])
        XCTAssertEqual(slices[0].percentage, 75, accuracy: 0.001)
        XCTAssertEqual(slices[0].endAngle, 270, accuracy: 0.001)
        XCTAssertEqual(slices[1].startAngle, 270, accuracy: 0.001)
        XCTAssertEqual(slices[1].endAngle, 360, accuracy: 0.001)
        XCTAssertEqual(slices[0].colorHex, InterventionStatsChart.colors[0])
        XCTAssertEqual(slices[1].colorHex, InterventionStatsChart.colors[1])
    }

    func testSlicesEmptyWhenTotalZero() {
        XCTAssertTrue(InterventionStatsChart.slices([unit("a", entity: nil, count: 0)]).isEmpty)
    }

    func testFormatPercentageUsesGermanDecimals() {
        XCTAssertEqual(InterventionStatsChart.formatPercentage(75), "75")
        XCTAssertEqual(InterventionStatsChart.formatPercentage(12.34), "12,3")
        XCTAssertEqual(InterventionStatsChart.formatPercentage(5), "5,0")
        XCTAssertEqual(InterventionStatsChart.formatPercentage(7.26), "7,3")
    }

    func testFilterUnitsByEntity() {
        let units = [
            unit("a", entity: "N", count: 1),
            unit("b", entity: "S", count: 1),
            unit("c", entity: nil, count: 1)
        ]
        let noViewAll = InterventionStatsChart.filterUnitsByEntity(units, canViewAll: false, entityNames: ["N"])
        XCTAssertEqual(noViewAll.count, 3)
        XCTAssertEqual(InterventionStatsChart.filterUnitsByEntity(units, canViewAll: true, entityNames: []).count, 3)
        XCTAssertEqual(
            InterventionStatsChart.filterUnitsByEntity(units, canViewAll: true, entityNames: ["N"]).map(\.unitId),
            ["a"]
        )
    }
}
