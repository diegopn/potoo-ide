use super::{MainWindow, SessionContents};
use crate::app::window::MainWindowMsg;
use relm4::ComponentSender;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

struct Request {
    generation: u64,
    contents: SessionContents,
    sender: ComponentSender<MainWindow>,
}

#[derive(Default)]
struct Queue {
    latest: Option<Request>,
    shutdown: bool,
}

pub(in crate::app::window) struct SessionWriter {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    generation: Arc<AtomicU64>,
    write_lock: Arc<Mutex<()>>,
}

impl SessionWriter {
    pub(in crate::app::window) fn new() -> Self {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let generation = Arc::new(AtomicU64::new(0));
        let write_lock = Arc::new(Mutex::new(()));
        let worker_queue = Arc::clone(&queue);
        let worker_generation = Arc::clone(&generation);
        let worker_lock = Arc::clone(&write_lock);
        std::thread::spawn(move || {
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
                    queue.latest.take().expect("request was checked")
                };
                let _guard = worker_lock
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if worker_generation.load(Ordering::Acquire) != request.generation {
                    continue;
                }
                if let Err(error) = request.contents.save()
                    && worker_generation.load(Ordering::Acquire) == request.generation
                {
                    request.sender.input(MainWindowMsg::SessionRecoveryFailed(
                        request.generation,
                        error,
                    ));
                }
            }
        });
        Self {
            queue,
            generation,
            write_lock,
        }
    }

    pub(super) fn submit(&self, contents: SessionContents, sender: ComponentSender<MainWindow>) {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let (lock, wake) = &*self.queue;
        let mut queue = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !queue.shutdown {
            queue.latest = Some(Request {
                generation,
                contents,
                sender,
            });
            wake.notify_one();
        }
    }

    pub(in crate::app::window) fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::Acquire) == generation
    }

    pub(super) fn write_now(&self, contents: SessionContents) -> Result<(), String> {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        contents.save()
    }
}

impl Drop for SessionWriter {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let (lock, wake) = &*self.queue;
        let mut queue = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        queue.shutdown = true;
        queue.latest = None;
        wake.notify_one();
    }
}
