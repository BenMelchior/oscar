package lu.osc.oscar.domain

import java.util.Locale

/** Port of `frontend/src/lib/kiosk-calendar-appearance.ts` — ids must match the backend allowlist. */
object CalendarAppearance {
    val ICON_IDS: List<String> =
        listOf(
            "calendar",
            "calendar-days",
            "briefcase",
            "users",
            "home",
            "car",
            "plane",
            "heart",
            "stethoscope",
            "graduation-cap",
            "wrench",
            "flame",
            "star",
            "trophy",
            "party-popper",
            "map-pin",
            "clock",
        )

    const val DEFAULT_COLOR = "#3b82f6"
    const val DEFAULT_ICON = "calendar"

    private val hexColor = Regex("^#[0-9A-Fa-f]{6}$")

    fun normalizeColor(value: String?): String {
        val v = value?.trim().orEmpty()
        return if (hexColor.matches(v)) v else DEFAULT_COLOR
    }

    fun normalizeIcon(value: String?): String {
        val id = value?.trim()?.lowercase(Locale.ROOT).orEmpty()
        return if (id in ICON_IDS) id else DEFAULT_ICON
    }

    /** `#RRGGBB` → opaque ARGB. */
    fun argb(color: String?): Long {
        val hex = normalizeColor(color).substring(1)
        return 0xFF000000L or hex.toLong(16)
    }
}
