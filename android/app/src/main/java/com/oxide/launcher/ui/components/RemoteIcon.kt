package com.oxide.launcher.ui.components

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import com.oxide.launcher.ui.theme.ZincBorder
import com.oxide.launcher.ui.theme.ZincCardAlt
import com.oxide.launcher.ui.theme.ZincMuted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL

private object ModIconCache {
    val cache = LruCache<String, Bitmap>(120)
}

@Composable
fun ModIconThumbnail(
    url: String?,
    modifier: Modifier = Modifier,
) {
    var bmp by remember(url) {
        mutableStateOf(url?.let { ModIconCache.cache.get(it) })
    }

    LaunchedEffect(url) {
        if (url.isNullOrBlank() || bmp != null) return@LaunchedEffect
        val loaded = withContext(Dispatchers.IO) {
            runCatching {
                val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 5000
                    readTimeout = 5000
                    setRequestProperty("User-Agent", "Oxide-Launcher-Android")
                }
                conn.inputStream.use { stream ->
                    BitmapFactory.decodeStream(stream)
                }
            }.getOrNull()
        }
        if (loaded != null) {
            ModIconCache.cache.put(url, loaded)
            bmp = loaded
        }
    }

    val shape = RoundedCornerShape(8.dp)
    Surface(
        color = ZincCardAlt,
        shape = shape,
        border = BorderStroke(1.dp, ZincBorder),
        modifier = modifier.size(44.dp),
    ) {
        val current = bmp
        if (current != null) {
            Image(
                bitmap = current.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .clip(shape),
            )
        } else {
            Box(contentAlignment = Alignment.Center) {
                Icon(
                    imageVector = Icons.Default.Extension,
                    contentDescription = null,
                    tint = ZincMuted,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }
}
