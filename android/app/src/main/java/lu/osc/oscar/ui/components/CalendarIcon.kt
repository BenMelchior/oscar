package lu.osc.oscar.ui.components

import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Celebration
import androidx.compose.material.icons.outlined.DirectionsCar
import androidx.compose.material.icons.outlined.EmojiEvents
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material.icons.outlined.Flight
import androidx.compose.material.icons.outlined.Group
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.LocalFireDepartment
import androidx.compose.material.icons.outlined.MedicalServices
import androidx.compose.material.icons.outlined.Place
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.School
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material.icons.outlined.Work
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import lu.osc.oscar.domain.CalendarAppearance

/** The 17 calendar icon ids mapped onto Material symbols (`CalendarIcon.tsx` uses Lucide). */
fun calendarIconVector(id: String): ImageVector =
    when (CalendarAppearance.normalizeIcon(id)) {
        "calendar-days" -> Icons.Outlined.CalendarMonth
        "briefcase" -> Icons.Outlined.Work
        "users" -> Icons.Outlined.Group
        "home" -> Icons.Outlined.Home
        "car" -> Icons.Outlined.DirectionsCar
        "plane" -> Icons.Outlined.Flight
        "heart" -> Icons.Outlined.FavoriteBorder
        "stethoscope" -> Icons.Outlined.MedicalServices
        "graduation-cap" -> Icons.Outlined.School
        "wrench" -> Icons.Outlined.Build
        "flame" -> Icons.Outlined.LocalFireDepartment
        "star" -> Icons.Outlined.StarOutline
        "trophy" -> Icons.Outlined.EmojiEvents
        "party-popper" -> Icons.Outlined.Celebration
        "map-pin" -> Icons.Outlined.Place
        "clock" -> Icons.Outlined.Schedule
        else -> Icons.Outlined.CalendarToday
    }

/** `#RRGGBB` (or anything else → default blue) as a Compose color. */
fun calendarColor(hex: String?): Color = Color(CalendarAppearance.argb(hex))

@Composable
fun CalendarIcon(
    icon: String,
    color: Color,
    size: Int = 14,
    modifier: Modifier = Modifier,
) {
    Icon(
        imageVector = calendarIconVector(icon),
        contentDescription = null,
        tint = color,
        modifier = modifier.size(size.dp),
    )
}
