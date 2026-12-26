use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use ureq::Agent;

use crate::domain::download::DownloadTask;
use crate::domain::error::EngineError;
use crate::domain::model::{DownloadProgress, DownloadStatus, ModelDescriptor};
use crate::domain::ports::ModelDownloader;

const CHUNK_SIZE: usize = 64 * 1024;
const PROGRESS_STEP: u64 = 256 * 1024;

pub struct UreqModelDownloader {
    agent: Agent,
}

impl Default for UreqModelDownloader {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqModelDownloader {
    pub fn new() -> Self {
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(5)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build();
        Self {
            agent: config.new_agent(),
        }
    }

    #[cfg(test)]
    fn with_agent(agent: Agent) -> Self {
        Self { agent }
    }
}

fn download_error(reason: impl Into<String>) -> EngineError {
    EngineError::Download {
        reason: reason.into(),
    }
}

fn emit(
    state: &Mutex<DownloadProgress>,
    on_progress: &dyn Fn(DownloadProgress),
    status: DownloadStatus,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    message: Option<String>,
) {
    let progress = DownloadProgress {
        status,
        downloaded_bytes,
        total_bytes,
        message,
    };
    if let Ok(mut guard) = state.lock() {
        *guard = progress.clone();
    }
    on_progress(progress);
}

impl ModelDownloader for UreqModelDownloader {
    fn start(
        &self,
        dir: PathBuf,
        descriptor: ModelDescriptor,
        on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    ) -> Result<Arc<DownloadTask>, EngineError> {
        fs::create_dir_all(&dir).map_err(|e| download_error(format!("Model directory: {e}")))?;
        let target = dir.join(&descriptor.filename);
        if let Ok(meta) = fs::metadata(&target)
            && meta.is_file()
            && meta.len() > 0
            && descriptor
                .expected_bytes
                .is_none_or(|expected| expected == meta.len())
        {
            let progress = DownloadProgress {
                status: DownloadStatus::Completed,
                downloaded_bytes: meta.len(),
                total_bytes: Some(meta.len()),
                message: None,
            };
            on_progress(progress.clone());
            return Ok(Arc::new(DownloadTask::completed(progress)));
        }

        let part = dir.join(format!("{}.part", descriptor.filename));
        let cancel = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(DownloadProgress {
            status: DownloadStatus::Downloading,
            downloaded_bytes: 0,
            total_bytes: descriptor.expected_bytes,
            message: None,
        }));

        let thread_cancel = Arc::clone(&cancel);
        let thread_state = Arc::clone(&state);
        let thread_callback = Arc::clone(&on_progress);
        let agent = self.agent.clone();

        let handle = thread::Builder::new()
            .name("model-download".to_string())
            .spawn(move || {
                let result = run_download(
                    &agent,
                    &descriptor,
                    &part,
                    &target,
                    &thread_cancel,
                    &thread_state,
                    &*thread_callback,
                );

                let final_progress = match result {
                    Ok(bytes) => DownloadProgress {
                        status: DownloadStatus::Completed,
                        downloaded_bytes: bytes,
                        total_bytes: Some(bytes),
                        message: None,
                    },
                    Err(err) => {
                        let _ = fs::remove_file(&part);
                        let status = if thread_cancel.load(Ordering::SeqCst) {
                            DownloadStatus::Cancelled
                        } else {
                            DownloadStatus::Failed
                        };
                        let downloaded_bytes =
                            thread_state.lock().map(|p| p.downloaded_bytes).unwrap_or(0);
                        DownloadProgress {
                            status,
                            downloaded_bytes,
                            total_bytes: descriptor.expected_bytes,
                            message: if status == DownloadStatus::Failed {
                                Some(err.to_string())
                            } else {
                                None
                            },
                        }
                    }
                };
                if let Ok(mut guard) = thread_state.lock() {
                    *guard = final_progress.clone();
                }
                thread_callback(final_progress);
            })
            .map_err(|e| download_error(format!("Failed to start download thread: {e}")))?;

        Ok(Arc::new(DownloadTask::new(cancel, state, handle)))
    }
}

fn run_download(
    agent: &Agent,
    descriptor: &ModelDescriptor,
    part: &Path,
    target: &Path,
    cancel: &AtomicBool,
    state: &Mutex<DownloadProgress>,
    on_progress: &dyn Fn(DownloadProgress),
) -> Result<u64, EngineError> {
    let existing = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut request = agent.get(&descriptor.url);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let mut response = request.call()?;

    let status = response.status();
    let resumed = status == 206 && existing > 0;
    if status != 200 && !resumed {
        return Err(download_error(format!("Unexpected HTTP status {status}")));
    }
    if resumed {
        let range = response
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if !range.starts_with(&format!("bytes {existing}-")) {
            return Err(download_error("Incompatible partial response"));
        }
    }

    let content_len = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let total_bytes = if resumed {
        content_len
            .map(|n| n + existing)
            .or(descriptor.expected_bytes)
    } else {
        content_len.or(descriptor.expected_bytes)
    };
    if let (Some(expected), Some(total)) = (descriptor.expected_bytes, total_bytes)
        && expected != total
    {
        return Err(download_error(format!(
            "Size mismatch: server reports {total} bytes, expected {expected}"
        )));
    }

    let file = if resumed {
        OpenOptions::new().append(true).open(part)?
    } else {
        File::create(part)?
    };
    let mut writer = BufWriter::new(file);
    let mut reader = response.body_mut().as_reader();
    let mut downloaded = if resumed { existing } else { 0 };
    let mut since_last_emit = 0u64;

    emit(
        state,
        on_progress,
        DownloadStatus::Downloading,
        downloaded,
        total_bytes,
        None,
    );

    let mut buffer = vec![0u8; CHUNK_SIZE];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(download_error("Cancelled"));
        }
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        if cancel.load(Ordering::SeqCst) {
            return Err(download_error("Cancelled"));
        }
        writer.write_all(&buffer[..read])?;
        downloaded += read as u64;
        since_last_emit += read as u64;
        if since_last_emit >= PROGRESS_STEP {
            writer.flush()?;
            emit(
                state,
                on_progress,
                DownloadStatus::Downloading,
                downloaded,
                total_bytes,
                None,
            );
            since_last_emit = 0;
        }
    }

    writer.flush()?;
    let file = writer
        .into_inner()
        .map_err(|e| download_error(format!("Flush failed: {}", e.error())))?;
    file.sync_all()?;
    drop(file);

    if let Some(expected) = descriptor.expected_bytes
        && downloaded != expected
    {
        return Err(download_error(format!(
            "Incomplete download: {downloaded} of {expected} bytes"
        )));
    }
    if let Some(total) = total_bytes
        && downloaded != total
    {
        return Err(download_error(format!(
            "Incomplete download: {downloaded} of {total} bytes"
        )));
    }
    if let Some(expected_hash) = &descriptor.sha256 {
        verify_sha256(part, expected_hash)?;
    }

    if target.exists() {
        fs::remove_file(target)?;
    }
    fs::rename(part, target)?;
    Ok(downloaded)
}

fn verify_sha256(path: &Path, expected: &str) -> Result<(), EngineError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    let actual = format!("{:x}", hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(download_error("SHA-256 checksum mismatch"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn local_agent() -> Agent {
        Agent::config_builder()
            .https_only(false)
            .build()
            .new_agent()
    }

    fn descriptor(url: &str) -> ModelDescriptor {
        ModelDescriptor {
            name: "test".to_string(),
            filename: "test.gguf".to_string(),
            url: url.to_string(),
            expected_bytes: None,
            sha256: None,
        }
    }

    fn serve_once(payload: &[u8], status: usize, range: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = payload.to_vec();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
            }
            let req_text = String::from_utf8_lossy(&request);
            let start = if range {
                req_text
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range: bytes="))
                    .and_then(|l| l.split('=').nth(1))
                    .and_then(|v| v.trim_end_matches('-').parse::<usize>().ok())
                    .unwrap_or(0)
            } else {
                0
            };
            let body = &payload[start..];
            let status_line = if status == 206 {
                "HTTP/1.1 206 Partial Content"
            } else {
                "HTTP/1.1 200 OK"
            };
            let header = format!(
                "{status_line}\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                body.len(),
                start,
                payload.len() - 1,
                payload.len()
            );
            stream.write_all(header.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        });
        format!("http://{addr}/model.gguf")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("memory-dl-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn downloads_and_renames_atomically() {
        let payload = vec![42u8; 300_000];
        let url = serve_once(&payload, 200, false);
        let dir = temp_dir("basic");
        let events = Arc::new(Mutex::new(Vec::<DownloadProgress>::new()));
        let cb_events = Arc::clone(&events);
        let downloader = UreqModelDownloader::with_agent(local_agent());

        let task = downloader
            .start(
                dir.clone(),
                descriptor(&url),
                Arc::new(move |p| cb_events.lock().unwrap().push(p)),
            )
            .unwrap();
        while !task.is_finished() {
            thread::sleep(Duration::from_millis(20));
        }

        assert_eq!(fs::read(dir.join("test.gguf")).unwrap(), payload);
        assert!(!dir.join("test.gguf.part").exists());
        let emitted = events.lock().unwrap();
        assert_eq!(emitted.last().unwrap().status, DownloadStatus::Completed);
        assert_eq!(emitted.last().unwrap().downloaded_bytes, 300_000);
        assert!(
            emitted
                .iter()
                .any(|p| p.status == DownloadStatus::Downloading)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn resumes_partial_file() {
        let payload: Vec<u8> = (0..100_000).map(|i| (i % 251) as u8).collect();
        let url = serve_once(&payload, 206, true);
        let dir = temp_dir("resume");
        fs::write(dir.join("test.gguf.part"), &payload[..40_000]).unwrap();
        let downloader = UreqModelDownloader::with_agent(local_agent());
        let task = downloader
            .start(dir.clone(), descriptor(&url), Arc::new(|_| {}))
            .unwrap();
        while !task.is_finished() {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(task.progress().status, DownloadStatus::Completed);
        assert_eq!(fs::read(dir.join("test.gguf")).unwrap(), payload);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cancels_and_cleans_up() {
        let payload = vec![7u8; 2_000_000];
        let url = serve_once(&payload, 200, false);
        let dir = temp_dir("cancel");
        let downloader = UreqModelDownloader::with_agent(local_agent());
        let task = downloader
            .start(dir.clone(), descriptor(&url), Arc::new(|_| {}))
            .unwrap();
        task.cancel();
        while !task.is_finished() {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(task.progress().status, DownloadStatus::Cancelled);
        assert!(!dir.join("test.gguf.part").exists());
        assert!(!dir.join("test.gguf").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fails_on_checksum_mismatch() {
        let payload = vec![9u8; 1000];
        let url = serve_once(&payload, 200, false);
        let dir = temp_dir("sha");
        let mut desc = descriptor(&url);
        desc.sha256 =
            Some("0000000000000000000000000000000000000000000000000000000000000000".to_string());
        let downloader = UreqModelDownloader::with_agent(local_agent());
        let task = downloader
            .start(dir.clone(), desc, Arc::new(|_| {}))
            .unwrap();
        while !task.is_finished() {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(task.progress().status, DownloadStatus::Failed);
        assert!(!dir.join("test.gguf.part").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
