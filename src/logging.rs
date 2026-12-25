//! Lightweight stderr logger with a 200-line ring buffer for the Media/System Info dialog.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

use log::{Level, LevelFilter, Log, Metadata, Record};

const RING_CAPACITY: usize = 200;

struct AppLogger {
    verbose: bool,
    ring: Mutex<VecDeque<String>>,
}

static LOGGER: OnceLock<AppLogger> = OnceLock::new();

impl Log for AppLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        if self.verbose {
            metadata.level() <= Level::Debug
        } else {
            metadata.level() <= Level::Warn
        }
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{}] {}: {}",
            record.level(),
            record.target(),
            record.args()
        );
        push_ring_line(&line);
        let _ = writeln!(std::io::stderr(), "{line}");
    }

    fn flush(&self) {}
}

pub fn init(verbose: bool) {
    let logger = LOGGER.get_or_init(|| AppLogger {
        verbose,
        ring: Mutex::new(VecDeque::with_capacity(RING_CAPACITY)),
    });
    let level = if verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    };
    let _ = log::set_logger(logger).map(|()| log::set_max_level(level));
}

pub fn push_ring_line(line: &str) {
    if let Some(logger) = LOGGER.get()
        && let Ok(mut ring) = logger.ring.lock()
    {
        if ring.len() >= RING_CAPACITY {
            ring.pop_front();
        }
        ring.push_back(line.to_string());
    }
}

pub fn recent_lines(limit: usize) -> Vec<String> {
    let Some(logger) = LOGGER.get() else {
        return Vec::new();
    };
    let Ok(ring) = logger.ring.lock() else {
        return Vec::new();
    };
    let skip = ring.len().saturating_sub(limit);
    ring.iter().skip(skip).cloned().collect()
}
