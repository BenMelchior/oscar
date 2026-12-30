package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RecurrenceFreq
import lu.osc.oscar.data.model.RecurrenceRule
import lu.osc.oscar.data.model.RecurrenceWeekday
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** Port of `frontend/src/lib/recurrence.ts`. */
object Recurrence {
    val WEEKDAYS: List<RecurrenceWeekday> = RecurrenceWeekday.entries

    val WEEKDAY_LABELS: Map<RecurrenceWeekday, String> =
        mapOf(
            RecurrenceWeekday.MO to "Mo",
            RecurrenceWeekday.TU to "Di",
            RecurrenceWeekday.WE to "Mi",
            RecurrenceWeekday.TH to "Do",
            RecurrenceWeekday.FR to "Fr",
            RecurrenceWeekday.SA to "Sa",
            RecurrenceWeekday.SU to "So",
        )

    val FREQ_LABELS: Map<RecurrenceFreq, String> =
        mapOf(
            RecurrenceFreq.DAILY to "Täglich",
            RecurrenceFreq.WEEKLY to "Wöchentlich",
            RecurrenceFreq.MONTHLY to "Monatlich",
            RecurrenceFreq.YEARLY to "Jährlich",
        )

    private val UNIT_PLURAL: Map<RecurrenceFreq, String> =
        mapOf(
            RecurrenceFreq.DAILY to "Tage",
            RecurrenceFreq.WEEKLY to "Wochen",
            RecurrenceFreq.MONTHLY to "Monate",
            RecurrenceFreq.YEARLY to "Jahre",
        )

    private val dayMonth = DateTimeFormatter.ofPattern("dd.MM.", Formatters.locale)
    private val fullDate = DateTimeFormatter.ofPattern("dd.MM.yyyy", Formatters.locale)

    /** Monday-first weekday id of a local date. */
    fun weekdayOf(day: LocalDate): RecurrenceWeekday = WEEKDAYS[day.dayOfWeek.value - 1]

    fun defaultRule(
        freq: RecurrenceFreq,
        start: LocalDate,
    ): RecurrenceRule =
        RecurrenceRule(
            freq = freq,
            interval = 1,
            byWeekday = if (freq == RecurrenceFreq.WEEKLY) listOf(weekdayOf(start)) else emptyList(),
            until = null,
            count = null,
        )

    /** German one-liner such as "Alle 2 Wochen am Mo, Mi · bis 31.12.2026". */
    fun describe(
        rule: RecurrenceRule,
        start: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String {
        var base =
            if (rule.interval <= 1) {
                FREQ_LABELS.getValue(rule.freq)
            } else {
                "Alle ${rule.interval} ${UNIT_PLURAL.getValue(rule.freq)}"
            }
        when (rule.freq) {
            RecurrenceFreq.WEEKLY -> {
                val days =
                    rule.byWeekday
                        .ifEmpty { listOf(weekdayOf(start)) }
                        .joinToString(", ") { WEEKDAY_LABELS.getValue(it) }
                base += " am $days"
            }

            RecurrenceFreq.MONTHLY -> {
                base += " am ${start.dayOfMonth}."
            }

            RecurrenceFreq.YEARLY -> {
                base += " am ${start.format(dayMonth)}"
            }

            RecurrenceFreq.DAILY -> {
                Unit
            }
        }
        val until = rule.until?.let { Formatters.zoned(it, zone) }
        if (until != null) {
            base += " · bis ${until.toLocalDate().format(fullDate)}"
        } else if (rule.count != null && rule.count > 0) {
            base += " · ${rule.count} ${if (rule.count == 1) "Termin" else "Termine"}"
        }
        return base
    }
}
