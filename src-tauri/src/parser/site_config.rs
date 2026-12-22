//! Configurable site adapter. A new site is described by a JSON file instead of
//! a new Rust module; `twmanga` stays as the built-in default.

use super::sites::{self, ChapterInfo, ImageRef};
use serde::Deserialize;
use std::path::PathBuf;
use url::Url;

fn default_min() -> u32 {
    450
}

#[derive(Debug, Clone, Deserialize)]
pub struct SiteSpec {
    pub name: String,
    /// Origin used for relative links, e.g. `https://www.twmanga.com`.
    pub base_url: String,
    /// Manga page URL, `{slug}` is substituted.
    pub comic_url_template: String,
    /// Chapter URL, `{slug}` and `{index}` (chapter + 1) are substituted.
    pub chapter_url_template: String,
    /// Extra parts of a chapter (e.g. `_2.html`), same placeholders.
    #[serde(default)]
    pub extra_part_templates: Vec<String>,
    /// Discovery: only links containing this substring are chapters.
    #[serde(default)]
    pub chapter_href_contains: String,
    /// Discovery: optional regex over the href when `chapter_href_contains` is empty.
    #[serde(default)]
    pub chapter_regex: Option<String>,
    #[serde(default = "default_min")]
    pub min_width: u32,
    #[serde(default = "default_min")]
    pub min_height: u32,
}

impl SiteSpec {
    pub fn builtin_twmanga() -> Self {
        Self {
            name: "twmanga".into(),
            base_url: "https://www.twmanga.com".into(),
            comic_url_template: "https://www.twmanga.com/comic/{slug}".into(),
            chapter_url_template: "https://www.twmanga.com/comic/chapter/{slug}/0_{index}.html"
                .into(),
            extra_part_templates: vec![
                "https://www.twmanga.com/comic/chapter/{slug}/0_{index}_2.html".into(),
            ],
            chapter_href_contains: "/comic/chapter/".into(),
            chapter_regex: None,
            min_width: 450,
            min_height: 450,
        }
    }

    fn render(&self, template: &str, slug: &str, index: u32) -> String {
        template
            .replace("{slug}", slug)
            .replace("{index}", &index.to_string())
    }

    /// Chapter URLs: the main part plus any configured extra parts.
    pub fn chapter_urls(&self, slug: &str, number: u32) -> Vec<String> {
        let index = number + 1;
        let mut urls = vec![self.render(&self.chapter_url_template, slug, index)];
        for template in &self.extra_part_templates {
            urls.push(self.render(template, slug, index));
        }
        urls
    }

    pub fn comic_url(&self, slug: &str) -> String {
        self.render(&self.comic_url_template, slug, 0)
    }

    pub fn matches_url(&self, url: &str) -> bool {
        url.starts_with(&self.base_url)
    }

    fn is_chapter_href(&self, href: &str) -> bool {
        if !self.chapter_href_contains.is_empty() {
            return href.contains(&self.chapter_href_contains);
        }
        if let Some(pattern) = &self.chapter_regex {
            if let Ok(regex) = regex::Regex::new(pattern) {
                return regex.is_match(href);
            }
        }
        true
    }

    /// Parse chapter links from a manga page using this site's rules.
    pub fn parse_chapter_links(&self, html: &str, base_url: &str) -> Vec<ChapterInfo> {
        let Ok(base) = Url::parse(base_url) else {
            return Vec::new();
        };
        let mut grouped: std::collections::BTreeMap<u32, (String, Vec<String>)> =
            std::collections::BTreeMap::new();
        for captures in sites::link_re().captures_iter(html) {
            let attributes = captures.get(1).map(|value| value.as_str()).unwrap_or("");
            let inner = captures.get(2).map(|value| value.as_str()).unwrap_or("");
            let Some(href) = sites::href_re()
                .captures(attributes)
                .and_then(|captures| captures.get(1))
                .map(|value| value.as_str())
            else {
                continue;
            };
            if !self.is_chapter_href(href) {
                continue;
            }
            let text = sites::strip_tags(inner);
            let data_chapter = sites::data_chapter_re()
                .captures(attributes)
                .and_then(|captures| captures.get(1))
                .map(|value| value.as_str())
                .unwrap_or("");
            let Some(number) = sites::extract_chapter_number(&text, data_chapter, href) else {
                continue;
            };
            let Some(url) = sites::absolute(&base, href) else {
                continue;
            };
            let entry = grouped
                .entry(number)
                .or_insert_with(|| (text.clone(), Vec::new()));
            if entry.0.is_empty() && !text.is_empty() {
                entry.0 = text;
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

    /// Parse image URLs from raw HTML (fallback when the DOM path is empty).
    pub fn parse_images(&self, html: &str, base_url: &str) -> Vec<ImageRef> {
        let Ok(base) = Url::parse(base_url) else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        let mut images = Vec::new();
        for captures in sites::image_attr_re().captures_iter(html) {
            let Some(raw) = captures.get(1).map(|value| value.as_str()) else {
                continue;
            };
            let Some(url) = sites::absolute(&base, raw) else {
                continue;
            };
            if seen.insert(url.clone()) {
                images.push(ImageRef {
                    url,
                    width: 0,
                    height: 0,
                });
            }
        }
        images
    }
}

/// Load a site spec: an explicit file path, `$ZPS_SITES_DIR/<name>.json`,
/// `sites/<name>.json`, or the built-in `twmanga` spec.
pub fn load(name_or_path: &str) -> Result<SiteSpec, String> {
    let value = name_or_path.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("twmanga") {
        return Ok(SiteSpec::builtin_twmanga());
    }
    let direct = PathBuf::from(value);
    if direct.is_file() {
        return read_spec(&direct);
    }
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("ZPS_SITES_DIR") {
        if !dir.trim().is_empty() {
            candidates.push(PathBuf::from(dir).join(format!("{value}.json")));
        }
    }
    candidates.push(PathBuf::from("sites").join(format!("{value}.json")));
    for candidate in candidates {
        if candidate.is_file() {
            return read_spec(&candidate);
        }
    }
    Err(format!(
        "конфиг сайта '{value}' не найден (нет файла и нет встроенного адаптера)"
    ))
}

fn read_spec(path: &std::path::Path) -> Result<SiteSpec, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("не удалось прочитать {}: {error}", path.display()))?;
    serde_json::from_str::<SiteSpec>(&text)
        .map_err(|error| format!("некорректный конфиг {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twmanga_chapter_urls_use_the_index_plus_one() {
        let spec = SiteSpec::builtin_twmanga();
        let urls = spec.chapter_urls("abc", 69);
        assert_eq!(
            urls,
            vec![
                "https://www.twmanga.com/comic/chapter/abc/0_70.html".to_string(),
                "https://www.twmanga.com/comic/chapter/abc/0_70_2.html".to_string(),
            ]
        );
        assert_eq!(spec.comic_url("abc"), "https://www.twmanga.com/comic/abc");
    }

    #[test]
    fn custom_spec_drives_urls_and_discovery() {
        let json = r#"{
            "name": "example",
            "base_url": "https://example.org",
            "comic_url_template": "https://example.org/manga/{slug}",
            "chapter_url_template": "https://example.org/read/{slug}/{index}",
            "extra_part_templates": [],
            "chapter_href_contains": "/read/",
            "min_width": 300,
            "min_height": 300
        }"#;
        let spec: SiteSpec = serde_json::from_str(json).unwrap();
        assert_eq!(
            spec.chapter_urls("x", 4),
            vec!["https://example.org/read/x/5".to_string()]
        );
        let html = r#"<a href="/read/x/5">Глава 4</a><a href="/other">nope</a>"#;
        let chapters = spec.parse_chapter_links(html, "https://example.org/manga/x");
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0].number, 4);
        assert_eq!(chapters[0].urls, vec!["https://example.org/read/x/5"]);
    }

    #[test]
    fn images_are_absolutized_and_deduplicated() {
        let spec = SiteSpec::builtin_twmanga();
        let html =
            r#"<img src="/img/a.jpg"><img data-src="https://cdn/b.webp"><img src="/img/a.jpg">"#;
        let images = spec.parse_images(html, "https://www.twmanga.com/comic/x");
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].url, "https://www.twmanga.com/img/a.jpg");
        assert_eq!(images[1].url, "https://cdn/b.webp");
    }

    #[test]
    fn unknown_site_without_config_is_an_error() {
        assert!(load("definitely-not-a-site").is_err());
    }
}
