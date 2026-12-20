//! Visible Chromium session with a persistent profile (login/captcha).

use crate::parser::collect;
use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::page::Page;
use futures::StreamExt;
use serde::de::DeserializeOwned;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct BrowserOptions {
    pub profile_dir: PathBuf,
    /// Visible browser so the user can pass a captcha or log in.
    pub headed: bool,
    pub executable: Option<PathBuf>,
    pub ready_timeout_ms: u64,
    pub settle_ms: u64,
}

impl Default for BrowserOptions {
    fn default() -> Self {
        Self {
            profile_dir: PathBuf::from(".twmanga-profile"),
            headed: true,
            executable: None,
            ready_timeout_ms: 60_000,
            settle_ms: 500,
        }
    }
}

pub struct BrowserSession {
    browser: Browser,
    page: Page,
    handler: tokio::task::JoinHandle<()>,
    ready_timeout_ms: u64,
    settle_ms: u64,
}

impl BrowserSession {
    pub async fn open(options: &BrowserOptions) -> Result<Self, String> {
        std::fs::create_dir_all(&options.profile_dir).map_err(|error| {
            format!(
                "не удалось создать профиль {}: {error}",
                options.profile_dir.display()
            )
        })?;
        let mut builder = BrowserConfig::builder()
            .user_data_dir(&options.profile_dir)
            .no_sandbox()
            .window_size(1280, 900);
        if options.headed {
            builder = builder.with_head();
        }
        if let Some(executable) = &options.executable {
            builder = builder.chrome_executable(executable);
        }
        let config = builder
            .build()
            .map_err(|error| format!("не удалось собрать конфиг Chromium: {error}"))?;
        let (browser, mut handler) = Browser::launch(config)
            .await
            .map_err(|error| format!("не удалось запустить Chromium: {error}"))?;
        let handle = tokio::spawn(async move { while handler.next().await.is_some() {} });
        let page = browser
            .new_page("about:blank")
            .await
            .map_err(|error| format!("не удалось открыть страницу: {error}"))?;
        Ok(Self {
            browser,
            page,
            handler: handle,
            ready_timeout_ms: options.ready_timeout_ms,
            settle_ms: options.settle_ms,
        })
    }

    pub async fn goto(&self, url: &str) -> Result<(), String> {
        self.page
            .goto(url)
            .await
            .map_err(|error| format!("не удалось открыть {url}: {error}"))?;
        self.wait_ready().await
    }

    async fn wait_ready(&self) -> Result<(), String> {
        let started = Instant::now();
        loop {
            let state = self.eval::<String>(collect::READY_STATE_JS).await;
            if matches!(state.as_deref(), Ok("complete")) {
                break;
            }
            if started.elapsed().as_millis() as u64 > self.ready_timeout_ms {
                return Err("страница не догрузилась за отведённое время".into());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tokio::time::sleep(Duration::from_millis(self.settle_ms)).await;
        Ok(())
    }

    pub async fn eval<T: DeserializeOwned>(&self, expression: &str) -> Result<T, String> {
        let result = self
            .page
            .evaluate(expression)
            .await
            .map_err(|error| format!("ошибка evaluate: {error}"))?;
        result
            .into_value()
            .map_err(|error| format!("не удалось разобрать результат: {error}"))
    }

    pub async fn html(&self) -> Result<String, String> {
        self.page
            .content()
            .await
            .map_err(|error| format!("не удалось получить HTML: {error}"))
    }

    pub async fn url(&self) -> Result<Option<String>, String> {
        self.page
            .url()
            .await
            .map_err(|error| format!("не удалось получить URL: {error}"))
    }

    /// Scroll the container (or the page) until its height stops growing.
    pub async fn scroll(&self, selector: Option<&str>, max_steps: usize) -> Result<(), String> {
        let selector = serde_json::to_string(&selector).map_err(|error| error.to_string())?;
        let expression = format!("({})({selector})", collect::SCROLL_STEP_JS);
        let mut previous = 0u64;
        let mut stable = 0;
        for _ in 0..max_steps.max(1) {
            let height: u64 = self.eval(&expression).await?;
            if height == previous {
                stable += 1;
                if stable >= 3 {
                    break;
                }
            } else {
                stable = 0;
                previous = height;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Ok(())
    }

    /// Cookie header for the direct HTTP downloader (hotlink protection).
    pub async fn cookies_header(&self) -> Result<Option<String>, String> {
        let cookies = self
            .page
            .get_cookies()
            .await
            .map_err(|error| format!("не удалось прочитать куки: {error}"))?;
        let header = cookies
            .iter()
            .map(|cookie| format!("{}={}", cookie.name, cookie.value))
            .collect::<Vec<_>>()
            .join("; ");
        Ok(if header.is_empty() {
            None
        } else {
            Some(header)
        })
    }

    pub async fn close(mut self) {
        let _ = self.browser.close().await;
        self.handler.abort();
    }
}

impl Drop for BrowserSession {
    fn drop(&mut self) {
        self.handler.abort();
    }
}

/// Chromium found in the sandbox or on a developer machine.
pub fn default_executable() -> Option<PathBuf> {
    for candidate in [
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::sites::ImageRef;

    #[test]
    fn default_executable_is_optional() {
        // Must not panic when no browser is installed.
        let _ = default_executable();
    }

    #[tokio::test]
    async fn collects_images_from_a_local_page() {
        if std::env::var("ZPS_PARSER_BROWSER").is_err() {
            return;
        }
        let Some(executable) = default_executable() else {
            return;
        };
        let server = tiny_http::Server::http("127.0.0.1:0").expect("server");
        let port = server.server_addr().to_ip().expect("ip").port();
        let html = format!(
            r#"<html><body>
                <img src="http://127.0.0.1:{port}/comic/1.jpg" width="800" height="1200">
                <img src="http://127.0.0.1:{port}/comic/2.jpg" width="800" height="1200">
            </body></html>"#
        );
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                if request.url().ends_with("/page") {
                    let header = tiny_http::Header::from_bytes(
                        &b"Content-Type"[..],
                        &b"text/html; charset=utf-8"[..],
                    )
                    .expect("header");
                    let _ = request.respond(
                        tiny_http::Response::from_string(html.clone()).with_header(header),
                    );
                } else {
                    let _ = request.respond(tiny_http::Response::empty(404));
                }
            }
        });
        let dir = std::env::temp_dir().join(format!("zps-parser-browser-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let options = BrowserOptions {
            profile_dir: dir.clone(),
            headed: false,
            executable: Some(executable),
            ready_timeout_ms: 20_000,
            settle_ms: 100,
        };
        let session = BrowserSession::open(&options).await.expect("browser");
        session
            .goto(&format!("http://127.0.0.1:{port}/page"))
            .await
            .expect("page");
        let images: Vec<ImageRef> = session
            .eval(collect::COLLECT_IMAGES_JS)
            .await
            .expect("images");
        assert_eq!(images.len(), 2);
        assert!(images[0].width >= 800);
        session.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
