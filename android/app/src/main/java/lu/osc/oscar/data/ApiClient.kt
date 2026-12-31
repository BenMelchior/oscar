package lu.osc.oscar.data

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.SerializationStrategy
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.nullable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lu.osc.oscar.data.model.ActivityDetail
import lu.osc.oscar.data.model.ActivityParticipant
import lu.osc.oscar.data.model.AlarmResponseContext
import lu.osc.oscar.data.model.AlarmResponseSubmitRequest
import lu.osc.oscar.data.model.AlarmResponsesSummary
import lu.osc.oscar.data.model.AuthResponse
import lu.osc.oscar.data.model.CalDavAccount
import lu.osc.oscar.data.model.CalDavProfileTicket
import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarEventsResponse
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.data.model.CreateCalDavProfileTicketRequest
import lu.osc.oscar.data.model.DemoAlarmResponse
import lu.osc.oscar.data.model.EditScope
import lu.osc.oscar.data.model.InstanceInfo
import lu.osc.oscar.data.model.InterventionDetail
import lu.osc.oscar.data.model.InterventionLocation
import lu.osc.oscar.data.model.InterventionNotificationSettings
import lu.osc.oscar.data.model.InterventionSearchResponse
import lu.osc.oscar.data.model.InterventionStats
import lu.osc.oscar.data.model.InterventionStatsByUnitResponse
import lu.osc.oscar.data.model.IssueCalDavAppPasswordRequest
import lu.osc.oscar.data.model.IssuedCalDavAppPassword
import lu.osc.oscar.data.model.LoginRequest
import lu.osc.oscar.data.model.MessageResponse
import lu.osc.oscar.data.model.OpenSurveyItem
import lu.osc.oscar.data.model.OverviewCalendarsPayload
import lu.osc.oscar.data.model.OwnAuditLogPage
import lu.osc.oscar.data.model.PatchSubscription
import lu.osc.oscar.data.model.PatchSubscriptionsRequest
import lu.osc.oscar.data.model.PatchUserPreferencesRequest
import lu.osc.oscar.data.model.PendingAlarmResponse
import lu.osc.oscar.data.model.PendingAlarmResponsesResponse
import lu.osc.oscar.data.model.RecentInterventionItem
import lu.osc.oscar.data.model.RecentInterventionsResponse
import lu.osc.oscar.data.model.RefreshRequest
import lu.osc.oscar.data.model.RegisterPushTokenRequest
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.data.model.SurveyRespondRequest
import lu.osc.oscar.data.model.TestPushResult
import lu.osc.oscar.data.model.UnitRoster
import lu.osc.oscar.data.model.UnregisterPushTokenRequest
import lu.osc.oscar.data.model.UpdateEmailRequest
import lu.osc.oscar.data.model.UpdateEmailResponse
import lu.osc.oscar.data.model.UpdateEventRequest
import lu.osc.oscar.data.model.UpsertEventRequest
import lu.osc.oscar.data.model.User
import lu.osc.oscar.data.model.VerifyCodeRequest
import lu.osc.oscar.data.model.VerifyTokenRequest
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

class ApiException(
    val status: Int,
    override val message: String,
) : Exception(message)

/** Raw result of one HTTP exchange, read completely on the IO dispatcher. */
private class RawResponse(
    val code: Int,
    val body: ByteArray,
) {
    val isSuccessful: Boolean get() = code in 200..299

    fun text(): String = body.toString(Charsets.UTF_8)
}

/**
 * Talks to one Oscar backend for one account — one client per account, owned by
 * [ClientRegistry]. The access token is held in memory, refreshed once — never
 * concurrently — on a 401; the refresh token is read from and written to [TokenStore]
 * under [accountId].
 *
 * Suspend functions here are main-safe: they switch to [io] themselves rather
 * than making every caller remember to, and response bodies are read inside the
 * IO block so no network I/O ever happens on the caller's dispatcher.
 */
class ApiClient(
    val accountId: String,
    val baseUrl: String,
    private val tokenStore: TokenStore,
    private val http: OkHttpClient = OkHttpClient(),
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    private val refreshMutex = Mutex()

    @Volatile private var accessToken: String? = null

    private val _forcedSignOut = MutableSharedFlow<String>(extraBufferCapacity = 1)

    /**
     * Emits [accountId] when the session is gone for good: refresh failed, or the backend
     * revoked all sessions.
     */
    val forcedSignOut: SharedFlow<String> = _forcedSignOut.asSharedFlow()

    private val _unreachable = MutableSharedFlow<String>(extraBufferCapacity = 1)

    /**
     * Emits [accountId] when a request did not reach the server at all (no route, no such host,
     * TLS). The session then asks the web app whether the API moved (`ServerResolver`).
     */
    val unreachable: SharedFlow<String> = _unreachable.asSharedFlow()

    // ---- public -----------------------------------------------------------

    /** `GET /api/public/instance` of this client's server. */
    suspend fun instanceInfo(): InstanceInfo = getPublic("/api/public/instance", InstanceInfo.serializer())

    /** Unauthenticated GET, no refresh and no retry. */
    suspend fun <T> getPublic(
        path: String,
        deserializer: DeserializationStrategy<T>,
    ): T = fetchPublic(baseUrl + path, deserializer, http, io)

    // ---- auth -------------------------------------------------------------

    suspend fun login(email: String) {
        val raw = postPublic("/api/auth/login", json.encodeToString(LoginRequest.serializer(), LoginRequest(email)))
        raw.requireSuccess()
    }

    suspend fun verify(
        email: String,
        code: String,
    ): User =
        consume(postPublic("/api/auth/verify", encode(VerifyCodeRequest.serializer(), VerifyCodeRequest(email, code))))

    /** Magic-link path — the token from the `oscar://verify` deep link. */
    suspend fun verify(token: String): User =
        consume(postPublic("/api/auth/verify", encode(VerifyTokenRequest.serializer(), VerifyTokenRequest(token))))

    suspend fun logout() {
        try {
            send<Unit>("POST", "/api/auth/logout", body = null, deserializer = null)
        } catch (e: ApiException) {
            // Best effort: the local session is cleared regardless.
        } catch (e: IOException) {
            // Offline sign-out is still a sign-out.
        }
        clearSession()
    }

    /**
     * Permanently deletes the signed-in member's account (`DELETE /api/auth/me`, Play and App
     * Store account-deletion rule). The caller removes the local account afterwards.
     */
    suspend fun deleteAccount() {
        send<Unit>("DELETE", "/api/auth/me", body = null, deserializer = null)
    }

    /**
     * Everything the server stores about the signed-in member as one JSON document
     * (`GET /api/auth/me/export`, GDPR Art. 15 and 20). Returned as text: the member saves it,
     * the app never interprets it.
     */
    suspend fun exportMyData(): String =
        authorized("/api/auth/me/export") { token ->
            Request
                .Builder()
                .url(baseUrl + "/api/auth/me/export")
                .header("Authorization", "Bearer $token")
                .get()
                .build()
        }.requireSuccess()

    /** The member's own audit entries, newest first (`GET /api/auth/me/audit-log`, GDPR Art. 15). */
    suspend fun ownAuditLog(
        limit: Int,
        offset: Int,
    ): OwnAuditLogPage =
        get(
            "/api/auth/me/audit-log" + query("limit" to limit.toString(), "offset" to offset.toString()),
            OwnAuditLogPage.serializer(),
        )

    /** Drops this account's local credentials without talking to the server. */
    suspend fun clearSession() {
        accessToken = null
        withContext(io) { tokenStore.clear(accountId) }
    }

    /** Clears the session and tells the UI to go back to login (e.g. `sessionRevoked: true`). */
    suspend fun forceSignOut() {
        clearSession()
        _forcedSignOut.tryEmit(accountId)
    }

    suspend fun restoreSession(): Boolean = refreshAccessToken() != null

    /** True when a refresh token is persisted, i.e. this account has signed in on this device. */
    suspend fun hasSession(): Boolean = withContext(io) { tokenStore.refreshToken(accountId) != null }

    /** Bearer token for image loaders that fetch the avatar themselves. */
    fun currentAccessToken(): String? = accessToken

    /**
     * What the map needs to load tiles through this backend (`/api/tiles`) instead of from the
     * tile provider, which would see the phone's IP address next to the incident's location.
     * A cheap authorized call comes first: it refreshes an expired access token, so the one
     * handed out is valid.
     */
    suspend fun tileAccess(): TileAccess? {
        send<Unit>("GET", "/api/auth/me", body = null, deserializer = null)
        return accessToken?.let { TileAccess(baseUrl, it) }
    }

    private suspend fun consume(raw: RawResponse): User {
        val auth = json.decodeFromString(AuthResponse.serializer(), raw.requireSuccess())
        accessToken = auth.token
        withContext(io) { tokenStore.setRefreshToken(accountId, auth.refreshToken) }
        return auth.user
    }

    // ---- me ---------------------------------------------------------------

    suspend fun me(): User = get("/api/auth/me", User.serializer())

    suspend fun patchPreferences(request: PatchUserPreferencesRequest): User =
        sendRequired(
            "PATCH",
            "/api/auth/me/preferences",
            encode(PatchUserPreferencesRequest.serializer(), request),
            User.serializer(),
        )

    suspend fun updateEmail(email: String): UpdateEmailResponse =
        sendRequired(
            "PATCH",
            "/api/auth/me",
            encode(UpdateEmailRequest.serializer(), UpdateEmailRequest(email)),
            UpdateEmailResponse.serializer(),
        )

    /** `null` when the user has no avatar (404). */
    suspend fun avatar(): ByteArray? = getBytes("/api/auth/me/avatar")

    suspend fun uploadAvatar(
        bytes: ByteArray,
        mimeType: String,
    ): User {
        // The backend answers `{message}`, not the user; re-read `/me` for the new `hasAvatar`.
        uploadMultipart("/api/auth/me/avatar", "file", bytes, mimeType, MessageResponse.serializer())
        return me()
    }

    suspend fun deleteAvatar() {
        try {
            send<Unit>("DELETE", "/api/auth/me/avatar", body = null, deserializer = null)
        } catch (e: ApiException) {
            if (e.status != 404) throw e
        }
    }

    suspend fun overviewCalendars(): OverviewCalendarsPayload =
        get("/api/auth/me/calendars", OverviewCalendarsPayload.serializer())

    suspend fun interventionNotificationSettings(): InterventionNotificationSettings =
        get("/api/auth/me/intervention-notifications", InterventionNotificationSettings.serializer())

    suspend fun updateInterventionNotificationSettings(
        subscriptions: List<PatchSubscription>,
    ): InterventionNotificationSettings =
        sendRequired(
            "PUT",
            "/api/auth/me/intervention-notifications",
            encode(PatchSubscriptionsRequest.serializer(), PatchSubscriptionsRequest(subscriptions)),
            InterventionNotificationSettings.serializer(),
        )

    /** Removes this device's token from the caller's account (sign-out on a shared phone). */
    suspend fun unregisterPushToken(token: String) {
        send<Unit>(
            "DELETE",
            "/api/auth/me/push-token",
            encode(UnregisterPushTokenRequest.serializer(), UnregisterPushTokenRequest(token)),
            deserializer = null,
        )
    }

    suspend fun registerPushToken(request: RegisterPushTokenRequest): MessageResponse =
        sendRequired(
            "POST",
            "/api/auth/me/push-token",
            encode(RegisterPushTokenRequest.serializer(), request),
            MessageResponse.serializer(),
        )

    suspend fun sendTestPush(): TestPushResult =
        // Rate-limited server-side (one per 10 s, burst 3); the 429 body is plain text.
        sendRequired(
            "POST",
            "/api/auth/me/push-token/test",
            body = null,
            TestPushResult.serializer(),
        ) { status -> if (status == 429) "Bitte kurz warten und erneut versuchen." else null }

    // ---- rosters ----------------------------------------------------------

    suspend fun units(): List<RosterUnit> = get("/api/rosters", ListSerializer(RosterUnit.serializer()))

    suspend fun myShifts(scope: String = "current"): List<ShiftListItem> =
        get("/api/rosters/me/shifts" + query("scope" to scope), ListSerializer(ShiftListItem.serializer()))

    /** The backend answers `null` when the user is not on duty — the common case. */
    suspend fun myCurrentShift(): ShiftListItem? =
        send("GET", "/api/rosters/me/current", null, ShiftListItem.serializer().nullable)

    suspend fun unitRoster(unitId: String): UnitRoster = get("/api/rosters/${encode(unitId)}", UnitRoster.serializer())

    // ---- alarms -----------------------------------------------------------

    suspend fun searchInterventions(
        query: String? = null,
        limit: Int = 25,
        offset: Int = 0,
    ): InterventionSearchResponse =
        get(
            "/api/alarms" +
                query(
                    "q" to query?.trim()?.ifEmpty { null },
                    "limit" to limit.toString(),
                    "offset" to offset.toString(),
                ),
            InterventionSearchResponse.serializer(),
        )

    suspend fun intervention(id: String): InterventionDetail =
        get("/api/alarms/${encode(id)}", InterventionDetail.serializer()) { status ->
            when (status) {
                403 -> "Kein Zugriff auf diesen Einsatz"
                404 -> "Einsatz nicht gefunden"
                else -> null
            }
        }

    /** Server-resolved coordinates. The app must never call a geocoding provider. */
    suspend fun interventionLocation(id: String): InterventionLocation =
        get("/api/alarms/${encode(id)}/location", InterventionLocation.serializer())

    suspend fun recentInterventions(): List<RecentInterventionItem> =
        get("/api/alarms/recent", RecentInterventionsResponse.serializer()).interventions

    suspend fun interventionStats(): InterventionStats = get("/api/alarms/stats", InterventionStats.serializer())

    suspend fun interventionStatsByUnit(period: String): InterventionStatsByUnitResponse =
        get("/api/alarms/stats/by-unit" + query("period" to period), InterventionStatsByUnitResponse.serializer())

    /**
     * Alarms whose backup window is still open for the caller, newest first. Unanswered ones
     * only, unless [includeAnswered] (overlay and dashboard box, which also show the own answer).
     */
    suspend fun pendingAlarmResponses(includeAnswered: Boolean = false): List<PendingAlarmResponse> =
        get(
            "/api/alarms/pending-responses" + query("includeAnswered" to if (includeAnswered) "true" else null),
            PendingAlarmResponsesResponse.serializer(),
        ).items

    suspend fun alarmResponseContext(alarmId: String): AlarmResponseContext =
        get("/api/alarms/${encode(alarmId)}/responses/me", AlarmResponseContext.serializer(), ::alarmResponseMessage)

    /** `answer` is `coming` | `coming_later` | `not_coming`. */
    suspend fun submitAlarmResponse(
        alarmId: String,
        answer: String,
    ): AlarmResponseContext =
        sendRequired(
            "PUT",
            "/api/alarms/${encode(alarmId)}/responses/me",
            encode(AlarmResponseSubmitRequest.serializer(), AlarmResponseSubmitRequest(answer)),
            AlarmResponseContext.serializer(),
            ::alarmResponseMessage,
        )

    /** Who is coming (`alarms:view_details`, or answered "coming" / "coming later" in the current round). */
    suspend fun alarmResponses(alarmId: String): AlarmResponsesSummary =
        get("/api/alarms/${encode(alarmId)}/responses", AlarmResponsesSummary.serializer()) { status ->
            when (status) {
                403 -> "Kein Zugriff auf diesen Einsatz"
                else -> alarmResponseMessage(status)
            }
        }

    // ---- activities ----

    suspend fun openActivitySurveys(): List<OpenSurveyItem> =
        get("/api/activities/mine/surveys", ListSerializer(OpenSurveyItem.serializer()))

    suspend fun activity(id: String): ActivityDetail =
        get("/api/activities/${encode(id)}", ActivityDetail.serializer(), ::activityMessage)

    /** `answer` is `present` | `excused`. */
    suspend fun respondToActivitySurvey(
        id: String,
        answer: String,
    ): ActivityParticipant =
        sendRequired(
            "POST",
            "/api/activities/${encode(id)}/survey/respond",
            encode(SurveyRespondRequest.serializer(), SurveyRespondRequest(answer)),
            ActivityParticipant.serializer(),
            ::activityMessage,
        )

    // ---- demo -------------------------------------------------------------

    /**
     * `POST /api/demo/alarm`: fires a synthetic alarm through the real ingest pipeline. Routed
     * only on a demo server (404 elsewhere) and rate-limited to one per 30 s (429, plain text).
     */
    suspend fun triggerDemoAlarm(): DemoAlarmResponse =
        sendRequired("POST", "/api/demo/alarm", body = null, DemoAlarmResponse.serializer()) { status ->
            when (status) {
                429 -> "Bitte kurz warten"
                404 -> "Dieser Server ist keine Demo-Instanz"
                else -> null
            }
        }

    // ---- calendars --------------------------------------------------------

    suspend fun calendars(): List<CalendarListItem> =
        get("/api/calendars", ListSerializer(CalendarListItem.serializer()), ::calendarMessage)

    suspend fun calendarEvents(
        from: String,
        to: String,
    ): CalendarEventsResponse =
        get(
            "/api/calendars/events" + query("from" to from, "to" to to),
            CalendarEventsResponse.serializer(),
            ::calendarMessage,
        )

    suspend fun createEvent(
        calendarId: String,
        payload: UpsertEventRequest,
    ): CalendarEvent =
        sendRequired(
            "POST",
            "/api/calendars/${encode(calendarId)}/events",
            encode(UpsertEventRequest.serializer(), payload),
            CalendarEvent.serializer(),
            ::calendarMessage,
        )

    suspend fun updateEvent(
        calendarId: String,
        uid: String,
        payload: UpsertEventRequest,
        scope: EditScope,
        occurrenceStart: String?,
    ): CalendarEvent =
        sendRequired(
            "PUT",
            "/api/calendars/${encode(calendarId)}/events/${encode(uid)}",
            encode(UpdateEventRequest.serializer(), UpdateEventRequest.from(payload, scope, occurrenceStart)),
            CalendarEvent.serializer(),
            ::calendarMessage,
        )

    suspend fun deleteEvent(
        calendarId: String,
        uid: String,
        scope: EditScope,
        occurrenceStart: String?,
    ) {
        send<Unit>(
            "DELETE",
            "/api/calendars/${encode(calendarId)}/events/${encode(uid)}" +
                query("scope" to scope.wire, "occurrenceStart" to occurrenceStart),
            body = null,
            deserializer = null,
            messageFor = ::calendarMessage,
        )
    }

    // ---- calendar apps (CalDAV) -------------------------------------------

    suspend fun calDavAccount(): CalDavAccount = get("/api/auth/me/caldav", CalDavAccount.serializer(), ::calDavMessage)

    /** The plaintext password in the response is shown once and never stored. */
    suspend fun issueCalDavAppPassword(name: String): IssuedCalDavAppPassword =
        sendRequired(
            "POST",
            "/api/auth/me/caldav/app-passwords",
            encode(IssueCalDavAppPasswordRequest.serializer(), IssueCalDavAppPasswordRequest(name)),
            IssuedCalDavAppPassword.serializer(),
            ::calDavMessage,
        )

    suspend fun revokeCalDavAppPassword(id: String) {
        send<Unit>(
            "DELETE",
            "/api/auth/me/caldav/app-passwords/${encode(id)}",
            body = null,
            deserializer = null,
            messageFor = ::calDavMessage,
        )
    }

    /** iOS configuration-profile link; unused by the Android UI, kept for parity with web and iOS. */
    suspend fun createCalDavProfileTicket(name: String): CalDavProfileTicket =
        sendRequired(
            "POST",
            "/api/auth/me/caldav/profile-tickets",
            encode(CreateCalDavProfileTicketRequest.serializer(), CreateCalDavProfileTicketRequest(name)),
            CalDavProfileTicket.serializer(),
            ::calDavMessage,
        )

    // ---- generic transport ----------------------------------------------

    /** Authorized GET decoded with [deserializer]. */
    suspend fun <T> get(
        path: String,
        deserializer: DeserializationStrategy<T>,
        messageFor: (Int) -> String? = { null },
    ): T =
        requireNotNull(send("GET", path, null, deserializer, messageFor)) {
            "GET $path decoded to null without a nullable serializer"
        }

    /**
     * Authorized request with an optional JSON [body]. Returns `null` when [deserializer]
     * is null (the body is discarded). [messageFor] overrides the error text per status.
     */
    suspend fun <T> send(
        method: String,
        path: String,
        body: String?,
        deserializer: DeserializationStrategy<T>?,
        messageFor: (Int) -> String? = { null },
    ): T? {
        val raw =
            authorized(path) { token ->
                val builder = Request.Builder().url(baseUrl + path).header("Authorization", "Bearer $token")
                when (method) {
                    "GET" -> builder.get()
                    else -> builder.method(method, (body ?: "").toRequestBody(JSON_MEDIA_TYPE))
                }.build()
            }
        val text = raw.requireSuccess(messageFor)
        return deserializer?.let { json.decodeFromString(it, text) }
    }

    /** [send] for responses that always carry a body. */
    private suspend fun <T> sendRequired(
        method: String,
        path: String,
        body: String?,
        deserializer: DeserializationStrategy<T>,
        messageFor: (Int) -> String? = { null },
    ): T =
        requireNotNull(send(method, path, body, deserializer, messageFor)) {
            "$method $path decoded to null without a nullable serializer"
        }

    /** Authorized multipart upload with one file field. */
    suspend fun <T> uploadMultipart(
        path: String,
        field: String,
        bytes: ByteArray,
        mimeType: String,
        deserializer: DeserializationStrategy<T>,
    ): T {
        val raw =
            authorized(path) { token ->
                val extension = mimeType.substringAfter('/', "bin").substringBefore(';')
                val multipart =
                    MultipartBody
                        .Builder()
                        .setType(MultipartBody.FORM)
                        .addFormDataPart(field, "$field.$extension", bytes.toRequestBody(mimeType.toMediaType()))
                        .build()
                Request
                    .Builder()
                    .url(baseUrl + path)
                    .header("Authorization", "Bearer $token")
                    .post(multipart)
                    .build()
            }
        return json.decodeFromString(deserializer, raw.requireSuccess())
    }

    /** Authorized GET of raw bytes; `null` on 404. */
    suspend fun getBytes(path: String): ByteArray? {
        val raw =
            authorized(path) { token ->
                Request
                    .Builder()
                    .url(baseUrl + path)
                    .header("Authorization", "Bearer $token")
                    .get()
                    .build()
            }
        if (raw.code == 404) return null
        raw.requireSuccess()
        return raw.body
    }

    /** `?k=v&k2=v2` with URL encoding; null values are skipped; empty when nothing remains. */
    fun query(vararg params: Pair<String, String?>): String {
        val parts = params.mapNotNull { (key, value) -> value?.let { "${encode(key)}=${encode(it)}" } }
        return if (parts.isEmpty()) "" else "?" + parts.joinToString("&")
    }

    /** German messages of `frontend/src/lib/calendars-api.ts` for the calendar routes. */
    fun activityMessage(status: Int): String? =
        when (status) {
            404 -> "Aktivität nicht gefunden"
            else -> null
        }

    /** German messages of `handlers/alarms.rs` for the response routes. */
    fun alarmResponseMessage(status: Int): String? =
        when (status) {
            403 -> "Du bist für diesen Einsatz nicht rückmeldeberechtigt"
            404 -> "Einsatz nicht gefunden"
            409 -> "Die Rückmeldefrist ist abgelaufen"
            else -> null
        }

    fun calendarMessage(status: Int): String? =
        when (status) {
            403 -> "Keine Berechtigung"
            409 -> "Der Termin wurde zwischenzeitlich geändert. Bitte neu laden."
            503 -> "Kalenderserver ist nicht konfiguriert"
            502 -> "Kalenderserver nicht erreichbar"
            else -> null
        }

    /** German messages for the `/auth/me/caldav*` routes (the backend answers in English). */
    fun calDavMessage(status: Int): String? =
        when (status) {
            403 -> "Keine Berechtigung für Kalender-Apps"
            404 -> "Gerät nicht gefunden"
            409 -> "Es sind bereits 10 Geräte eingerichtet. Entferne zuerst ein Gerät."
            422 -> "Der Gerätename muss 1 bis 100 Zeichen lang sein."
            429 -> "Bitte kurz warten und erneut versuchen."
            503 -> "Kalender-Apps sind nicht verfügbar"
            else -> null
        }

    private fun <T> encode(
        strategy: SerializationStrategy<T>,
        value: T,
    ): String = json.encodeToString(strategy, value)

    /**
     * One path segment. IDs reach this from deep links and notification extras, so `.`/`..`
     * (which `URLEncoder` leaves alone and OkHttp would resolve) are refused outright.
     */
    private fun encode(value: String): String {
        if (value == "." || value == ".." || value.isBlank()) throw ApiException(400, "Ungültige Kennung.")
        return URLEncoder.encode(value, "UTF-8").replace("+", "%20")
    }

    private fun RawResponse.requireSuccess(messageFor: (Int) -> String? = { null }): String {
        val text = text()
        if (!isSuccessful) {
            val serverMessage = errorMessage(text)
            // The demo guard's 403 wins over a route's generic "Keine Berechtigung" override.
            val message =
                serverMessage?.takeIf { code == 403 && it == DEMO_DISABLED_MESSAGE }
                    ?: messageFor(code)
                    ?: serverMessage
                    ?: "Serverfehler ($code)"
            throw ApiException(code, message)
        }
        return text
    }

    private suspend fun execute(request: Request): RawResponse =
        withContext(io) {
            try {
                http.newCall(request).execute().use { response ->
                    RawResponse(response.code, response.body?.bytes() ?: ByteArray(0))
                }
            } catch (e: IOException) {
                _unreachable.tryEmit(accountId)
                throw e
            }
        }

    private suspend fun postPublic(
        path: String,
        body: String,
    ): RawResponse =
        execute(
            Request
                .Builder()
                .url(baseUrl + path)
                .post(body.toRequestBody(JSON_MEDIA_TYPE))
                .build(),
        )

    private suspend fun authorized(
        path: String,
        build: (token: String) -> Request,
    ): RawResponse {
        val token = accessToken ?: refreshAccessToken() ?: throw ApiException(401, "Nicht angemeldet.")

        val first = execute(build(token))
        if (first.code != 401) return first

        // Pass the token that just failed, so a concurrent caller that already
        // refreshed wins and we don't hand back the same stale token.
        val retryToken =
            refreshAccessToken(invalidating = token)
                ?: throw ApiException(401, "Nicht angemeldet.")
        return execute(build(retryToken))
    }

    /**
     * Coalesces concurrent refreshes, the way `refreshInFlight` does in the
     * TypeScript client: whoever loses the race sees the token the winner stored
     * rather than starting a second refresh. A failed refresh clears the stored
     * refresh token and signals [forcedSignOut].
     */
    private suspend fun refreshAccessToken(invalidating: String? = null): String? =
        refreshMutex.withLock {
            val current = accessToken
            if (current != null && current != invalidating) return@withLock current

            val refreshToken = withContext(io) { tokenStore.refreshToken(accountId) } ?: return@withLock null

            val body = encode(RefreshRequest.serializer(), RefreshRequest(refreshToken))
            val token =
                try {
                    val raw = postPublic("/api/auth/refresh", body)
                    if (!raw.isSuccessful) {
                        null
                    } else {
                        val auth = json.decodeFromString(AuthResponse.serializer(), raw.text())
                        withContext(io) { tokenStore.setRefreshToken(accountId, auth.refreshToken) }
                        auth.token
                    }
                } catch (e: IOException) {
                    // Offline: keep the refresh token, the next attempt may succeed.
                    accessToken = null
                    return@withLock null
                }

            if (token == null) {
                withContext(io) { tokenStore.clear(accountId) }
                _forcedSignOut.tryEmit(accountId)
            }
            accessToken = token
            token
        }

    companion object {
        private val JSON_MEDIA_TYPE = "application/json; charset=utf-8".toMediaType()

        /**
         * One Json config for the whole app. No naming strategy — the wire format is mixed
         * and every model spells its keys. Defaults are not encoded, so a nullable request
         * field with a `= null` default is omitted when unset, while a field without a
         * default (e.g. `rrule`) is always sent — as an explicit `null` when empty.
         */
        val json: Json =
            Json {
                ignoreUnknownKeys = true
            }

        const val NOT_AN_OSCAR_SERVER = "Kein Oscar-Server (oder zu alt)"

        /** The `error` of a demo server's 403 for routes it switches off. */
        const val DEMO_DISABLED_MESSAGE = "In der Demo deaktiviert"

        /**
         * The server step of the login: `GET {baseUrl}/api/public/instance` before any account
         * exists. A 404 (older backend), a non-JSON body or a body that isn't an instance
         * record all read as [NOT_AN_OSCAR_SERVER]; network errors surface as [IOException].
         */
        suspend fun instanceInfo(
            baseUrl: String,
            http: OkHttpClient,
            io: CoroutineDispatcher,
        ): InstanceInfo =
            try {
                fetchPublic("$baseUrl/api/public/instance", InstanceInfo.serializer(), http, io)
            } catch (e: ApiException) {
                if (e.status == 404) throw ApiException(404, NOT_AN_OSCAR_SERVER) else throw e
            } catch (e: SerializationException) {
                throw ApiException(502, NOT_AN_OSCAR_SERVER)
            } catch (e: IllegalArgumentException) {
                // OkHttp rejects a malformed URL; the server step validated it, so a non-JSON
                // instance body is the likelier cause (both end in "not an Oscar server").
                throw ApiException(502, NOT_AN_OSCAR_SERVER)
            }

        /**
         * The web app's `/.well-known/oscar.json` (see `ServerResolver`). Redirects are not
         * followed and the body is small JSON or it does not count: a 404, the single-page app
         * answering with its HTML and every network error all read as [ServerDiscovery.Absent].
         */
        suspend fun discovery(
            webUrl: String,
            http: OkHttpClient,
            io: CoroutineDispatcher,
        ): ServerDiscovery =
            withContext(io) {
                val client =
                    http
                        .newBuilder()
                        .followRedirects(false)
                        .followSslRedirects(false)
                        .callTimeout(DISCOVERY_TIMEOUT_SECONDS, TimeUnit.SECONDS)
                        .build()
                try {
                    val request =
                        Request
                            .Builder()
                            .url("$webUrl/.well-known/oscar.json")
                            .get()
                            .build()
                    client.newCall(request).execute().use { response ->
                        val body = response.body
                        if (response.code != 200 || body == null) return@withContext ServerDiscovery.Absent
                        if (!body.source().request(DISCOVERY_MAX_BYTES + 1)) {
                            val text = body.source().readUtf8()
                            val file = json.decodeFromString(DiscoveryFile.serializer(), text)
                            ServerDiscovery.Found(file.apiUrl)
                        } else {
                            ServerDiscovery.Absent
                        }
                    }
                } catch (e: IOException) {
                    ServerDiscovery.Absent
                } catch (e: SerializationException) {
                    ServerDiscovery.Absent
                } catch (e: IllegalArgumentException) {
                    ServerDiscovery.Absent
                }
            }

        private const val DISCOVERY_TIMEOUT_SECONDS = 10L
        private const val DISCOVERY_MAX_BYTES = 4096L

        private suspend fun <T> fetchPublic(
            url: String,
            deserializer: DeserializationStrategy<T>,
            http: OkHttpClient,
            io: CoroutineDispatcher,
        ): T {
            val raw =
                withContext(io) {
                    http
                        .newCall(
                            Request
                                .Builder()
                                .url(url)
                                .get()
                                .build(),
                        ).execute()
                        .use { response ->
                            RawResponse(response.code, response.body?.bytes() ?: ByteArray(0))
                        }
                }
            val text = raw.text()
            if (!raw.isSuccessful) throw ApiException(raw.code, errorMessage(text) ?: "Serverfehler (${raw.code})")
            return json.decodeFromString(deserializer, text)
        }

        private fun errorMessage(body: String): String? =
            runCatching {
                val element = json.parseToJsonElement(body)
                val obj = element as? JsonObject ?: return null
                (obj["error"] ?: obj["message"])?.let { (it as? JsonPrimitive)?.content }
            }.getOrNull()
    }
}

/** Backend address and a valid access token for loading map tiles. */
data class TileAccess(
    val baseUrl: String,
    val token: String,
)

/** `/.well-known/oscar.json` of the web app. */
@Serializable
private data class DiscoveryFile(
    @SerialName("apiUrl") val apiUrl: String? = null,
)
