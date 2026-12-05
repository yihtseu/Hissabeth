// SPDX-License-Identifier: GPL-3.0-or-later
// Zero-dependency scoped thread parallelism for CPU optical workloads.

use std::cell::Cell;

thread_local! {
    /// Set on worker threads so nested parallel maps run inline instead of
    /// multiplying threads (e.g. a parallel tolerance run tracing wavefronts).
    static IN_WORKER: Cell<bool> = const { Cell::new(false) };
}

/// Returns the number of worker threads to use (capped reasonably for desktop responsiveness).
pub fn worker_count(items: usize, min_chunk: usize) -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (items, min_chunk);
        1
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if items <= min_chunk || IN_WORKER.with(Cell::get) {
            return 1;
        }
        let available = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let needed = items.div_ceil(min_chunk);
        available.min(needed).clamp(1, 32)
    }
}

/// Maps `0..len` in parallel using scoped threads, preserving output order.
pub fn par_map_index<T, F>(len: usize, min_chunk: usize, f: F) -> Vec<T>
where
    T: Send,
    F: Fn(usize) -> T + Sync,
{
    #[cfg(target_arch = "wasm32")]
    {
        let _ = min_chunk;
        (0..len).map(f).collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = worker_count(len, min_chunk);
        if workers <= 1 {
            return (0..len).map(f).collect();
        }
        let chunk = len.div_ceil(workers);
        let mut chunks: Vec<Vec<T>> = Vec::with_capacity(workers);
        std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            for worker in 0..workers {
                let start = worker * chunk;
                if start >= len {
                    break;
                }
                let end = (start + chunk).min(len);
                let func = &f;
                handles.push(scope.spawn(move || {
                    IN_WORKER.with(|flag| flag.set(true));
                    (start..end).map(func).collect::<Vec<T>>()
                }));
            }
            for handle in handles {
                chunks.push(handle.join().expect("parallel worker panicked"));
            }
        });
        let mut out = Vec::with_capacity(len);
        for mut part in chunks {
            out.append(&mut part);
        }
        out
    }
}

/// Maps a slice in parallel using scoped threads, preserving output order.
pub fn par_map<I, T, F>(items: &[I], min_chunk: usize, f: F) -> Vec<T>
where
    I: Sync,
    T: Send,
    F: Fn(&I) -> T + Sync,
{
    par_map_index(items.len(), min_chunk, |i| f(&items[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_map_matches_sequential_order() {
        let input: Vec<usize> = (0..257).collect();
        let out = par_map(&input, 16, |x| x * x + 3);
        let expected: Vec<usize> = input.iter().map(|x| x * x + 3).collect();
        assert_eq!(out, expected);
    }

    #[test]
    fn nested_maps_run_inline_on_workers() {
        let inner = par_map_index(64, 1, |_| worker_count(1000, 1));
        assert!(inner.iter().all(|&n| n == 1) || worker_count(64, 1) == 1);
        let nested = par_map_index(8, 1, |i| par_map_index(50, 1, |j| i * 100 + j));
        let expected: Vec<Vec<usize>> = (0..8)
            .map(|i| (0..50).map(|j| i * 100 + j).collect())
            .collect();
        assert_eq!(nested, expected);
    }
}
