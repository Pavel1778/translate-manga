//! Local crash reports and a short action log for panic diagnostics.
//!
//! Release builds use `panic = "abort"`, so a panic ends the process; the hook
//! still runs first and writes a report next to the app data. Nothing leaves
//! the machine.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_REPORTS: usize = 10;
const MAX_EVENTS: usize = 50;

static EVENTS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Directory for crash reports: `ZPS_DATA_DIR/logs` or the platform data dir.
pub fn logs_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("ZPS_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("logs");
        }
    }
    dirs::data_dir()
        .map(|dir| dir.join("zato-pereveli-studio").join("logs"))
        .unwrap_or_else(|| std::env::temp_dir().join("zato-pereveli-studio-logs"))
}

/// Remember the last user-visible operations for the next crash report.
pub fn record_event(event: impl Into<String>) {
    if let Ok(mut events) = EVENTS.lock() {
        events.push_back(event.into());
        while events.len() > MAX_EVENTS {
            events.pop_front();
        }
    }
}

fn recent_events() -> Vec<String> {
    EVENTS
        .lock()
        .map(|events| events.iter().cloned().collect())
        .unwrap_or_default()
}

/// Install a panic hook that writes a local report before the process aborts.
pub fn install_panic_hook() {
    let dir = logs_dir();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = payload_message(info);
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown".into());
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let body = report_body(&message, &location, &thread);
        let _ = write_report_file(&dir, &body);
        previous(info);
    }));
}

fn payload_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    if let Some(message) = info.payload().downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = info.payload().downcast_ref::<String>() {
        message.clone()
    } else {
        "non-string panic payload".into()
    }
}

fn report_body(message: &str, location: &str, thread: &str) -> String {
    report_body_with_events(message, location, thread, &recent_events())
}

fn report_body_with_events(
    message: &str,
    location: &str,
    thread: &str,
    events: &[String],
) -> String {
    let mut body = String::new();
    let _ = writeln!(body, "version: {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(
        body,
        "os: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(body, "thread: {thread}");
    let _ = writeln!(body, "location: {location}");
    let _ = writeln!(body, "message: {message}");
    let _ = writeln!(
        body,
        "backtrace:\n{}",
        std::backtrace::Backtrace::force_capture()
    );
    body.push_str("recent events:\n");
    for event in events {
        let _ = writeln!(body, "  {event}");
    }
    body
}

fn write_report_file(dir: &Path, body: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("crash-{}-{}.log", timestamp(), std::process::id()));
    std::fs::write(&path, body)?;
    rotate(dir);
    Ok(path)
}

fn rotate(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut reports: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().starts_with("crash-"))
                .unwrap_or(false)
        })
        .collect();
    reports.sort();
    if reports.len() > MAX_REPORTS {
        for path in &reports[..reports.len() - MAX_REPORTS] {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn timestamp() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let seconds = millis / 1000;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let rem = seconds.rem_euclid(86_400);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}-{:03}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        millis % 1000
    )
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zps-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn report_body_carries_context_and_recent_events() {
        let body = report_body_with_events(
            "boom",
            "src/lib.rs:42",
            "worker",
            &["test-event-crash-report".to_string()],
        );
        assert!(body.contains(&format!("version: {}", env!("CARGO_PKG_VERSION"))));
        assert!(body.contains(std::env::consts::OS));
        assert!(body.contains("thread: worker"));
        assert!(body.contains("location: src/lib.rs:42"));
        assert!(body.contains("message: boom"));
        assert!(body.contains("test-event-crash-report"));
    }

    #[test]
    fn recent_events_are_capped() {
        for index in 0..(MAX_EVENTS + 10) {
            record_event(format!("event-{index}"));
        }
        let events = recent_events();
        assert_eq!(events.len(), MAX_EVENTS);
        assert!(events.last().unwrap().starts_with("event-"));
    }

    #[test]
    fn crash_reports_are_rotated() {
        let dir = dir("rotate");
        std::fs::create_dir_all(&dir).unwrap();
        for index in 0..(MAX_REPORTS + 2) {
            let path = dir.join(format!("crash-20260101000000-{index:03}.log"));
            std::fs::write(&path, "body").unwrap();
        }
        rotate(&dir);
        let left = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .count();
        assert_eq!(left, MAX_REPORTS);
        assert!(!dir.join("crash-20260101000000-000.log").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_report_file_creates_the_directory() {
        let dir = dir("write").join("nested");
        let path = write_report_file(&dir, "body").expect("report");
        assert!(path.exists());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "body");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn timestamp_has_a_sortable_shape() {
        let stamp = timestamp();
        assert_eq!(stamp.len(), 19, "{stamp}");
        assert!(stamp
            .chars()
            .all(|character| character.is_ascii_digit() || character == '-'));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}
