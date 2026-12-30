package lu.osc.oscar.ui.components

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import lu.osc.oscar.ui.theme.LocalOscarColors

/** Round avatar from the bytes `GET /api/auth/me/avatar` returned, or the person glyph. */
@Composable
fun AvatarImage(
    bytes: ByteArray?,
    size: Int,
    modifier: Modifier = Modifier,
) {
    val bitmap =
        remember(bytes) {
            bytes?.let { runCatching { BitmapFactory.decodeByteArray(it, 0, it.size) }.getOrNull() }
        }
    Box(
        modifier =
            modifier
                .size(size.dp)
                .clip(CircleShape)
                .background(LocalOscarColors.current.fill),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = "Profilbild",
                contentScale = ContentScale.Crop,
                modifier = Modifier.size(size.dp),
            )
        } else {
            Icon(
                Icons.Outlined.Person,
                contentDescription = "Profil",
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size((size * 0.6f).dp),
            )
        }
    }
}
