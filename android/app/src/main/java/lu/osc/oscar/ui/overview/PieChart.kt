package lu.osc.oscar.ui.overview

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import lu.osc.oscar.domain.InterventionPieSlice
import lu.osc.oscar.ui.components.calendarColor

/** Full pie from the slice angles of `InterventionStatsChart.buildSlices` (0° = 12 o'clock). */
@Composable
fun PieChart(
    slices: List<InterventionPieSlice>,
    modifier: Modifier = Modifier,
    size: Dp = 220.dp,
    radius: Dp = 92.dp,
) {
    Canvas(modifier = modifier.size(size)) {
        val r = radius.toPx()
        val center = Offset(this.size.width / 2f, this.size.height / 2f)
        val topLeft = Offset(center.x - r, center.y - r)
        val arcSize = Size(r * 2, r * 2)
        slices.forEach { slice ->
            val sweep = (slice.endAngle - slice.startAngle).toFloat()
            drawArc(
                color = calendarColor(slice.color),
                startAngle = slice.startAngle.toFloat() - 90f,
                sweepAngle = if (sweep >= 359.999f) 360f else sweep,
                useCenter = true,
                topLeft = topLeft,
                size = arcSize,
            )
        }
    }
}
