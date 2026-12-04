//! Service logs: what a service prints, and what the daemon does with it,
//! one timestamped line at a time, in `<name>.log`. Past [`MAX_SIZE`] the
//! file becomes `<name>.log.1`, replacing the previous one.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tokio::sync::broadcast;

pub const MAX_SIZE: u64 = 1024 * 1024;

pub struct LogSink {
    path: PathBuf,
    file: Mutex<Option<(std::fs::File, u64)>>,
    tx: broadcast::Sender<String>,
}

impl LogSink {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            file: Mutex::new(None),
            tx: broadcast::channel(256).0,
        }
    }

    /// New lines, as they are written.
    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }

    /// A line the service printed; `stream` is `out` or `err`.
    pub fn output(&self, stream: &str, text: &str) {
        self.write(&format!("{} {stream}| {text}", timestamp()));
    }

    /// Something the daemon did.
    pub fn event(&self, text: &str) {
        self.write(&format!("{} nux| {text}", timestamp()));
    }

    fn write(&self, line: &str) {
        let _ = self.tx.send(line.to_string());
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        // Logging is best effort: a full disk must not stop services.
        let _ = (|| -> std::io::Result<()> {
            if file.as_ref().is_some_and(|(_, size)| *size >= MAX_SIZE) {
                *file = None;
                std::fs::rename(&self.path, rotated(&self.path))?;
            }
            if file.is_none() {
                if let Some(dir) = self.path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                let opened = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)?;
                let size = opened.metadata()?.len();
                *file = Some((opened, size));
            }
            let (out, size) = file.as_mut().expect("opened above");
            out.write_all(line.as_bytes())?;
            out.write_all(b"\n")?;
            *size += line.len() as u64 + 1;
            Ok(())
        })();
    }
}

fn rotated(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

/// The last `count` lines of the log at `path`, older file included.
pub fn tail(path: &Path, count: usize) -> Vec<String> {
    let read = |path: &Path| std::fs::read(path).unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    for bytes in [read(&rotated(path)), read(path)] {
        lines.extend(String::from_utf8_lossy(&bytes).lines().map(str::to_string));
    }
    let skip = lines.len().saturating_sub(count);
    lines.split_off(skip)
}

/// The local time, as `2026-11-14 18:03:07`.
pub fn timestamp() -> String {
    // SAFETY: `time` accepts a null pointer; `localtime_r` writes into `tm`,
    // a plain struct for which zeroes are valid.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return now.to_string();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_rotate_and_tail_reads_both_files() {
        let dir = std::env::temp_dir().join(format!("nux-serviced-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("svc.log");
        let sink = LogSink::new(path.clone());
        let mut rx = sink.subscribe();
        sink.output("out", "hello");
        sink.event("started");
        assert!(rx.try_recv().unwrap().ends_with(" out| hello"));
        assert!(rx.try_recv().unwrap().ends_with(" nux| started"));

        let long = "x".repeat(1000);
        for _ in 0..(MAX_SIZE / 1000 + 10) {
            sink.output("err", &long);
        }
        sink.output("out", "last");
        assert!(rotated(&path).is_file());
        assert!(std::fs::metadata(&path).unwrap().len() < MAX_SIZE);
        let lines = tail(&path, 3);
        assert_eq!(lines.len(), 3);
        assert!(lines[2].ends_with(" out| last"));
        // Rotated once: the first lines are in the older file.
        assert!(
            tail(&path, usize::MAX)
                .iter()
                .any(|l| l.ends_with(" nux| started"))
        );
        assert_eq!(tail(&dir.join("missing.log"), 5), Vec::<String>::new());
        assert_eq!(timestamp().len(), "2026-11-14 18:03:07".len());
    }
}
