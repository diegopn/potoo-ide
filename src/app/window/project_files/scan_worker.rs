use crate::app::window::{MainWindow, MainWindowMsg, project::scan_project_files};
use relm4::ComponentSender;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

const MAX_WORKERS: usize = 2;

pub(super) struct Request {
    pub(super) project_generation: u64,
    pub(super) scan_generation: u64,
    pub(super) root: PathBuf,
    pub(super) load_project: bool,
    pub(super) sender: ComponentSender<MainWindow>,
}

#[derive(Default)]
struct Queue {
    latest: Option<Request>,
    workers: usize,
    active: usize,
    shutdown: bool,
}

impl Queue {
    fn needs_worker(&self) -> bool {
        self.workers == 0 || (self.active == self.workers && self.workers < MAX_WORKERS)
    }
}

type SharedQueue = Arc<(Mutex<Queue>, Condvar)>;

#[derive(Default)]
pub(in crate::app::window) struct ProjectScanWorker {
    queue: Option<SharedQueue>,
    generation: Arc<AtomicU64>,
}

fn run_worker(worker_queue: SharedQueue, generation: Arc<AtomicU64>) {
    loop {
        let request = {
            let (lock, wake) = &*worker_queue;
            let mut queue = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while queue.latest.is_none() && !queue.shutdown {
                queue = wake
                    .wait(queue)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            if queue.shutdown {
                return;
            }
            queue.active += 1;
            queue.latest.take().expect("request was checked")
        };
        let cancelled = || generation.load(Ordering::Acquire) != request.scan_generation;
        if !cancelled() {
            let result =
                scan_project_files(&request.root, &cancelled).map_err(|error| error.to_string());
            if !cancelled() {
                let _ = request
                    .sender
                    .input_sender()
                    .send(MainWindowMsg::ProjectScanCompleted {
                        project_generation: request.project_generation,
                        scan_generation: request.scan_generation,
                        root: request.root,
                        load_project: request.load_project,
                        result,
                    });
            }
        }
        let mut queue = worker_queue
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        queue.active -= 1;
    }
}

impl ProjectScanWorker {
    pub(super) fn submit(&mut self, request: Request) {
        self.generation
            .store(request.scan_generation, Ordering::Release);
        let queue = self
            .queue
            .get_or_insert_with(|| Arc::new((Mutex::new(Queue::default()), Condvar::new())));
        let (lock, wake) = &**queue;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.latest = Some(request);
        // A filesystem call can block after cancellation. Keep one spare worker
        // available for the next project, with a fixed upper bound.
        if state.needs_worker() {
            state.workers += 1;
            let worker_queue = Arc::clone(queue);
            let generation = Arc::clone(&self.generation);
            std::thread::spawn(move || run_worker(worker_queue, generation));
        }
        wake.notify_one();
    }

    pub(in crate::app::window) fn cancel(&mut self) {
        self.generation.store(0, Ordering::Release);
        if let Some(queue) = &self.queue {
            queue
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .latest = None;
        }
    }
}

impl Drop for ProjectScanWorker {
    fn drop(&mut self) {
        self.cancel();
        if let Some(queue) = &self.queue {
            let (lock, wake) = &**queue;
            let mut queue = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            queue.shutdown = true;
            wake.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_WORKERS, Queue};

    #[test]
    fn starts_a_spare_only_when_all_workers_are_busy() {
        let mut queue = Queue::default();
        assert!(queue.needs_worker());
        queue.workers = 1;
        assert!(!queue.needs_worker());
        queue.active = 1;
        assert!(queue.needs_worker());
        queue.workers = MAX_WORKERS;
        queue.active = MAX_WORKERS;
        assert!(!queue.needs_worker());
        queue.active -= 1;
        assert!(!queue.needs_worker());
    }
}
