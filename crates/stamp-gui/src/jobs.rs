//! Running analyses without freezing the interface.
//!
//! A job runs on its own thread and reports its progress, and can be
//! cancelled, through a shared [`Progress`]. Work can also be written as a
//! step that is called again and again until it has a result
//! ([`Job::spawn_steps`]), the form the resumable analyses take.
//!
//! The analyses of a job share their work among the threads of a pool
//! ([`set_threads`]); the results do not depend on its size.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex};

use stamp_core::stats::parallel::{thread_pool, with_pool, ThreadPool};

/// The pools jobs share their work among, one for each number of threads
/// asked for (0: one per core), made when first needed and kept.
static POOLS: Mutex<Vec<(usize, Arc<ThreadPool>)>> = Mutex::new(Vec::new());

thread_local! {
    /// The threads asked for by [`set_threads`] on this thread.
    static THREADS: Cell<usize> = const { Cell::new(0) };
}

/// Share the work of the jobs started from this thread from now on among
/// `threads` threads (0: one per core). Jobs already running keep the
/// threads they have. It is the window's thread that starts jobs, so this
/// is the window's setting (and each test's, each on a thread of its own).
pub fn set_threads(threads: usize) {
    THREADS.with(|current| current.set(threads));
}

/// The pool of `threads` threads.
fn pool_of(threads: usize) -> Arc<ThreadPool> {
    let mut pools = POOLS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, pool)) = pools.iter().find(|(asked, _)| *asked == threads) {
        return Arc::clone(pool);
    }
    let pool = Arc::new(thread_pool(threads));
    pools.push((threads, Arc::clone(&pool)));
    pool
}

/// The pool a job started now from this thread shares its work among.
fn pool() -> Arc<ThreadPool> {
    pool_of(THREADS.with(Cell::get))
}

/// The number of threads jobs started now from this thread run with.
pub fn threads() -> usize {
    pool().current_num_threads()
}

/// Shared progress of a running job.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    cancelled: AtomicBool,
    /// What the job is doing, for a label beside the progress bar.
    stage: Mutex<String>,
}

impl Progress {
    /// Report progress. Returns `false` once the job has been cancelled, at
    /// which point the work should stop.
    pub fn report(&self, done: usize, total: usize) -> bool {
        self.done.store(done, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        !self.cancelled.load(Ordering::Relaxed)
    }

    /// Report what the job is doing and how far it has got with that (a
    /// total of zero when that cannot be told). Returns `false` once the
    /// job has been cancelled.
    pub fn report_stage(&self, stage: &str, done: usize, total: usize) -> bool {
        {
            let mut current = self.stage.lock().unwrap_or_else(|e| e.into_inner());
            if *current != stage {
                current.clear();
                current.push_str(stage);
            }
        }
        self.report(done, total)
    }

    /// What the job said it is doing, if anything.
    pub fn stage(&self) -> String {
        self.stage.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// `(done, total)` of the current stage.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    /// Ask the work to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// True once the job has been asked to stop.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Fraction complete, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            0.0
        } else {
            (self.done.load(Ordering::Relaxed) as f32 / total as f32).clamp(0.0, 1.0)
        }
    }
}

/// The time in milliseconds, from some fixed moment: for working in slices
/// of a frame.
pub fn now_ms() -> f64 {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

/// A computation whose result arrives later.
pub struct Job<T> {
    inner: Inner<T>,
    progress: Arc<Progress>,
}

impl<T> Job<T> {
    pub fn fraction(&self) -> f32 {
        self.progress.fraction()
    }

    /// The job's progress, with what it is doing.
    pub fn progress(&self) -> &Arc<Progress> {
        &self.progress
    }

    /// Ask the job to stop. Its result, if any, is discarded when the job is
    /// dropped.
    pub fn cancel(&self) {
        self.progress.cancel();
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.progress.cancelled.store(true, Ordering::Relaxed);
    }
}

struct Inner<T>(Receiver<T>);

impl<T: Send + 'static> Job<T> {
    /// Start `work` on another thread. It is given the job's progress
    /// handle to report to and to learn of cancellation from.
    pub fn spawn(work: impl FnOnce(&Progress) -> T + Send + 'static) -> Job<T> {
        Job::spawn_shared(move |progress| work(&progress))
    }

    /// As [`Job::spawn`], with the progress handle given as one that can be
    /// kept, for work that hands it on.
    pub fn spawn_shared(work: impl FnOnce(Arc<Progress>) -> T + Send + 'static) -> Job<T> {
        let (sender, receiver) = channel();
        let progress = Arc::new(Progress::default());
        let shared = Arc::clone(&progress);
        let pool = pool();
        std::thread::spawn(move || {
            let value = with_pool(&pool, || work(shared));
            // The receiver is gone if the job was dropped; that is fine.
            let _ = sender.send(value);
        });
        Job {
            inner: Inner(receiver),
            progress,
        }
    }

    /// Start work made of steps. `step` is called until it returns a
    /// result; its second argument says whether it should return soon,
    /// which on its own thread it never needs to.
    pub fn spawn_steps(
        mut step: impl FnMut(&Progress, &dyn Fn() -> bool) -> Option<T> + Send + 'static,
    ) -> Job<T> {
        Job::spawn(move |progress| loop {
            if let Some(value) = step(progress, &|| false) {
                return value;
            }
        })
    }

    /// The result, once the job has finished. `Err(true)` while it is
    /// still running; `Err(false)` if it ended without a result.
    pub fn poll(&self) -> Result<T, bool> {
        match self.inner.0.try_recv() {
            Ok(value) => Ok(value),
            Err(TryRecvError::Empty) => Err(true),
            Err(TryRecvError::Disconnected) => Err(false),
        }
    }

    /// As [`Job::poll`], waiting up to `timeout` for the result.
    pub fn wait(&self, timeout: std::time::Duration) -> Result<T, bool> {
        match self.inner.0.recv_timeout(timeout) {
            Ok(value) => Ok(value),
            Err(RecvTimeoutError::Timeout) => Err(true),
            Err(RecvTimeoutError::Disconnected) => Err(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(job: &Job<T>) -> Option<T> {
        let start = Instant::now();
        loop {
            match job.poll() {
                Ok(value) => return Some(value),
                Err(false) => return None,
                Err(true) if start.elapsed() > Duration::from_secs(10) => {
                    panic!("job did not finish")
                }
                Err(true) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    #[test]
    fn returns_its_result_and_reports_progress() {
        let job = Job::spawn(|progress| {
            assert!(progress.report(5, 10));
            42
        });
        assert_eq!(wait(&job), Some(42));
        assert_eq!(job.fraction(), 0.5);
    }

    #[test]
    fn cancellation_stops_the_work() {
        let job = Job::spawn(|progress| {
            let mut steps = 0u64;
            while progress.report(0, 1) {
                steps += 1;
                std::thread::sleep(Duration::from_millis(1));
            }
            steps
        });
        job.cancel();
        assert!(wait(&job).is_some());
    }

    #[test]
    fn jobs_share_their_work_among_the_threads_chosen() {
        set_threads(3);
        assert_eq!(threads(), 3);
        let job = Job::spawn(|_| stamp_core::stats::parallel::current_threads());
        assert_eq!(wait(&job), Some(3));
        set_threads(0);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        if std::env::var_os("RAYON_NUM_THREADS").is_none() {
            assert_eq!(threads(), cores);
        }
    }

    #[test]
    fn work_in_steps_runs_until_it_has_a_result() {
        let mut count = 0;
        let job = Job::spawn_steps(move |progress, out_of_time| {
            count += 1;
            progress.report(count, 5);
            assert!(!out_of_time());
            (count == 5).then_some(count)
        });
        assert_eq!(wait(&job), Some(5));
        assert_eq!(job.fraction(), 1.0);
    }
}
