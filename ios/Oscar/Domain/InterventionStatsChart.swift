import Foundation

struct PieSlice: Identifiable, Equatable, Sendable {
    let id: String
    let label: String
    let sublabel: String?
    let value: Int
    let percentage: Double
    let colorHex: String
    let startAngle: Double
    let endAngle: Double
}

/// Port of `mobile/src/lib/intervention-stats-chart.ts` plus `filterUnitsByEntity`
/// from InterventionStatsByUnitModal.tsx.
enum InterventionStatsChart {
    static let colors = [
        "#3b82f6", "#22c55e", "#f59e0b", "#ef4444", "#8b5cf6", "#06b6d4", "#ec4899",
        "#84cc16", "#f97316", "#6366f1", "#14b8a6", "#a855f7", "#eab308", "#64748b"
    ]

    static func slices(_ units: [InterventionStatsByUnitItem]) -> [PieSlice] {
        let active = units.filter { $0.count >= 1 }
        let total = active.reduce(0) { $0 + $1.count }
        guard total > 0 else { return [] }

        var cursor = 0.0
        return active.enumerated().map { index, unit in
            let sweep = Double(unit.count) / Double(total) * 360
            let slice = PieSlice(
                id: unit.unitId,
                label: unit.unitName,
                sublabel: unit.entityName,
                value: unit.count,
                percentage: Double(unit.count) / Double(total) * 100,
                colorHex: colors[index % colors.count],
                startAngle: cursor,
                endAngle: cursor + sweep
            )
            cursor += sweep
            return slice
        }
    }

    /// `Intl.NumberFormat('de-DE', { minimumFractionDigits: value >= 10 ? 0 : 1, maximumFractionDigits: 1 })`
    static func formatPercentage(_ value: Double) -> String {
        let minimum = value >= 10 ? 0 : 1
        return value.formatted(
            .number
                .locale(Formatters.locale)
                .precision(.fractionLength(minimum ... 1))
        )
    }

    /// Units of the user's own entities when they may see all rosters and have entities.
    static func filterUnitsByEntity(
        _ units: [InterventionStatsByUnitItem],
        canViewAll: Bool,
        entityNames: [String]
    ) -> [InterventionStatsByUnitItem] {
        guard canViewAll, !entityNames.isEmpty else { return units }
        return units.filter { unit in
            guard let entity = unit.entityName else { return false }
            return entityNames.contains(entity)
        }
    }
}
