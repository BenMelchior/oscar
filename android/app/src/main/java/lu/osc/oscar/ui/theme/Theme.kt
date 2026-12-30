package lu.osc.oscar.ui.theme

import android.app.Activity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import lu.osc.oscar.data.AppTheme

/** Colors Material 3 has no role for (soft fills, separators, badge tones). */
data class OscarExtraColors(
    val primarySoft: Color,
    val dangerSoft: Color,
    val fill: Color,
    val separator: Color,
    val border: Color,
    val surfaceMuted: Color,
    val tabInactive: Color,
    val badgeTones: Map<String, BadgeTones.Tone>,
    val isDark: Boolean,
)

val LocalOscarColors =
    compositionLocalOf {
        OscarExtraColors(
            primarySoft = LightColors.PrimarySoft,
            dangerSoft = LightColors.DangerSoft,
            fill = LightColors.Fill,
            separator = LightColors.Separator,
            border = LightColors.Border,
            surfaceMuted = LightColors.SurfaceMuted,
            tabInactive = LightColors.TabInactive,
            badgeTones = BadgeTones.light,
            isDark = false,
        )
    }

private val LightScheme =
    lightColorScheme(
        primary = LightColors.Primary,
        onPrimary = Color.White,
        primaryContainer = LightColors.PrimarySoft,
        onPrimaryContainer = LightColors.Primary,
        secondary = LightColors.Primary,
        onSecondary = Color.White,
        // Selected nav-bar / drawer items, segmented buttons and chips; unset, Material falls
        // back to its baseline purple.
        secondaryContainer = LightColors.PrimarySoft,
        onSecondaryContainer = LightColors.Primary,
        background = LightColors.Background,
        onBackground = LightColors.TextPrimary,
        surface = LightColors.Background,
        onSurface = LightColors.TextPrimary,
        surfaceVariant = LightColors.SurfaceMuted,
        onSurfaceVariant = LightColors.TextSecondary,
        surfaceContainer = LightColors.Surface,
        surfaceContainerLow = LightColors.Surface,
        surfaceContainerLowest = LightColors.Surface,
        surfaceContainerHigh = LightColors.SurfaceMuted,
        surfaceContainerHighest = LightColors.SurfaceMuted,
        error = LightColors.Danger,
        onError = Color.White,
        errorContainer = LightColors.DangerSoft,
        onErrorContainer = LightColors.Danger,
        outline = LightColors.Border,
        outlineVariant = LightColors.Border,
    )

private val DarkScheme =
    darkColorScheme(
        primary = DarkColors.Primary,
        onPrimary = Color.White,
        primaryContainer = DarkColors.PrimarySoft,
        onPrimaryContainer = DarkColors.Primary,
        secondary = DarkColors.Primary,
        onSecondary = Color.White,
        secondaryContainer = DarkColors.PrimarySoft,
        onSecondaryContainer = DarkColors.Primary,
        background = DarkColors.Background,
        onBackground = DarkColors.TextPrimary,
        surface = DarkColors.Background,
        onSurface = DarkColors.TextPrimary,
        surfaceVariant = DarkColors.SurfaceMuted,
        onSurfaceVariant = DarkColors.TextSecondary,
        surfaceContainer = DarkColors.Surface,
        surfaceContainerLow = DarkColors.Surface,
        surfaceContainerLowest = DarkColors.Surface,
        surfaceContainerHigh = DarkColors.SurfaceMuted,
        surfaceContainerHighest = DarkColors.SurfaceMuted,
        error = DarkColors.Danger,
        onError = Color.White,
        errorContainer = DarkColors.DangerSoft,
        onErrorContainer = DarkColors.Danger,
        outline = DarkColors.Border,
        outlineVariant = DarkColors.Border,
    )

/** Explicit light/dark schemes; dynamic color is off so the app keeps the Oscar brand palette everywhere. */
@Composable
fun OscarTheme(
    theme: AppTheme,
    content: @Composable () -> Unit,
) {
    val dark =
        when (theme) {
            AppTheme.LIGHT -> false
            AppTheme.DARK -> true
            AppTheme.SYSTEM -> isSystemInDarkTheme()
        }
    val extras =
        if (dark) {
            OscarExtraColors(
                primarySoft = DarkColors.PrimarySoft,
                dangerSoft = DarkColors.DangerSoft,
                fill = DarkColors.Fill,
                separator = DarkColors.Separator,
                border = DarkColors.Border,
                surfaceMuted = DarkColors.SurfaceMuted,
                tabInactive = DarkColors.TabInactive,
                badgeTones = BadgeTones.dark,
                isDark = true,
            )
        } else {
            OscarExtraColors(
                primarySoft = LightColors.PrimarySoft,
                dangerSoft = LightColors.DangerSoft,
                fill = LightColors.Fill,
                separator = LightColors.Separator,
                border = LightColors.Border,
                surfaceMuted = LightColors.SurfaceMuted,
                tabInactive = LightColors.TabInactive,
                badgeTones = BadgeTones.light,
                isDark = false,
            )
        }

    val view = LocalView.current
    if (!view.isInEditMode) {
        SideEffect {
            val window = (view.context as? Activity)?.window ?: return@SideEffect
            WindowCompat.getInsetsController(window, view).isAppearanceLightStatusBars = !dark
            WindowCompat.getInsetsController(window, view).isAppearanceLightNavigationBars = !dark
        }
    }

    androidx.compose.runtime.CompositionLocalProvider(LocalOscarColors provides extras) {
        MaterialTheme(
            colorScheme = if (dark) DarkScheme else LightScheme,
            typography = OscarTypography,
            content = content,
        )
    }
}
