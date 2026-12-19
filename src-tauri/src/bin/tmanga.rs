//! `tmanga` — headless runner for the selective pipeline.
//!
//!   tmanga run job.toml [--json] [--jobs N] [--dry-run]
//!   tmanga validate job.toml
//!   tmanga stages

use std::path::PathBuf;
use std::process::ExitCode;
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

fn usage() {
    eprintln!("tmanga run <job.toml> [--json] [--jobs N] [--dry-run]");
    eprintln!("tmanga validate <job.toml>");
    eprintln!("tmanga stages");
}
