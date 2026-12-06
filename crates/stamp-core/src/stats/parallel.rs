//! Splitting the long analyses among threads.
//!
//! The per-feature tests, White's test, the permutation tests of whole
//! communities and the distances between samples share their work among the
//! threads of a `rayon` pool: the one given to [`with_pool`] on the thread
//! that runs them, else the one they run in ([`ThreadPool::install`]), else
//! the global one (a thread per core). The results never depend on how many
//! threads there are, or on where a run pauses: each feature, permutation
//! or row is worked out on its own, from its own stream of random numbers
//! ([`Streams`]), and the pieces are put together in order (or counted,
//! which takes no order).

use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rand::{RngExt, SeedableRng};
use rayon::prelude::*;

use super::results::{Control, Pace};
use super::two_sample::random_index;
use super::StampRng;

pub use rayon::ThreadPool;

/// A pool of `threads` threads to run analyses in; 0 means one per core
/// (or the number in the environment variable `RAYON_NUM_THREADS`).
pub fn thread_pool(threads: usize) -> ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("stamp-worker-{i}"))
        .build()
        .expect("threads can be started")
}

thread_local! {
    /// The pool given to [`with_pool`] on this thread.
    static POOL: RefCell<Option<Arc<ThreadPool>>> = const { RefCell::new(None) };
}

/// Run `work` on this thread, the analyses it runs sharing their work among
/// the threads of `pool`. Unlike [`ThreadPool::install`], which runs all of
/// `work` on one of the pool's threads, only the parts that are shared out
/// go to the pool, so that several long jobs, each on a thread of its own,
/// take turns at the pool rather than each holding one of its threads.
pub fn with_pool<R>(pool: &Arc<ThreadPool>, work: impl FnOnce() -> R) -> R {
    struct Restore(Option<Arc<ThreadPool>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            POOL.with(|current| *current.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(POOL.with(|current| current.replace(Some(Arc::clone(pool)))));
    work()
}

/// The pool given to [`with_pool`] on this thread, if any.
fn given_pool() -> Option<Arc<ThreadPool>> {
    POOL.with(|current| current.borrow().clone())
}

/// The number of threads the analyses would use if run now.
pub fn current_threads() -> usize {
    given_pool().map_or_else(rayon::current_num_threads, |pool| {
        pool.current_num_threads()
    })
}

/// Independent streams of random numbers, one for each feature or
/// permutation of a run, so that what each draws does not depend on what
/// was drawn before it, or on which thread draws it. They are ChaCha8 with
/// one key, drawn once from the caller's generator, and the index of the
/// feature or permutation as the stream number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Streams {
    key: [u8; 32],
}

impl Streams {
    /// Streams keyed by 32 bytes drawn from `rng`.
    pub fn new(rng: &mut StampRng) -> Streams {
        Streams { key: rng.random() }
    }

    /// The random numbers of item `index`.
    pub fn get(&self, index: usize) -> StampRng {
        let mut rng = StampRng::from_seed(self.key);
        rng.set_stream(index as u64);
        rng
    }
}

/// `values` shuffled in place (Fisher-Yates), drawing on `rng`.
pub(crate) fn shuffle(values: &mut [usize], rng: &mut StampRng) {
    for i in (1..values.len()).rev() {
        values.swap(i, random_index(rng, i + 1));
    }
}

/// Shortest and longest a chunk of work should take: long enough that
/// handing out the work costs little, short enough that progress is shown
/// and a cancel is noticed soon.
const SHORTEST: Duration = Duration::from_millis(20);
const LONGEST: Duration = Duration::from_millis(150);

/// How many items to hand the threads at a time. It starts at one per
/// thread and doubles while chunks are quick, halving when they are slow;
/// what is computed does not depend on it.
struct Chunks {
    size: usize,
    threads: usize,
}

impl Chunks {
    fn new() -> Chunks {
        let threads = current_threads().max(1);
        Chunks {
            size: threads,
            threads,
        }
    }

    fn took(&mut self, elapsed: Duration) {
        if elapsed < SHORTEST {
            self.size = (self.size * 2).min(1 << 20);
        } else if elapsed > LONGEST {
            self.size = (self.size / 2).max(self.threads);
        }
    }
}

/// Work out `work(i)` for every `i` from `*done` to `total`, a chunk at a
/// time, the items of a chunk on the threads of the current pool. `pace`
/// is asked before each chunk, with `*done` and `total`; each chunk's
/// results go to `keep` in order, and `*done` moves past it. `Err` holds
/// the [`Control`] that stopped the work early (a pause or a cancel).
pub(crate) fn in_chunks<T: Send>(
    done: &mut usize,
    total: usize,
    pace: Pace<'_>,
    work: impl Fn(usize) -> T + Sync + Send,
    mut keep: impl FnMut(Vec<T>),
) -> Result<(), Control> {
    let mut chunks = Chunks::new();
    let pool = given_pool();
    while *done < total {
        match pace(*done, total) {
            Control::Continue => {}
            stop => return Err(stop),
        }
        let end = (*done + chunks.size).min(total);
        let start = Instant::now();
        let items = *done..end;
        let compute = || -> Vec<T> { items.into_par_iter().map(&work).collect() };
        let results = match &pool {
            Some(pool) => pool.install(compute),
            None => compute(),
        };
        chunks.took(start.elapsed());
        keep(results);
        *done = end;
    }
    Ok(())
}

/// `work(i)` for every `i` below `count`, in order, on the threads of the
/// current pool, in one piece (for short work that is not paused).
pub(crate) fn map<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    let compute = || -> Vec<T> { (0..count).into_par_iter().map(&work).collect() };
    match given_pool() {
        Some(pool) => pool.install(compute),
        None => compute(),
    }
}

/// `work(item)` for each of `items`, on the threads of the current pool.
pub(crate) fn for_each_mut<T: Send>(items: Vec<&mut T>, work: impl Fn(&mut T) + Sync + Send) {
    let compute = || items.into_par_iter().for_each(work);
    match given_pool() {
        Some(pool) => pool.install(compute),
        None => compute(),
    }
}

/// [`in_chunks`] for results that are kept in a list: `work(i)` for `i`
/// from `out.len()` to `total`, appended to `out`.
pub(crate) fn extend_in_chunks<T: Send>(
    out: &mut Vec<T>,
    total: usize,
    pace: Pace<'_>,
    work: impl Fn(usize) -> T + Sync + Send,
) -> Result<(), Control> {
    let mut done = out.len();
    in_chunks(&mut done, total, pace, work, |chunk| out.extend(chunk))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::rng_from_seed;
    use rand::RngExt;

    #[test]
    fn streams_are_repeatable_and_independent() {
        let streams = Streams::new(&mut rng_from_seed(1));
        let draw = |mut rng: StampRng| -> Vec<u64> { (0..4).map(|_| rng.random()).collect() };
        assert_eq!(draw(streams.get(3)), draw(streams.get(3)));
        assert_ne!(draw(streams.get(3)), draw(streams.get(4)));
        assert_eq!(Streams::new(&mut rng_from_seed(1)), streams);
        assert_ne!(Streams::new(&mut rng_from_seed(2)), streams);
    }

    #[test]
    fn chunks_give_every_item_in_order_and_can_stop() {
        let mut out = Vec::new();
        let mut asked = 0;
        let stopped = extend_in_chunks(
            &mut out,
            1000,
            &mut |done, total| {
                asked += 1;
                assert_eq!(total, 1000);
                if done >= 10 && asked >= 3 {
                    Control::Pause
                } else {
                    Control::Continue
                }
            },
            |i| i * 2,
        );
        assert_eq!(stopped, Err(Control::Pause));
        assert!(!out.is_empty() && out.len() < 1000);
        extend_in_chunks(&mut out, 1000, &mut |_, _| Control::Continue, |i| i * 2).unwrap();
        assert_eq!(out, (0..1000).map(|i| i * 2).collect::<Vec<_>>());
    }

    #[test]
    fn the_pool_decides_the_threads() {
        assert_eq!(thread_pool(3).install(current_threads), 3);
        assert_eq!(thread_pool(1).install(current_threads), 1);
        let (two, five) = (Arc::new(thread_pool(2)), Arc::new(thread_pool(5)));
        let outside = current_threads();
        with_pool(&two, || {
            assert_eq!(current_threads(), 2);
            with_pool(&five, || assert_eq!(current_threads(), 5));
            assert_eq!(current_threads(), 2);
            // The work goes to the pool's threads.
            let mut seen = Vec::new();
            in_chunks(
                &mut 0,
                64,
                &mut |_, _| Control::Continue,
                |_| rayon::current_thread_index().is_some() && rayon::current_num_threads() == 2,
                |chunk| seen.extend(chunk),
            )
            .unwrap();
            assert!(seen.iter().all(|&in_pool| in_pool));
        });
        assert_eq!(current_threads(), outside);
    }
}
