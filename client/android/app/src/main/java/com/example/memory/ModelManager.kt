package com.example.memory

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

sealed interface DownloadState {

    data object Idle : DownloadState

    data class Downloading(
        val downloadedMb: Long,
        val totalMb: Long,
        val progress: Float
    ) : DownloadState

    data class Completed(
        val modelFile: File
    ) : DownloadState

    data class Error(
        val message: String
    ) : DownloadState
}

class ModelManager(private val context: Context) {
    companion object {
        const val MODEL_NAME = "Qwen2.5-1.5B-Instruct (Q4_K_M)"
        private const val FILE_NAME = "qwen2.5-1.5b-instruct-q4_k_m.gguf"
        private const val MODEL_URL = "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf?download=true"
    }

    fun getModelFile(): File{
        val dir=File(context.filesDir,"models").apply { mkdirs() }
        return File(dir,FILE_NAME)
    }

    fun isModelReady(): Boolean = getModelFile().let { it.exists() && it.length() > 0L}

    fun downloadModel(): Flow<DownloadState> = flow {
        val targetFile = getModelFile()
        if (isModelReady()) {
            emit(DownloadState.Completed(targetFile))
            return@flow
        }

        val tempFile = File(targetFile.parentFile,"$FILE_NAME.part")
        var connection: HttpURLConnection? = null

        try {
            var currentUrl=MODEL_URL

            for(i in 0 until 5){
                connection = URL(currentUrl).openConnection() as HttpURLConnection

                connection!!.instanceFollowRedirects = false
                connection!!.connectTimeout = 15_000
                connection!!.readTimeout = 30_000

                if (connection!!.responseCode in 301..308) {
                    val nextUrl = connection!!.getHeaderField("Location")
                        ?: throw Exception("Missing redirect URL")

                    connection!!.disconnect()
                    currentUrl = URL(URL(currentUrl), nextUrl).toString()
                } else {
                    break
                }
            }

            val conn = connection ?: throw Exception("Connection failed")

            if (conn.responseCode !in 200..299) {
                throw Exception("HTTP ${conn.responseCode}")
            }

            val totalBytes = conn.contentLengthLong
            var downloadedBytes = 0L

            conn.inputStream.use { input ->
                FileOutputStream(tempFile).use { output ->

                    val buffer = ByteArray(64 * 1024)

                    while (true) {
                        val bytesRead = input.read(buffer)

                        if (bytesRead == -1) break

                        output.write(buffer, 0, bytesRead)
                        downloadedBytes += bytesRead

                        val progress = if (totalBytes > 0) {
                            downloadedBytes.toFloat() / totalBytes
                        } else {
                            0f
                        }

                        emit(
                            DownloadState.Downloading(
                                downloadedMb = downloadedBytes / (1024 * 1024),
                                totalMb = if (totalBytes > 0) totalBytes / (1024 * 1024) else 1120L,
                                progress = progress.coerceIn(0f, 1f)
                            )
                        )
                    }
                }
            }

            if (totalBytes > 0 && downloadedBytes != totalBytes) {
                throw Exception("Incomplete download")
            }

            if (!tempFile.renameTo(targetFile)) {
                throw Exception("Failed to finalize model file")
            }

            emit(DownloadState.Completed(targetFile))

        } catch (e: Exception) {

            tempFile.delete()
            emit(DownloadState.Error(e.message ?: "Download failed"))

        } finally {

            connection?.disconnect()
        }

    }.flowOn(Dispatchers.IO)
}