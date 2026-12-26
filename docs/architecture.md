# Architecture

Memory uses a **3-layer architecture** designed to keep personal data local, modular, and portable across platforms.

```text
[ Top Layer: Frontend ]     Kotlin + Jetpack Compose (Android), Swift (planned), etc.
          │                 UI state, ViewModels, platform paths/permissions only
        UniFFI
          │                 records, enums, objects, progress callback interface
[ Middle Layer: Core ]      Rust (`core-engine`) — domain logic, traits, orchestration
          │
[ Bottom Layer: Data & AI ] SQLite + Vector DB (planned)  |  Local GGUF inference (llama.cpp)

Core modules:
  domain/   entities, EngineError, ports (MemoryRepository, InferenceProvider,
            ModelDownloader), DownloadTask
  infra/    SqliteMemoryRepository, LlamaInferenceProvider, UreqModelDownloader
  ffi/      UniFFI facade (CoreEngine, DownloadHandle, DownloadProgressCallback)
```

## Privacy boundary

Inference and storage are **local-only**: user data never leaves the device.
Model weights are fetched once over HTTPS from HuggingFace by `UreqModelDownloader`
in the Rust core (rustls + bundled Mozilla roots, resumable `.part` download,
size/SHA-256 verification, atomic rename). Android only supplies its private
`filesDir` path and keeps the `INTERNET` permission; `allowBackup` is disabled
and `files/` is excluded from backup/data extraction rules.

Cloud-hosted inference is a **future, opt-in plan** and is not part of the current
implementation.
