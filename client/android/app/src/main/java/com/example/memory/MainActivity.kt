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

class MainActivity : ComponentActivity() {
    private lateinit var engine: CoreEngine

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val dbPath = File(filesDir, "memory.db").absolutePath
        engine = CoreEngine(dbPath)

        setContent {
            MemoryTheme {
                Scaffold(modifier = Modifier.fillMaxSize()) { innerPadding ->
                    TaskPersistenceTestScreen(
                        engine = engine,
                        modifier = Modifier.padding(innerPadding)
                    )
                }
            }
        }
    }
}

@Composable
fun TaskPersistenceTestScreen(engine: CoreEngine, modifier: Modifier = Modifier) {
    var inputTitle by remember { mutableStateOf("") }
    var tasks by remember { mutableStateOf(engine.fetchTasks()) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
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