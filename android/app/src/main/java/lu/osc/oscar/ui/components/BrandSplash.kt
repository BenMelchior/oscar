package lu.osc.oscar.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import lu.osc.oscar.R
import lu.osc.oscar.ui.theme.OscarBrand

/** Full-screen brand splash shown while the stored session is restored. */
@Composable
fun BrandSplash(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier.fillMaxSize().background(OscarBrand.gradient),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_oscar_mark),
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.size(120.dp),
            )
            Text("Oscar", color = Color.White, style = MaterialTheme.typography.headlineLarge)
        }
        CircularProgressIndicator(
            color = Color.White,
            strokeWidth = 2.dp,
            modifier =
                Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 64.dp)
                    .size(24.dp),
        )
    }
}
