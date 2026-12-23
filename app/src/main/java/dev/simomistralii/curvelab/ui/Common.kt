package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun Panel(modifier: Modifier = Modifier, accent: Color = Mint, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .background(Ink2)
            .padding(16.dp),
        content = content
    )
}

@Composable
fun SectionTitle(text: String, trailing: String? = null) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(text, style = MaterialTheme.typography.titleMedium, color = Paper)
        if (trailing != null) {
            Text(trailing, style = MaterialTheme.typography.labelMedium, color = Mint)
        }
    }
    Spacer(Modifier.height(6.dp))
}

@Composable
fun Mono(text: String, size: Int = 12, color: Color = Paper) {
    Text(text, fontFamily = FontFamily.Monospace, fontSize = size.sp, color = color)
}

@Composable
fun Label(text: String, color: Color = Color(0xFF9FB0C3)) {
    Text(text, style = MaterialTheme.typography.labelMedium, color = color)
}

@Composable
fun KeyValue(k: String, v: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        Text(k, modifier = Modifier.width(88.dp), style = MaterialTheme.typography.labelMedium,
            color = Color(0xFF9FB0C3))
        Text(v, style = MaterialTheme.typography.bodyMedium, color = Paper, fontWeight = FontWeight.Medium)
    }
}

@Composable
fun HonestyCard(title: String, body: String, accent: Color = Amber) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(accent.copy(alpha = 0.12f))
            .padding(14.dp)
    ) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = accent)
        Spacer(Modifier.height(4.dp))
        Text(body, style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f))
    }
}
