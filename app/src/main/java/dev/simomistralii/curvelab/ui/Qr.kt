package dev.simomistralii.curvelab.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.unit.dp
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel

/**
 * A QR code of a string, drawn on the device.
 *
 * The app already carried zxing to read a QR code on the Scan screen and could
 * not draw one, so an address could come in off a screen and never go back out
 * to another device except by copying the text by hand. The writer is the same
 * library, so nothing new is linked in and no image is fetched.
 *
 * Addresses only. A QR code of anything secret would be the one thing this app
 * argues against, so no screen passes it a private key: there is none in the
 * app to pass.
 */
private fun encode(value: String, size: Int, dark: Int, light: Int): Bitmap? = runCatching {
    val hints = mapOf(
        // M corrects about 15 % of the symbol, which survives a phone screen
        // photographed by another phone. H would make the modules smaller.
        EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M,
        EncodeHintType.MARGIN to 1,
        EncodeHintType.CHARACTER_SET to "UTF-8",
    )
    val matrix = QRCodeWriter().encode(value, BarcodeFormat.QR_CODE, size, size, hints)
    val bmp = Bitmap.createBitmap(matrix.width, matrix.height, Bitmap.Config.ARGB_8888)
    val row = IntArray(matrix.width)
    for (y in 0 until matrix.height) {
        for (x in 0 until matrix.width) row[x] = if (matrix[x, y]) dark else light
        bmp.setPixels(row, 0, matrix.width, 0, y, matrix.width, 1)
    }
    bmp
}.getOrNull()

/**
 * The code on a white field whatever the theme is, because a reader needs the
 * contrast and a dark-on-dark code does not scan.
 */
@Composable
fun QrDialog(value: String, title: String, onDismiss: () -> Unit) {
    val bmp = remember(value) {
        encode(value, 720, android.graphics.Color.BLACK, android.graphics.Color.WHITE)
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                if (bmp == null) {
                    Text(
                        tr("This text is too long for one QR code.",
                            "Ce texte est trop long pour un seul QR code.",
                            "هذا النص أطول من أن يسعه رمز QR واحد."),
                        style = MaterialTheme.typography.bodySmall, color = Rose
                    )
                } else {
                    Surface(color = androidx.compose.ui.graphics.Color.White, shape = MaterialTheme.shapes.medium) {
                        Image(
                            painter = BitmapPainter(bmp.asImageBitmap()),
                            contentDescription = tr("QR code", "QR code", "رمز QR"),
                            modifier = Modifier.size(240.dp).padding(10.dp)
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    Ltr { Mono(value, 10) }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        tr("Drawn here from the text above. Nothing was fetched and nothing was sent.",
                            "Dessiné ici à partir du texte ci-dessus. Rien n'a été récupéré ni envoyé.",
                            "مرسوم هنا من النص أعلاه. لم يُجلب شيء ولم يُرسل شيء."),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text(tr("Close", "Fermer", "إغلاق")) } }
    )
}
