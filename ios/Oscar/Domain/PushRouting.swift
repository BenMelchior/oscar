import Foundation

/// Where a tapped notification leads.
enum PushDestination: Equatable, Sendable {
    case interventionDetail(alarmId: String)
    case interventions
    case activitySurvey(activityId: String)
    case alarmResponse(alarmId: String)
    case open
}

/// Routing on the `targetScreen` / `alarmId` / `activityId` keys of the APNs payload
/// (`services/push_notifications/message.rs`).
enum PushRouting {
    static func destination(targetScreen: String?, alarmId: String?, activityId: String? = nil) -> PushDestination {
        switch targetScreen {
        case "InterventionDetail":
            if let alarmId, !alarmId.isEmpty {
                return .interventionDetail(alarmId: alarmId)
            }
            return .open
        case "Interventions":
            return .interventions
        case "ActivitySurvey":
            if let activityId, !activityId.isEmpty {
                return .activitySurvey(activityId: activityId)
            }
            return .open
        case "AlarmResponse":
            if let alarmId, !alarmId.isEmpty {
                return .alarmResponse(alarmId: alarmId)
            }
            return .open
        default:
            return .open
        }
    }

    static func destination(userInfo: [String: String]) -> PushDestination {
        destination(
            targetScreen: userInfo["targetScreen"],
            alarmId: userInfo["alarmId"],
            activityId: userInfo["activityId"]
        )
    }

    /// The `instanceId` data key every backend sends since the instance identity: which
    /// account the push belongs to. `nil` from an older backend or a malformed value.
    static func instanceId(_ info: [String: String]) -> UUID? {
        guard let raw = info["instanceId"] else { return nil }
        return UUID(uuidString: raw)
    }

    /// Keeps only the string-valued top-level keys, which is all the payload carries
    /// besides `aps` — and the result is `Sendable`, unlike `[AnyHashable: Any]`.
    static func stringValues(_ userInfo: [AnyHashable: Any]) -> [String: String] {
        var result: [String: String] = [:]
        for (key, value) in userInfo {
            guard let key = key as? String, let value = value as? String else { continue }
            result[key] = value
        }
        return result
    }
}
