//! Files downloaded by the services.
//!
//! Downloads are saved to the user's downloads folder (the web engine picks a
//! free name there) and announced to the UI, which offers to open the file or
//! show it in its folder. Only paths recorded here can be opened: the UI names
//! downloads by id, never by path.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;
use tauri::{webview::DownloadEvent, AppHandle, Emitter, EventTarget, Manager, Runtime, Webview};

use crate::{
    error::{AppError, AppResult},
    views::MAIN_WEBVIEW,
};

pub const DOWNLOAD_EVENT: &str = "download";
/// Recent downloads kept in memory; older ones are forgotten.
const MAX_DOWNLOADS: usize = 50;

/// File types Portelo opens directly: documents, images, audio, video and
/// archives that the default applications only display. Anything else
/// (programs, scripts, macro-enabled documents, disk images, HTML, SVG,
/// unknown types) is only shown in its folder, so the user decides
/// deliberately. An allowlist, because no list of dangerous types is complete.
const SAFE_EXTENSIONS: &[&str] = &[
    // Documents
    "pdf", "txt", "md", "csv", "tsv", "rtf", "odt", "ods", "odp", "docx", "xlsx", "pptx", "epub",
    "ics", "vcf", // Images
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "avif", "heic", "tif", "tiff",
    // Audio and video
    "mp3", "wav", "ogg", "oga", "opus", "m4a", "flac", "mp4", "m4v", "webm", "mkv", "mov", "avi",
    // Archives (opened in the archive manager, not extracted or run)
    "zip", "gz", "tgz", "bz2", "xz", "7z", "tar",
];

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DownloadState {
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: u64,
    pub service_id: String,
    pub file_name: String,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub path: PathBuf,
    pub state: DownloadState,
    /// Not a known inert file type: the UI only offers its folder.
    pub risky: bool,
}

#[derive(Default)]
pub struct DownloadManager {
    state: Mutex<(u64, Vec<Download>)>,
}

impl DownloadManager {
    pub fn list(&self) -> Vec<Download> {
        self.state.lock().expect("downloads lock").1.clone()
    }

    /// Records a download that starts. A repeated notification for the same
    /// file (the engine may report it once per attached handler) is ignored.
    pub fn start(&self, service_id: &str, url: &str, path: &Path) -> Option<Download> {
        let mut guard = self.state.lock().expect("downloads lock");
        let (next_id, items) = &mut *guard;
        if items
            .iter()
            .any(|d| d.state == DownloadState::InProgress && d.url == url && d.path == path)
        {
            return None;
        }
        *next_id += 1;
        let download = Download {
            id: *next_id,
            service_id: service_id.to_string(),
            file_name: file_name(path),
            url: url.to_string(),
            path: path.to_path_buf(),
            state: DownloadState::InProgress,
            risky: is_risky(path),
        };
        items.push(download.clone());
        if items.len() > MAX_DOWNLOADS {
            items.remove(0);
        }
        Some(download)
    }

    /// Marks the oldest download in progress for `url` as finished.
    pub fn finish(&self, url: &str, path: Option<&Path>, success: bool) -> Option<Download> {
        let mut guard = self.state.lock().expect("downloads lock");
        let download = guard.1.iter_mut().find(|d| {
            d.state == DownloadState::InProgress && d.url == url && path.is_none_or(|p| p == d.path)
        })?;
        download.state = if success {
            DownloadState::Completed
        } else {
            DownloadState::Failed
        };
        if let Some(path) = path {
            download.path = path.to_path_buf();
            download.file_name = file_name(path);
            download.risky = is_risky(path);
        }
        Some(download.clone())
    }

    pub fn get(&self, id: u64) -> AppResult<Download> {
        self.state
            .lock()
            .expect("downloads lock")
            .1
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or(AppError::DownloadNotFound(id))
    }

    /// Path of a completed download that still exists on disk.
    pub fn completed_path(&self, id: u64) -> AppResult<PathBuf> {
        let download = self.get(id)?;
        if download.state != DownloadState::Completed || !download.path.is_file() {
            return Err(AppError::DownloadMissing(download.file_name));
        }
        Ok(download.path)
    }

    pub fn clear(&self) {
        self.state
            .lock()
            .expect("downloads lock")
            .1
            .retain(|d| d.state == DownloadState::InProgress);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Whether a file must not be opened directly (see `SAFE_EXTENSIONS`).
pub fn is_risky(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    // Windows ignores trailing dots and spaces ("setup.exe." runs setup.exe).
    if name.ends_with(['.', ' ']) {
        return true;
    }
    !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SAFE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A destination is accepted only as a plain, visible file directly inside
/// the downloads folder.
pub fn is_safe_destination(downloads_dir: &Path, destination: &Path) -> bool {
    let Some(name) = destination.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    destination.parent() == Some(downloads_dir) && !name.starts_with('.')
}

/// Handler for `WebviewBuilder::on_download` of the service `service_id`.
pub fn handler<R: Runtime>(
    service_id: String,
) -> impl Fn(Webview<R>, DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    move |webview, event| {
        let app = webview.app_handle();
        let manager = app.state::<DownloadManager>();
        match event {
            DownloadEvent::Requested { url, destination } => {
                let Ok(downloads_dir) = app.path().download_dir() else {
                    log::warn!("download refused: no downloads folder");
                    return false;
                };
                if !is_safe_destination(&downloads_dir, destination) {
                    log::warn!("download refused: unexpected destination");
                    return false;
                }
                log::info!("service {service_id} downloads {}", file_name(destination));
                if let Some(download) = manager.start(&service_id, url.as_str(), destination) {
                    emit(app, &download);
                }
                true
            }
            DownloadEvent::Finished { url, path, success } => {
                if let Some(download) = manager.finish(url.as_str(), path.as_deref(), success) {
                    log::info!("download {} finished: {success}", download.id);
                    emit(app, &download);
                }
                true
            }
            _ => true,
        }
    }
}

fn emit<R: Runtime>(app: &AppHandle<R>, download: &Download) {
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), DOWNLOAD_EVENT, download) {
        log::warn!("cannot emit download: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn records_downloads_once_and_finishes_them() {
        let manager = DownloadManager::default();
        let path = Path::new("/home/u/Downloads/report.pdf");
        let started = manager.start("s1", "https://a.example/r", path).unwrap();
        assert_eq!(started.id, 1);
        assert_eq!(started.file_name, "report.pdf");
        assert!(!started.risky);
        // The same download reported twice is recorded once.
        assert!(manager.start("s1", "https://a.example/r", path).is_none());

        let done = manager
            .finish("https://a.example/r", Some(path), true)
            .unwrap();
        assert_eq!(done.state, DownloadState::Completed);
        assert!(manager
            .finish("https://a.example/r", Some(path), true)
            .is_none());
        assert_eq!(manager.list().len(), 1);
    }

    #[test]
    fn failed_downloads_have_no_path_to_match() {
        let manager = DownloadManager::default();
        manager.start("s1", "https://a.example/f", Path::new("/d/f.zip"));
        let failed = manager.finish("https://a.example/f", None, false).unwrap();
        assert_eq!(failed.state, DownloadState::Failed);
        assert!(matches!(
            manager.completed_path(failed.id),
            Err(AppError::DownloadMissing(_))
        ));
    }

    #[test]
    fn only_existing_completed_files_can_be_opened() {
        let dir = std::env::temp_dir().join(format!("portelo-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notes.txt");
        std::fs::write(&path, "hi").unwrap();
        let manager = DownloadManager::default();
        let d = manager.start("s1", "https://a.example/n", &path).unwrap();
        assert!(manager.completed_path(d.id).is_err(), "still in progress");
        manager.finish("https://a.example/n", Some(&path), true);
        assert_eq!(manager.completed_path(d.id).unwrap(), path);
        std::fs::remove_file(&path).unwrap();
        assert!(manager.completed_path(d.id).is_err(), "deleted from disk");
        assert!(matches!(
            manager.completed_path(99),
            Err(AppError::DownloadNotFound(99))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keeps_a_bounded_history_and_clears_finished_ones() {
        let manager = DownloadManager::default();
        for i in 0..(MAX_DOWNLOADS + 5) {
            let path = PathBuf::from(format!("/d/{i}.txt"));
            manager.start("s", &format!("https://a.example/{i}"), &path);
        }
        assert_eq!(manager.list().len(), MAX_DOWNLOADS);
        assert_eq!(manager.list()[0].id, 6);
        manager.finish("https://a.example/10", None, true);
        manager.clear();
        assert_eq!(manager.list().len(), MAX_DOWNLOADS - 1);
    }

    #[test]
    fn opens_only_known_inert_file_types() {
        for risky in [
            "setup.exe",
            "run.SH",
            "x.desktop",
            "a.AppImage",
            "noext",
            "tool.py",
            "help.chm",
            "disk.iso",
            "macro.docm",
            "old.doc",
            "page.html",
            "image.svg",
            "setup.exe.",
            "a.pdf ",
            ".pdf",
        ] {
            assert!(is_risky(Path::new(risky)), "{risky}");
        }
        for safe in ["a.pdf", "b.tar.gz", "c.PNG", "d.docx", "e.mp4", "f.zip"] {
            assert!(!is_risky(Path::new(safe)), "{safe}");
        }
    }

    #[test]
    fn accepts_only_plain_files_in_the_downloads_folder() {
        let dir = Path::new("/home/u/Downloads");
        assert!(is_safe_destination(dir, &dir.join("a.pdf")));
        assert!(is_safe_destination(dir, &dir.join("a (1).pdf")));
        assert!(!is_safe_destination(dir, &dir.join(".bashrc")));
        assert!(!is_safe_destination(dir, Path::new("/home/u/.config/a")));
        assert!(!is_safe_destination(dir, &dir.join("sub/a.pdf")));
        assert!(!is_safe_destination(dir, dir));
    }

    #[test]
    fn serializes_without_paths() {
        let manager = DownloadManager::default();
        let d = manager
            .start("s1", "https://a.example/x", Path::new("/d/x.pdf"))
            .unwrap();
        assert_eq!(
            serde_json::to_value(d).unwrap(),
            json!({ "id": 1, "serviceId": "s1", "fileName": "x.pdf", "state": "inProgress", "risky": false })
        );
    }
}
