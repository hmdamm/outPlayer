//! Bounded parallel `ffprobe` duration prober with priority queue, timeout, and cancellation (Bug #11).

use std::collections::{HashSet, VecDeque};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::util::is_url;

const WORKERS: usize = 3;
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

struct SharedQueue {
    generation: u64,
    shutdown: bool,
    jobs: VecDeque<(u64, String)>,
    in_flight_or_queued: HashSet<(u64, String)>,
}

pub struct DurationProber {
    shared: Arc<(Mutex<SharedQueue>, Condvar)>,
    workers: Vec<JoinHandle<()>>,
    enabled: bool,
}

impl DurationProber {
    /// Starts the bounded worker pool when `ffprobe` is available on `PATH`.
    /// Results arrive as `(generation, path, duration_seconds)` on the returned channel receiver.
    pub fn new() -> (Self, async_channel::Receiver<(u64, String, f64)>) {
        let (tx, rx) = async_channel::unbounded();
        let enabled = which_ffprobe().is_some();
        let shared = Arc::new((
            Mutex::new(SharedQueue {
                generation: 1,
                shutdown: false,
                jobs: VecDeque::new(),
                in_flight_or_queued: HashSet::new(),
            }),
            Condvar::new(),
        ));

        let mut workers = Vec::new();
        if enabled {
            for _ in 0..WORKERS {
                let s = Arc::clone(&shared);
                let tx_w = tx.clone();
                workers.push(thread::spawn(move || worker_loop(s, tx_w)));
            }
        }

        (
            Self {
                shared,
                workers,
                enabled,
            },
            rx,
        )
    }

    pub fn generation(&self) -> u64 {
        self.shared.0.lock().map(|q| q.generation).unwrap_or(0)
    }

    pub fn enqueue(&self, paths: &[String], front: bool) {
        if !self.enabled || paths.is_empty() {
            return;
        }
        let (lock, cv) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            let generation = q.generation;
            let iter: Box<dyn Iterator<Item = &String>> = if front {
                Box::new(paths.iter().rev())
            } else {
                Box::new(paths.iter())
            };
            for path in iter {
                if is_url(path) {
                    continue;
                }
                let key = (generation, path.clone());
                if q.in_flight_or_queued.insert(key.clone()) {
                    if front {
                        q.jobs.push_front(key);
                    } else {
                        q.jobs.push_back(key);
                    }
                }
            }
            cv.notify_all();
        }
    }

    /// Moves already-queued paths for visible rows to the front of the queue.
    pub fn prioritize(&self, visible_paths: &[String]) {
        self.enqueue(visible_paths, true);
    }

    /// Clears pending work and advances generation so stale in-flight results are ignored.
    pub fn clear(&self) {
        let (lock, cv) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.generation = q.generation.wrapping_add(1).max(1);
            q.jobs.clear();
            q.in_flight_or_queued.clear();
            cv.notify_all();
        }
    }

    pub fn shutdown(&mut self) {
        let (lock, cv) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.shutdown = true;
            q.jobs.clear();
            q.in_flight_or_queued.clear();
            cv.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for DurationProber {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn which_ffprobe() -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join("ffprobe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn worker_loop(
    shared: Arc<(Mutex<SharedQueue>, Condvar)>,
    tx: async_channel::Sender<(u64, String, f64)>,
) {
    let (lock, cv) = &*shared;
    loop {
        let (generation, path) = {
            let Ok(mut q) = lock.lock() else {
                return;
            };
            while q.jobs.is_empty() && !q.shutdown {
                q = match cv.wait(q) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if q.shutdown {
                return;
            }
            match q.jobs.pop_front() {
                Some(job) => job,
                None => continue,
            }
        };

        if let Some(dur) = probe_one(&path, &shared, generation) {
            let current_gen = lock.lock().map(|q| q.generation).unwrap_or(0);
            if current_gen == generation {
                let _ = tx.try_send((generation, path, dur));
            }
        }
    }
}

fn probe_one(
    path: &str,
    shared: &Arc<(Mutex<SharedQueue>, Condvar)>,
    generation: u64,
) -> Option<f64> {
    let mut child = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            path,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return None;
            }
            let mut out = String::new();
            if let Some(mut stdout) = child.stdout.take() {
                use std::io::Read;
                let _ = stdout.read_to_string(&mut out);
            }
            let val: f64 = out.trim().parse().ok()?;
            return (val.is_finite() && val > 0.0).then_some(val);
        }

        let cancelled = shared
            .0
            .lock()
            .is_ok_and(|q| q.shutdown || q.generation != generation);
        if cancelled || Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(25));
    }
}
