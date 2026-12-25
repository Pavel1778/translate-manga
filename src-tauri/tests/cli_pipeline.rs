use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zps-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_job(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("job.toml");
    std::fs::write(&path, body).unwrap();
    path
}

fn tmanga() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tmanga"))
}

#[test]
fn cli_validate_dry_run_and_runtime_codes() {
    let dir = fixture("codes");
    std::fs::write(dir.join("001.png"), b"not an image").unwrap();
    let valid = write_job(
        &dir,
        "id=\"x\"\npages=\"*.png\"\n[steps]\nstitch={}\nexport={format=\"png\", out=\"out\"}\n",
    );

    let output = tmanga().arg("validate").arg(&valid).output().unwrap();
    assert!(output.status.success());

    let output = tmanga()
        .arg("run")
        .arg(&valid)
        .arg("--dry-run")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!dir.join("out").exists());

    let broken = dir.join("broken.toml");
    std::fs::write(&broken, "id=\"x\"\npages=\"*.png\"\n[steps]\n").unwrap();
    let output = tmanga().arg("validate").arg(&broken).output().unwrap();
    assert_eq!(output.status.code(), Some(2));

    let output = tmanga().arg("run").arg(&valid).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "corrupt page is a runtime error"
    );

    let output = tmanga().arg("stages").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("inpaint"));
    let _ = std::fs::remove_dir_all(&dir);
}
