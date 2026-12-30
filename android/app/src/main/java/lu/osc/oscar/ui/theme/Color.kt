package lu.osc.oscar.ui.theme

import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color

// Oscar brand palette (shared with frontend/src/index.css and ios/Oscar/Theme), as Material 3 roles.

/** The three gradient stops of the app icon. */
object OscarBrand {
    val Deep = Color(0xFF0047DD)
    val Blue = Color(0xFF0B6CF0)
    val Sky = Color(0xFF55CAFE)
    val gradient: Brush = Brush.linearGradient(listOf(Deep, Blue, Sky))
}

object LightColors {
    val Background = Color(0xFFF4F6FB)
    val Surface = Color(0xFFFFFFFF)
    val SurfaceMuted = Color(0xFFEEF2F8)
    val TextPrimary = Color(0xFF0B1220)
    val TextSecondary = Color(0xFF526079)
    val Border = Color(0xFFDEE4EE)
    val Separator = Border
    val Primary = OscarBrand.Blue
    val PrimarySoft = Color(0xFFE8F0FE)
    val Danger = Color(0xFFFF3B30)
    val DangerSoft = Color(0x1FFF3B30)
    val Fill = Color(0xFFE3E8F2)
    val TabInactive = Color(0xFF7C8AA5)
}

object DarkColors {
    val Background = Color(0xFF0A1020)
    val Surface = Color(0xFF111A2E)
    val SurfaceMuted = Color(0xFF1A2540)
    val TextPrimary = Color(0xFFEEF2FA)
    val TextSecondary = Color(0xFF9AA8C2)
    val Border = Color(0xFF223050)
    val Separator = Border
    val Primary = Color(0xFF3B8AF9)
    val PrimarySoft = Color(0xFF15294A)
    val Danger = Color(0xFFFF453A)
    val DangerSoft = Color(0x2EFF453A)
    val Fill = Color(0xFF1F2B47)
    val TabInactive = Color(0xFF7C8AA5)
}

/** Status badge tones of `components/ui/StatusBadge.tsx`. */
object BadgeTones {
    data class Tone(
        val background: Color,
        val text: Color,
    )

    val light: Map<String, Tone> =
        mapOf(
            "COMPLETE" to Tone(Color(0xFF16A34A), Color.White),
            "PARTIAL" to Tone(Color(0xFF0891B2), Color.White),
            "DEGRADED" to Tone(Color(0xFF2563EB), Color.White),
            "INCOMPLETE" to Tone(Color(0xFFD97706), Color.White),
            "EMPTY" to Tone(Color(0xFFDC2626), Color.White),
        )

    val dark: Map<String, Tone> =
        mapOf(
            "COMPLETE" to Tone(Color(0xFF166534), Color(0xFFDCFCE7)),
            "PARTIAL" to Tone(Color(0xFF155E75), Color(0xFFCFFAFE)),
            "DEGRADED" to Tone(Color(0xFF1E3A8A), Color(0xFFDBEAFE)),
            "INCOMPLETE" to Tone(Color(0xFF78350F), Color(0xFFFEF3C7)),
            "EMPTY" to Tone(Color(0xFF7F1D1D), Color(0xFFFEE2E2)),
        )
}
