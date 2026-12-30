package lu.osc.oscar.domain

import lu.osc.oscar.data.model.AlarmResponseCounts
import lu.osc.oscar.data.model.PendingAlarmResponse
import kotlin.math.roundToLong

/** `responseRate` of `frontend/src/lib/alarm-responses-api.ts`. */
data class ResponseRate(
    val answered: Int,
    val eligible: Int,
    val percent: Int,
) {
    /** "{answered} / {eligible} Rückmeldungen · {pct} %". */
    val label: String get() = "$answered / $eligible Rückmeldungen · $percent %"

    /** 0…1 for a progress bar. */
    val fraction: Float get() = if (eligible == 0) 0f else (answered.toFloat() / eligible).coerceIn(0f, 1f)
}

/**
 * Client-side logic of the feedback rounds (Rückmeldung), shared by the overlay, the dashboard
 * box and the intervention page. The rate denominator is `eligible`, which includes the on-duty
 * crew (they count as "coming").
 */
object AlarmResponseRounds {
    fun responseRate(counts: AlarmResponseCounts): ResponseRate {
        val answered = counts.eligible - counts.noAnswer
        // Math.round in JS rounds .5 up; roundToLong does the same for non-negative values.
        val percent = if (counts.eligible == 0) 0 else (answered * 100.0 / counts.eligible).roundToLong().toInt()
        return ResponseRate(answered = answered, eligible = counts.eligible, percent = percent)
    }

    /** Rounds whose window is still open at [nowMs]; an unparseable deadline counts as closed. */
    fun open(
        items: List<PendingAlarmResponse>,
        nowMs: Long,
    ): List<PendingAlarmResponse> = items.filter { (Formatters.epochMillis(it.respondUntil) ?: 0L) > nowMs }

    /**
     * The round the overlay asks about: the first unanswered open one (the list is newest
     * first), skipping [skip] (rounds the overlay already closed, e.g. after a 409).
     */
    fun nextUnanswered(
        items: List<PendingAlarmResponse>,
        nowMs: Long,
        skip: Set<String> = emptySet(),
    ): PendingAlarmResponse? = open(items, nowMs).firstOrNull { it.myAnswer == null && it.alarmId !in skip }

    /** Whole seconds left until [respondUntil], never negative. */
    fun secondsLeft(
        respondUntil: String,
        nowMs: Long,
    ): Long = (((Formatters.epochMillis(respondUntil) ?: nowMs) - nowMs).coerceAtLeast(0L) + 999L) / 1000L

    /** "m:ss" (or "h:mm:ss") countdown text. */
    fun formatCountdown(seconds: Long): String {
        val h = seconds / 3600
        val m = (seconds % 3600) / 60
        val s = seconds % 60
        return if (h > 0) "%d:%02d:%02d".format(h, m, s) else "%d:%02d".format(m, s)
    }
}
