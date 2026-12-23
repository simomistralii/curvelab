package dev.simomistralii.curvelab.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.FlashlightOff
import androidx.compose.material.icons.filled.FlashlightOn
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import java.util.concurrent.Executors

/**
 * Camera scanning with an embedded ZXing decoder: no Google Play Services, no
 * network, nothing sent anywhere. The permission is asked at the moment it is
 * used and the screen says why in one line. Refusing it leaves pasting intact.
 *
 * Two things were wrong in 0.2.0. The manifest did not declare CAMERA, so the
 * request below was refused by Android without showing a dialog and the screen
 * was stuck on "permission refused" for good. And the decoder stopped at the
 * first code it read, so pointing the phone at a second QR code did nothing
 * until the screen was reset by hand. It now keeps reading, frame after frame,
 * and stops only when it is paused or the screen goes away.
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
    var asked by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var found by remember { mutableStateOf<String?>(null) }
    var reads by remember { mutableIntStateOf(0) }
    var paused by remember { mutableStateOf(false) }
    var torch by remember { mutableStateOf(false) }
    var camera by remember { mutableStateOf<Camera?>(null) }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        granted = ok
        asked = true
    }

    LaunchedEffect(Unit) {
        if (!granted) ask.launch(Manifest.permission.CAMERA)
    }

    // The analyser runs on its own thread and the provider holds the camera, so
    // both are released when the screen goes away rather than left running.
    val executor = remember { Executors.newSingleThreadExecutor() }
    DisposableEffect(Unit) {
        onDispose {
            runCatching { ProcessCameraProvider.getInstance(context).get().unbindAll() }
            executor.shutdown()
        }
    }
    LaunchedEffect(torch) { runCatching { camera?.cameraControl?.enableTorch(torch) } }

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
                tr("Pasting still works and every other screen is unaffected. Android stops asking after two refusals, and then only system settings can grant it.",
                    "Le collage fonctionne toujours et les autres écrans ne changent pas. Android cesse de demander après deux refus ; seuls les réglages du système peuvent alors l'accorder.",
                    "اللصق لا يزال يعمل وكل الشاشات الأخرى كما هي. ويتوقّف أندرويد عن السؤال بعد رفضين، فلا يمنحه بعدها إلا إعدادات النظام."),
                Amber
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { ask.launch(Manifest.permission.CAMERA) }) {
                    Text(tr("Ask again", "Redemander", "اطلب مرة أخرى"))
                }
                if (asked) {
                    OutlinedButton(onClick = {
                        runCatching {
                            context.startActivity(
                                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                    Uri.fromParts("package", context.packageName, null))
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                            )
                        }
                    }) { Text(tr("Open settings", "Ouvrir les réglages", "افتح الإعدادات")) }
                }
            }
        } else {
            Box(Modifier.fillMaxWidth().height(340.dp).clip(RoundedCornerShape(20.dp))) {
                AndroidView(
                    modifier = Modifier.matchParentSize(),
                    factory = { ctx ->
                        val view = PreviewView(ctx).apply {
                            scaleType = PreviewView.ScaleType.FILL_CENTER
                        }
                        val providerFuture = ProcessCameraProvider.getInstance(ctx)
                        providerFuture.addListener({
                            runCatching {
                                val provider = providerFuture.get()
                                val preview = Preview.Builder().build()
                                    .also { it.setSurfaceProvider(view.surfaceProvider) }
                                val analysis = ImageAnalysis.Builder()
                                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                                    .build()
                                // One reader, reused: it keeps decoding every frame
                                // instead of stopping at the first code it reads.
                                val reader = MultiFormatReader().apply {
                                    setHints(mapOf(DecodeHintType.TRY_HARDER to true))
                                }
                                analysis.setAnalyzer(executor) { proxy: ImageProxy ->
                                    if (!paused) {
                                        runCatching {
                                            val source = PlanarYUVLuminanceSource(
                                                yPlane(proxy), proxy.width, proxy.height,
                                                0, 0, proxy.width, proxy.height, false
                                            )
                                            val text = reader.decodeWithState(
                                                BinaryBitmap(HybridBinarizer(source))
                                            ).text
                                            if (text != found) { found = text; reads += 1 }
                                        }.onFailure {
                                            // No code in this frame is the normal case.
                                            reader.reset()
                                        }
                                    }
                                    proxy.close()
                                }
                                provider.unbindAll()
                                camera = provider.bindToLifecycle(
                                    lifecycleOwner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis
                                )
                            }.onFailure { error = it.message ?: "camera could not be started" }
                        }, ContextCompat.getMainExecutor(ctx))
                        view
                    }
                )
                ScanReticle(active = !paused)
                FilledTonalIconButton(
                    onClick = { torch = !torch },
                    modifier = Modifier.align(Alignment.TopEnd).padding(10.dp)
                ) {
                    Icon(
                        if (torch) Icons.Filled.FlashlightOn else Icons.Filled.FlashlightOff,
                        tr("Torch", "Lampe", "الضوء")
                    )
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically) {
                FilterChip(
                    selected = !paused,
                    onClick = { paused = !paused },
                    label = {
                        Text(
                            if (paused) tr("Paused", "En pause", "متوقف")
                            else tr("Reading continuously", "Lecture continue", "قراءة مستمرة")
                        )
                    }
                )
                Label(tr("$reads read", "$reads lus", "$reads مقروء"))
            }

            error?.let { HonestyCard(tr("Camera unavailable", "Caméra indisponible", "الكاميرا غير متاحة"), it, Rose) }

            AnimatedVisibility(visible = found != null) {
                found?.let { text ->
                    Panel(accent = Mint) {
                        SectionTitle(tr("Read", "Lu", "قُرئ"))
                        Ltr { Mono(text, 11) }
                        Spacer(Modifier.height(8.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(onClick = { onResult(text) }) { Text(tr("Use it", "Utiliser", "استخدمه")) }
                            OutlinedButton(onClick = { found = null }) {
                                Text(tr("Clear", "Effacer", "امسح"))
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                        Label(tr("The camera keeps reading: point it at another code and this changes.",
                            "La caméra continue de lire : visez un autre code et ceci change.",
                            "الكاميرا تواصل القراءة: وجّهها إلى رمز آخر فيتغيّر هذا."))
                    }
                }
            }
        }

        OutlinedButton(onClick = onClose) { Text(tr("Back to pasting", "Revenir au collage", "العودة إلى اللصق")) }
    }
}

/** A frame with a line that sweeps while the decoder is reading. */
@Composable
private fun ScanReticle(active: Boolean) {
    val sweep = rememberInfiniteTransition(label = "sweep")
    val y by sweep.animateFloat(
        initialValue = 0f, targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(2200), RepeatMode.Reverse),
        label = "y"
    )
    Canvas(Modifier.fillMaxSize()) {
        val inset = size.minDimension * 0.12f
        val box = Size(size.width - inset * 2, size.height - inset * 2)
        val corner = box.minDimension * 0.14f
        val c = if (active) Mint else Paper.copy(alpha = 0.4f)
        // Four corners rather than a full frame: it hides less of the picture.
        listOf(
            Offset(inset, inset) to Offset(inset + corner, inset),
            Offset(inset, inset) to Offset(inset, inset + corner),
            Offset(inset + box.width, inset) to Offset(inset + box.width - corner, inset),
            Offset(inset + box.width, inset) to Offset(inset + box.width, inset + corner),
            Offset(inset, inset + box.height) to Offset(inset + corner, inset + box.height),
            Offset(inset, inset + box.height) to Offset(inset, inset + box.height - corner),
            Offset(inset + box.width, inset + box.height) to Offset(inset + box.width - corner, inset + box.height),
            Offset(inset + box.width, inset + box.height) to Offset(inset + box.width, inset + box.height - corner),
        ).forEach { (a, b) -> drawLine(c, a, b, strokeWidth = 6f) }
        if (active) {
            val ly = inset + box.height * y
            drawRect(
                brush = Brush.verticalGradient(
                    listOf(Mint.copy(alpha = 0f), Mint.copy(alpha = 0.35f), Mint.copy(alpha = 0f)),
                    startY = ly - 26f, endY = ly + 26f
                ),
                topLeft = Offset(inset, ly - 26f),
                size = Size(box.width, 52f)
            )
        }
    }
}

private fun yPlane(proxy: ImageProxy): ByteArray {
    val buffer = proxy.planes[0].buffer
    val bytes = ByteArray(buffer.remaining())
    buffer.get(bytes)
    return bytes
}
