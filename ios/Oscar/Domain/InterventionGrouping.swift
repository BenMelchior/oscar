import Foundation

struct InterventionSection: Identifiable, Equatable, Sendable {
    let dateKey: String
    let title: String
    let items: [InterventionListItem]

    var id: String {
        dateKey
    }
}

/// Paging and day grouping of the intervention list — the logic of
/// `mobile/src/screens/InterventionsScreen.tsx`.
enum InterventionGrouping {
    static let pageSize = 25
    static let unknownDateKey = "unknown"

    private static let utc: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? .current
        return calendar
    }()

    static func dedupe(_ items: [InterventionListItem]) -> [InterventionListItem] {
        var seen = Set<String>()
        return items.filter { seen.insert($0.id).inserted }
    }

    static func hasMore(loaded: Int, total: Int) -> Bool {
        loaded < total
    }

    /// `YYYY-MM-DD` of the alarm time in UTC (`toISOString().slice(0, 10)`).
    static func dayKey(for date: Date?) -> String {
        guard let date else { return unknownDateKey }
        let parts = utc.dateComponents([.year, .month, .day], from: date)
        guard let year = parts.year, let month = parts.month, let day = parts.day else { return unknownDateKey }
        return String(format: "%04d-%02d-%02d", year, month, day)
    }

    /// The UTC midnight of a key, formatted in local time like the Expo screen does.
    static func sectionTitle(for key: String, calendar: Calendar = .current) -> String {
        guard key != unknownDateKey, let date = utcMidnight(of: key) else { return "Ohne Datum" }
        return Formatters.longDate(date, calendar: calendar)
    }

    static func sections(_ items: [InterventionListItem], calendar: Calendar = .current) -> [InterventionSection] {
        let sorted = items.sorted { lhs, rhs in
            (lhs.alarmDatetime ?? .distantPast) > (rhs.alarmDatetime ?? .distantPast)
        }
        var order: [String] = []
        var grouped: [String: [InterventionListItem]] = [:]
        for item in sorted {
            let key = dayKey(for: item.alarmDatetime)
            if grouped[key] == nil {
                order.append(key)
            }
            grouped[key, default: []].append(item)
        }
        return order.map { key in
            InterventionSection(
                dateKey: key,
                title: sectionTitle(for: key, calendar: calendar),
                items: grouped[key] ?? []
            )
        }
    }

    private static func utcMidnight(of key: String) -> Date? {
        let parts = key.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        return utc.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }
}
