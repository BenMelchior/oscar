package lu.osc.oscar.data.model

import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.nullable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Fixtures mirror the backend handlers exactly: `is_active` on the user, the
 * snake_case roster island, camelCase alarms and calendars, `rrule` on an event.
 */
class ModelsDecodingTest {
    private val json =
        Json {
            ignoreUnknownKeys = true
        }

    @Test
    fun `UserResponse decodes is_active and the preference fields`() {
        val user =
            json.decodeFromString(
                User.serializer(),
                """
            {"id":"u1","name":"Max","email":null,"handle":"MAX","is_active":true,"roles":["member"],
             "permissions":["alarms:see_own"],"entityNames":["CIS A"],"hasAvatar":false,
             "activeMemberInternship":{"id":"x","internshipId":"y","internshipName":"z"},
             "overviewCalendarWindowMode":"events","overviewCalendarWindowDays":7,"overviewCalendarWindowEvents":15,
             "overviewDashboardWidgets":[{"id":"rosters","visible":false},{"id":"calendar","visible":true}],
             "recentInterventionsHours":6}
            """,
            )
        assertTrue(user.isActive)
        assertNull(user.email)
        assertEquals("events", user.overviewCalendarWindowMode)
        assertEquals(15, user.overviewCalendarWindowEvents)
        assertEquals(6, user.recentInterventionsHours)
        assertEquals(listOf("rosters", "calendar"), user.overviewDashboardWidgets.map { it.id })
        assertFalse(user.overviewDashboardWidgets[0].visible)
    }

    @Test
    fun `roster island decodes snake_case keys`() {
        val items =
            json.decodeFromString(
                ListSerializer(ShiftListItem.serializer()),
                """
            [{"unit":{"id":"un1","name":"HLF 1","entity_name":"CIS A","vehicle_name":"HLF","roster_type":"24h"},
              "shift":{"id":"s1","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00Z","status":"COMPLETE",
                       "assignments":[{"position_name":"Chef","position_order":1,"user_id":"u1","user_handle":"MAX",
                                       "user_display_name":"Max Mustermann","as_professional":true,"is_barracked":null}]}}]
            """,
            )
        val shift = items.single().shift
        assertEquals("2026-10-06T06:00:00Z", shift.startAt)
        assertEquals("Max Mustermann", shift.assignments[0].userDisplayName)
        assertEquals(true, shift.assignments[0].asProfessional)
        assertNull(shift.assignments[0].isBarracked)
        assertEquals("CIS A", items.single().unit.entityName)

        val units =
            json.decodeFromString(
                ListSerializer(RosterUnit.serializer()),
                """[{"id":"un1","name":"HLF 1","entity_name":null,"vehicle_name":null,"roster_type":null,"current_shift_status":"PARTIAL"}]""",
            )
        assertEquals("PARTIAL", units[0].currentShiftStatus)

        val current = json.decodeFromString(ShiftListItem.serializer().nullable, "null")
        assertNull(current)
    }

    @Test
    fun `alarm list uses the alarms key and the detail nests a snake_case calledShift`() {
        val search =
            json.decodeFromString(
                InterventionSearchResponse.serializer(),
                """{"alarms":[{"id":"a1","incidentNumber":"2026-001","keyword":"Brand","targetLocality":"Ort","resourceCalled":"HLF 1",
                 "alarmDatetime":"2026-10-06T10:00:00.123Z","alarmMessageId":"m","roster_id":null}],"total":1}""",
            )
        assertEquals(1, search.total)
        assertEquals("Brand", search.alarms[0].keyword)
        // Older payloads have no canViewDetails: no link unless the permission says so.
        assertFalse(search.alarms[0].canViewDetails)

        val detail =
            json.decodeFromString(
                InterventionDetail.serializer(),
                """{"id":"a1","incidentNumber":"2026-001","keyword":null,"description":"d","targetStreet":"Rue","targetLocality":"Ort",
                "targetMunicipality":null,"targetRegion":null,"latitude":49.6,"longitude":6.1,"resourceCalled":"HLF 1",
                "alarmDatetime":"2026-10-06T10:00:00Z",
                "calledShift":{"id":"s1","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00Z","status":"COMPLETE","assignments":[]}}""",
            )
        assertEquals(49.6, detail.latitude ?: 0.0, 1e-9)
        assertEquals("COMPLETE", detail.calledShift?.status)
        assertEquals("2026-10-06T06:00:00Z", detail.calledShift?.startAt)
        // An old backend sends only calledShift: it becomes the one entry, without a unit name.
        assertEquals(listOf("s1"), detail.shownCalledShifts.map { it.shift.id })
        assertEquals("", detail.shownCalledShifts[0].unitName)
    }

    @Test
    fun `detail decodes every called shift in order`() {
        fun shift(id: String) =
            """{"id":"$id","start_at":"2026-10-06T06:00:00Z","end_at":"2026-10-06T18:00:00Z","status":"COMPLETE","assignments":[]}"""
        val detail =
            json.decodeFromString(
                InterventionDetail.serializer(),
                """{"id":"a1","incidentNumber":"2026-001","resourceCalled":"HLF 1, RTW 2","calledShift":${shift("s1")},
                "calledShifts":[{"unitId":"u1","unitName":"HLF 1","shift":${shift("s1")}},
                {"unitId":"u2","unitName":"RTW 2","shift":${shift("s2")}}]}""",
            )
        assertEquals(listOf("HLF 1", "RTW 2"), detail.shownCalledShifts.map { it.unitName })
        assertEquals(listOf("s1", "s2"), detail.shownCalledShifts.map { it.shift.id })

        val none =
            json.decodeFromString(
                InterventionDetail.serializer(),
                """{"id":"a1","incidentNumber":"2026-001","calledShifts":[]}""",
            )
        assertTrue(none.shownCalledShifts.isEmpty())
    }

    @Test
    fun `calendar event decodes rrule and the window response`() {
        val response =
            json.decodeFromString(
                CalendarEventsResponse.serializer(),
                """
            {"from":"2026-10-05T00:00:00Z","to":"2026-10-12T00:00:00Z",
             "calendars":[{"id":"c1","name":"Team","description":null,"color":"#3b82f6","icon":"users","kind":"internal","access":"write",
                           "canWrite":true,"createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"}],
             "events":[{"id":"uid1_20261006T070000Z","uid":"uid1","calendarId":"c1","summary":"Training","location":"Halle",
                        "startAt":"2026-10-06T07:00:00Z","endAt":"2026-10-06T08:00:00Z","allDay":false,
                        "recurrenceId":"2026-10-06T07:00:00Z","isRecurring":true,"isException":false,
                        "rrule":{"freq":"weekly","interval":2,"byWeekday":["mo","we"],"until":"2026-12-31T22:59:59Z"},
                        "seriesStart":"2026-09-01T07:00:00Z"}]}
            """,
            )
        val event = response.events.single()
        assertTrue(event.isRecurring)
        val rule = requireNotNull(event.rrule) { "rrule expected" }
        assertEquals(RecurrenceFreq.WEEKLY, rule.freq)
        assertEquals(2, rule.interval)
        assertEquals(listOf(RecurrenceWeekday.MO, RecurrenceWeekday.WE), rule.byWeekday)
        assertNull(rule.count)
        assertEquals("2026-10-06T07:00:00Z", event.recurrenceId)
        assertTrue(response.calendars[0].canWrite)
        assertFalse(response.calendars[0].isIcal)
    }

    @Test
    fun `update request encodes scope lowercase and an explicit null rrule`() {
        val payload =
            UpsertEventRequest(
                summary = "x",
                startAt = "2026-10-06T07:00:00Z",
                endAt = "2026-10-06T08:00:00Z",
                allDay = false,
                rrule = null,
            )
        val encoded =
            json.encodeToString(
                UpdateEventRequest.serializer(),
                UpdateEventRequest.from(payload, EditScope.FOLLOWING, "2026-10-06T07:00:00Z"),
            )
        val obj = json.parseToJsonElement(encoded).jsonObject
        assertEquals("\"following\"", obj["scope"].toString())
        assertTrue(obj.containsKey("rrule"))
        assertEquals(JsonNull, obj["rrule"])
        assertFalse(obj.containsKey("description"))
        assertEquals("\"2026-10-06T07:00:00Z\"", obj["occurrenceStart"].toString())
    }

    @Test
    fun `UserResponse decodes overviewRostersExpanded and defaults it to false`() {
        val on = json.decodeFromString(User.serializer(), """{"id":"u1","overviewRostersExpanded":true}""")
        assertTrue(on.overviewRostersExpanded)
        val legacy = json.decodeFromString(User.serializer(), """{"id":"u1"}""")
        assertFalse(legacy.overviewRostersExpanded)
    }

    @Test
    fun `preferences patch carries only overviewRostersExpanded`() {
        val patch =
            json.encodeToString(
                PatchUserPreferencesRequest.serializer(),
                PatchUserPreferencesRequest(overviewRostersExpanded = true),
            )
        assertEquals("""{"overviewRostersExpanded":true}""", patch)
    }

    @Test
    fun `preferences patch omits unset fields and push registration carries platform android`() {
        val patch =
            json.encodeToString(
                PatchUserPreferencesRequest.serializer(),
                PatchUserPreferencesRequest(recentInterventionsHours = 4),
            )
        assertEquals("""{"recentInterventionsHours":4}""", patch)
        val push =
            json
                .parseToJsonElement(
                    json.encodeToString(
                        RegisterPushTokenRequest.serializer(),
                        RegisterPushTokenRequest(
                            token = "fcm:abc",
                            platform = "android",
                            appVersion = "0.1.0",
                            deviceName = "Pixel",
                        ),
                    ),
                ).jsonObject
        assertEquals("\"android\"", push["platform"].toString())
        val test = json.decodeFromString(TestPushResult.serializer(), """{"deviceCount":2,"sentCount":1}""")
        assertEquals(2, test.deviceCount)
    }

    /** The backend requires `visible` on every widget; a default must still be encoded. */
    @Test
    fun `dashboard widgets always encode visible`() {
        val body =
            json.encodeToString(
                PatchUserPreferencesRequest.serializer(),
                PatchUserPreferencesRequest(
                    overviewDashboardWidgets =
                        listOf(OverviewDashboardWidget("calendar"), OverviewDashboardWidget("rosters", false)),
                ),
            )
        assertTrue(body, body.contains("""{"id":"calendar","visible":true}"""))
        assertTrue(body, body.contains("""{"id":"rosters","visible":false}"""))
    }

    @Test
    fun `AlarmResponseContext decodes with and without an answer`() {
        val answered =
            json.decodeFromString(
                AlarmResponseContext.serializer(),
                """{"alarm":{"alarmId":"a1","incidentNumber":"2026-TEST-0001","keyword":"Brand","resourceCalled":"JUNGLINSTER-RTW1",
                "unitName":"JUNGLINSTER-RTW1","shiftStatus":"INCOMPLETE","alarmDatetime":"2026-10-12T10:55:05.198772Z",
                "respondUntil":"2026-10-12T12:55:05.198772Z","backupRequestedAt":"2026-10-12T11:00:05.198772Z"},
                "role":"backup","isOpen":true,"myAnswer":"coming_later","respondedAt":"2026-10-12T11:21:34.064961Z"}""",
            )
        assertEquals(AlarmResponseAnswer.COMING_LATER, answered.myAnswer)
        assertEquals("2026-10-12T11:21:34.064961Z", answered.respondedAt)
        assertEquals(RespondentRole.BACKUP, answered.role)
        assertTrue(answered.isOpen)
        assertEquals("2026-10-12T12:55:05.198772Z", answered.alarm.respondUntil)
        assertEquals("Komme später (>20 Min.)", AlarmResponseAnswer.label(answered.myAnswer))

        val unanswered =
            json.decodeFromString(
                AlarmResponseContext.serializer(),
                """{"alarm":{"alarmId":"a1","incidentNumber":"2026-TEST-0001","keyword":null,"resourceCalled":null,
                "unitName":null,"shiftStatus":null,"alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z",
                "backupRequestedAt":null},"role":"backup","isOpen":false,"myAnswer":null,"respondedAt":null}""",
            )
        assertNull(unanswered.myAnswer)
        assertNull(unanswered.respondedAt)
        assertNull(unanswered.alarm.keyword)
        assertFalse(unanswered.isOpen)
        assertEquals("Keine Antwort", AlarmResponseAnswer.label(unanswered.myAnswer))
    }

    @Test
    fun `AlarmResponsesSummary decodes responders and counts`() {
        val summary =
            json.decodeFromString(
                AlarmResponsesSummary.serializer(),
                """{"alarmId":"a1","respondUntil":"2026-10-12T12:55:05Z","isOpen":true,
                "backupRequestedAt":"2026-10-12T11:00:05Z","backupGroupName":"JUNGLINSTER-G-INCSA",
                "coming":[{"userId":"u1","displayName":"Camille SZYMANIAK","handle":"SZCA01","role":"on_duty","respondedAt":null},
                          {"userId":"u2","displayName":"Erika Musterfrau","handle":"MUER01","role":"backup","respondedAt":"2026-10-12T11:21:34Z"}],
                "comingLater":[],"counts":{"coming":3,"comingLater":0,"notComing":0,"noAnswer":0,"eligible":3}}""",
            )
        assertEquals("JUNGLINSTER-G-INCSA", summary.backupGroupName)
        assertEquals(2, summary.coming.size)
        assertEquals(RespondentRole.ON_DUTY, summary.coming[0].role)
        assertNull(summary.coming[0].respondedAt)
        assertEquals("Schicht", RespondentRole.label(summary.coming[0].role))
        assertEquals("Alarmgruppe", RespondentRole.label(summary.coming[1].role))
        assertTrue(summary.comingLater.isEmpty())
        assertEquals(3, summary.counts.coming)
        assertEquals(3, summary.counts.eligible)
        // An older backend omits hasRound / notComing.
        assertFalse(summary.hasRound)
        assertTrue(summary.notComing.isEmpty())
    }

    @Test
    fun `AlarmResponsesSummary decodes hasRound and the notComing names`() {
        val summary =
            json.decodeFromString(
                AlarmResponsesSummary.serializer(),
                """{"alarmId":"a1","respondUntil":"2026-10-12T12:55:05Z","isOpen":false,"backupRequestedAt":null,
                "backupGroupName":"Alarmgruppe HLF","hasRound":true,"coming":[],"comingLater":[],
                "notComing":[{"userId":"u3","displayName":"Anna Muster","handle":"ANMU01","role":"backup",
                              "respondedAt":"2026-10-12T11:30:00Z"}],
                "counts":{"coming":0,"comingLater":0,"notComing":1,"noAnswer":0,"eligible":1}}""",
            )
        assertTrue(summary.hasRound)
        assertFalse(summary.isOpen)
        assertEquals("Anna Muster", summary.notComing.single().displayName)
        assertEquals(RespondentRole.BACKUP, summary.notComing.single().role)
        assertEquals(1, summary.counts.notComing)
    }

    @Test
    fun `list and recent items decode canViewDetails`() {
        val search =
            json.decodeFromString(
                InterventionSearchResponse.serializer(),
                """{"alarms":[{"id":"a1","incidentNumber":"2026-001","canViewDetails":true}],"total":1}""",
            )
        assertTrue(search.alarms.single().canViewDetails)

        val recent =
            json.decodeFromString(
                RecentInterventionsResponse.serializer(),
                """{"interventions":[{"id":"a1","incidentNumber":"2026-001","keyword":"Brand","resourceCalled":null,
                "alarmDatetime":"2026-10-06T10:00:00Z","canViewDetails":true},
                {"id":"a2","incidentNumber":"2026-002"}]}""",
            )
        assertTrue(recent.interventions[0].canViewDetails)
        assertFalse(recent.interventions[1].canViewDetails)
    }

    @Test
    fun `pending alarm responses decode the flat alarm fields plus role`() {
        val pending =
            json.decodeFromString(
                PendingAlarmResponsesResponse.serializer(),
                """{"items":[{"alarmId":"fe3e","incidentNumber":"2026-TEST-0001","keyword":"Brand","resourceCalled":"JUNGLINSTER-RTW1",
                "unitName":"JUNGLINSTER-RTW1","shiftStatus":"INCOMPLETE","alarmDatetime":"2026-10-12T10:55:05.198772Z",
                "respondUntil":"2026-10-12T12:55:05.198772Z","backupRequestedAt":"2026-10-12T11:00:05.198772Z","role":"backup"}]}""",
            )
        val item = pending.items.single()
        assertEquals("fe3e", item.alarmId)
        assertEquals("Brand", item.keyword)
        assertEquals(RespondentRole.BACKUP, item.role)
        assertEquals("2026-10-12T12:55:05.198772Z", item.respondUntil)
        // An older backend omits myAnswer / respondedAt / counts.
        assertNull(item.myAnswer)
        assertNull(item.respondedAt)
        assertNull(item.counts)

        val body = json.encodeToString(AlarmResponseSubmitRequest.serializer(), AlarmResponseSubmitRequest("coming"))
        assertEquals("""{"answer":"coming"}""", body)
    }

    @Test
    fun `pending alarm responses decode the own answer and counts`() {
        val pending =
            json.decodeFromString(
                PendingAlarmResponsesResponse.serializer(),
                """{"items":[
                {"alarmId":"a2","incidentNumber":"2026-TEST-0002","keyword":null,"resourceCalled":null,"unitName":null,
                 "shiftStatus":"EMPTY","alarmDatetime":null,"respondUntil":"2026-10-12T12:55:05Z","backupRequestedAt":null,
                 "role":"backup","myAnswer":"coming_later","respondedAt":"2026-10-12T11:21:34Z",
                 "counts":{"coming":2,"comingLater":1,"notComing":1,"noAnswer":3,"eligible":7}},
                {"alarmId":"a1","incidentNumber":"2026-TEST-0001","respondUntil":"2026-10-12T12:50:00Z","role":"backup",
                 "myAnswer":null,"respondedAt":null,
                 "counts":{"coming":0,"comingLater":0,"notComing":0,"noAnswer":0,"eligible":0}}]}""",
            )
        val answered = pending.items[0]
        assertEquals(AlarmResponseAnswer.COMING_LATER, answered.myAnswer)
        assertEquals("2026-10-12T11:21:34Z", answered.respondedAt)
        assertEquals(AlarmResponseCounts(2, 1, 1, 3, 7), answered.counts)
        val unanswered = pending.items[1]
        assertNull(unanswered.myAnswer)
        assertEquals(0, unanswered.counts?.eligible)
    }

    @Test
    fun `CalDAV account and the flattened issued password decode`() {
        val account =
            json.decodeFromString(
                CalDavAccount.serializer(),
                """
            {"serverUrl":"http://127.0.0.1:8081/dav/","principalUrl":"http://127.0.0.1:8081/dav/principals/u1/",
             "username":"MAX","useSsl":false,
             "appPasswords":[{"id":"p1","name":"Pixel 8","prefix":"abcd","createdAt":"2026-10-20T08:00:00Z",
                              "lastUsedAt":null}]}
            """,
            )
        assertFalse(account.useSsl)
        assertEquals("abcd", account.appPasswords.single().prefix)
        assertNull(account.appPasswords.single().lastUsedAt)

        val issued =
            json.decodeFromString(
                IssuedCalDavAppPassword.serializer(),
                """
            {"id":"p2","name":"Pixel 8","prefix":"efgh","createdAt":"2026-10-21T08:00:00Z","lastUsedAt":null,
             "password":"efgh-ijkl-mnop-qrst-uvwx-yz23","username":"MAX",
             "serverUrl":"http://127.0.0.1:8081/dav/","principalUrl":"http://127.0.0.1:8081/dav/principals/u1/"}
            """,
            )
        assertEquals("p2", issued.id)
        assertEquals("efgh-ijkl-mnop-qrst-uvwx-yz23", issued.password)
        assertEquals("http://127.0.0.1:8081/dav/", issued.serverUrl)
    }

    @Test
    fun `InstanceInfo decodes without demo as on a production server`() {
        val info =
            json.decodeFromString(
                InstanceInfo.serializer(),
                """{"id":"i1","name":"Oscar","privacyUrl":"https://x/p","imprintUrl":"https://x/i"}""",
            )
        assertEquals("i1", info.id)
        assertEquals("https://x/i", info.imprintUrl)
        assertNull(info.demo)
    }

    @Test
    fun `InstanceInfo decodes the demo login of a demo server`() {
        val info =
            json.decodeFromString(
                InstanceInfo.serializer(),
                """
            {"id":"i1","name":"CIS Musterstadt (Demo)","privacyUrl":"","imprintUrl":"",
             "demo":{"loginEmail":"demo@demo.invalid","loginCode":"123456","resetsAt":"03:00"}}
            """,
            )
        assertEquals(DemoInfo("demo@demo.invalid", "123456", "03:00"), info.demo)

        val alarm =
            json.decodeFromString(
                DemoAlarmResponse.serializer(),
                """{"alarmId":"a1","keyword":"B2"}""",
            )
        assertEquals("a1", alarm.alarmId)
        assertEquals("B2", alarm.keyword)
    }
}
