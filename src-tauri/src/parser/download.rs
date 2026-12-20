//! Parallel image downloading with resume, retries and size limits.

use crate::parser::collect::{extension_from_content_type, extension_from_url, referer_for};
use crate::parser::sites::ImageRef;
use reqwest::Client;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub output_dir: PathBuf,
    pub workers: usize,
    pub retries: u32,
    pub retry_delay_ms: u64,
    pub timeout_ms: u64,
    pub min_bytes: u64,
    pub max_bytes: u64,
    pub user_agent: String,
    pub cookie: Option<String>,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::new(),
            workers: 6,
            retries: 3,
            retry_delay_ms: 1_500,
            timeout_ms: 30_000,
            min_bytes: 1_024,
            max_bytes: 200 * 1024 * 1024,
            user_agent: "Mozilla/5.0 (X11; Linux x86_64) ZatoPereveli/1.5.2".into(),
            cookie: None,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DownloadReport {
    pub saved: usize,
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub files: Vec<PathBuf>,
    pub errors: Vec<String>,
}

pub trait ProgressSink: Send + Sync {
    fn on_image(&self, _done: usize, _total: usize) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

pub struct NoProgress;
impl ProgressSink for NoProgress {}

fn existing_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("не удалось прочитать {}: {error}", dir.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.metadata()
                .map(|metadata| metadata.is_file() && metadata.len() > 0)
                .unwrap_or(false)
        })
        .filter(|path| {
            path.file_name()
                .map(|name| {
                    let name = name.to_string_lossy();
                    name.len() >= 3
                        && name[..3]
                            .chars()
                            .all(|character| character.is_ascii_digit())
                })
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    Ok(files)
}

fn index_of(path: &Path) -> Option<usize> {
    path.file_name()?
        .to_string_lossy()
        .get(..3)?
        .parse::<usize>()
        .ok()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(".part-{}", std::process::id()));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes)
        .map_err(|error| format!("не удалось записать {}: {error}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        format!("не удалось завершить запись {}: {error}", path.display())
    })
}

async fn fetch(
    client: &Client,
    url: &str,
    cookie: Option<&str>,
    options: &DownloadOptions,
) -> Result<(Vec<u8>, Option<String>), String> {
    let mut last_error = String::new();
    for attempt in 1..=options.retries.max(1) {
        let mut request = client.get(url);
        if let Some(referer) = referer_for(url) {
            request = request.header(reqwest::header::REFERER, referer);
        }
        if let Some(cookie) = cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }
        match request.send().await {
            Ok(response) => {
                if !response.status().is_success() {
                    last_error = format!("HTTP {} для {url}", response.status());
                } else {
                    let content_type = response
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|value| value.to_str().ok())
                        .map(|value| value.to_string());
                    if let Some(length) = response.content_length() {
                        if length > options.max_bytes {
                            return Err(format!("изображение больше лимита: {length} байт"));
                        }
                    }
                    match response.bytes().await {
                        Ok(bytes) => {
                            if bytes.len() as u64 > options.max_bytes {
                                return Err(format!(
                                    "изображение больше лимита: {} байт",
                                    bytes.len()
                                ));
                            }
                            if (bytes.len() as u64) < options.min_bytes {
                                last_error =
                                    format!("слишком маленький ответ: {} байт", bytes.len());
                            } else {
                                return Ok((bytes.to_vec(), content_type));
                            }
                        }
                        Err(error) => last_error = format!("чтение ответа: {error}"),
                    }
                }
            }
            Err(error) => last_error = format!("запрос: {error}"),
        }
        if attempt < options.retries.max(1) {
            tokio::time::sleep(Duration::from_millis(
                options.retry_delay_ms * attempt as u64,
            ))
            .await;
        }
    }
    Err(last_error)
}

/// Download images into `options.output_dir` as `NNN.ext`.
pub async fn download_images(
    refs: &[ImageRef],
    options: &DownloadOptions,
    sink: Arc<dyn ProgressSink>,
) -> Result<DownloadReport, String> {
    std::fs::create_dir_all(&options.output_dir).map_err(|error| {
        format!(
            "не удалось создать {}: {error}",
            options.output_dir.display()
        )
    })?;
    let existing = existing_files(&options.output_dir)?;
    let existing_indices: HashSet<usize> =
        existing.iter().filter_map(|path| index_of(path)).collect();
    let mut report = DownloadReport {
        skipped: refs
            .iter()
            .enumerate()
            .filter(|(index, _)| existing_indices.contains(&(index + 1)))
            .count(),
        files: existing,
        ..DownloadReport::default()
    };

    let pending: Vec<(usize, ImageRef)> = refs
        .iter()
        .enumerate()
        .filter(|(index, _)| !existing_indices.contains(&(index + 1)))
        .map(|(index, image)| (index, image.clone()))
        .collect();
    if pending.is_empty() {
        return Ok(report);
    }

    let client = Client::builder()
        .timeout(Duration::from_millis(options.timeout_ms))
        .user_agent(&options.user_agent)
        .build()
        .map_err(|error| format!("не удалось создать HTTP-клиент: {error}"))?;
    let semaphore = Arc::new(Semaphore::new(options.workers.max(1)));
    let saved = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let total = pending.len();
    let mut set = JoinSet::new();

    for (index, image) in pending {
        if sink.is_cancelled() {
            report.cancelled = true;
            break;
        }
        let permit = semaphore.clone();
        let client = client.clone();
        let options = options.clone();
        let sink = sink.clone();
        let saved = saved.clone();
        let failed = failed.clone();
        let done = done.clone();
        set.spawn(async move {
            let _permit = match permit.acquire_owned().await {
                Ok(permit) => permit,
                Err(error) => {
                    failed.fetch_add(1, Ordering::Relaxed);
                    return (index, Err(format!("семафор: {error}")));
                }
            };
            let result = fetch(&client, &image.url, options.cookie.as_deref(), &options).await;
            let result = match result {
                Ok((bytes, content_type)) => {
                    let extension = content_type
                        .as_deref()
                        .and_then(extension_from_content_type)
                        .or_else(|| extension_from_url(&image.url))
                        .unwrap_or("jpg");
                    let path = options
                        .output_dir
                        .join(format!("{:03}.{extension}", index + 1));
                    match write_atomic(&path, &bytes) {
                        Ok(()) => {
                            saved.fetch_add(1, Ordering::Relaxed);
                            Ok(path)
                        }
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            };
            if result.is_err() {
                failed.fetch_add(1, Ordering::Relaxed);
            }
            let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
            sink.on_image(finished, total);
            (index, result)
        });
    }

    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_, Ok(path))) => report.files.push(path),
            Ok((_, Err(error))) => report.errors.push(error),
            Err(error) => report.errors.push(format!("задача упала: {error}")),
        }
    }
    report.saved = saved.load(Ordering::Relaxed);
    report.failed = failed.load(Ordering::Relaxed);
    report.files.sort();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    use std::io::Cursor;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn jpeg_bytes(width: u32, height: u32) -> Vec<u8> {
        let image =
            image::DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([200, 30, 30])));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
            .unwrap();
        bytes
    }

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let image =
            image::DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([30, 30, 200])));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    struct Server {
        base: String,
        hits: Arc<AtomicUsize>,
    }

    impl Server {
        fn start() -> Self {
            let server = tiny_http::Server::http("127.0.0.1:0").expect("server");
            let port = server.server_addr().to_ip().expect("ip").port();
            let hits = Arc::new(AtomicUsize::new(0));
            let counter = hits.clone();
            let base = format!("http://127.0.0.1:{port}");
            let jpeg = jpeg_bytes(40, 60);
            let png = png_bytes(40, 60);
            std::thread::spawn(move || {
                for request in server.incoming_requests() {
                    let url = request.url().to_string();
                    counter.fetch_add(1, Ordering::Relaxed);
                    let (status, content_type, body) = if url.ends_with("/a.jpg") {
                        (200, "image/jpeg", jpeg.clone())
                    } else if url.ends_with("/b.png") {
                        (200, "image/png", png.clone())
                    } else if url.ends_with("/flaky.jpg") {
                        // First two hits fail, the third succeeds.
                        let hit = counter.load(Ordering::Relaxed);
                        if hit.is_multiple_of(3) {
                            (200, "image/jpeg", jpeg.clone())
                        } else {
                            (500, "text/plain", b"boom".to_vec())
                        }
                    } else {
                        (404, "text/plain", b"missing".to_vec())
                    };
                    let header = tiny_http::Header::from_bytes(
                        &b"Content-Type"[..],
                        content_type.as_bytes(),
                    )
                    .expect("header");
                    let response = tiny_http::Response::from_data(body)
                        .with_status_code(status)
                        .with_header(header);
                    let _ = request.respond(response);
                }
            });
            Self { base, hits }
        }
    }

    fn options(dir: &Path) -> DownloadOptions {
        DownloadOptions {
            output_dir: dir.to_path_buf(),
            workers: 3,
            retries: 3,
            retry_delay_ms: 5,
            timeout_ms: 5_000,
            min_bytes: 1,
            ..DownloadOptions::default()
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zps-download-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn downloads_in_parallel_and_resumes() {
        let server = Server::start();
        let dir = temp_dir("parallel");
        let refs = vec![
            ImageRef {
                url: format!("{}/a.jpg", server.base),
                width: 40,
                height: 60,
            },
            ImageRef {
                url: format!("{}/b.png", server.base),
                width: 40,
                height: 60,
            },
        ];
        let report = download_images(&refs, &options(&dir), Arc::new(NoProgress))
            .await
            .unwrap();
        assert_eq!(report.saved, 2);
        assert_eq!(report.failed, 0);
        assert!(dir.join("001.jpg").is_file());
        assert!(dir.join("002.png").is_file());
        let bytes = std::fs::read(dir.join("001.jpg")).unwrap();
        assert_eq!(&bytes[0..2], &[0xFF, 0xD8]);

        let hits_before = server.hits.load(Ordering::Relaxed);
        let report = download_images(&refs, &options(&dir), Arc::new(NoProgress))
            .await
            .unwrap();
        assert_eq!(report.skipped, 2);
        assert_eq!(report.saved, 0);
        assert_eq!(
            server.hits.load(Ordering::Relaxed),
            hits_before,
            "resume must not re-download"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn retries_failed_requests() {
        let server = Server::start();
        let dir = temp_dir("retry");
        let refs = vec![ImageRef {
            url: format!("{}/flaky.jpg", server.base),
            width: 40,
            height: 60,
        }];
        let report = download_images(&refs, &options(&dir), Arc::new(NoProgress))
            .await
            .unwrap();
        assert_eq!(report.saved, 1, "{report:?}");
        assert_eq!(report.failed, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn reports_missing_images_without_panicking() {
        let server = Server::start();
        let dir = temp_dir("missing");
        let refs = vec![ImageRef {
            url: format!("{}/missing.jpg", server.base),
            width: 40,
            height: 60,
        }];
        let report = download_images(&refs, &options(&dir), Arc::new(NoProgress))
            .await
            .unwrap();
        assert_eq!(report.saved, 0);
        assert_eq!(report.failed, 1);
        assert_eq!(report.errors.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn refuses_images_above_the_size_limit() {
        let server = Server::start();
        let dir = temp_dir("limit");
        let mut opts = options(&dir);
        opts.max_bytes = 10;
        let refs = vec![ImageRef {
            url: format!("{}/a.jpg", server.base),
            width: 40,
            height: 60,
        }];
        let report = download_images(&refs, &opts, Arc::new(NoProgress))
            .await
            .unwrap();
        assert_eq!(report.saved, 0);
        assert_eq!(report.failed, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
