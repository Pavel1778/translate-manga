//! Internal selective pipeline: stages over the existing editor modules.
//!
//! The GUI and the `tmanga` CLI build the same [`Pipeline`] from a job config and
//! call [`Pipeline::run`]. Stages are thin wrappers; image algorithms stay in
//! their modules.

pub mod config;
pub mod runner;
pub mod stage;

use crate::page_analysis::PageAnalysis;
use crate::stitcher::PageInfo;
use image::RgbImage;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub use config::{JobConfig, StepsConfig};

/// One OCR/translation block in page-local coordinates.
#[derive(Clone, Debug, Default)]
pub struct TextBlock {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Source text as recognised by OCR.
    pub text: String,
    /// Final Russian text; empty means "do not letter this block".
    pub translation: String,
    pub confidence: f32,
    /// `vision::RegionKind` label.
    pub kind: String,
    pub translatable: bool,
    /// Final cleaning state of this block in the output image.
    pub cleaned: bool,
    /// Whether the translation was lettered inside the box.
    pub fits: bool,
    /// Font size actually used by the renderer.
    pub font_size: f32,
    /// Text-tight box (union of OCR lines) in page coordinates. The block box
    /// stays the bubble area used for cleaning; this is where the text is.
    pub text_box: Option<[f32; 4]>,
}

#[derive(Clone, Debug)]
pub struct JobPaths {
    pub job_dir: PathBuf,
    pub input: PathBuf,
    pub output: PathBuf,
    pub temp: PathBuf,
}

impl JobPaths {
    pub fn new(job_dir: &Path, output: &Path) -> Self {
        Self {
            job_dir: job_dir.to_path_buf(),
            input: job_dir.to_path_buf(),
            output: output.to_path_buf(),
            temp: std::env::temp_dir(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StageParams {
    pub job_dir: PathBuf,
    pub job_id: String,
}

pub struct JobCtx {
    pub pages: Vec<RgbImage>,
    pub strip: Option<RgbImage>,
    pub page_infos: Vec<PageInfo>,
    pub page_paths: Vec<PathBuf>,
    pub page_analysis: Vec<PageAnalysis>,
    pub masks: Vec<(usize, crate::cleaner::Mask)>,
    pub blocks: Vec<TextBlock>,
    /// OCR regions rejected as fragments: kept for review, never translated.
    pub ocr_fragments: Vec<TextBlock>,
    pub units: Vec<crate::dialogue::DialogueUnit>,
    pub cleaning: crate::qa::CleaningStats,
    pub glossary: Option<crate::glossary::Glossary>,
    pub language: String,
    pub paths: JobPaths,
    pub params: StageParams,
}

impl JobCtx {
    pub fn new(paths: JobPaths, params: StageParams) -> Self {
        Self {
            pages: Vec::new(),
            strip: None,
            page_infos: Vec::new(),
            page_paths: Vec::new(),
            page_analysis: Vec::new(),
            masks: Vec::new(),
            blocks: Vec::new(),
            ocr_fragments: Vec::new(),
            units: Vec::new(),
            cleaning: Default::default(),
            glossary: None,
            language: "chi_sim".into(),
            paths,
            params,
        }
    }

    /// Pages whose pixels duplicate an earlier page, mapped to the canonical page.
    pub fn duplicate_map(&self) -> Vec<Option<usize>> {
        self.page_analysis
            .iter()
            .map(|analysis| analysis.duplicate_of)
            .collect()
    }

    /// Rebuild the vertical strip after a stage changed one or more pages.
    pub fn rebuild_strip(&mut self) {
        if self.pages.is_empty() {
            self.strip = None;
            return;
        }
        let width = self
            .pages
            .iter()
            .map(|page| page.width())
            .max()
            .unwrap_or(1);
        let height: u32 = self.pages.iter().map(|page| page.height()).sum();
        let mut strip = RgbImage::from_pixel(width, height.max(1), image::Rgb([255, 255, 255]));
        let mut y = 0u32;
        for page in &self.pages {
            image::imageops::replace(&mut strip, page, 0, y as i64);
            y += page.height();
        }
        self.strip = Some(strip);
    }

    pub fn page_rects(&self) -> Vec<(u32, u32, u32)> {
        self.page_infos
            .iter()
            .map(|page| (page.y, page.height, page.width))
            .collect()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageReport {
    pub stage: &'static str,
    pub duration_ms: u64,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineReport {
    pub job_id: String,
    pub total_ms: u64,
    pub stages: Vec<StageReport>,
}

pub trait Stage: Send + Sync {
    fn name(&self) -> &'static str;
    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String>;
}

pub struct Pipeline {
    stages: Vec<Box<dyn Stage>>,
    names: Vec<&'static str>,
}

impl Pipeline {
    pub fn from_config(config: &JobConfig, job_dir: &Path) -> Result<Self, String> {
        let mut stages: Vec<Box<dyn Stage>> = Vec::new();
        if let Some(step) = &config.steps.stitch {
            stages.push(Box::new(stage::StitchStage::new(step.clone())?));
        }
        if let Some(step) = &config.steps.detect {
            let language = step
                .language
                .clone()
                .or_else(|| config.steps.ocr.as_ref().map(|ocr| ocr.lang.clone()))
                .unwrap_or_else(|| "chi_sim".to_string());
            stages.push(Box::new(stage::DetectStage::new(
                step.clone(),
                job_dir,
                &language,
            )));
        }
        if let Some(step) = &config.steps.ocr {
            stages.push(Box::new(stage::OcrStage::new(step.clone())));
        }
        if let Some(step) = &config.steps.translate {
            stages.push(Box::new(stage::TranslateStage::new(step.clone())));
        }
        if let Some(step) = &config.steps.mask {
            stages.push(Box::new(stage::MaskStage::new(step.clone())));
        }
        if let Some(step) = &config.steps.inpaint {
            stages.push(Box::new(stage::InpaintStage::new(step.clone())));
        }
        if let Some(step) = &config.steps.typeset {
            stages.push(Box::new(stage::TypesetStage::new(step.clone())));
        }
        if let Some(step) = &config.steps.qa {
            stages.push(Box::new(stage::QaStage::new(step.clone(), job_dir)));
        }
        if let Some(step) = &config.steps.export {
            stages.push(Box::new(stage::ExportStage::new(step.clone(), job_dir)));
        }
        let names: Vec<&'static str> = stages.iter().map(|stage| stage.name()).collect();
        validate_stage_names(&names)?;
        Ok(Self { stages, names })
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_stage_names(&self.names)
    }

    pub fn stage_names(&self) -> &[&'static str] {
        &self.names
    }

    pub fn run(&self, ctx: &mut JobCtx) -> Result<PipelineReport, String> {
        self.validate()?;
        let started = Instant::now();
        let mut stages = Vec::with_capacity(self.stages.len());
        for stage in &self.stages {
            let stage_started = Instant::now();
            let notes = stage.run(ctx)?;
            stages.push(StageReport {
                stage: stage.name(),
                duration_ms: stage_started.elapsed().as_millis() as u64,
                notes,
            });
        }
        Ok(PipelineReport {
            job_id: ctx.params.job_id.clone(),
            total_ms: started.elapsed().as_millis() as u64,
            stages,
        })
    }
}

fn validate_stage_names(names: &[&'static str]) -> Result<(), String> {
    let has = |name: &str| names.contains(&name);
    if names.is_empty() {
        return Err("В job нет ни одной стадии".into());
    }
    if names.iter().any(|name| *name != "stitch") && !has("stitch") {
        return Err("Стадии detect/ocr/mask/inpaint/typeset/export требуют stitch".into());
    }
    if has("qa") && !has("ocr") {
        return Err("qa требует ocr".into());
    }
    if has("inpaint") && !has("mask") && !has("detect") {
        return Err("inpaint требует mask или detect".into());
    }
    if has("typeset") && (!has("ocr") || !has("translate")) {
        return Err("typeset требует ocr и translate".into());
    }
    if has("export") && !has("stitch") {
        return Err("export требует stitch (источник изображения)".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn fixture_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("zps-pipeline-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn job(dir: &Path, steps: &str) -> PathBuf {
        let path = dir.join("job.toml");
        std::fs::write(
            &path,
            format!("id = \"fixture\"\npages = \"*.png\"\n[steps]\n{steps}"),
        )
        .unwrap();
        path
    }

    #[test]
    fn parses_a_valid_job_and_keeps_stage_order() {
        let config: JobConfig = toml::from_str(
            r#"
id = "ch12"
pages = "in/*.png"
[steps]
export = { format = "png", out = "out" }
stitch = { direction = "vertical" }
mask = { mode = "magic_wand", seed = [1, 2], tolerance = 20 }
inpaint = { method = "telea" }
"#,
        )
        .unwrap();
        assert_eq!(config.id, "ch12");
        let pipeline = Pipeline::from_config(&config, Path::new(".")).unwrap();
        assert_eq!(
            pipeline.stage_names(),
            &["stitch", "mask", "inpaint", "export"]
        );
    }

    #[test]
    fn rejects_unknown_step_and_unknown_key() {
        let unknown_step: Result<JobConfig, _> =
            toml::from_str("id=\"x\"\npages=\"*.png\"\n[steps]\nbad = {}\n");
        assert!(unknown_step.is_err());
        let unknown_key: Result<JobConfig, _> = toml::from_str(
            "id=\"x\"\npages=\"*.png\"\n[steps]\nstitch = { direction=\"vertical\", foo=1 }\n",
        );
        assert!(unknown_key.is_err());
    }

    #[test]
    fn validates_dag_dependencies() {
        let no_ocr: JobConfig = toml::from_str(
            "id=\"x\"\npages=\"*.png\"\n[steps]\nstitch={}\ntranslate={provider=\"none\"}\ntypeset={}\nexport={}\n",
        )
        .unwrap();
        assert!(Pipeline::from_config(&no_ocr, Path::new(".")).is_err());

        let no_stitch: JobConfig =
            toml::from_str("id=\"x\"\npages=\"*.png\"\n[steps]\nexport={}\n").unwrap();
        assert!(Pipeline::from_config(&no_stitch, Path::new(".")).is_err());

        let no_mask: JobConfig = toml::from_str(
            "id=\"x\"\npages=\"*.png\"\n[steps]\nstitch={}\ninpaint={}\nexport={}\n",
        )
        .unwrap();
        assert!(Pipeline::from_config(&no_mask, Path::new(".")).is_err());
    }

    #[test]
    fn runs_a_golden_job_without_ocr() {
        let dir = fixture_dir("golden");
        for (index, color) in [(0u32, [200, 20, 20]), (1, [20, 20, 200])] {
            let image = RgbImage::from_pixel(64, 96, Rgb(color));
            image
                .save(dir.join(format!("{:03}.png", index + 1)))
                .unwrap();
        }
        let path = job(
            &dir,
            "stitch = { direction = \"vertical\" }\nmask = { mode = \"magic_wand\", page = 0, seed = [1, 1], tolerance = 10, contiguous = true }\ninpaint = { method = \"telea\", radius = 3 }\nexport = { format = \"png\", out = \"out\" }\n",
        );
        let report = runner::run_job(&path).unwrap();
        assert_eq!(report.job_id, "fixture");
        assert_eq!(report.stages.len(), 4);
        assert!(report.total_ms > 0);
        assert!(dir.join("out/001.png").is_file());
        assert!(dir.join("out/002.png").is_file());
        assert!(std::fs::metadata(dir.join("out/001.png")).unwrap().len() > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn runs_a_golden_job_with_webp_and_pdf_exports() {
        let dir = fixture_dir("formats");
        RgbImage::from_pixel(32, 48, Rgb([120, 30, 200]))
            .save(dir.join("001.png"))
            .unwrap();
        RgbImage::from_pixel(32, 48, Rgb([20, 200, 30]))
            .save(dir.join("002.png"))
            .unwrap();

        let webp_job = job(
            &dir,
            "stitch = {}\nexport = { format = \"webp\", out = \"webp\" }\n",
        );
        let report = runner::run_job(&webp_job).unwrap();
        assert!(report.stages[1].notes[0].contains("2 файлов"));
        let bytes = std::fs::read(dir.join("webp/001.webp")).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");

        let pdf_job = job(
            &dir,
            "stitch = {}\nexport = { format = \"pdf\", out = \"pdf\" }\n",
        );
        let report = runner::run_job(&pdf_job).unwrap();
        assert!(report.stages[1].notes[0].contains("1 файлов"));
        let bytes = std::fs::read(dir.join("pdf/fixture.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert_eq!(
            bytes.windows(12).filter(|w| *w == b"/Type /Page ").count(),
            2
        );
        assert!(bytes.windows(10).any(|w| w == b"/DCTDecode"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dry_run_does_not_create_output() {
        let dir = fixture_dir("dry");
        RgbImage::from_pixel(16, 24, Rgb([1, 2, 3]))
            .save(dir.join("001.png"))
            .unwrap();
        let path = job(
            &dir,
            "stitch = {}\nexport = { format = \"png\", out = \"out\" }\n",
        );
        let prepared = runner::prepare(&path).unwrap();
        assert!(!dir.join("out").exists());
        assert_eq!(prepared.pipeline.stage_names(), &["stitch", "export"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn range_keeps_the_requested_window_of_sorted_pages() {
        let mut files: Vec<PathBuf> = (1..=5)
            .map(|index| PathBuf::from(format!("{index:03}.png")))
            .collect();
        config::apply_range(&mut files, Some([2, 4])).unwrap();
        assert_eq!(
            files,
            vec![
                PathBuf::from("002.png"),
                PathBuf::from("003.png"),
                PathBuf::from("004.png")
            ]
        );

        let mut single: Vec<PathBuf> = (1..=5)
            .map(|index| PathBuf::from(format!("{index:03}.png")))
            .collect();
        config::apply_range(&mut single, Some([3, 3])).unwrap();
        assert_eq!(single, vec![PathBuf::from("003.png")]);

        let mut untouched = single.clone();
        config::apply_range(&mut untouched, None).unwrap();
        assert_eq!(untouched, single);
    }

    #[test]
    fn range_rejects_invalid_bounds() {
        let make = || -> Vec<PathBuf> {
            (1..=3)
                .map(|index| PathBuf::from(format!("{index:03}.png")))
                .collect()
        };
        assert!(config::apply_range(&mut make(), Some([0, 2])).is_err());
        assert!(config::apply_range(&mut make(), Some([3, 2])).is_err());
        assert!(config::apply_range(&mut make(), Some([1, 4])).is_err());
    }

    #[test]
    fn pages_sort_naturally_before_range_is_applied() {
        let dir = fixture_dir("natural");
        for name in ["page10.png", "page2.png", "page1.png"] {
            RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]))
                .save(dir.join(name))
                .unwrap();
        }
        let resolved = config::resolve_pages(&dir, "*.png").unwrap();
        let names: Vec<String> = resolved
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["page1.png", "page2.png", "page10.png"]);

        let mut second = resolved.clone();
        config::apply_range(&mut second, Some([2, 2])).unwrap();
        assert_eq!(
            second[0].file_name().unwrap().to_string_lossy(),
            "page2.png"
        );

        let mut third = resolved;
        config::apply_range(&mut third, Some([3, 3])).unwrap();
        assert_eq!(
            third[0].file_name().unwrap().to_string_lossy(),
            "page10.png"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pages_with_the_same_name_sort_by_full_path() {
        let dir = fixture_dir("ties");
        for sub in ["b", "a"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
            RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]))
                .save(dir.join(sub).join("001.png"))
                .unwrap();
        }
        let resolved = config::resolve_pages(&dir, "*/001.png").unwrap();
        assert_eq!(resolved.len(), 2);
        for (path, expected_parent) in resolved.iter().zip(["a", "b"]) {
            assert_eq!(
                path.parent()
                    .and_then(|parent| parent.file_name())
                    .map(|name| name.to_string_lossy().to_string())
                    .as_deref(),
                Some(expected_parent),
                "{resolved:?}"
            );
            assert_eq!(path.file_name().unwrap(), "001.png");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn range_limits_a_golden_job_to_the_requested_pages() {
        let dir = fixture_dir("range");
        let colors = [
            [200, 20, 20],
            [20, 200, 20],
            [20, 20, 200],
            [200, 200, 20],
            [20, 200, 200],
        ];
        for (index, color) in colors.iter().enumerate() {
            RgbImage::from_pixel(32, 48, Rgb(*color))
                .save(dir.join(format!("{:03}.png", index + 1)))
                .unwrap();
        }
        let path = dir.join("job.toml");
        std::fs::write(
            &path,
            "id = \"range\"\npages = \"*.png\"\nrange = [2, 4]\n[steps]\nstitch = {}\nexport = { format = \"png\", out = \"out\" }\n",
        )
        .unwrap();
        let report = runner::run_job(&path).unwrap();
        assert!(report.stages[0].notes[0].contains("3 страниц"));
        let mut exported: Vec<_> = std::fs::read_dir(dir.join("out"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        exported.sort();
        assert_eq!(exported, vec!["001.png", "002.png", "003.png"]);
        for (index, name) in ["001.png", "002.png", "003.png"].iter().enumerate() {
            let pixel = image::open(dir.join("out").join(name))
                .unwrap()
                .to_rgb8()
                .get_pixel(1, 1)
                .0;
            assert_eq!(pixel, colors[index + 1]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn context(dir: &Path) -> JobCtx {
        let paths = JobPaths::new(dir, &dir.join("out"));
        JobCtx::new(
            paths,
            StageParams {
                job_dir: dir.to_path_buf(),
                job_id: "test".into(),
            },
        )
    }

    #[test]
    fn manual_detect_applies_right_to_left_reading_order() {
        let dir = fixture_dir("detect-order");
        std::fs::write(
            dir.join("boxes.json"),
            r#"{"boxes":[
                {"page":0,"x":10,"y":10,"w":40,"h":20},
                {"page":0,"x":200,"y":12,"w":40,"h":20},
                {"page":0,"x":100,"y":14,"w":40,"h":20}
            ]}"#,
        )
        .unwrap();
        let mut ctx = context(&dir);
        ctx.pages = vec![RgbImage::from_pixel(400, 200, Rgb([255, 255, 255]))];
        let step = super::config::DetectStep {
            mode: "manual".into(),
            boxes: Some("boxes.json".into()),
            language: Some("jpn".into()),
        };
        let stage = stage::DetectStage::new(step, &dir, "jpn");
        stage.run(&mut ctx).unwrap();
        let xs: Vec<f32> = ctx.blocks.iter().map(|block| block.x).collect();
        assert_eq!(xs, vec![200.0, 100.0, 10.0]);
        assert_eq!(ctx.language, "jpn");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn translate_stage_refuses_to_fake_a_provider() {
        let dir = fixture_dir("translate-none");
        let mut ctx = context(&dir);
        ctx.blocks = vec![TextBlock {
            page: 0,
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            text: "你好".into(),
            ..Default::default()
        }];
        let none = stage::TranslateStage::new(super::config::TranslateStep {
            provider: "none".into(),
            target: None,
            model: None,
            base_url: None,
            api_key_env: None,
            context: None,
            review: false,
        });
        let notes = none.run(&mut ctx).unwrap();
        assert!(notes[0].contains("не выполняется"));
        assert!(ctx.blocks[0].translation.is_empty());

        let gemini = stage::TranslateStage::new(super::config::TranslateStep {
            provider: "gemini".into(),
            target: Some("ru".into()),
            model: Some("some-model".into()),
            base_url: None,
            api_key_env: Some("ZPS_TEST_MISSING_KEY".into()),
            context: None,
            review: false,
        });
        let error = gemini.run(&mut ctx).unwrap_err();
        assert!(error.contains("API-ключ"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn qa_stage_reports_rollback_and_skips_honestly() {
        let dir = fixture_dir("qa-stage");
        let mut ctx = context(&dir);
        ctx.pages = vec![RgbImage::from_pixel(100, 100, Rgb([255, 255, 255]))];
        let options = crate::page_analysis::AnalyzeOptions::default();
        ctx.page_analysis = vec![crate::page_analysis::analyze_page(
            &ctx.pages[0],
            0,
            &options,
        )];
        ctx.blocks = vec![
            TextBlock {
                page: 0,
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 20.0,
                text: "你好".into(),
                translation: "Привет".into(),
                confidence: 0.9,
                kind: "speech".into(),
                translatable: true,
                cleaned: true,
                fits: true,
                font_size: 20.0,
                ..Default::default()
            },
            TextBlock {
                page: 0,
                x: 10.0,
                y: 40.0,
                w: 50.0,
                h: 20.0,
                text: "再见".into(),
                confidence: 0.9,
                kind: "speech".into(),
                translatable: true,
                cleaned: false,
                fits: false,
                font_size: 0.0,
                ..Default::default()
            },
        ];
        ctx.cleaning = crate::qa::CleaningStats {
            attempted: 2,
            succeeded: 1,
            incomplete: 0,
            rejected: 0,
            rolled_back: 1,
        };
        let qa_step = super::config::QaStep {
            out: "qa.json".into(),
        };
        let stage = stage::QaStage::new(qa_step, &dir);
        stage.run(&mut ctx).unwrap();
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("qa.json")).unwrap()).unwrap();
        assert_eq!(value["translated"], 1);
        assert_eq!(value["skipped"], 1);
        assert_eq!(value["overflow"], 0);
        assert_eq!(value["lettering_skipped"], 1);
        assert!((value["scores"]["cleaning"]["score"].as_f64().unwrap() - 0.5).abs() < 1e-6);
        assert!(value["scores"]["lettering"]["basis"]
            .as_str()
            .unwrap()
            .contains("skipped"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typeset_cleans_the_original_strokes_before_lettering() {
        let dir = fixture_dir("typeset-clean");
        let mut original = RgbImage::from_pixel(200, 100, Rgb([255, 255, 255]));
        for x in (12..48).step_by(4) {
            for y in 12..28 {
                original.put_pixel(x, y, Rgb([0, 0, 0]));
                original.put_pixel(x + 1, y, Rgb([0, 0, 0]));
            }
        }
        let block = TextBlock {
            page: 0,
            x: 8.0,
            y: 8.0,
            w: 60.0,
            h: 26.0,
            text: "HELLO".into(),
            translation: "Привет".into(),
            confidence: 0.9,
            kind: "speech".into(),
            translatable: true,
            ..Default::default()
        };
        let mean_luma = |image: &RgbImage| {
            let mut sum = 0u64;
            let mut count = 0u64;
            for y in 10..30 {
                for x in 10..50 {
                    sum += image.get_pixel(x, y)[0] as u64;
                    count += 1;
                }
            }
            sum as f32 / count as f32
        };

        let mut keep = context(&dir);
        keep.pages = vec![original.clone()];
        keep.blocks = vec![block.clone()];
        let without = stage::TypesetStage::new(super::config::TypesetStep {
            font: "Noto Sans".into(),
            auto_fit: true,
            font_size: 24.0,
            clean: false,
        });
        without.run(&mut keep).unwrap();

        let mut clean = context(&dir);
        clean.pages = vec![original];
        clean.blocks = vec![block];
        let with = stage::TypesetStage::new(super::config::TypesetStep {
            font: "Noto Sans".into(),
            auto_fit: true,
            font_size: 24.0,
            clean: true,
        });
        let notes = with.run(&mut clean).unwrap();

        assert_eq!(clean.cleaning.attempted, 1);
        assert_eq!(clean.cleaning.succeeded, 1);
        assert!(clean.blocks[0].cleaned);
        assert!(clean.blocks[0].fits);
        assert!(clean.blocks[0].font_size >= 10.0);
        let delta = mean_luma(&clean.pages[0]) - mean_luma(&keep.pages[0]);
        assert!(
            delta > 40.0,
            "the original strokes must be erased before lettering, delta={delta}"
        );
        assert!(notes.iter().any(|note| note.contains("очищено")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ocr_lines_union_is_normalized_to_the_region() {
        let line = |x: f32, y: f32, w: f32, h: f32| crate::ocr::OcrLine {
            x,
            y,
            w,
            h,
            text: "x".into(),
            confidence: 90.0,
        };
        let bounds = stage::lines_box(
            &[line(0.1, 0.2, 0.4, 0.3), line(0.1, 0.6, 0.4, 0.2)],
            400,
            500,
        )
        .unwrap();
        assert!((bounds.0 - 0.1).abs() < 1e-6);
        assert!((bounds.1 - 0.2).abs() < 1e-6);
        assert!((bounds.2 - 0.4).abs() < 1e-6);
        assert!((bounds.3 - 0.6).abs() < 1e-6);
        // page mapping used by the stage: block (100,200,400,500)
        let page = (100.0 + bounds.0 * 400.0, 200.0 + bounds.1 * 500.0);
        assert!((page.0 - 140.0).abs() < 1e-3);
        assert!((page.1 - 300.0).abs() < 1e-3);
        assert!(stage::lines_box(&[], 400, 500).is_none());
    }

    #[test]
    fn single_glyph_cjk_regions_are_dropped_as_fragments() {
        assert!(stage::is_cjk_fragment("区", "chi_sim"));
        assert!(stage::is_cjk_fragment("NS", "chi_sim"));
        assert!(!stage::is_cjk_fragment("你好", "chi_sim"));
        assert!(!stage::is_cjk_fragment("好。", "chi_sim"));
        assert!(!stage::is_cjk_fragment("OK", "eng"));
    }

    #[test]
    fn qa_step_requires_ocr_in_the_dag() {
        let config: JobConfig =
            toml::from_str("id=\"x\"\npages=\"*.png\"\n[steps]\nstitch={}\nqa={}\nexport={}\n")
                .unwrap();
        assert!(Pipeline::from_config(&config, Path::new(".")).is_err());
    }
}
