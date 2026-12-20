//! Collecting image URLs from a rendered chapter page.

use crate::parser::sites::ImageRef;
use url::Url;

/// Runs in the page: collects `img`/`amp-img` sources with their natural size.
pub const COLLECT_IMAGES_JS: &str = r#"() => {
  const out = [], seen = new Set();
  const pick = (el) => el.currentSrc || el.src ||
    el.getAttribute('data-src') || el.getAttribute('data-original') ||
    el.getAttribute('data-lazy-src') || '';
  document.querySelectorAll('img, amp-img').forEach((el) => {
    const src = pick(el);
    if (!src || seen.has(src)) return;
    seen.add(src);
    let url;
    try { url = new URL(src, document.baseURI).href; } catch (error) { return; }
    out.push({
      url,
      width: el.naturalWidth || el.width || 0,
      height: el.naturalHeight || el.height || 0,
    });
  });
  return out;
}"#;

/// Runs in the page: scrolls the container (or the page) by 80% and returns
/// the scroll height after the move.
pub const SCROLL_STEP_JS: &str = r#"(selector) => {
  const el = selector ? document.querySelector(selector) : null;
  const target = el || document.scrollingElement || document.documentElement;
  const step = (el ? el.clientHeight : window.innerHeight) * 0.8;
  target.scrollBy(0, step);
  return target.scrollHeight;
}"#;

pub const SCROLL_HEIGHT_JS: &str = r#"(selector) => {
  const el = selector ? document.querySelector(selector) : null;
  const target = el || document.scrollingElement || document.documentElement;
  return target.scrollHeight;
}"#;

pub const READY_STATE_JS: &str = r#"() => document.readyState"#;

/// Manga pages put chapter images under these paths; used as a size hint for
/// AMP pages where the DOM has no natural size.
pub fn is_amp_image(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("/comic/") || lower.contains("scomic") || lower.contains("chapter")
}

pub fn is_large_enough(width: u32, height: u32, min_width: u32, min_height: u32) -> bool {
    width >= min_width && height >= min_height
}

/// Keep large images and chapter-path images; drop banners, avatars and icons.
pub fn filter_images(images: Vec<ImageRef>, min_width: u32, min_height: u32) -> Vec<ImageRef> {
    let mut seen = std::collections::HashSet::new();
    images
        .into_iter()
        .filter(|image| image.url.starts_with("http://") || image.url.starts_with("https://"))
        .filter(|image| {
            is_large_enough(image.width, image.height, min_width, min_height)
                || is_amp_image(&image.url)
        })
        .filter(|image| seen.insert(image.url.clone()))
        .collect()
}

/// Image extension from the URL path, ignoring the query string.
pub fn extension_from_url(url: &str) -> Option<&'static str> {
    let path = Url::parse(url).ok()?.path().to_lowercase();
    let name = path.rsplit('/').next()?;
    match name.rsplit_once('.')?.1 {
        "jpg" | "jpeg" => Some("jpg"),
        "png" => Some("png"),
        "webp" => Some("webp"),
        "gif" => Some("gif"),
        "bmp" => Some("bmp"),
        _ => None,
    }
}

pub fn extension_from_content_type(content_type: &str) -> Option<&'static str> {
    let value = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    match value.as_str() {
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "image/bmp" => Some("bmp"),
        _ => None,
    }
}

/// `Referer` is sent only to the image's own origin (hotlink protection).
pub fn referer_for(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    Some(format!("{}://{}/", parsed.scheme(), host))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(url: &str, width: u32, height: u32) -> ImageRef {
        ImageRef {
            url: url.into(),
            width,
            height,
        }
    }

    #[test]
    fn keeps_large_and_chapter_images_only() {
        let images = vec![
            image("https://site/img/1.jpg", 800, 1200),
            image("https://site/img/avatar.png", 64, 64),
            image("https://site/comic/chapter/1/2.jpg", 0, 0),
            image("data:image/png;base64,AAAA", 900, 900),
            image("https://site/img/1.jpg", 800, 1200),
        ];
        let filtered = filter_images(images, 450, 450);
        assert_eq!(filtered.len(), 2);
        assert!(filtered[0].url.ends_with("1.jpg"));
        assert!(filtered[1].url.contains("/comic/chapter/"));
    }

    #[test]
    fn detects_extensions_from_url_and_content_type() {
        assert_eq!(extension_from_url("https://x/a/b.JPG?token=1"), Some("jpg"));
        assert_eq!(extension_from_url("https://x/a/b.jpeg"), Some("jpg"));
        assert_eq!(extension_from_url("https://x/a/b.webp"), Some("webp"));
        assert_eq!(extension_from_url("https://x/a/b"), None);
        assert_eq!(
            extension_from_content_type("image/jpeg; charset=binary"),
            Some("jpg")
        );
        assert_eq!(extension_from_content_type("image/webp"), Some("webp"));
        assert_eq!(extension_from_content_type("text/html"), None);
    }

    #[test]
    fn referer_is_limited_to_the_image_origin() {
        assert_eq!(
            referer_for("https://www.twmanga.com/img/1.jpg"),
            Some("https://www.twmanga.com/".into())
        );
        assert_eq!(referer_for("not a url"), None);
    }

    #[test]
    fn amp_heuristic_matches_chapter_paths() {
        assert!(is_amp_image("https://x/comic/chapter/1/2.jpg"));
        assert!(is_amp_image("https://x/scomic/2.jpg"));
        assert!(!is_amp_image("https://x/banner/2.jpg"));
    }
}
