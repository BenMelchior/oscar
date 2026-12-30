import Foundation

/// Port of `mobile/src/utils/shiftBlocks.ts`: contiguous shifts of one unit form a
/// block, and adjacent segments with the same team collapse into one row.
struct ShiftContiguousBlock: Equatable, Sendable, Identifiable {
    let unit: RosterUnitSummary
    var segments: [ShiftListItem]

    var id: String {
        segments.map(\.shift.id).joined(separator: "-")
    }

    /// Earliest start of the block — the day heading is derived from it.
    var anchor: Date {
        segments.map(\.shift.startAt).min() ?? Date.distantPast
    }

    var startAt: Date {
        segments.first?.shift.startAt ?? anchor
    }

    var endAt: Date {
        segments.last?.shift.endAt ?? anchor
    }
}

struct MergedBlockRow: Equatable, Sendable, Identifiable, TimeSpanning {
    let startAt: Date
    let endAt: Date
    let status: String
    let assignments: [RosterAssignment]
    let rowKey: String

    var id: String {
        rowKey
    }
}

enum ShiftBlocks {
    static func groupContiguous(_ items: [ShiftListItem]) -> [ShiftContiguousBlock] {
        let sorted = stableSortedByStart(items)
        var blocks: [ShiftContiguousBlock] = []
        for item in sorted {
            if let lastIndex = blocks.indices.last,
               blocks[lastIndex].unit.id == item.unit.id,
               let last = blocks[lastIndex].segments.last,
               item.shift.startAt <= last.shift.endAt {
                blocks[lastIndex].segments.append(item)
            } else {
                blocks.append(ShiftContiguousBlock(unit: item.unit, segments: [item]))
            }
        }
        return blocks
    }

    static func mergeSameTeamRows(_ segments: [ShiftListItem], now: Date = Date()) -> [MergedBlockRow] {
        let sorted = stableSortedByStart(segments)
        guard let first = sorted.first else { return [] }

        var rows: [MergedBlockRow] = []
        var current = Accumulator(shift: first.shift)

        for item in sorted.dropFirst() {
            let shift = item.shift
            let contiguous = shift.startAt <= current.endAt
            if contiguous, teamFingerprint(current.assignments) == teamFingerprint(shift.assignments) {
                if shift.endAt > current.endAt {
                    current.endAt = shift.endAt
                }
                current.ids.append(shift.id)
                if now >= shift.startAt, now < shift.endAt {
                    current.status = shift.status
                }
            } else {
                rows.append(current.row)
                current = Accumulator(shift: shift)
            }
        }
        rows.append(current.row)
        return rows
    }

    /// Start order with input order as tie-break, matching the stable `Array.sort` of the TS source.
    private static func stableSortedByStart(_ items: [ShiftListItem]) -> [ShiftListItem] {
        items.enumerated()
            .sorted { lhs, rhs in
                lhs.element.shift.startAt == rhs.element.shift.startAt
                    ? lhs.offset < rhs.offset
                    : lhs.element.shift.startAt < rhs.element.shift.startAt
            }
            .map(\.element)
    }

    static func sameLocalCalendarDay(_ lhs: Date, _ rhs: Date, calendar: Calendar = .current) -> Bool {
        calendar.isDate(lhs, inSameDayAs: rhs)
    }

    /// Position + handle pairs, order-independent — `sameRosterTeam`.
    static func teamFingerprint(_ assignments: [RosterAssignment]) -> String {
        assignments
            .map { "\($0.positionName)\u{0}\($0.userHandle ?? "")" }
            .sorted()
            .joined(separator: "|")
    }
}

private struct Accumulator {
    let startAt: Date
    var endAt: Date
    var status: String
    let assignments: [RosterAssignment]
    var ids: [String]

    init(shift: RosterShift) {
        startAt = shift.startAt
        endAt = shift.endAt
        status = shift.status
        assignments = shift.assignments
        ids = [shift.id]
    }

    var row: MergedBlockRow {
        MergedBlockRow(
            startAt: startAt,
            endAt: endAt,
            status: status,
            assignments: assignments,
            rowKey: ids.joined(separator: "-")
        )
    }
}
