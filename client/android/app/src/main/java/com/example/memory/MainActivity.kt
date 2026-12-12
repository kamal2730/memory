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
import com.example.memory.ui.theme.MemoryTheme
import uniffi.core_engine.CoreEngine
import uniffi.core_engine.TaskItem
import java.io.File
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext


class MainActivity : ComponentActivity() {
    private lateinit var engine: CoreEngine
    private lateinit var modelManager: ModelManager

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val dbPath = File(filesDir, "memory.db").absolutePath
        engine = CoreEngine(dbPath)
        modelManager = ModelManager(applicationContext)

        setContent {
            MemoryTheme {
                Scaffold(modifier = Modifier.fillMaxSize()) { innerPadding ->
                    TaskPersistenceTestScreen(
                        engine = engine,
                        modelManager = modelManager,
                        modifier = Modifier.padding(innerPadding)
                    )
                }
            }
        }
    }
}

@Composable
fun TaskPersistenceTestScreen(engine: CoreEngine,modelManager: ModelManager,modifier: Modifier = Modifier) {
    var inputTitle by remember { mutableStateOf("") }
    var tasks by remember { mutableStateOf(engine.fetchTasks()) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        val scope = rememberCoroutineScope()
        var job by remember { mutableStateOf<Job?>(null) }
        var state by remember {
            mutableStateOf<DownloadState>(
                if (modelManager.isModelReady()) DownloadState.Completed(modelManager.getModelFile())
                else DownloadState.Idle
            )
        }

        when (val s = state) {
            is DownloadState.Idle -> Button(onClick = { job = scope.launch { modelManager.downloadModel().collect { state = it } } }) { Text("Download Model") }
            is DownloadState.Downloading -> {
                LinearProgressIndicator(progress = { s.progress }, modifier = Modifier.fillMaxWidth())
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("${s.downloadedMb}/${s.totalMb} MB (${(s.progress * 100).toInt()}%)")
                    TextButton(onClick = { job?.cancel(); state = DownloadState.Idle }) { Text("Cancel") }
                }
            }
            is DownloadState.Completed -> {
                var loadStatus by remember { mutableStateOf<String?>(null) }
                var isLoading by remember { mutableStateOf(false) }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        enabled = !isLoading,
                        onClick = {
                            isLoading = true
                            loadStatus = "Loading GGUF into RAM..."
                            scope.launch {
                                loadStatus = try {
                                    withContext(Dispatchers.IO) {
                                        engine.loadModel(s.modelFile.absolutePath)
                                    }
                                } catch (e: Exception) {
                                    "Error: ${e.message}"
                                } finally {
                                    isLoading = false
                                }
                            }
                        }
                    ) {
                        Text(if (isLoading) "Loading..." else "Load Model")
                    }

                    OutlinedButton(onClick = {
                        s.modelFile.delete()
                        loadStatus = null
                        state = DownloadState.Idle
                    }) {
                        Text("Delete (${s.modelFile.length() / (1024 * 1024)} MB)")
                    }
                }

                loadStatus?.let {
                    Text(text = it, style = MaterialTheme.typography.bodySmall)
                }
            }
            is DownloadState.Error -> Button(onClick = { job = scope.launch { modelManager.downloadModel().collect { state = it } } }) { Text("Error: ${s.message} - Retry") }
        }

        Text("Local SQLite Memory Check", style = MaterialTheme.typography.titleLarge)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = inputTitle,
                onValueChange = { inputTitle = it },
                placeholder = { Text("Enter a commitment...") },
                modifier = Modifier.weight(1f)
            )
            Button(onClick = {
                if (inputTitle.isNotBlank()) {
                    engine.saveTask(inputTitle.trim())
                    inputTitle = ""
                    tasks = engine.fetchTasks()
                }
            }) {
                Text("Save")
            }
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(tasks, key = { it.id }) { task: TaskItem ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(text = task.title)
                        TextButton(onClick = {
                            engine.logExcuse(task.id, "Pushed from test UI")
                            tasks = engine.fetchTasks()
                        }) {
                            Text("Postpone (${task.postponeCount})")
                        }
                    }
                }
            }
        }
    }
}