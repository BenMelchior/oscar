package lu.osc.oscar.domain

import lu.osc.oscar.data.model.InterventionListItem
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException

data class InterventionSection(
    val dateKey: String,
    val title: String,
    val items: List<InterventionListItem>,
)

/** Paging and UTC-day grouping of `mobile/src/screens/InterventionsScreen.tsx`. */
object InterventionGrouping {
    const val PAGE_SIZE = 25
    const val UNKNOWN_KEY = "unknown"

    private val sectionTitle = DateTimeFormatter.ofPattern("EEEE, dd.MM.yyyy", Formatters.locale)

    /** Keeps the first occurrence of every id across pages. */
    fun dedupe(items: List<InterventionListItem>): List<InterventionListItem> {
        val seen = HashSet<String>()
        return items.filter { seen.add(it.id) }
    }

    fun hasMore(
        loaded: Int,
        total: Int,
    ): Boolean = loaded < total

    /** UTC `yyyy-MM-dd` of the alarm, or [UNKNOWN_KEY]. */
    fun dateKey(alarmDatetime: String?): String =
        Formatters
            .parseInstant(alarmDatetime)
            ?.atOffset(ZoneOffset.UTC)
            ?.toLocalDate()
            ?.toString() ?: UNKNOWN_KEY

    fun formatSectionTitle(dateKey: String): String {
        if (dateKey == UNKNOWN_KEY) return "Ohne Datum"
        return try {
            LocalDate.parse(dateKey).format(sectionTitle)
        } catch (e: DateTimeParseException) {
            "Ohne Datum"
        }
    }

    fun formatInterventionTime(
        alarmDatetime: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String = Formatters.formatTime(alarmDatetime, zone)

    /** Newest first; items without a parsable date sort last and share the "Ohne Datum" section. */
    fun sections(items: List<InterventionListItem>): List<InterventionSection> {
        val sorted = dedupe(items).sortedByDescending { Formatters.epochMillis(it.alarmDatetime) ?: Long.MIN_VALUE }
        val grouped = LinkedHashMap<String, MutableList<InterventionListItem>>()
        for (item in sorted) grouped.getOrPut(dateKey(item.alarmDatetime)) { mutableListOf() } += item
        return grouped.map { (key, list) -> InterventionSection(key, formatSectionTitle(key), list) }
    }
}
