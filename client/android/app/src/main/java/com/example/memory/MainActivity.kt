package com.example.memory

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import com.example.memory.ui.theme.MemoryTheme
import uniffi.core_engine.CoreEngine
import uniffi.core_engine.DownloadStatus
import uniffi.core_engine.TaskItem
import java.io.File

class MainActivity : ComponentActivity() {
    private lateinit var engine: CoreEngine
    private lateinit var viewModel: MemoryViewModel

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val dbPath = File(filesDir, "memory.db").absolutePath
        engine = CoreEngine(dbPath)
        viewModel = ViewModelProvider(
            this,
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T {
                    if (modelClass.isAssignableFrom(MemoryViewModel::class.java)) {
                        return MemoryViewModel(engine) as T
                    }
                    throw IllegalArgumentException("Unknown ViewModel: ${modelClass.name}")
                }
            },
        )[MemoryViewModel::class.java]

        setContent {
            MemoryTheme {
                Scaffold(modifier = Modifier.fillMaxSize()) { innerPadding ->
                    MemoryScreen(
                        viewModel = viewModel,
                        modifier = Modifier.padding(innerPadding),
                    )
                }
            }
        }
    }
}

private fun megabytes(bytes: ULong): Long = (bytes / (1024UL * 1024UL)).toLong()

@Composable
fun MemoryScreen(viewModel: MemoryViewModel, modifier: Modifier = Modifier) {
    val state by viewModel.uiState.collectAsState()
    var inputTitle by remember { mutableStateOf("") }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        when (state.downloadStatus) {
            DownloadStatus.IDLE, DownloadStatus.CANCELLED, DownloadStatus.FAILED -> {
                Button(onClick = { viewModel.downloadModel() }) {
                    Text(if (state.downloadStatus == DownloadStatus.FAILED) "Retry Model Download" else "Download Model")
                }
                state.downloadMessage?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            }

            DownloadStatus.DOWNLOADING -> {
                val progress = if (state.totalBytes != null && state.totalBytes!! >= state.downloadedBytes && state.totalBytes!! > 0UL) {
                    (state.downloadedBytes.toFloat() / state.totalBytes!!.toFloat()).coerceIn(0f, 1f)
                } else {
                    0f
                }
                LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
                val totalText = state.totalBytes?.let { "${megabytes(it)} MB" } ?: "unknown"
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("${megabytes(state.downloadedBytes)}/$totalText")
                    TextButton(onClick = { viewModel.cancelDownload() }) { Text("Cancel") }
                }
            }

            DownloadStatus.COMPLETED -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        enabled = !state.isLoadingModel,
                        onClick = { viewModel.loadModel() },
                    ) {
                        Text(if (state.isLoadingModel) "Loading..." else "Load Model")
                    }
                    OutlinedButton(onClick = { viewModel.deleteModel() }) {
                        Text("Delete (${megabytes(state.modelSizeBytes)} MB)")
                    }
                }
                state.loadStatus?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            }
        }

        Text("Local SQLite Memory", style = MaterialTheme.typography.titleLarge)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = inputTitle,
                onValueChange = { inputTitle = it },
                placeholder = { Text("Enter a commitment...") },
                modifier = Modifier.weight(1f),
            )
            Button(
                onClick = {
                    if (inputTitle.isNotBlank()) {
                        viewModel.saveTask(inputTitle.trim())
                        inputTitle = ""
                    }
                },
            ) {
                Text("Save")
            }
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(state.tasks, key = { it.id }) { task: TaskItem ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(text = task.title)
                        TextButton(onClick = { viewModel.postponeTask(task.id) }) {
                            Text("Postpone (${task.postponeCount})")
                        }
                    }
                }
            }
        }
    }
}
