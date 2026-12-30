@testable import Oscar
import XCTest

final class AlarmResponseOverlayTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_791_266_400)

    private func item(_ id: String, answer: String? = nil, until: TimeInterval) throws -> PendingAlarmResponse {
        let myAnswer = answer.map { "\"\($0)\"" } ?? "null"
        let json = """
        {"alarmId":"\(id)","incidentNumber":"2026-\(id)","keyword":null,"resourceCalled":null,"unitName":null,
         "shiftStatus":null,"alarmDatetime":null,"respondUntil":"\(Timestamp.format(now.addingTimeInterval(until)))",
         "backupRequestedAt":null,"role":"backup","myAnswer":\(myAnswer),"respondedAt":null}
        """
        return try APIClient.decoder.decode(PendingAlarmResponse.self, from: Data(json.utf8))
    }

    /// Newest first, one at a time: the first unanswered round that is still open.
    func testNextSkipsAnsweredExpiredAndSettledRounds() throws {
        let items = try [
            item("answered", answer: "coming", until: 600),
            item("expired", until: -1),
            item("open-newer", until: 300),
            item("open-older", until: 900)
        ]
        XCTAssertEqual(AlarmResponseOverlayModel.next(in: items, now: now)?.alarmId, "open-newer")
        XCTAssertEqual(
            AlarmResponseOverlayModel.next(in: items, excluding: ["open-newer"], now: now)?.alarmId,
            "open-older"
        )
        XCTAssertNil(AlarmResponseOverlayModel.next(in: items, now: now.addingTimeInterval(900)))
        XCTAssertNil(AlarmResponseOverlayModel.next(in: [], now: now))
    }

    func testCountdown() {
        XCTAssertEqual(AlarmResponseOverlayModel.countdown(until: now.addingTimeInterval(299), now: now), "Noch 4:59")
        XCTAssertEqual(AlarmResponseOverlayModel.countdown(until: now.addingTimeInterval(0.2), now: now), "Noch 0:01")
        XCTAssertEqual(AlarmResponseOverlayModel.countdown(until: now.addingTimeInterval(-5), now: now), "Noch 0:00")
        XCTAssertEqual(
            AlarmResponseOverlayModel.countdown(until: now.addingTimeInterval(3_725), now: now),
            "Noch 1:02:05"
        )
    }

    func testOverviewBoxDropsRoundsPastTheirWindow() throws {
        let items = try [item("open", until: 60), item("closed", until: 0)]
        XCTAssertEqual(OpenResponseRoundsCard.open(items, now: now).map(\.alarmId), ["open"])
        XCTAssertTrue(OpenResponseRoundsCard.open(items, now: now.addingTimeInterval(60)).isEmpty)
    }

    /// Coming leads to the detail; not coming stays put with `alarms:view_details`, else goes home.
    func testAnswerDestinations() {
        XCTAssertEqual(
            AlarmResponseOverlayModel.destination(after: .coming, alarmId: "al-1", permissions: []),
            .interventionDetail(alarmId: "al-1")
        )
        XCTAssertEqual(
            AlarmResponseOverlayModel.destination(after: .comingLater, alarmId: "al-1", permissions: nil),
            .interventionDetail(alarmId: "al-1")
        )
        XCTAssertNil(
            AlarmResponseOverlayModel.destination(
                after: .notComing, alarmId: "al-1", permissions: ["alarms:see_own", "alarms:view_details"]
            )
        )
        XCTAssertEqual(
            AlarmResponseOverlayModel.destination(after: .notComing, alarmId: "al-1", permissions: ["alarms:see_own"]),
            .overview
        )
        XCTAssertEqual(
            AlarmResponseOverlayModel.destination(after: .notComing, alarmId: "al-1", permissions: nil),
            .overview
        )
    }

    func testAnswerButtonsAndAccess() {
        XCTAssertEqual(AlarmResponseAnswer.selectable.map(\.buttonTitle), ["Komme", "Komme später", "Komme nicht"])
        XCTAssertEqual(AlarmResponseAnswer.selectable.map(\.grantsDetailAccess), [true, true, false])
        XCTAssertFalse(AlarmResponseAnswer.unknown.grantsDetailAccess)
    }

    /// `responseRate` in `frontend/src/lib/alarm-responses-api.ts`: answered = eligible − noAnswer.
    func testResponseRate() {
        let counts = AlarmResponseCounts(coming: 2, comingLater: 1, notComing: 1, noAnswer: 3, eligible: 7)
        let rate = AlarmResponseRate(counts)
        XCTAssertEqual(rate.answered, 4)
        XCTAssertEqual(rate.eligible, 7)
        XCTAssertEqual(rate.percent, 57)
        XCTAssertEqual(rate.text, "4 / 7 Rückmeldungen · 57 %")
        XCTAssertEqual(AlarmResponseRate(.zero).percent, 0)
        let half = AlarmResponseCounts(coming: 1, comingLater: 0, notComing: 0, noAnswer: 1, eligible: 2)
        XCTAssertEqual(AlarmResponseRate(half).percent, 50)
        let oneThird = AlarmResponseCounts(coming: 1, comingLater: 0, notComing: 0, noAnswer: 2, eligible: 3)
        XCTAssertEqual(AlarmResponseRate(oneThird).percent, 33)
        let twoThirds = AlarmResponseCounts(coming: 2, comingLater: 0, notComing: 0, noAnswer: 1, eligible: 3)
        XCTAssertEqual(AlarmResponseRate(twoThirds).percent, 67)
    }
}
