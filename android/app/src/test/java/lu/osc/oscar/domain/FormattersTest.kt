package lu.osc.oscar.domain

import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.ZoneId

class FormattersTest {
    private val zone = ZoneId.of("Europe/Luxembourg")

    @Test
    fun activityTimeRangeOnOneDayShowsOnlyTheEndTime() {
        assertEquals(
            "Fr, 23.10.2026 19:00 – 21:00",
            Formatters.formatActivityTimeRange("2026-10-23T17:00:00Z", "2026-10-23T19:00:00Z", zone),
        )
    }

    @Test
    fun activityTimeRangeAcrossDaysShowsBothTimestamps() {
        assertEquals(
            "Fr, 23.10.2026 19:00 – Sa, 24.10.2026 09:00",
            Formatters.formatActivityTimeRange("2026-10-23T17:00:00Z", "2026-10-24T07:00:00Z", zone),
        )
    }
}
