package com.example.memory

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.core_engine.CoreEngine
import uniffi.core_engine.DownloadHandle
import uniffi.core_engine.DownloadProgress
import uniffi.core_engine.DownloadProgressCallback
import uniffi.core_engine.DownloadStatus
import uniffi.core_engine.TaskItem

data class MemoryUiState(
    val tasks: List<TaskItem> = emptyList(),
    val downloadStatus: DownloadStatus = DownloadStatus.IDLE,
    val downloadedBytes: ULong = 0UL,
    val totalBytes: ULong? = null,
    val downloadMessage: String? = null,
    val isDownloading: Boolean = false,
    val modelReady: Boolean = false,
    val modelSizeBytes: ULong = 0UL,
    val loadStatus: String? = null,
    val isLoadingModel: Boolean = false,
)

class MemoryViewModel(private val engine: CoreEngine) : ViewModel() {
    private val _uiState = MutableStateFlow(MemoryUiState())
    val uiState: StateFlow<MemoryUiState> = _uiState.asStateFlow()

    private var downloadHandle: DownloadHandle? = null

    private val progressCallback = object : DownloadProgressCallback {
        override fun onProgress(progress: DownloadProgress) {
            val current = _uiState.value
            _uiState.value = current.copy(
                downloadStatus = progress.status,
                downloadedBytes = progress.downloadedBytes,
                totalBytes = progress.totalBytes,
                downloadMessage = progress.message,
                isDownloading = progress.status == DownloadStatus.DOWNLOADING,
                modelReady = progress.status == DownloadStatus.COMPLETED || current.modelReady,
                modelSizeBytes = if (progress.status == DownloadStatus.COMPLETED) {
                    progress.downloadedBytes
                } else {
                    current.modelSizeBytes
                },
            )
            if (progress.status != DownloadStatus.DOWNLOADING) {
                downloadHandle = null
            }
        }
    }

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch(Dispatchers.IO) {
            val tasks = engine.fetchTasks()
            _uiState.value = _uiState.value.copy(
                tasks = tasks,
                modelReady = engine.isModelReady(),
                modelSizeBytes = engine.modelFileSize(),
            )
        }
    }

    fun saveTask(title: String) {
        if (title.isBlank()) return
        viewModelScope.launch(Dispatchers.IO) {
            engine.saveTask(title.trim())
            _uiState.value = _uiState.value.copy(tasks = engine.fetchTasks())
        }
    }

    fun postponeTask(taskId: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            engine.logExcuse(taskId, "Pushed from UI")
            _uiState.value = _uiState.value.copy(tasks = engine.fetchTasks())
        }
    }

    fun downloadModel() {
        if (_uiState.value.isDownloading) return
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val handle = engine.startModelDownload(progressCallback)
                val active = !handle.isFinished()
                downloadHandle = if (active) handle else null
                if (active) {
                    _uiState.value = _uiState.value.copy(
                        downloadStatus = DownloadStatus.DOWNLOADING,
                        downloadMessage = null,
                        isDownloading = true,
                    )
                }
            } catch (e: Exception) {
                downloadHandle = null
                _uiState.value = _uiState.value.copy(
                    downloadStatus = DownloadStatus.FAILED,
                    downloadMessage = e.message,
                    isDownloading = false,
                )
            }
        }
    }

    fun cancelDownload() {
        downloadHandle?.cancel()
        downloadHandle = null
        _uiState.value = _uiState.value.copy(
            downloadStatus = DownloadStatus.CANCELLED,
            isDownloading = false,
        )
    }

    fun loadModel() {
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.value = _uiState.value.copy(
                isLoadingModel = true,
                loadStatus = "Loading GGUF into RAM...",
            )
            val status = try {
                engine.loadModel(engine.modelFilePath())
            } catch (e: Exception) {
                "Error: ${e.message}"
            }
            _uiState.value = _uiState.value.copy(isLoadingModel = false, loadStatus = status)
        }
    }

    fun deleteModel() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                engine.deleteModel()
                _uiState.value = _uiState.value.copy(
                    downloadStatus = DownloadStatus.IDLE,
                    downloadedBytes = 0UL,
                    totalBytes = null,
                    downloadMessage = null,
                    isDownloading = false,
                    modelReady = false,
                    modelSizeBytes = 0UL,
                    loadStatus = null,
                )
            } catch (e: Exception) {
                _uiState.value = _uiState.value.copy(downloadMessage = e.message)
            }
        }
    }

    override fun onCleared() {
        downloadHandle?.cancel()
        downloadHandle = null
        super.onCleared()
    }
}
