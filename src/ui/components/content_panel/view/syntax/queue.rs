use super::{
    CursorHighlights, HighlightPlan, Language, SyntaxTags, apply_highlight_span, highlight_buffer,
    highlight_plan, update_cursor_highlights,
};
use gtk::glib::{self, ControlFlow};
use gtk::prelude::TextBufferExt;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

const ASYNC_CHAR_THRESHOLD: i32 = 100_000;
const APPLY_BUDGET: Duration = Duration::from_millis(4);
const SNAPSHOT_CHUNK_CHARS: i32 = 16_384;

fn append_snapshot_chunk(
    buffer: &gtk::TextBuffer,
    source: &mut String,
    offset: i32,
    length: i32,
) -> i32 {
    let next = offset.saturating_add(SNAPSHOT_CHUNK_CHARS).min(length);
    let first = buffer.iter_at_offset(offset);
    let last = buffer.iter_at_offset(next);
    source.push_str(&buffer.text(&first, &last, false));
    next
}

#[derive(Clone, Default)]
pub(crate) struct HighlightQueue {
    generation: Arc<AtomicU64>,
    pending: Rc<Cell<bool>>,
    pub(crate) delimiters: Rc<RefCell<Vec<(usize, usize)>>>,
    pub(crate) cursor: Rc<Cell<CursorHighlights>>,
}

impl HighlightQueue {
    pub(crate) fn is_pending(&self) -> bool {
        self.pending.get()
    }

    pub(crate) fn invalidate(&self) {
        if self.pending.get() {
            self.generation.fetch_add(1, Ordering::AcqRel);
        }
    }

    pub(crate) fn start(&self, buffer: &gtk::TextBuffer, language: Language, tags: &SyntaxTags) {
        let debounce = self.pending.get();
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.pending.set(false);
        self.cursor.set(CursorHighlights::default());
        self.delimiters.borrow_mut().clear();

        if buffer.char_count() < ASYNC_CHAR_THRESHOLD {
            *self.delimiters.borrow_mut() = highlight_buffer(buffer, language, tags);
            return;
        }

        self.pending.set(true);
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        for tag in [&tags.current_line, &tags.matching_delimiter] {
            buffer.remove_tag(tag, &start, &end);
        }
        let (send, receive) = mpsc::sync_channel(1);
        let worker_generation = Arc::clone(&self.generation);
        let mut send = Some(send);
        let length = buffer.char_count();
        let mut snapshot = String::new();
        let mut snapshot_offset = 0;
        let ready_at = Instant::now()
            + if debounce {
                Duration::from_millis(75)
            } else {
                Duration::ZERO
            };

        let queue = self.clone();
        let buffer = buffer.clone();
        let tags = tags.clone();
        // Poll only while computation is in progress. GTK mutations stay on the main thread.
        glib::timeout_add_local(Duration::from_millis(8), move || {
            if queue.generation.load(Ordering::Acquire) != generation {
                return ControlFlow::Break;
            }
            if Instant::now() < ready_at {
                return ControlFlow::Continue;
            }
            if send.is_some() {
                // Copy only the surviving generation, in short UI-thread slices.
                let started = Instant::now();
                if snapshot_offset == 0 {
                    snapshot.reserve(length as usize);
                }
                while snapshot_offset < length {
                    snapshot_offset =
                        append_snapshot_chunk(&buffer, &mut snapshot, snapshot_offset, length);
                    if started.elapsed() >= APPLY_BUDGET && snapshot_offset < length {
                        return ControlFlow::Continue;
                    }
                }
                let send = send.take().expect("snapshot has a receiver");
                let source = std::mem::take(&mut snapshot);
                let worker_generation = Arc::clone(&worker_generation);
                std::thread::spawn(move || {
                    let plan = highlight_plan(&source, language, true, || {
                        worker_generation.load(Ordering::Acquire) != generation
                    });
                    if let Some(plan) = plan {
                        let _ = send.send(plan);
                    }
                });
            }
            match receive.try_recv() {
                Ok(plan) => {
                    queue.apply_plan(buffer.clone(), tags.clone(), generation, plan);
                    ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    queue.pending.set(false);
                    ControlFlow::Break
                }
            }
        });
    }

    fn apply_plan(
        &self,
        buffer: gtk::TextBuffer,
        tags: SyntaxTags,
        generation: u64,
        plan: HighlightPlan,
    ) {
        let queue = self.clone();
        let mut spans = plan.spans.into_iter();
        let mut delimiters = Some(plan.delimiters);
        let length = buffer.char_count().max(0) as usize;
        let mut cleared = 0;
        glib::idle_add_local(move || {
            if queue.generation.load(Ordering::Acquire) != generation {
                return ControlFlow::Break;
            }
            let started = Instant::now();
            loop {
                if cleared < length {
                    let end = (cleared + 16_384).min(length);
                    let first_iter = buffer.iter_at_offset(cleared as i32);
                    let end_iter = buffer.iter_at_offset(end as i32);
                    for tag in [&tags.keyword, &tags.string, &tags.number, &tags.comment] {
                        buffer.remove_tag(tag, &first_iter, &end_iter);
                    }
                    cleared = end;
                    if started.elapsed() >= APPLY_BUDGET {
                        return ControlFlow::Continue;
                    }
                    continue;
                }
                let Some((range, kind)) = spans.next() else {
                    *queue.delimiters.borrow_mut() = delimiters.take().unwrap_or_default();
                    let cursor = update_cursor_highlights(
                        &buffer,
                        &tags,
                        &queue.delimiters.borrow(),
                        queue.cursor.get(),
                    );
                    queue.cursor.set(cursor);
                    queue.pending.set(false);
                    return ControlFlow::Break;
                };
                apply_highlight_span(&buffer, &tags, range, kind, 0);
                if started.elapsed() >= APPLY_BUDGET {
                    return ControlFlow::Continue;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a GTK display"]
    fn snapshot_chunks_preserve_unicode_and_hidden_text() {
        gtk::init().unwrap();
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text(&"ação 🦉\r\n".repeat(8_000));
        let hidden = gtk::TextTag::builder().invisible(true).build();
        buffer.tag_table().add(&hidden);
        buffer.apply_tag(
            &hidden,
            &buffer.iter_at_offset(SNAPSHOT_CHUNK_CHARS - 2),
            &buffer.iter_at_offset(SNAPSHOT_CHUNK_CHARS + 3),
        );
        let expected = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        let mut source = String::new();
        let mut offset = 0;
        while offset < buffer.char_count() {
            offset = append_snapshot_chunk(&buffer, &mut source, offset, buffer.char_count());
        }
        assert_eq!(source, expected.as_str());
    }

    #[test]
    #[ignore = "requires a GTK display"]
    fn obsolete_highlighting_never_updates_the_replacement_buffer() {
        gtk::init().unwrap();
        let buffer = gtk::TextBuffer::new(None);
        let tags = super::super::make_syntax_tags(&buffer);
        let queue = HighlightQueue::default();
        buffer.set_text(&"escreva(1)\n".repeat(12_000));
        queue.start(&buffer, Language::Portugol, &tags);
        assert!(queue.is_pending());
        queue.invalidate();
        buffer.set_text(&"se (verdadeiro) { }\n".repeat(6_000));
        queue.start(&buffer, Language::Portugol, &tags);

        let context = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(30);
        while queue.is_pending() && Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!queue.is_pending());
        let expected = gtk::TextBuffer::new(None);
        expected.set_text(&"se (verdadeiro) { }\n".repeat(6_000));
        let expected_tags = super::super::make_syntax_tags(&expected);
        let expected_pairs = highlight_buffer(&expected, Language::Portugol, &expected_tags);
        assert_eq!(*queue.delimiters.borrow(), expected_pairs);
        for offset in [0, 1, 3, 4, 14, 18, 20, 50_000, 100_000] {
            let actual = buffer.iter_at_offset(offset);
            let reference = expected.iter_at_offset(offset);
            assert_eq!(
                actual.has_tag(&tags.keyword),
                reference.has_tag(&expected_tags.keyword)
            );
            assert_eq!(
                actual.has_tag(&tags.number),
                reference.has_tag(&expected_tags.number)
            );
        }
    }
}

#[cfg(test)]
mod measurements {
    use super::*;

    #[test]
    #[ignore = "requires a GTK display"]
    fn large_highlight_main_loop_measurement() {
        if std::env::var_os("POTOO_MEASURE_LARGE").is_none() {
            return;
        }
        gtk::init().unwrap();
        let buffer = gtk::TextBuffer::new(None);
        let tags = super::super::make_syntax_tags(&buffer);
        let line = "    escreva(\"teste\")\n";
        buffer.set_text(&line.repeat(5_000_000 / line.len()));
        let queue = HighlightQueue::default();
        let start = Instant::now();
        queue.start(&buffer, Language::Portugol, &tags);
        let schedule = start.elapsed();
        let context = glib::MainContext::default();
        let mut longest_iteration = Duration::ZERO;
        while queue.is_pending() && start.elapsed() < Duration::from_secs(60) {
            if context.pending() {
                let tick = Instant::now();
                context.iteration(false);
                longest_iteration = longest_iteration.max(tick.elapsed());
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(!queue.is_pending());
        eprintln!(
            "schedule={schedule:?} complete={:?} longest_iteration={longest_iteration:?}",
            start.elapsed()
        );
    }
}
