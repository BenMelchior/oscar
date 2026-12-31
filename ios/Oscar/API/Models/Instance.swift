import Foundation

/// `InstanceInfoResponse` from `GET /api/public/instance` (handlers/instance.rs): the identity
/// of one Oscar backend. `id` is generated once per database and tells the servers apart in
/// push payloads (`instanceId`); `name` is `INSTANCE_NAME`, the push title prefix. Older
/// backends answer 404, which the login reads as "not an Oscar server (or too old)".
/// `demo` is present only on a server run as a public demo.
struct InstanceInfo: Decodable, Sendable, Equatable {
    let id: UUID
    /// The web app's origin (`FRONTEND_URL`); absent on backends that predate it. Proves that
    /// an API found through a web address belongs to that address (`ServerResolver`).
    let webUrl: String?
    let name: String
    let privacyUrl: String
    let imprintUrl: String
    let demo: DemoInfo?

    enum CodingKeys: String, CodingKey {
        case id, webUrl, name, privacyUrl, imprintUrl, demo
    }
}

/// `DemoInfo` (handlers/instance.rs): the published demo admin login and the local time of the
/// nightly reset ("03:00"). Public by design — never stored on the device.
struct DemoInfo: Decodable, Sendable, Equatable {
    let loginEmail: String
    let loginCode: String
    let resetsAt: String

    enum CodingKeys: String, CodingKey {
        case loginEmail, loginCode, resetsAt
    }

    /// The slim banner above the signed-in app.
    var bannerText: String {
        "Demo-Instanz — alle Daten werden täglich um \(resetsAt) Uhr zurückgesetzt."
    }
}

/// `POST /api/demo/alarm` → `201 {alarmId, keyword}` (handlers/demo.rs).
struct DemoAlarmResponse: Decodable, Sendable, Equatable {
    let alarmId: String
    let keyword: String

    enum CodingKeys: String, CodingKey {
        case alarmId, keyword
    }
}
