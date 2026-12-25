//! `tmanga` — headless runner for the selective pipeline.
//!
//!   tmanga run job.toml [--json] [--jobs N] [--dry-run]
//!   tmanga validate job.toml
//!   tmanga stages

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use zato_pereveli_studio_lib::parser::{
    self, BrowserOptions, CollectOptions, DownloadOptions, PostOptions,
};
use zato_pereveli_studio_lib::pipeline::{self, runner};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        usage();
        return ExitCode::from(2);
    };
    match command.as_str() {
        "stages" => {
            for stage in pipeline::stage::registered_stages() {
                println!("{stage}");
            }
            ExitCode::SUCCESS
        }
        "validate" => {
            let Some(path) = args.next() else {
                usage();
                return ExitCode::from(2);
            };
            match runner::validate_job(&PathBuf::from(path)) {
                Ok(stages) => {
                    println!("ok: {}", stages.join(" -> "));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::from(2)
                }
            }
        }
        "run" => run(args),
        "parse" => parse(args),
        other => {
            eprintln!("Неизвестная команда: {other}");
            usage();
            ExitCode::from(2)
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> ExitCode {
    let Some(path) = args.next() else {
        usage();
        return ExitCode::from(2);
    };
    let mut json = false;
    let mut dry_run = false;
    let mut jobs: Option<usize> = None;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--jobs" => {
                let Some(value) = args.next() else {
                    eprintln!("--jobs требует число");
                    return ExitCode::from(2);
                };
                match value.parse::<usize>() {
                    Ok(value) if value > 0 => jobs = Some(value),
                    _ => {
                        eprintln!("--jobs: ожидалось положительное число");
                        return ExitCode::from(2);
                    }
                }
            }
            other => {
                eprintln!("Неизвестный флаг: {other}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(jobs) = jobs {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build_global();
    }

    let prepared = match runner::prepare(&PathBuf::from(&path)) {
        Ok(prepared) => prepared,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    if dry_run {
        println!("{}", prepared.pipeline.stage_names().join(" -> "));
        return ExitCode::SUCCESS;
    }
    let job_id = prepared.config.id.clone();
    let mut ctx = prepared.ctx;
    match prepared.pipeline.run(&mut ctx) {
        Ok(report) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report)
                        .unwrap_or_else(|error| format!("{{\"error\":\"{error}\"}}"))
                );
            } else {
                eprintln!("job {job_id}: {} мс", report.total_ms);
                for stage in &report.stages {
                    eprintln!(
                        "  {:<10} {:>7} мс  {}",
                        stage.stage,
                        stage.duration_ms,
                        stage.notes.join("; ")
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

struct ParseArgs {
    slug: Option<String>,
    url: Option<String>,
    site: Option<String>,
    chapters: Option<String>,
    out: PathBuf,
    profile: PathBuf,
    headed: bool,
    workers: usize,
    dry_run: bool,
    json: bool,
    split_tall: bool,
    max_height: u32,
    merge_full: bool,
}

fn parse(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut parsed = ParseArgs {
        slug: None,
        url: None,
        site: None,
        chapters: None,
        out: PathBuf::new(),
        profile: PathBuf::from(".twmanga-profile"),
        headed: true,
        workers: 6,
        dry_run: false,
        json: false,
        split_tall: false,
        max_height: 4000,
        merge_full: false,
    };
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{flag} требует значение"))
        };
        match flag.as_str() {
            "--slug" => match value() {
                Ok(value) => parsed.slug = Some(value),
                Err(error) => return usage_error(&error),
            },
            "--url" => match value() {
                Ok(value) => parsed.url = Some(value),
                Err(error) => return usage_error(&error),
            },
            "--site" => match value() {
                Ok(value) => parsed.site = Some(value),
                Err(error) => return usage_error(&error),
            },
            "--chapters" => match value() {
                Ok(value) => parsed.chapters = Some(value),
                Err(error) => return usage_error(&error),
            },
            "--out" => match value() {
                Ok(value) => parsed.out = PathBuf::from(value),
                Err(error) => return usage_error(&error),
            },
            "--profile" => match value() {
                Ok(value) => parsed.profile = PathBuf::from(value),
                Err(error) => return usage_error(&error),
            },
            "--workers" => match value()
                .and_then(|value| value.parse().map_err(|_| "--workers: число".to_string()))
            {
                Ok(value) if value > 0 => parsed.workers = value,
                Ok(_) => return usage_error("--workers: ожидалось положительное число"),
                Err(error) => return usage_error(&error),
            },
            "--max-height" => match value()
                .and_then(|value| value.parse().map_err(|_| "--max-height: число".to_string()))
            {
                Ok(value) => parsed.max_height = value,
                Err(error) => return usage_error(&error),
            },
            "--headless" => parsed.headed = false,
            "--headed" => parsed.headed = true,
            "--dry-run" => parsed.dry_run = true,
            "--json" => parsed.json = true,
            "--split-tall" => parsed.split_tall = true,
            "--merge-full" => parsed.merge_full = true,
            other => return usage_error(&format!("неизвестный флаг: {other}")),
        }
    }
    if parsed.out.as_os_str().is_empty() {
        return usage_error("--out обязателен");
    }
    if parsed.slug.is_none() && parsed.url.is_none() {
        return usage_error("нужен --slug или --url");
    }
    if parsed.slug.is_some() && parsed.url.is_some() {
        return usage_error("--slug и --url взаимоисключающие");
    }
    if parsed.slug.is_some() && parsed.chapters.is_none() {
        return usage_error("для --slug обязателен --chapters (например, latest:5)");
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("не удалось создать runtime: {error}");
            return ExitCode::from(1);
        }
    };
    match runtime.block_on(parse_async(parsed)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("{message}");
    usage();
    ExitCode::from(2)
}

async fn parse_async(args: ParseArgs) -> Result<(), String> {
    let browser_options = BrowserOptions {
        profile_dir: args.profile.clone(),
        headed: args.headed,
        executable: parser::browser::default_executable(),
        ..BrowserOptions::default()
    };
    let spec = parser::site_config::load(args.site.as_deref().unwrap_or("twmanga"))?;
    let collect_options = CollectOptions {
        min_width: spec.min_width,
        min_height: spec.min_height,
        ..CollectOptions::default()
    };
    let post_options = PostOptions {
        split_tall: args.split_tall,
        max_height: args.max_height.max(1),
        merge_full: args.merge_full,
    };
    let cache_dir = args.profile.join("cache");

    let (chapters, single_url) = if let Some(url) = &args.url {
        let number = parser::sites::extract_chapter_number("", "", url)
            .ok_or_else(|| format!("не удалось определить номер главы из {url}"))?;
        (
            vec![parser::ChapterInfo {
                number,
                title: format!("Глава {number}"),
                urls: vec![url.clone()],
            }],
            true,
        )
    } else {
        let slug = args.slug.as_deref().unwrap_or_default();
        let selector = parser::parse_selector(args.chapters.as_deref().unwrap_or("all"))?;
        match parser::selector_numbers(&selector) {
            // Explicit numbers: build the twmanga URLs directly so any chapter
            // can be fetched, even one that is not linked on the comic page.
            Some(numbers) => {
                let chapters = numbers
                    .into_iter()
                    .map(|number| parser::ChapterInfo {
                        number,
                        title: format!("Глава {number}"),
                        urls: spec.chapter_urls(slug, number),
                    })
                    .collect();
                (chapters, false)
            }
            None => {
                let slug_url = spec.comic_url(slug);
                let session = parser::BrowserSession::open(&browser_options).await?;
                let discovered = parser::discover_with(&session, &slug_url, &spec).await;
                session.close().await;
                let discovered = discovered?;
                let available: Vec<u32> = discovered.iter().map(|chapter| chapter.number).collect();
                let selected = parser::select_chapters(&selector, &available);
                let selected_chapters: Vec<parser::ChapterInfo> = discovered
                    .into_iter()
                    .filter(|chapter| selected.contains(&chapter.number))
                    .collect();
                (selected_chapters, false)
            }
        }
    };
    if chapters.is_empty() {
        return Err("выбранные главы не найдены на странице".into());
    }
    if args.dry_run {
        for chapter in &chapters {
            println!("{}: {}", chapter.number, chapter.urls.join(" "));
        }
        return Ok(());
    }

    let session = parser::BrowserSession::open(&browser_options).await?;
    let mut collected: Vec<(parser::ChapterInfo, Vec<parser::sites::ImageRef>)> = Vec::new();
    for chapter in chapters {
        let images = parser::collect_chapter(
            &session,
            chapter.number,
            &chapter.urls,
            &collect_options,
            &cache_dir,
        )
        .await?;
        eprintln!("глава {}: {} изображений", chapter.number, images.len());
        collected.push((chapter, images));
    }
    let cookie = session.cookies_header().await.unwrap_or(None);
    session.close().await;

    let mut summaries = Vec::new();
    for (chapter, images) in collected {
        let output_dir = args.out.join(format!("Глава_{}", chapter.number));
        let mut download_options = DownloadOptions {
            output_dir: output_dir.clone(),
            workers: args.workers,
            ..DownloadOptions::default()
        };
        download_options.cookie = cookie.clone();
        struct Progress;
        impl parser::ProgressSink for Progress {
            fn on_image(&self, done: usize, total: usize) {
                eprintln!("\rизображение {done}/{total}");
            }
        }
        let report =
            parser::download::download_images(&images, &download_options, Arc::new(Progress))
                .await?;
        let post = parser::postprocess::postprocess_chapter(
            &output_dir,
            post_options.split_tall,
            post_options.max_height,
            post_options.merge_full,
        )?;
        if args.json {
            summaries.push(serde_json::json!({
                "chapter": chapter.number,
                "saved": report.saved,
                "skipped": report.skipped,
                "failed": report.failed,
                "split": post.split,
                "merged": post.merged.map(|path| path.display().to_string()),
                "errors": report.errors,
            }));
        } else {
            eprintln!(
                "глава {}: сохранено {}, пропущено {}, ошибок {}, разрезано {}, склеено {}",
                chapter.number,
                report.saved,
                report.skipped,
                report.failed,
                post.split,
                if post.merged.is_some() {
                    "да"
                } else {
                    "нет"
                }
            );
        }
        if report.failed > 0 {
            for error in &report.errors {
                eprintln!("  ошибка: {error}");
            }
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "chapters": summaries,
                "single_url": single_url,
            }))
            .unwrap_or_else(|error| format!("{{\"error\":\"{error}\"}}"))
        );
    }
    Ok(())
}

fn usage() {
    eprintln!("tmanga run <job.toml> [--json] [--jobs N] [--dry-run]");
    eprintln!("tmanga validate <job.toml>");
    eprintln!("tmanga stages");
    eprintln!("tmanga parse --slug <slug|url> --chapters 70-80,latest:5 --out <dir>");
    eprintln!("            [--site twmanga|<name>|sites/<name>.json] [--profile <dir>]");
    eprintln!("            [--headless] [--workers N] [--dry-run] [--json]");
    eprintln!("            [--split-tall --max-height 4000] [--merge-full]");
    eprintln!("tmanga parse --url <chapter-url> --out <dir> [--headless] [--json]");
}
