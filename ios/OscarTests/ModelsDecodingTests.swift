@testable import Oscar
import XCTest

/// Wire fixtures as `handlers/*.rs` emit them: `is_active`, the roster snake_case island,
/// camelCase everywhere else, `rrule` on calendar events.
final class ModelsDecodingTests: XCTestCase {
    private func decode<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
        try APIClient.decoder.decode(type, from: Data(json.utf8))
    }

    func testUserDecodesSnakeCaseIsActiveAndPreferences() throws {
        let json = """
        {"id":"u1","name":"Max Mustermann","email":"max@example.com","handle":"MAX","is_active":true,
         "roles":["member"],"permissions":["alarms:see_own","calendars:read"],"entityNames":["CIS Nord"],
         "hasAvatar":true,"overviewCalendarWindowMode":"events","overviewCalendarWindowDays":10,
         "overviewCalendarWindowEvents":15,
         "overviewDashboardWidgets":[{"id":"rosters","visible":false},{"id":"unknown","visible":true}],
         "recentInterventionsHours":6,"overviewRostersExpanded":true}
        """
        let user = try decode(User.self, json)
        XCTAssertTrue(user.isActive)
        XCTAssertEqual(user.entityNames, ["CIS Nord"])
        XCTAssertEqual(user.overviewCalendarWindowMode, .events)
        XCTAssertEqual(user.overviewCalendarWindowDays, 10)
        XCTAssertEqual(user.overviewCalendarWindowEvents, 15)
        XCTAssertEqual(user.recentInterventionsHours, 6)
        XCTAssertTrue(user.overviewRostersExpanded)
        XCTAssertEqual(user.overviewDashboardWidgets.map(\.id), [
            .rosters, .currentShift, .calendar, .interventionStats, .recentInterventions, .activitySurveys
        ])
        XCTAssertEqual(user.overviewDashboardWidgets.first?.visible, false)
    }

    func testPatchPreferencesEncodesOnlyRostersExpanded() throws {
        let body = PatchUserPreferencesRequest(overviewRostersExpanded: true)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: APIClient.encoder.encode(body)) as? [String: Any])
        XCTAssertEqual(object.count, 1)
        XCTAssertEqual(object["overviewRostersExpanded"] as? Bool, true)
    }

    func testUserIsLenientAboutMissingFields() throws {
        let user = try decode(User.self, #"{"id":"u2"}"#)
        XCTAssertFalse(user.isActive)
        XCTAssertEqual(user.overviewDashboardWidgets, OverviewDashboard.defaultWidgets())
        XCTAssertEqual(user.recentInterventionsHours, 2)
        XCTAssertEqual(user.overviewCalendarWindowMode, .days)
        XCTAssertFalse(user.overviewRostersExpanded)
    }

    func testRosterIslandDecodesSnakeCase() throws {
        let json = """
        [{"unit":{"id":"un1","name":"HLF 1","entity_name":"CIS Nord","vehicle_name":"HLF","roster_type":"daily"},
          "shift":{"id":"s1","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00.123456Z",
                   "status":"complete","assignments":[
                     {"position_name":"CE","position_order":1,"user_id":"u1","user_handle":"MAX",
                      "user_display_name":"Max Mustermann","as_professional":true,"is_barracked":null}]}}]
        """
        let items = try decode([ShiftListItem].self, json)
        let item = try XCTUnwrap(items.first)
        XCTAssertEqual(item.unit.entityName, "CIS Nord")
        XCTAssertEqual(item.shift.startAt, Date(timeIntervalSince1970: 1_791_266_400))
        XCTAssertEqual(item.shift.assignments.first?.userDisplayName, "Max Mustermann")
        XCTAssertEqual(item.shift.assignments.first?.asProfessional, true)
        XCTAssertNil(item.shift.assignments.first?.isBarracked)
    }

    func testUnitListAndRosterResponse() throws {
        let units = try decode([RosterUnit].self, """
        [{"id":"un1","name":"HLF 1","entity_name":null,"vehicle_name":null,"roster_type":null,
          "current_shift_status":"PARTIAL"}]
        """)
        XCTAssertEqual(units.first?.currentShiftStatus, "PARTIAL")
        let roster = try decode(UnitRosterResponse.self, """
        {"unit":{"id":"un1","name":"HLF 1","entity_name":null,"vehicle_name":null,"roster_type":null},
         "shifts":[],"last_intervention":{"id":"x"}}
        """)
        XCTAssertEqual(roster.unit.name, "HLF 1")
        XCTAssertTrue(roster.shifts.isEmpty)
    }

    func testAlarmDetailHasCamelCaseOuterAndSnakeCaseCalledShift() throws {
        let json = """
        {"id":"a1","incidentNumber":"2026-0001","keyword":"Brand","description":null,"targetStreet":"Rue X",
         "targetLocality":"Ort","targetMunicipality":null,"targetRegion":null,"latitude":49.6,"longitude":6.1,
         "resourceCalled":"HLF 1","alarmDatetime":"2026-10-06T07:30:00+00:00",
         "calledShift":{"id":"s1","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00Z",
                        "status":"complete","assignments":[]}}
        """
        let detail = try decode(InterventionDetail.self, json)
        XCTAssertEqual(detail.latitude, 49.6)
        XCTAssertEqual(detail.calledShift?.id, "s1")
        XCTAssertEqual(detail.alarmDatetime, Date(timeIntervalSince1970: 1_791_271_800))
    }

    func testSearchResponseUsesAlarmsKey() throws {
        let response = try decode(InterventionSearchResponse.self, """
        {"alarms":[{"id":"a1","incidentNumber":"1","alarmDatetime":null,"keyword":null,"targetLocality":null,
                    "resourceCalled":null}],"total":1}
        """)
        XCTAssertEqual(response.interventions.count, 1)
        XCTAssertEqual(response.total, 1)
        XCTAssertNil(response.interventions.first?.alarmDatetime)
    }

    func testStatsAndNotificationSettings() throws {
        let stats = try decode(InterventionStatsByUnitResponse.self, """
        {"period":"week","total":4,"units":[{"unitId":"u","unitName":"HLF","entityName":null,"count":4}]}
        """)
        XCTAssertEqual(stats.period, .week)
        let settings = try decode(InterventionNotificationSettings.self, """
        {"primaryEntityName":"CIS Nord","units":[{"unitId":"u","unitName":"HLF","vehicleName":null,
         "pushEnabled":true,"frontendEnabled":false}]}
        """)
        XCTAssertEqual(settings.units.first?.pushEnabled, true)
        XCTAssertEqual(settings.units.first?.patch.frontendEnabled, false)
    }

    func testOverviewCalendarsPayload() throws {
        let payload = try decode(OverviewCalendarsPayload.self, """
        {"calendars":[{"feedId":"f1","name":"Dienst","color":"#ff0000","icon":"flame","fetchedAt":null,
          "events":[{"id":"e1","summary":"Übung","startAt":"2026-10-06T18:00:00Z","endAt":"2026-10-06T20:00:00Z",
                     "allDay":false}]}],
         "settings":{"calendarWindowMode":"days","calendarWindowDays":7,"calendarWindowEvents":20}}
        """)
        XCTAssertEqual(payload.calendars.first?.events.first?.summary, "Übung")
        XCTAssertEqual(payload.settings.calendarWindowMode, .days)
    }

    func testCalendarEventWithRrule() throws {
        let json = """
        {"from":"2026-09-28T00:00:00Z","to":"2026-11-09T00:00:00Z",
         "calendars":[{"id":"c1","name":"Team","description":null,"color":"#3b82f6","icon":"users","kind":"internal",
                       "access":"write","canWrite":true,"createdAt":"2026-01-01T00:00:00Z",
                       "updatedAt":"2026-01-01T00:00:00Z"},
                      {"id":"c2","name":"Feed","description":"x","color":"#000000","icon":"calendar","kind":"ical",
                       "access":"read","canWrite":false,"createdAt":"2026-01-01T00:00:00Z",
                       "updatedAt":"2026-01-01T00:00:00Z"}],
         "events":[{"id":"uid1_20261006T070000Z","uid":"uid1","calendarId":"c1","summary":"Serie","description":null,
                    "location":"Halle","startAt":"2026-10-06T07:00:00Z","endAt":"2026-10-06T08:00:00Z","allDay":false,
                    "recurrenceId":"2026-10-06T07:00:00Z","isRecurring":true,"isException":false,
                    "rrule":{"freq":"weekly","interval":2,"byWeekday":["tu","th"],"until":"2026-12-31T22:59:59Z"},
                    "seriesStart":"2026-09-01T07:00:00Z"}]}
        """
        let response = try decode(CalendarEventsResponse.self, json)
        XCTAssertEqual(response.calendars.map(\.kind), [.internal, .ical])
        XCTAssertEqual(response.calendars.last?.access, .read)
        let event = try XCTUnwrap(response.events.first)
        XCTAssertTrue(event.isRecurring)
        XCTAssertEqual(event.recurrenceId, Date(timeIntervalSince1970: 1_791_270_000))
        let rule = try XCTUnwrap(event.rrule)
        XCTAssertEqual(rule.freq, .weekly)
        XCTAssertEqual(rule.interval, 2)
        XCTAssertEqual(rule.byWeekday, [.tu, .th])
        XCTAssertNotNil(rule.until)
        XCTAssertNil(rule.count)
    }

    func testRecurrenceRuleDefaultsIntervalAndWeekdays() throws {
        let rule = try decode(RecurrenceRule.self, #"{"freq":"daily"}"#)
        XCTAssertEqual(rule.interval, 1)
        XCTAssertEqual(rule.byWeekday, [])
    }

    func testEmailChangeAndPushResponses() throws {
        let email = try decode(UpdateEmailResponse.self, """
        {"user":{"id":"u1","is_active":true},"sessionRevoked":true,
         "message":"E-Mail aktualisiert. Bitte melde dich erneut an."}
        """)
        XCTAssertTrue(email.sessionRevoked)
        XCTAssertEqual(email.user.id, "u1")
        let push = try decode(TestPushResult.self, #"{"deviceCount":2,"sentCount":1}"#)
        XCTAssertEqual(push.deviceCount, 2)
        XCTAssertEqual(push.sentCount, 1)
    }

    func testRegisterPushTokenEncodesCamelCase() throws {
        let body = RegisterPushTokenRequest(token: "ab12", platform: "ios", appVersion: "0.1.0", deviceName: nil)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: APIClient.encoder.encode(body)) as? [String: Any])
        XCTAssertEqual(object["appVersion"] as? String, "0.1.0")
        XCTAssertEqual(object["platform"] as? String, "ios")
    }

    func testCalendarAndInterventionErrorTexts() {
        XCTAssertEqual(APIClient.calendarMessage(for: 403), "Keine Berechtigung")
        XCTAssertEqual(
            APIClient.calendarMessage(for: 409),
            "Der Termin wurde zwischenzeitlich geändert. Bitte neu laden."
        )
        XCTAssertEqual(APIClient.calendarMessage(for: 502), "Kalenderserver nicht erreichbar")
        XCTAssertEqual(APIClient.calendarMessage(for: 503), "Kalenderserver ist nicht konfiguriert")
        XCTAssertNil(APIClient.calendarMessage(for: 500))
        XCTAssertEqual(APIClient.interventionMessage(for: 403), "Kein Zugriff auf diesen Einsatz")
        XCTAssertEqual(APIClient.interventionMessage(for: 404), "Einsatz nicht gefunden")
    }

    func testAlarmResponseContextDecodesWithAndWithoutAnswer() throws {
        let answered = try decode(AlarmResponseContext.self, """
        {"alarm":{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":"Brand",
                  "resourceCalled":"JUNGLINSTER-RTW1","unitName":"JUNGLINSTER-RTW1","shiftStatus":"INCOMPLETE",
                  "alarmDatetime":"2026-10-12T10:55:05.198772Z","respondUntil":"2026-10-12T12:55:05.198772Z",
                  "backupRequestedAt":"2026-10-12T11:00:05.198772Z"},
         "role":"backup","isOpen":true,"myAnswer":"coming_later","respondedAt":"2026-10-12T11:21:34.064961Z"}
        """)
        XCTAssertEqual(answered.alarm.alarmId, "fe3e")
        XCTAssertEqual(answered.role, .backup)
        XCTAssertTrue(answered.isOpen)
        XCTAssertEqual(answered.myAnswer, .comingLater)
        XCTAssertEqual(answered.myAnswer?.label, "Komme später (>20 Min.)")
        XCTAssertNotNil(answered.respondedAt)
        XCTAssertNotNil(answered.alarm.alarmDatetime)

        let unanswered = try decode(AlarmResponseContext.self, """
        {"alarm":{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":null,"resourceCalled":null,
                  "unitName":null,"shiftStatus":null,"alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z",
                  "backupRequestedAt":null},
         "role":"backup","isOpen":false,"myAnswer":null,"respondedAt":null}
        """)
        XCTAssertNil(unanswered.myAnswer)
        XCTAssertNil(unanswered.respondedAt)
        XCTAssertNil(unanswered.alarm.keyword)
        XCTAssertFalse(unanswered.isOpen)
    }

    func testAlarmResponsesSummaryDecodesRolesAndCounts() throws {
        let summary = try decode(AlarmResponsesSummary.self, """
        {"alarmId":"fe3e","respondUntil":"2026-10-12T12:55:05.198772Z","isOpen":true,
         "backupRequestedAt":"2026-10-12T11:00:05.198772Z","backupGroupName":"JUNGLINSTER-G-INCSA",
         "coming":[{"userId":"u1","displayName":"Camille SZYMANIAK","handle":"SZCA01","role":"on_duty",
                    "respondedAt":null},
                   {"userId":"u2","displayName":"Erika Musterfrau","handle":"MUER01","role":"backup",
                    "respondedAt":"2026-10-12T11:21:34.064961Z"}],
         "comingLater":[],
         "counts":{"coming":3,"comingLater":0,"notComing":0,"noAnswer":0,"eligible":3}}
        """)
        XCTAssertEqual(summary.backupGroupName, "JUNGLINSTER-G-INCSA")
        XCTAssertEqual(summary.coming.map(\.role), [.onDuty, .backup])
        XCTAssertEqual(summary.coming.first?.role.label, "Schicht")
        XCTAssertNil(summary.coming.first?.respondedAt)
        XCTAssertNotNil(summary.coming.last?.respondedAt)
        XCTAssertTrue(summary.comingLater.isEmpty)
        XCTAssertEqual(summary.counts.coming, 3)
        XCTAssertEqual(summary.counts.eligible, 3)
    }

    func testPendingAlarmResponsesAndErrorTexts() throws {
        let response = try decode(PendingAlarmResponsesResponse.self, """
        {"items":[{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":"Brand",
                   "resourceCalled":"JUNGLINSTER-RTW1","unitName":"JUNGLINSTER-RTW1","shiftStatus":"INCOMPLETE",
                   "alarmDatetime":"2026-10-12T10:55:05.198772Z","respondUntil":"2026-10-12T12:55:05.198772Z",
                   "backupRequestedAt":"2026-10-12T11:00:05.198772Z","role":"backup"}]}
        """)
        XCTAssertEqual(response.items.count, 1)
        XCTAssertEqual(response.items.first?.id, "fe3e")
        XCTAssertEqual(response.items.first?.role, .backup)
        XCTAssertEqual(response.items.first?.keyword, "Brand")

        let body = AlarmResponseSubmitRequest(answer: .notComing)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: APIClient.encoder.encode(body)) as? [String: Any])
        XCTAssertEqual(object["answer"] as? String, "not_coming")

        XCTAssertEqual(
            APIClient.alarmResponseMessage(for: 403),
            "Du bist für diesen Einsatz nicht rückmeldeberechtigt"
        )
        XCTAssertEqual(APIClient.alarmResponseMessage(for: 404), "Einsatz nicht gefunden")
        XCTAssertEqual(APIClient.alarmResponseMessage(for: 409), "Die Rückmeldefrist ist abgelaufen")
        XCTAssertNil(APIClient.alarmResponseMessage(for: 400))
    }

    func testUnknownAnswerAndRoleDecodeToUnknown() throws {
        let context = try decode(AlarmResponseContext.self, """
        {"alarm":{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":null,"resourceCalled":null,
                  "unitName":null,"shiftStatus":null,"alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z",
                  "backupRequestedAt":null},
         "role":"backup","isOpen":true,"myAnswer":"maybe","respondedAt":null}
        """)
        XCTAssertEqual(context.myAnswer, .unknown)
        XCTAssertEqual(context.myAnswer?.label, "Unbekannt")

        let summary = try decode(AlarmResponsesSummary.self, """
        {"alarmId":"fe3e","respondUntil":"2026-10-12T12:55:05Z","isOpen":true,"backupRequestedAt":null,
         "backupGroupName":null,
         "coming":[{"userId":"u1","displayName":"Erika Musterfrau","handle":"MUER01","role":"guest",
                    "respondedAt":null}],
         "comingLater":[],
         "counts":{"coming":1,"comingLater":0,"notComing":0,"noAnswer":0,"eligible":1}}
        """)
        XCTAssertEqual(summary.coming.first?.role, .unknown)
        XCTAssertEqual(summary.coming.first?.role.label, "Unbekannt")
    }

    func testKnownAnswersRoundTripAndUnknownCannotBeEncoded() throws {
        XCTAssertEqual(AlarmResponseAnswer.selectable, [.coming, .comingLater, .notComing])
        for (answer, wire) in [
            (AlarmResponseAnswer.coming, "coming"),
            (.comingLater, "coming_later"),
            (.notComing, "not_coming")
        ] {
            let data = try APIClient.encoder.encode(AlarmResponseSubmitRequest(answer: answer))
            let object = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
            XCTAssertEqual(object["answer"] as? String, wire)
            XCTAssertEqual(try APIClient.decoder.decode(AlarmResponseSubmitRequestEcho.self, from: data).answer, answer)
        }

        XCTAssertThrowsError(try APIClient.encoder.encode(AlarmResponseSubmitRequest(answer: .unknown))) { error in
            guard case EncodingError.invalidValue = error else {
                return XCTFail("Expected EncodingError.invalidValue, got \(error)")
            }
        }
    }
}

/// The response-round fields added with the overlay: new keys, and old payloads without them.
extension ModelsDecodingTests {
    func testPendingAlarmResponseDecodesAnswerAndCounts() throws {
        let response = try decode(PendingAlarmResponsesResponse.self, """
        {"items":[{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":"Brand",
                   "resourceCalled":null,"unitName":"JUNGLINSTER-RTW1","shiftStatus":"EMPTY",
                   "alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z","backupRequestedAt":null,
                   "role":"backup","myAnswer":"coming_later","respondedAt":"2026-10-12T11:21:34.064961Z",
                   "counts":{"coming":2,"comingLater":1,"notComing":1,"noAnswer":3,"eligible":7}},
                  {"alarmId":"ab12","incidentNumber":"2026-TEST-0002","keyword":null,"resourceCalled":null,
                   "unitName":null,"shiftStatus":null,"alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z",
                   "backupRequestedAt":null,"role":"backup","myAnswer":null,"respondedAt":null,
                   "counts":{"coming":0,"comingLater":0,"notComing":0,"noAnswer":4,"eligible":4}}]}
        """)
        let answered = try XCTUnwrap(response.items.first)
        XCTAssertEqual(answered.myAnswer, .comingLater)
        XCTAssertNotNil(answered.respondedAt)
        XCTAssertEqual(answered.counts.comingLater, 1)
        XCTAssertEqual(answered.counts.eligible, 7)
        let unanswered = try XCTUnwrap(response.items.last)
        XCTAssertNil(unanswered.myAnswer)
        XCTAssertNil(unanswered.respondedAt)
        XCTAssertEqual(unanswered.counts.noAnswer, 4)
    }

    /// Payloads from before the overlay carry none of the new keys.
    func testOldPayloadsDecodeWithDefaults() throws {
        let pending = try decode(PendingAlarmResponse.self, """
        {"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":null,"resourceCalled":null,
         "unitName":null,"shiftStatus":null,"alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z",
         "backupRequestedAt":null,"role":"backup"}
        """)
        XCTAssertNil(pending.myAnswer)
        XCTAssertNil(pending.respondedAt)
        XCTAssertEqual(pending.counts, .zero)

        let summary = try decode(AlarmResponsesSummary.self, """
        {"alarmId":"fe3e","respondUntil":"2026-10-12T12:55:05Z","isOpen":true,"backupRequestedAt":null,
         "backupGroupName":null,"coming":[],"comingLater":[],
         "counts":{"coming":0,"comingLater":0,"notComing":2,"noAnswer":0,"eligible":2}}
        """)
        XCTAssertFalse(summary.hasRound)
        XCTAssertTrue(summary.notComing.isEmpty)

        let list = try decode(InterventionSearchResponse.self, """
        {"alarms":[{"id":"a1","incidentNumber":"2026-0001","alarmDatetime":null,"keyword":null,
                    "targetLocality":null,"resourceCalled":null}],"total":1}
        """)
        XCTAssertEqual(list.interventions.first?.canViewDetails, false)
        let recent = try decode(RecentInterventionsResponse.self, """
        {"interventions":[{"id":"a1","incidentNumber":"2026-0001","keyword":null,"resourceCalled":null,
                           "alarmDatetime":null}]}
        """)
        XCTAssertEqual(recent.interventions.first?.canViewDetails, false)
    }

    func testSummaryDecodesRoundFlagAndNotComingNames() throws {
        let summary = try decode(AlarmResponsesSummary.self, """
        {"alarmId":"fe3e","respondUntil":"2026-10-12T12:55:05Z","isOpen":false,"backupRequestedAt":null,
         "backupGroupName":"Alarmgruppe HLF","hasRound":true,"coming":[],"comingLater":[],
         "notComing":[{"userId":"u3","displayName":"Anna Muster","handle":"ANMU01","role":"backup",
                       "respondedAt":"2026-10-12T11:30:00Z"}],
         "counts":{"coming":0,"comingLater":0,"notComing":1,"noAnswer":0,"eligible":1}}
        """)
        XCTAssertTrue(summary.hasRound)
        XCTAssertFalse(summary.isOpen)
        XCTAssertEqual(summary.notComing.map(\.displayName), ["Anna Muster"])
        XCTAssertEqual(summary.notComing.first?.role, .backup)
    }

    func testListAndRecentItemsDecodeCanViewDetails() throws {
        let list = try decode(InterventionSearchResponse.self, """
        {"alarms":[{"id":"a1","incidentNumber":"2026-0001","alarmDatetime":null,"keyword":null,
                    "targetLocality":null,"resourceCalled":null,"canViewDetails":true}],"total":1}
        """)
        XCTAssertEqual(list.interventions.first?.canViewDetails, true)
        let recent = try decode(RecentInterventionsResponse.self, """
        {"interventions":[{"id":"a1","incidentNumber":"2026-0001","keyword":null,"resourceCalled":null,
                           "alarmDatetime":null,"canViewDetails":true}]}
        """)
        XCTAssertEqual(recent.interventions.first?.canViewDetails, true)
    }
}

/// Decodes the submit body back so the known answers can be checked in both directions.
private struct AlarmResponseSubmitRequestEcho: Decodable {
    let answer: AlarmResponseAnswer
}
