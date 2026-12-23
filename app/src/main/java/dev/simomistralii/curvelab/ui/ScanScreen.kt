package dev.simomistralii.curvelab.ui

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.google.zxing.BinaryBitmap
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import java.util.concurrent.Executors

/**
 * Camera scanning with an embedded ZXing decoder: no Google Play Services, no
 * network, nothing sent anywhere. The permission is asked at the moment it is
 * used and the screen says why in one line. Refusing it leaves pasting intact.
 */
@Composable
fun ScanScreen(onResult: (String) -> Unit, onClose: () -> Unit) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var granted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        )
    }
    var error by remember { mutableStateOf<String?>(null) }
    var found by remember { mutableStateOf<String?>(null) }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> granted = ok }

    LaunchedEffect(Unit) {
        if (!granted) ask.launch(Manifest.permission.CAMERA)
    }

    Column(Modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(tr("Scan an address", "Scanner une adresse", "امسح عنوانًا"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("The camera is used only to read the QR code on this screen. Nothing is recorded or sent.",
                "La caméra sert uniquement à lire le QR code affiché ici. Rien n'est enregistré ni envoyé.",
                "الكاميرا تُستخدم فقط لقراءة رمز QR في هذه الشاشة. لا شيء يُسجَّل أو يُرسل."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        if (!granted) {
            HonestyCard(
                tr("Camera permission refused", "Autorisation caméra refusée", "تم رفض إذن الكاميرا"),
                tr("Pasting still works and every other screen is unaffected. You can grant the permission later from system settings.",
                    "Le collage fonctionne toujours et les autres écrans ne changent pas. Vous pouvez accorder l'autorisation plus tard dans les réglages.",
                    "اللصق لا يزال يعمل وكل الشاشات الأخرى كما هي. ويمكنك منح الإذن لاحقًا من إعدادات النظام."),
                Amber
            )
            Button(onClick = { ask.launch(Manifest.permission.CAMERA) }) {
                Text(tr("Ask again", "Redemander", "اطلب مرة أخرى"))
            }
        } else {
            AndroidView(
                modifier = Modifier.fillMaxWidth().height(360.dp),
                factory = { ctx ->
                    val view = PreviewView(ctx)
                    val executor = Executors.newSingleThreadExecutor()
                    val providerFuture = ProcessCameraProvider.getInstance(ctx)
                    providerFuture.addListener({
                        runCatching {
                            val provider = providerFuture.get()
                            val preview = Preview.Builder().build().also { it.setSurfaceProvider(view.surfaceProvider) }
                            val analysis = ImageAnalysis.Builder()
                                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                                .build()
                            analysis.setAnalyzer(executor) { proxy: ImageProxy ->
                                if (found == null) {
                                    runCatching {
                                        val data = yPlane(proxy)
                                        val source = PlanarYUVLuminanceSource(
                                            data, proxy.width, proxy.height, 0, 0, proxy.width, proxy.height, false
                                        )
                                        val result = MultiFormatReader().decode(BinaryBitmap(HybridBinarizer(source)))
                                        found = result.text
                                    }.onFailure { /* no code in this frame is the normal case */ }
                                }
                                proxy.close()
                            }
                            provider.unbindAll()
                            provider.bindToLifecycle(
                                lifecycleOwner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis
                            )
                        }.onFailure { error = it.message }
                    }, ContextCompat.getMainExecutor(ctx))
                    view
                }
            )

            error?.let { HonestyCard(tr("Camera unavailable", "Caméra indisponible", "الكاميرا غير متاحة"), it, Rose) }

            found?.let { text ->
                Panel(accent = Mint) {
                    SectionTitle(tr("Read", "Lu", "قُرئ"))
                    Ltr { Mono(text, 11) }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = { onResult(text) }) { Text(tr("Use it", "Utiliser", "استخدمه")) }
                        OutlinedButton(onClick = { found = null }) { Text(tr("Scan again", "Scanner encore", "امسح مجددًا")) }
                    }
                }
            }
        }

        OutlinedButton(onClick = onClose) { Text(tr("Back to pasting", "Revenir au collage", "العودة إلى اللصق")) }
    }
}

private fun yPlane(proxy: ImageProxy): ByteArray {
    val buffer = proxy.planes[0].buffer
    val bytes = ByteArray(buffer.remaining())
    buffer.get(bytes)
    return bytes
}
