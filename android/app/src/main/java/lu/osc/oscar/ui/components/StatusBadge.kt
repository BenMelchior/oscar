package lu.osc.oscar.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.util.Locale

/** Shift status pill (COMPLETE / PARTIAL / DEGRADED / INCOMPLETE / EMPTY); unknown values use the EMPTY tone. */
@Composable
fun StatusBadge(
    status: String,
    modifier: Modifier = Modifier,
) {
    val normalized = status.trim().uppercase(Locale.ROOT)
    val tones = LocalOscarColors.current.badgeTones
    val tone = tones[normalized] ?: tones.getValue("EMPTY")
    Text(
        text = normalized,
        color = tone.text,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.2.sp,
        modifier =
            modifier
                .background(tone.background, RoundedCornerShape(999.dp))
                .padding(horizontal = 8.dp, vertical = 3.dp),
    )
}
