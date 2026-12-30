package lu.osc.oscar.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import lu.osc.oscar.ui.theme.LocalOscarColors

/**
 * Surface card of the Oscar design: 14 dp radius, hairline border, padding 16, no shadow. The default
 * fill is translucent so the screen's watermark shows through; Compose has no live blur, so opacity only.
 */
@Composable
fun OscarCard(
    modifier: Modifier = Modifier,
    containerColor: Color = translucentCardColor(),
    border: BorderStroke? = BorderStroke(1.dp, LocalOscarColors.current.border),
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(14.dp),
        color = containerColor,
        border = border,
        tonalElevation = 0.dp,
        shadowElevation = 0.dp,
    ) {
        Column(Modifier.padding(contentPadding), content = content)
    }
}

/** Tune on device: dark mode should read lighter than the old opaque block while text keeps 4.5:1. */
private const val CARD_ALPHA_LIGHT = 0.80f
private const val CARD_ALPHA_DARK = 0.72f

@Composable
private fun translucentCardColor(): Color =
    MaterialTheme.colorScheme.surfaceContainer.copy(
        alpha = if (LocalOscarColors.current.isDark) CARD_ALPHA_DARK else CARD_ALPHA_LIGHT,
    )
