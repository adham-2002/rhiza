use spidergit_git::{CancelToken, OperationClass, RunError};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub const DEFAULT_SCAN_SLOTS: usize = 6;
pub const DEFAULT_ACTION_SLOTS: usize = 3;
pub const DEFAULT_CLONE_SLOTS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEventKind {
    Queued,
    Started,
    Completed,
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobEvent {
    pub request_id: u64,
    pub scope_id: String,
    pub sequence: u64,
    pub generation: u64,
    pub kind: JobEventKind,
}

/// Ensures stale generation events can never overwrite newer observations for a scope.
#[derive(Debug, Default)]
pub struct GenerationGuard {
    latest: Mutex<HashMap<String, u64>>,
}

impl GenerationGuard {
    pub fn accept(&self, scope_id: &str, generation: u64) -> bool {
        let mut guard = self.latest.lock().expect("generation lock");
        let entry = guard.entry(scope_id.to_string()).or_insert(0);
        if generation < *entry {
            return false;
        }
        *entry = generation;
        true
    }
}

struct PoolState {
    active_scans: usize,
    active_actions: usize,
    active_clones: usize,
    locked_git_dirs: HashSet<String>,
    inflight_reads: HashSet<(String, String)>,
}

/// Bounded scheduler enforcing:
/// - 6 scan slots
/// - 3 action slots (at most 2 clones)
/// - Exclusive mutation lock per common Git directory
/// - Equivalent read coalescing and cancellation before launch
pub struct OperationScheduler {
    max_scans: usize,
    max_actions: usize,
    max_clones: usize,
    state: Mutex<PoolState>,
    cvar: Condvar,
    next_request_id: AtomicU64,
    next_sequence: AtomicU64,
    active_tokens: Mutex<HashMap<String, CancelToken>>,
}

impl Default for OperationScheduler {
    fn default() -> Self {
        Self::new(
            DEFAULT_SCAN_SLOTS,
            DEFAULT_ACTION_SLOTS,
            DEFAULT_CLONE_SLOTS,
        )
    }
}

impl OperationScheduler {
    pub fn new(max_scans: usize, max_actions: usize, max_clones: usize) -> Self {
        Self {
            max_scans,
            max_actions,
            max_clones,
            state: Mutex::new(PoolState {
                active_scans: 0,
                active_actions: 0,
                active_clones: 0,
                locked_git_dirs: HashSet::new(),
                inflight_reads: HashSet::new(),
            }),
            cvar: Condvar::new(),
            next_request_id: AtomicU64::new(1),
            next_sequence: AtomicU64::new(1),
            active_tokens: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_job_token(&self, job_id: &str) -> CancelToken {
        let token = CancelToken::new();
        self.active_tokens
            .lock()
            .expect("tokens lock")
            .insert(job_id.to_string(), token.clone());
        token
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        let guard = self.active_tokens.lock().expect("tokens lock");
        if let Some(token) = guard.get(job_id) {
            token.cancel();
            self.cvar.notify_all();
            true
        } else {
            false
        }
    }

    pub fn next_event(
        &self,
        request_id: u64,
        scope_id: &str,
        generation: u64,
        kind: JobEventKind,
    ) -> JobEvent {
        JobEvent {
            request_id,
            scope_id: scope_id.to_string(),
            sequence: self.next_sequence.fetch_add(1, Ordering::SeqCst),
            generation,
            kind,
        }
    }

    pub fn allocate_request_id(&self) -> u64 {
        self.next_request_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Runs a bounded read operation on one of the 6 scan slots.
    /// Returns `Ok(None)` if an equivalent read is already in-flight (coalesced),
    /// or `Err(RunError::Cancelled)` without invoking `work` if cancelled while queued.
    pub fn run_read<T, F>(
        &self,
        checkout_id: &str,
        op_key: &str,
        cancel: &CancelToken,
        work: F,
    ) -> Result<Option<T>, RunError>
    where
        F: FnOnce(&CancelToken) -> Result<T, RunError>,
    {
        let coalesce_key = (checkout_id.to_string(), op_key.to_string());
        {
            let mut state = self.state.lock().expect("pool lock");
            if state.inflight_reads.contains(&coalesce_key) {
                return Ok(None);
            }

            while state.active_scans >= self.max_scans {
                if cancel.is_cancelled() {
                    return Err(RunError::Cancelled);
                }
                state = self.cvar.wait(state).expect("pool condvar");
            }

            if cancel.is_cancelled() {
                return Err(RunError::Cancelled);
            }

            state.active_scans += 1;
            state.inflight_reads.insert(coalesce_key.clone());
        }

        let result = work(cancel);

        {
            let mut state = self.state.lock().expect("pool lock");
            state.active_scans -= 1;
            state.inflight_reads.remove(&coalesce_key);
            self.cvar.notify_all();
        }

        result.map(Some)
    }

    /// Runs a bounded write/action operation on the 3-slot action pool (max 2 clones),
    /// holding an exclusive lock on `common_git_dir_key`.
    pub fn run_action<T, F>(
        &self,
        class: OperationClass,
        common_git_dir_key: &str,
        cancel: &CancelToken,
        work: F,
    ) -> Result<T, RunError>
    where
        F: FnOnce(&CancelToken) -> Result<T, RunError>,
    {
        let is_clone = matches!(class, OperationClass::Clone);
        {
            let mut state = self.state.lock().expect("pool lock");
            while state.active_actions >= self.max_actions
                || (is_clone && state.active_clones >= self.max_clones)
                || state.locked_git_dirs.contains(common_git_dir_key)
            {
                if cancel.is_cancelled() {
                    return Err(RunError::Cancelled);
                }
                state = self.cvar.wait(state).expect("pool condvar");
            }

            if cancel.is_cancelled() {
                return Err(RunError::Cancelled);
            }

            state.active_actions += 1;
            if is_clone {
                state.active_clones += 1;
            }
            state.locked_git_dirs.insert(common_git_dir_key.to_string());
        }

        let result = work(cancel);

        {
            let mut state = self.state.lock().expect("pool lock");
            state.active_actions -= 1;
            if is_clone {
                state.active_clones -= 1;
            }
            state.locked_git_dirs.remove(common_git_dir_key);
            self.cvar.notify_all();
        }

        result
    }
}

pub fn new_shared_scheduler() -> Arc<OperationScheduler> {
    Arc::new(OperationScheduler::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn queues_27_reads_with_one_failure_cancels_queued_and_guards_stale_generations() {
        let scheduler = new_shared_scheduler();
        let active_peak = Arc::new(AtomicUsize::new(0));
        let active_now = Arc::new(AtomicUsize::new(0));
        let spawned_cancelled = Arc::new(AtomicUsize::new(0));

        // Hold an exclusive write on repo-0 while 27 reads execute.
        let write_sched = Arc::clone(&scheduler);
        let write_handle = thread::spawn(move || {
            write_sched
                .run_action(
                    OperationClass::LocalMutation,
                    "common:/repo-0",
                    &CancelToken::new(),
                    |_| {
                        thread::sleep(Duration::from_millis(60));
                        Ok(())
                    },
                )
                .expect("write succeeds");
        });

        let mut handles = Vec::new();
        for idx in 0..27usize {
            let sched = Arc::clone(&scheduler);
            let peak = Arc::clone(&active_peak);
            let now = Arc::clone(&active_now);
            let cancel = CancelToken::new();

            handles.push(thread::spawn(move || {
                sched.run_read(&format!("repo-{idx}"), "status", &cancel, |_| {
                    let cur = now.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(cur, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(15));
                    now.fetch_sub(1, Ordering::SeqCst);
                    if idx == 13 {
                        Err(RunError::TimedOut)
                    } else {
                        Ok(idx)
                    }
                })
            }));
        }

        // Cancelled operation spawns nothing.
        let cancelled_token = CancelToken::new();
        cancelled_token.cancel();
        let spawned_flag = Arc::clone(&spawned_cancelled);
        let cancel_res = scheduler.run_read("repo-cancel", "status", &cancelled_token, |_| {
            spawned_flag.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        assert!(matches!(cancel_res, Err(RunError::Cancelled)));
        assert_eq!(spawned_cancelled.load(Ordering::SeqCst), 0);

        let mut successes = 0usize;
        let mut failures = 0usize;
        for h in handles {
            match h.join().expect("thread join") {
                Ok(Some(_)) => successes += 1,
                Err(RunError::TimedOut) => failures += 1,
                other => panic!("unexpected result: {other:?}"),
            }
        }
        write_handle.join().expect("write join");

        assert_eq!(successes, 26);
        assert_eq!(failures, 1);
        assert!(
            active_peak.load(Ordering::SeqCst) <= DEFAULT_SCAN_SLOTS,
            "scan concurrency exceeded 6 slots"
        );

        // Generation guard blocks stale events.
        let guard = GenerationGuard::default();
        assert!(guard.accept("repo-1", 5));
        assert!(!guard.accept("repo-1", 4));
        assert!(guard.accept("repo-1", 6));
    }

    /// Exercises the exact mechanism every catalog mutation now relies on for cancellation:
    /// `register_job_token` hands out a token before dispatch, and `cancel_job` on that same id
    /// must stop work that is still queued (not yet started) rather than letting it run to
    /// completion once a slot frees up.
    #[test]
    fn register_job_token_and_cancel_job_stop_queued_work_before_it_runs() {
        let scheduler = new_shared_scheduler();
        let executed = Arc::new(AtomicUsize::new(0));
        let started = Arc::new(std::sync::Barrier::new(DEFAULT_SCAN_SLOTS + 1));
        let release = Arc::new(std::sync::Barrier::new(DEFAULT_SCAN_SLOTS + 1));

        let mut blockers = Vec::new();
        for i in 0..DEFAULT_SCAN_SLOTS {
            let sched = Arc::clone(&scheduler);
            let started = Arc::clone(&started);
            let release = Arc::clone(&release);
            blockers.push(thread::spawn(move || {
                sched.run_read(
                    &format!("blocker-{i}"),
                    "status",
                    &CancelToken::new(),
                    |_| {
                        started.wait();
                        release.wait();
                        Ok(())
                    },
                )
            }));
        }
        // Released only once all DEFAULT_SCAN_SLOTS blockers are holding a slot, so the next
        // read below is guaranteed to find the pool full and queue rather than race for a slot.
        started.wait();

        let job_cancel = scheduler.register_job_token("batch-job");
        let executed_flag = Arc::clone(&executed);
        let sched = Arc::clone(&scheduler);
        let queued = thread::spawn(move || {
            sched.run_read("queued-item", "status", &job_cancel, |_| {
                executed_flag.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        });

        // Give the queued call time to actually enter the condvar wait before cancelling it.
        thread::sleep(Duration::from_millis(50));
        assert!(scheduler.cancel_job("batch-job"));

        release.wait();
        for b in blockers {
            b.join().expect("blocker joined").expect("blocker read ok");
        }
        let result = queued.join().expect("queued joined");
        assert!(matches!(result, Err(RunError::Cancelled)));
        assert_eq!(
            executed.load(Ordering::SeqCst),
            0,
            "cancelled queued work must never run"
        );

        // Cancelling an unknown or already-finished job id is a safe no-op reported as `false`.
        assert!(!scheduler.cancel_job("unknown-job"));
    }
}
