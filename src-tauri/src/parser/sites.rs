//! Site adapters and HTML parsing for chapter discovery and image URLs.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterInfo {
    pub number: u32,
    pub title: String,
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRef {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

pub(crate) fn link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<a\b([^>]*)>(.*?)</a>").expect("valid link regex"))
}

pub(crate) fn href_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?i)href\s*=\s*["']([^"']+)["']"#).expect("valid href regex"))
}

pub(crate) fn data_chapter_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)data-chapter\s*=\s*["']([^"']+)["']"#).expect("valid data-chapter regex")
    })
}

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<[^>]+>").expect("valid tag regex"))
}

fn chapter_number_in_href_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+)(?:_\d+)?\.html?$").expect("valid chapter regex"))
}

pub(crate) fn image_attr_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:src|data-src|data-original|data-lazy-src)\s*=\s*["']([^"']+)["']"#)
            .expect("valid image regex")
    })
}

/// `shaoshuaimeitianduzaichicu-bianyuewenhua` -> the manga page URL.
pub fn slug_url(slug: &str) -> String {
    if slug.starts_with("http://") || slug.starts_with("https://") {
        slug.to_string()
    } else {
        format!("https://www.twmanga.com/comic/{slug}")
    }
}

/// Accepts a comic slug or a comic/chapter URL and returns just the slug.
pub fn comic_slug(value: &str) -> String {
    let trimmed = value.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.split("/comic/chapter/").nth(1) {
        return rest.split('/').next().unwrap_or(rest).to_string();
    }
    if let Some(rest) = trimmed.split("/comic/").nth(1) {
        return rest.split('/').next().unwrap_or(rest).to_string();
    }
    trimmed.to_string()
}

/// twmanga chapter URL scheme: logical chapter `n` lives at `0_{n+1}.html`,
/// and a chapter may be split into a second part `0_{n+1}_2.html`. Building
/// the URLs directly lets the parser fetch any chapter, even one that is not
/// linked on the comic page.
pub fn chapter_urls(slug: &str, number: u32) -> Vec<String> {
    let slug = comic_slug(slug);
    let index = number + 1;
    vec![
        format!("https://www.twmanga.com/comic/chapter/{slug}/0_{index}.html"),
        format!("https://www.twmanga.com/comic/chapter/{slug}/0_{index}_2.html"),
    ]
}

/// Only http(s) URLs are allowed; `file:`, `javascript:` and `data:` are refused.
pub fn validate_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("некорректный URL {value}: {error}"))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        other => Err(format!("схема {other} не поддерживается")),
    }
}

pub(crate) fn absolute(base: &Url, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty()
        || href.starts_with("data:")
        || href.starts_with("javascript:")
        || href.starts_with('#')
    {
        return None;
    }
    base.join(href).ok().map(|url| url.to_string())
}

pub(crate) fn strip_tags(value: &str) -> String {
    let text = tag_re().replace_all(value, " ");
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Chapter number from `data-chapter`, link text or the `0_N(_M).html` URL.
pub fn extract_chapter_number(text: &str, data_chapter: &str, href: &str) -> Option<u32> {
    if let Ok(number) = data_chapter.trim().parse::<u32>() {
        return Some(number);
    }
    let digits: String = text
        .chars()
        .skip_while(|character| !character.is_ascii_digit())
        .take_while(|character| character.is_ascii_digit())
        .collect();
    if let Ok(number) = digits.parse::<u32>() {
        return Some(number);
    }
    chapter_number_in_href_re()
        .captures(href)
        .and_then(|captures| captures.get(1))
        .and_then(|number| number.as_str().parse::<u32>().ok())
}

/// Parse chapter links from a manga page. Parts of one chapter are grouped.
pub fn parse_chapter_links(html: &str, base_url: &str) -> Vec<ChapterInfo> {
    let Ok(base) = Url::parse(base_url) else {
        return Vec::new();
    };
    let mut grouped: BTreeMap<u32, (String, Vec<String>)> = BTreeMap::new();
    for captures in link_re().captures_iter(html) {
        let attributes = captures.get(1).map(|value| value.as_str()).unwrap_or("");
        let inner = captures.get(2).map(|value| value.as_str()).unwrap_or("");
        let Some(href) = href_re()
            .captures(attributes)
            .and_then(|captures| captures.get(1))
            .map(|value| value.as_str())
        else {
            continue;
        };
        let text = strip_tags(inner);
        let data_chapter = data_chapter_re()
            .captures(attributes)
            .and_then(|captures| captures.get(1))
            .map(|value| value.as_str())
            .unwrap_or("");
        let looks_like_chapter = href.contains("/comic/chapter/")
            || href.contains("chapter")
            || !data_chapter.is_empty()
            || text.to_lowercase().contains("глава")
            || text.to_lowercase().contains("chapter");
        if !looks_like_chapter {
            continue;
        }
        let Some(number) = extract_chapter_number(&text, data_chapter, href) else {
            continue;
        };
        let Some(url) = absolute(&base, href) else {
            continue;
        };
        let title = text
            .trim_matches(|character: char| {
                !character.is_alphanumeric() && !character.is_whitespace()
            })
            .to_string();
        let entry = grouped
            .entry(number)
            .or_insert_with(|| (title.clone(), Vec::new()));
        if entry.0.is_empty() && !title.is_empty() {
            entry.0 = title;
        }
        entry.1.push(url);
    }
    grouped
        .into_iter()
        .map(|(number, (title, mut urls))| {
            urls.sort();
            urls.dedup();
            ChapterInfo {
                number,
                title: if title.is_empty() {
                    format!("Глава {number}")
                } else {
                    title
                },
                urls,
            }
        })
        .collect()
}

/// Fallback for pages where JavaScript does not expose image sizes (AMP).
pub fn parse_image_tags(html: &str, base_url: &str) -> Vec<ImageRef> {
    let Ok(base) = Url::parse(base_url) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut images = Vec::new();
    for captures in image_attr_re().captures_iter(html) {
        let Some(raw) = captures.get(1).map(|value| value.as_str()) else {
            continue;
        };
        let Some(url) = absolute(&base, raw) else {
            continue;
        };
        if !seen.insert(url.clone()) {
            continue;
        }
        images.push(ImageRef {
            url,
            width: 0,
            height: 0,
        });
    }
    images
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
        <html><body>
          <a href="/comic/chapter/demo/0_70.html">Глава 70</a>
          <a href="/comic/chapter/demo/0_70_2.html">Глава 70 (продолжение)</a>
          <a href="/comic/chapter/demo/0_71.html">Глава 71</a>
          <a href="/comic/chapter/demo/0_72.html" data-chapter="72">...</a>
          <a href="/profile">Профиль</a>
          <a href="/comic/chapter/demo/0_80.html">Chapter 80</a>
        </body></html>
    "#;

    #[test]
    fn groups_chapter_parts_and_ignores_other_links() {
        let chapters = parse_chapter_links(PAGE, "https://www.twmanga.com/comic/demo");
        assert_eq!(chapters.len(), 4);
        let numbers: Vec<u32> = chapters.iter().map(|chapter| chapter.number).collect();
        assert_eq!(numbers, vec![70, 71, 72, 80]);
        assert_eq!(chapters[0].urls.len(), 2, "0_70 and 0_70_2");
        assert!(chapters[0].urls[0].ends_with("0_70.html"));
        assert!(chapters[0].urls[1].ends_with("0_70_2.html"));
        assert_eq!(chapters[2].title, "Глава 72");
    }

    #[test]
    fn extracts_numbers_from_text_data_and_url() {
        assert_eq!(
            extract_chapter_number("Глава 70", "", "/x/0_70.html"),
            Some(70)
        );
        assert_eq!(
            extract_chapter_number("...", "72", "/x/0_70.html"),
            Some(72)
        );
        assert_eq!(extract_chapter_number("", "", "/x/0_70_2.html"), Some(70));
        assert_eq!(extract_chapter_number("", "", "/x/0_70.html?x=1"), None);
    }

    #[test]
    fn rejects_unsafe_schemes() {
        assert!(validate_url("https://www.twmanga.com/comic/x").is_ok());
        assert!(validate_url("http://example.com").is_ok());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("data:text/html,hi").is_err());
    }

    #[test]
    fn slug_url_builds_twmanga_page() {
        assert_eq!(
            slug_url("demo"),
            "https://www.twmanga.com/comic/demo".to_string()
        );
        assert_eq!(
            slug_url("https://example.com/comic/x"),
            "https://example.com/comic/x".to_string()
        );
    }

    #[test]
    fn parses_image_tags_with_attributes_and_dedup() {
        let html = r#"
            <img src="/img/a.jpg" width="800" height="1200">
            <img data-src="/img/b.webp">
            <amp-img src="/img/a.jpg"></amp-img>
            <img src="data:image/png;base64,AAAA">
            <div style="background-image: url('/img/c.png')"></div>
        "#;
        let images = parse_image_tags(html, "https://www.twmanga.com/comic/demo/0_70.html");
        let urls: Vec<&str> = images.iter().map(|image| image.url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "https://www.twmanga.com/img/a.jpg",
                "https://www.twmanga.com/img/b.webp"
            ]
        );
    }

    #[test]
    fn chapter_urls_use_the_twmanga_scheme() {
        let urls = chapter_urls("shaoshuaimeitianduzaichicu-bianyuewenhua", 69);
        assert_eq!(
            urls[0],
            "https://www.twmanga.com/comic/chapter/shaoshuaimeitianduzaichicu-bianyuewenhua/0_70.html"
        );
        assert_eq!(
            urls[1],
            "https://www.twmanga.com/comic/chapter/shaoshuaimeitianduzaichicu-bianyuewenhua/0_70_2.html"
        );
    }

    #[test]
    fn comic_slug_accepts_slug_and_urls() {
        assert_eq!(comic_slug("abc"), "abc");
        assert_eq!(comic_slug("https://www.twmanga.com/comic/abc"), "abc");
        assert_eq!(
            comic_slug("https://www.twmanga.com/comic/chapter/abc/0_70.html"),
            "abc"
        );
    }
}
