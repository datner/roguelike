//! Running the bench's games on every core (docs/plans/bench-cli.md): each run is a game of its own,
//! built from its seed, so they share nothing and the order they finish in changes no number.
//! Results come back in job order, so the report reads the same as a run on one core. While a
//! terminal watches, one stderr line says how far along it is.

use std::io::{IsTerminal, Write as _};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// `work` on every job, on as many threads as the machine has, the results in job order. The
/// first error (in job order) wins. `part` and `label` name the work and each job for the
/// progress line.
pub(crate) fn run_all<J, R>(
    part: &str,
    jobs: &[J],
    label: impl Fn(&J) -> String + Sync,
    work: impl Fn(&J) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String>
where
    J: Sync,
    R: Send,
{
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicUsize::new(0);
    let progress = Progress::new(part, jobs.len());
    let mut done: Vec<(usize, Result<R, String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers.min(jobs.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(at) else {
                            return mine;
                        };
                        mine.push((at, work(job)));
                        progress.tick(|| label(job));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            // A worker that panicked would leave holes: the panic goes on up instead.
            .flat_map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    progress.finish();
    done.sort_by_key(|&(at, _)| at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// The progress line, on stderr. On a terminal it is one line rewritten at every job. Off one (a
/// pipe, as in an agent session) it is a plain line as the part starts and at every 10% of its
/// jobs, so whoever reads the log (the `/balance-report` skill) can relay how far along it is.
struct Progress<'a> {
    part: &'a str,
    of: usize,
    /// Jobs done, and the last tenth a plain line was written for.
    done: Mutex<(usize, usize)>,
    start: Instant,
    shown: bool,
    plain: Option<Mutex<Box<dyn std::io::Write + Send + 'a>>>,
}

impl<'a> Progress<'a> {
    fn new(part: &'a str, of: usize) -> Self {
        let terminal = std::io::stderr().is_terminal();
        let plain: Option<Box<dyn std::io::Write + Send + 'a>> =
            (!terminal).then(|| Box::new(std::io::stderr()) as _);
        Self::with(part, of, terminal, plain)
    }

    /// `plain` is where the non-terminal lines go (injectable for the test).
    fn with(
        part: &'a str,
        of: usize,
        shown: bool,
        plain: Option<Box<dyn std::io::Write + Send + 'a>>,
    ) -> Self {
        let progress = Self {
            part,
            of,
            done: Mutex::new((0, 0)),
            start: Instant::now(),
            shown,
            plain: plain.map(Mutex::new),
        };
        progress.plain_line(0);
        progress
    }

    /// `bench: <part> <done>/<total> <pct>% <elapsed>, ~<eta> left`, the ETA from the mean time per
    /// finished job.
    fn plain_line(&self, done: usize) {
        let Some(sink) = &self.plain else {
            return;
        };
        let pct = (done * 100).checked_div(self.of).unwrap_or(100);
        let eta = if done == 0 {
            "?".to_string()
        } else {
            let left = self.start.elapsed().as_secs_f64() / done as f64 * (self.of - done) as f64;
            format!("{}:{:02}", left as u64 / 60, left as u64 % 60)
        };
        if let Ok(mut sink) = sink.lock() {
            let _ = writeln!(
                sink,
                "bench: {} {done}/{} {pct}% {}, ~{eta} left",
                self.part,
                self.of,
                clock(self.start)
            );
        }
    }

    fn tick(&self, label: impl FnOnce() -> String) {
        let Ok(mut state) = self.done.lock() else {
            return;
        };
        state.0 += 1;
        let done = state.0;
        let tenth = done * 10 / self.of.max(1);
        if tenth > state.1 {
            state.1 = tenth;
            self.plain_line(done);
        }
        if self.shown {
            // Holding the lock keeps two workers' lines from interleaving.
            let line = format!(
                "{} {}/{} · {} · {}",
                self.part,
                done,
                self.of,
                label(),
                clock(self.start)
            );
            let _ = write!(std::io::stderr(), "\r\x1b[2K{line}");
        }
    }

    fn finish(&self) {
        let clear = if self.shown { "\r\x1b[2K" } else { "" };
        eprintln!(
            "{clear}{}: {} runs in {}",
            self.part,
            self.of,
            clock(self.start)
        );
    }
}

/// `m:ss` since `start`.
fn clock(start: Instant) -> String {
    let secs = start.elapsed().as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer the test can read back.
    #[derive(Clone, Default)]
    struct Sink(std::sync::Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_pipe_gets_a_line_at_the_start_and_every_tenth() {
        let sink = Sink::default();
        let progress = Progress::with("dives", 20, false, Some(Box::new(sink.clone())));
        for _ in 0..20 {
            progress.tick(String::new);
        }
        let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 11, "{text}");
        for (at, line) in lines.iter().enumerate() {
            let prefix = format!("bench: dives {}/20 {}% ", at * 2, at * 10);
            assert!(line.starts_with(&prefix), "{line}");
            assert!(line.ends_with(" left"), "{line}");
        }
    }

    #[test]
    fn results_come_back_in_job_order_and_the_first_error_wins() {
        let jobs: Vec<u64> = (0..500).collect();
        let label = |n: &u64| n.to_string();
        let squares = run_all("test", &jobs, label, |&n| Ok(n * n)).unwrap();
        assert_eq!(squares, jobs.iter().map(|n| n * n).collect::<Vec<_>>());
        let failed = run_all("test", &jobs, label, |&n| {
            if n % 100 == 7 {
                Err(format!("job {n}"))
            } else {
                Ok(n)
            }
        });
        assert_eq!(failed, Err("job 7".to_string()));
        assert_eq!(
            run_all("test", &[] as &[u64], label, |&n| Ok(n)),
            Ok(Vec::new())
        );
    }
}
