package lu.osc.oscar.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lu.osc.oscar.data.model.RosterAssignment
import lu.osc.oscar.domain.abbreviateName
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.util.Locale

enum class AssignmentVariant { LIST, DETAIL }

/** `RosterAssignmentLabel.tsx`: abbreviated name, barracked (house) and professional (shield) markers. */
@Composable
fun RosterAssignmentLabel(
    assignment: RosterAssignment,
    currentUserHandle: String?,
    variant: AssignmentVariant = AssignmentVariant.LIST,
    modifier: Modifier = Modifier,
) {
    val abbrev = abbreviateName(assignment.userDisplayName)
    if (abbrev.isEmpty()) return
    val isCurrentUser =
        !currentUserHandle.isNullOrEmpty() &&
            assignment.userHandle?.uppercase(Locale.ROOT) == currentUserHandle.uppercase(Locale.ROOT)

    val colors = MaterialTheme.colorScheme
    val iconColor = if (isCurrentUser) colors.primary else colors.onSurfaceVariant
    val nameColor =
        when {
            isCurrentUser -> colors.primary
            variant == AssignmentVariant.DETAIL -> colors.onSurface
            else -> colors.onSurfaceVariant
        }

    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        modifier =
            if (isCurrentUser) {
                modifier
                    .background(LocalOscarColors.current.primarySoft, RoundedCornerShape(6.dp))
                    .padding(horizontal = 6.dp, vertical = 2.dp)
            } else {
                modifier
            },
    ) {
        if (assignment.isBarracked == true && assignment.asProfessional != true) {
            Icon(Icons.Outlined.Home, contentDescription = "Caserné", tint = iconColor, modifier = Modifier.size(12.dp))
        }
        if (assignment.asProfessional == true) {
            Icon(
                Icons.Outlined.Shield,
                contentDescription = "Professionnel",
                tint = iconColor,
                modifier = Modifier.size(12.dp),
            )
        }
        Text(
            abbrev,
            color = nameColor,
            fontSize = 12.sp,
            lineHeight = 16.sp,
            fontWeight = if (isCurrentUser) FontWeight.Bold else FontWeight.Medium,
        )
    }
}
