package lu.osc.oscar.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.min
import lu.osc.oscar.R
import lu.osc.oscar.ui.theme.LocalOscarColors

private const val LIGHT_WATERMARK_ALPHA = 0.11f
private const val DARK_WATERMARK_ALPHA = 0.14f

/**
 * The dashboard look behind every screen: the brand background with the hydrant glyph, large
 * and faint, centred on the end edge so only its start half shows. Sits outside the NavHost, so
 * the watermark stays put during navigation while screens and cards move over it.
 */
@Composable
fun OscarBackground(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        Watermark()
        // What the replaced `Surface` provided; transparent Scaffolds inherit it.
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurface) {
            content()
        }
    }
}

@Composable
private fun Watermark() {
    // The resolved app theme, so the in-app light/dark override switches the alpha too.
    val alpha = if (LocalOscarColors.current.isDark) DARK_WATERMARK_ALPHA else LIGHT_WATERMARK_ALPHA
    BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
        val side = min(maxWidth * 1.2f, maxHeight * 0.85f)
        Icon(
            painter = painterResource(R.drawable.ic_oscar_mark),
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary.copy(alpha = alpha),
            modifier =
                Modifier.layout { measurable, constraints ->
                    val sidePx = side.roundToPx()
                    val placeable = measurable.measure(Constraints.fixed(sidePx, sidePx))
                    layout(constraints.maxWidth, constraints.maxHeight) {
                        placeable.place(constraints.maxWidth - sidePx / 2, (constraints.maxHeight - sidePx) / 2)
                    }
                },
        )
    }
}
