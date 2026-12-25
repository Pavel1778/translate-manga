//! Run a TOML job and print per-stage timings as JSON.
//!
//!   ZPS_PIPELINE_JOB=/tmp/job/job.toml \
//!     CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example pipeline_bench

use zato_pereveli_studio_lib::pipeline::runner;

fn main() {
    let path = std::env::var("ZPS_PIPELINE_JOB").unwrap_or_else(|_| "job.toml".into());
    let started = std::time::Instant::now();
    match runner::run_job(std::path::Path::new(&path)) {
        Ok(report) => {
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            eprintln!("total wall: {} ms", started.elapsed().as_millis());
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
