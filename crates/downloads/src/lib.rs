use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use thiserror::Error;
use url::Url;

const ALLOWED_HOSTS: [&str; 3] = [
    "dhammadownload.com",
    "www.dhammadownload.com",
    "www.abhidhammafoundation.org",
];

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("Download URL is not on an approved HTTPS host")]
    DisallowedUrl,
    #[error("Download already in progress")]
    AlreadyRunning,
    #[error("Download cancelled")]
    Cancelled,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Network error: {0}")]
    Network(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    InProgress { downloaded: u64, total: Option<u64> },
    Completed { path: PathBuf },
    Failed { message: String },
}

#[derive(Clone, Default)]
pub struct DownloadManager {
    jobs: Arc<Mutex<HashMap<i64, DownloadStatus>>>,
    cancellations: Arc<Mutex<HashMap<i64, Arc<AtomicBool>>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> HashMap<i64, DownloadStatus> {
        self.jobs.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn cancel(&self, talk_id: i64) {
        if let Ok(guard) = self.cancellations.lock()
            && let Some(flag) = guard.get(&talk_id)
        {
            flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn clear_terminal(&self, talk_id: i64) {
        if let Ok(mut guard) = self.jobs.lock()
            && !matches!(guard.get(&talk_id), Some(DownloadStatus::InProgress { .. }))
        {
            guard.remove(&talk_id);
        }
    }

    pub fn start_download(
        &self,
        talk_id: i64,
        extension: &str,
        candidates: Vec<Url>,
        downloads_dir: PathBuf,
    ) -> Result<(), DownloadError> {
        let valid: Vec<Url> = candidates
            .into_iter()
            .filter(is_allowed_https_url)
            .collect();
        if valid.is_empty() {
            return Err(DownloadError::DisallowedUrl);
        }

        let ext = sanitize_extension(extension);
        let cancel_flag = Arc::new(AtomicBool::new(false));

        {
            let mut guard = self.jobs.lock().unwrap();
            if matches!(guard.get(&talk_id), Some(DownloadStatus::InProgress { .. })) {
                return Err(DownloadError::AlreadyRunning);
            }
            guard.insert(
                talk_id,
                DownloadStatus::InProgress {
                    downloaded: 0,
                    total: None,
                },
            );
        }
        if let Ok(mut cguard) = self.cancellations.lock() {
            cguard.insert(talk_id, Arc::clone(&cancel_flag));
        }

        let jobs = Arc::clone(&self.jobs);
        let cancellations = Arc::clone(&self.cancellations);

        std::thread::Builder::new()
            .name(format!("dhamma-dl-{talk_id}"))
            .spawn(move || {
                let result =
                    run_download_worker(talk_id, &ext, &valid, &downloads_dir, &jobs, &cancel_flag);
                if let Ok(mut guard) = jobs.lock() {
                    match result {
                        Ok(path) => {
                            guard.insert(talk_id, DownloadStatus::Completed { path });
                        }
                        Err(DownloadError::Cancelled) => {
                            guard.remove(&talk_id);
                        }
                        Err(err) => {
                            guard.insert(
                                talk_id,
                                DownloadStatus::Failed {
                                    message: err.to_string(),
                                },
                            );
                        }
                    }
                }
                if let Ok(mut cguard) = cancellations.lock() {
                    cguard.remove(&talk_id);
                }
            })?;

        Ok(())
    }
}

pub fn is_allowed_https_url(url: &Url) -> bool {
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    url.host_str()
        .map(|h| ALLOWED_HOSTS.contains(&h.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn remove_downloaded_file(path: &Path, downloads_dir: &Path) -> Result<(), DownloadError> {
    let canonical_dir = fs::canonicalize(downloads_dir)?;
    let canonical_file = fs::canonicalize(path)?;
    if canonical_file.starts_with(&canonical_dir) && canonical_file.is_file() {
        fs::remove_file(canonical_file)?;
    }
    Ok(())
}

fn sanitize_extension(ext: &str) -> String {
    match ext.trim().to_ascii_lowercase().as_str() {
        "pdf" => "pdf".to_string(),
        _ => "mp3".to_string(),
    }
}

fn run_download_worker(
    talk_id: i64,
    ext: &str,
    candidates: &[Url],
    downloads_dir: &Path,
    jobs: &Arc<Mutex<HashMap<i64, DownloadStatus>>>,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<PathBuf, DownloadError> {
    fs::create_dir_all(downloads_dir)?;
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.stop();
            }
            if is_allowed_https_url(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| DownloadError::Network(e.to_string()))?;

    let final_path = downloads_dir.join(format!("talk-{talk_id}.{ext}"));
    let part_path = downloads_dir.join(format!("talk-{talk_id}.{ext}.part"));

    let mut last_err = String::from("All download mirrors failed");
    for candidate in candidates {
        if cancel_flag.load(Ordering::SeqCst) {
            let _ = fs::remove_file(&part_path);
            return Err(DownloadError::Cancelled);
        }
        let resp = match client.get(candidate.clone()).send() {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                last_err = format!("HTTP {}", r.status());
                continue;
            }
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };

        let total = resp.content_length();
        let mut reader = resp;
        let mut file = fs::File::create(&part_path)?;
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded: u64 = 0;

        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                drop(file);
                let _ = fs::remove_file(&part_path);
                return Err(DownloadError::Cancelled);
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            downloaded += n as u64;
            if let Ok(mut guard) = jobs.lock() {
                guard.insert(talk_id, DownloadStatus::InProgress { downloaded, total });
            }
        }
        file.flush()?;
        drop(file);
        fs::rename(&part_path, &final_path)?;
        return Ok(final_path);
    }

    let _ = fs::remove_file(&part_path);
    Err(DownloadError::Network(last_err))
}
