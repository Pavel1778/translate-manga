//! Job loading and execution shared by the CLI and the Tauri command.

use super::config::{apply_range, load_job, resolve_pages, JobConfig};
use super::{JobCtx, JobPaths, Pipeline, PipelineReport, StageParams};
use std::path::{Path, PathBuf};

pub struct PreparedJob {
    pub config: JobConfig,
    pub pipeline: Pipeline,
    pub ctx: JobCtx,
}

pub fn prepare(path: &Path) -> Result<PreparedJob, String> {
    let config = load_job(path)?;
    let job_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut page_paths = resolve_pages(job_dir, &config.pages)?;
    apply_range(&mut page_paths, config.range)?;
    let output = job_dir.join("out");
    let paths = JobPaths::new(job_dir, &output);
    let params = StageParams {
        job_dir: job_dir.to_path_buf(),
        job_id: config.id.clone(),
    };
    let mut ctx = JobCtx::new(paths, params);
    ctx.page_paths = page_paths;
    if let Some(ocr) = &config.steps.ocr {
        ctx.language = ocr.lang.clone();
    }
    let glossary_path = job_dir.join("glossary.json");
    if glossary_path.exists() {
        ctx.glossary = Some(crate::glossary::Glossary::load(&glossary_path)?);
    }
    let pipeline = Pipeline::from_config(&config, job_dir)?;
    pipeline.validate()?;
    Ok(PreparedJob {
        config,
        pipeline,
        ctx,
    })
}

pub fn validate_job(path: &Path) -> Result<Vec<&'static str>, String> {
    let prepared = prepare(path)?;
    Ok(prepared.pipeline.stage_names().to_vec())
}

pub fn run_job(path: &Path) -> Result<PipelineReport, String> {
    let PreparedJob {
        pipeline, mut ctx, ..
    } = prepare(path)?;
    pipeline.run(&mut ctx)
}

pub fn job_output(path: &Path) -> Result<PathBuf, String> {
    let config = load_job(path)?;
    let job_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let out = config
        .steps
        .export
        .as_ref()
        .map(|step| step.out.clone())
        .unwrap_or_else(|| "out".into());
    let out = Path::new(&out);
    Ok(if out.is_absolute() {
        out.to_path_buf()
    } else {
        job_dir.join(out)
    })
}
