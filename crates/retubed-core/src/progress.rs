use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Cooperative cancellation token shared across pipeline stages and GUI.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// Structured progress events emitted by the native pipeline.
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Log(String),
    StageStart {
        stage: String,
        index: usize,
        total: usize,
    },
    StageProgress {
        stage: String,
        fraction: Option<f32>,
        detail: String,
    },
    StageDone {
        stage: String,
        seconds: f64,
        skipped: bool,
        up_to_date: bool,
    },
    StageFailed {
        stage: String,
        error: String,
    },
    PipelineDone {
        total_seconds: f64,
        out_dir: PathBuf,
    },
}

pub type ProgressSink = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

/// Emit a formatted `HH:MM:SS <msg>` log line to stdout (matches `recomp/convert.py`).
pub fn format_log_line(msg: &str) -> String {
    let ts = chrono::Local::now().format("%H:%M:%S");
    format!("{ts} {msg}")
}

/// Sink that writes human-readable timestamped lines to stdout matching `recomp/convert.py`
/// so `rl_build.py`'s `StageMap` parser works identically.
pub fn stdout_sink() -> ProgressSink {
    Arc::new(|ev| match ev {
        ProgressEvent::Log(msg) => {
            let _ = writeln!(io::stdout(), "{}", format_log_line(&msg));
            let _ = io::stdout().flush();
        }
        ProgressEvent::StageStart { stage, .. } => {
            let _ = writeln!(io::stdout(), "{}", format_log_line(&format!("{stage}: running")));
            let _ = io::stdout().flush();
        }
        ProgressEvent::StageProgress {
            stage,
            fraction,
            detail,
        } => {
            let line = if !detail.is_empty() {
                format!("{stage}: {detail}")
            } else if let Some(f) = fraction {
                format!("{stage}: {} %", (f.clamp(0.0, 1.0) * 100.0).round() as i32)
            } else {
                return;
            };
            let _ = writeln!(io::stdout(), "{}", format_log_line(&line));
            let _ = io::stdout().flush();
        }
        ProgressEvent::StageDone {
            stage,
            seconds,
            up_to_date,
            ..
        } => {
            let msg = if up_to_date {
                format!("{stage}: up to date")
            } else {
                format!("{stage}: done in {seconds} s")
            };
            let _ = writeln!(io::stdout(), "{}", format_log_line(&msg));
            let _ = io::stdout().flush();
        }
        ProgressEvent::StageFailed { stage, error } => {
            let _ = writeln!(
                io::stdout(),
                "{}",
                format_log_line(&format!("{stage}: FAILED: {error}"))
            );
            let _ = io::stdout().flush();
        }
        ProgressEvent::PipelineDone { .. } => {}
    })
}

/// Sink that discards all events.
pub fn noop_sink() -> ProgressSink {
    Arc::new(|_| {})
}

pub fn emit_log(sink: Option<&ProgressSink>, msg: impl Into<String>) {
    if let Some(s) = sink {
        s(ProgressEvent::Log(msg.into()));
    }
}
