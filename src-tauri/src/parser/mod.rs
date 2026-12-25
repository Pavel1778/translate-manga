//! Chapter downloader: browser discovery, image collection, parallel download
//! and post-processing. The Python script this ports is a behaviour reference;
//! nothing here shells out to Python.

pub mod browser;
pub mod cache;
pub mod collect;
pub mod download;
pub mod postprocess;
pub mod site_config;
pub mod sites;
pub mod spec;

pub use browser::{BrowserOptions, BrowserSession};
pub use download::{DownloadOptions, DownloadReport, NoProgress, ProgressSink};
pub use sites::{ChapterInfo, ImageRef};
pub use spec::{parse_selector, select_chapters, selector_numbers, ChapterRange, ChapterSelector};

use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct CollectOptions {
    pub min_width: u32,
    pub min_height: u32,
    pub container_selector: Option<String>,
    pub max_scroll_steps: usize,
}

impl Default for CollectOptions {
    fn default() -> Self {
        Self {
            min_width: 450,
            min_height: 450,
            container_selector: Some(".comic-contain, .chapter-main".into()),
            max_scroll_steps: 200,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PostOptions {
    pub split_tall: bool,
    pub max_height: u32,
    pub merge_full: bool,
}

/// Read the chapter list from a manga page with a specific site adapter.
pub async fn discover_with(
    session: &BrowserSession,
    slug_url: &str,
    spec: &site_config::SiteSpec,
) -> Result<Vec<ChapterInfo>, String> {
    let url = sites::validate_url(slug_url)?;
    session.goto(url.as_str()).await?;
    let html = session.html().await?;
    Ok(spec.parse_chapter_links(&html, url.as_str()))
}

/// Read the chapter list from a manga page using the built-in twmanga adapter.
pub async fn discover(
    session: &BrowserSession,
    slug_url: &str,
) -> Result<Vec<ChapterInfo>, String> {
    discover_with(session, slug_url, &site_config::SiteSpec::builtin_twmanga()).await
}

/// Collect image URLs for one chapter part: DOM first, scroll only if needed,
/// regex over HTML as the last resort.
pub async fn collect_part(
    session: &BrowserSession,
    url: &str,
    options: &CollectOptions,
) -> Result<Vec<ImageRef>, String> {
    let parsed = sites::validate_url(url)?;
    session.goto(parsed.as_str()).await?;
    let fast: Vec<ImageRef> = session.eval(collect::COLLECT_IMAGES_JS).await?;
    let fast = collect::filter_images(fast, options.min_width, options.min_height);
    if !fast.is_empty()
        && fast.iter().all(|image| {
            collect::is_large_enough(
                image.width,
                image.height,
                options.min_width,
                options.min_height,
            )
        })
    {
        return Ok(fast);
    }
    session
        .scroll(
            options.container_selector.as_deref(),
            options.max_scroll_steps,
        )
        .await?;
    let after: Vec<ImageRef> = session.eval(collect::COLLECT_IMAGES_JS).await?;
    let after = collect::filter_images(after, options.min_width, options.min_height);
    if !after.is_empty() {
        return Ok(after);
    }
    let html = session.html().await?;
    Ok(sites::parse_image_tags(&html, parsed.as_str()))
}

/// Collect every part of a chapter, using the on-disk cache when possible.
pub async fn collect_chapter(
    session: &BrowserSession,
    chapter: u32,
    urls: &[String],
    options: &CollectOptions,
    cache_dir: &std::path::Path,
) -> Result<Vec<ImageRef>, String> {
    if let Some(cached) = cache::load(cache_dir, chapter) {
        return Ok(cached);
    }
    let mut images = Vec::new();
    for url in urls {
        // A chapter's second part may not exist; a missing or broken part must
        // not abort the whole chapter.
        match collect_part(session, url, options).await {
            Ok(part) => images.extend(part),
            Err(error) => eprintln!("часть {url}: {error}"),
        }
    }
    let mut seen = std::collections::HashSet::new();
    images.retain(|image| seen.insert(image.url.clone()));
    if images.is_empty() {
        return Err(format!("глава {chapter}: не найдено ни одного изображения"));
    }
    cache::store(cache_dir, chapter, &images)?;
    Ok(images)
}

/// Full chapter pipeline: discover images in a browser, close it, download in
/// parallel, then split/merge the result.
pub async fn download_chapter(
    chapter: u32,
    urls: &[String],
    browser_options: &BrowserOptions,
    collect_options: &CollectOptions,
    mut download_options: DownloadOptions,
    post: &PostOptions,
    sink: Arc<dyn ProgressSink>,
) -> Result<DownloadReport, String> {
    if urls.is_empty() {
        return Err("не задано ни одного URL главы".into());
    }
    for url in urls {
        sites::validate_url(url)?;
    }
    let cache_dir = browser_options.profile_dir.join("cache");
    let images = {
        let session = BrowserSession::open(browser_options).await?;
        let cookies = session.cookies_header().await.unwrap_or(None);
        let images = collect_chapter(&session, chapter, urls, collect_options, &cache_dir).await;
        session.close().await;
        download_options.cookie = cookies;
        images?
    };
    let report = download::download_images(&images, &download_options, sink).await?;
    if report.cancelled {
        return Ok(report);
    }
    postprocess::postprocess_chapter(
        &download_options.output_dir,
        post.split_tall,
        post.max_height,
        post.merge_full,
    )?;
    Ok(report)
}
