//! ONNX Runtime environment.
//!
//! `ort` 2.0 requires an explicit [`Environment`] and allows only one per
//! process. It is created once and kept alive for the lifetime of the app;
//! `ort` stores only a weak reference globally, so dropping it would break
//! later sessions.
//!
//! The runtime is loaded dynamically (`load-dynamic`): a static ONNX Runtime
//! bundles its own protobuf and clashes with `sentencepiece-sys` (ct2rs) at
//! link time. Point `ORT_DYLIB_PATH` at `libonnxruntime.so`, or place it next
//! to the binary.

use std::path::PathBuf;
use std::sync::OnceLock;

static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();

/// Return the process-wide ONNX Runtime environment, creating it on first use.
pub fn environment() -> Result<&'static ort::environment::Environment, String> {
    match ENV.get_or_init(|| {
        let path = dylib_path().ok_or_else(|| {
            "ONNX Runtime dylib не найден: задайте ORT_DYLIB_PATH (libonnxruntime.so) \
             или положите библиотеку рядом с бинарником"
                .to_string()
        })?;
        ort::init_from(&path)
            .map_err(|error| format!("ONNX Runtime dylib {}: {error}", path.display()))?
            .with_name("zato-pereveli-studio")
            .build()
            .map_err(|error| format!("ONNX Runtime environment: {error}"))
    }) {
        Ok(environment) => Ok(environment),
        Err(error) => Err(error.clone()),
    }
}

fn dylib_path() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("ORT_DYLIB_PATH") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let name = format!(
        "{}onnxruntime{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(&name));
        }
    }
    for dir in ["/usr/lib/x86_64-linux-gnu", "/usr/local/lib", "/usr/lib"] {
        candidates.push(PathBuf::from(dir).join(&name));
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    /// Proves a shared ONNX Runtime actually loads and initialises, not just
    /// that the crate compiled. Needs `ORT_DYLIB_PATH` (or a dylib next to the
    /// test binary).
    #[test]
    fn environment_initialises() {
        super::environment().expect("ONNX Runtime environment");
    }
}
