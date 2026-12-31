use super::*;
use crate::app::{UiLanguage, tr};
use crate::languages::model::Language;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib, prelude::*};
use sourceview5::{CompletionActivation, CompletionCell, CompletionColumn, CompletionContext};
use sourceview5::{subclass::prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    future::{Future, poll_fn},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    task::{Poll, Waker},
    time::Duration,
};

const MAX_COMPLETION_WORKERS: usize = 2;

struct CompletionFlight(Arc<AtomicUsize>);

impl CompletionFlight {
    fn try_start(workers: &Arc<AtomicUsize>) -> Option<Self> {
        workers
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < MAX_COMPLETION_WORKERS).then_some(count + 1)
            })
            .ok()
            .map(|_| Self(Arc::clone(workers)))
    }
}

impl Drop for CompletionFlight {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct CompletionRequest {
    state: Arc<CompletionRequestState>,
    buffer: sourceview5::Buffer,
    changed: Option<glib::SignalHandlerId>,
}

#[derive(Default)]
struct CompletionRequestState {
    cancelled: AtomicBool,
    revision: AtomicU64,
    wake: Mutex<Option<Waker>>,
}

impl CompletionRequestState {
    fn notify(&self) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.notify();
    }

    fn changed(&self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
        self.notify();
    }

    fn obsolete(&self, revision: u64) -> bool {
        self.cancelled.load(Ordering::Acquire) || self.revision.load(Ordering::Acquire) != revision
    }
}

impl Drop for CompletionRequest {
    fn drop(&mut self) {
        self.state.cancel();
        if let Some(changed) = self.changed.take() {
            self.buffer.disconnect(changed);
        }
    }
}

#[derive(Clone)]
struct ProposalData {
    item: CompletionItem,
    replace_start: usize,
    append_closing_quote: bool,
}

mod proposal_imp {
    use super::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub(super) struct Proposal {
        pub(super) data: RefCell<Option<ProposalData>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Proposal {
        const NAME: &'static str = "PotooCompletionProposal";
        type Type = super::Proposal;
        type Interfaces = (CompletionProposal,);
    }

    impl ObjectImpl for Proposal {}
    impl CompletionProposalImpl for Proposal {}
}

glib::wrapper! {
    struct Proposal(ObjectSubclass<proposal_imp::Proposal>) @implements CompletionProposal;
}

impl Proposal {
    fn new(data: ProposalData) -> Self {
        let proposal: Self = glib::Object::new();
        proposal.imp().data.replace(Some(data));
        proposal
    }

    fn data(&self) -> Option<ProposalData> {
        self.imp().data.borrow().clone()
    }
}

pub(crate) mod provider_imp {
    use super::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub(crate) struct Provider {
        pub(super) language: Cell<Option<Language>>,
        pub(super) ui_language: Cell<Option<UiLanguage>>,
        pub(super) request: RefCell<Option<Arc<CompletionRequestState>>>,
        pub(super) workers: Arc<AtomicUsize>,
    }

    impl Provider {
        pub(super) fn cancel_request(&self) {
            if let Some(request) = self.request.borrow_mut().take() {
                request.cancel();
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Provider {
        const NAME: &'static str = "PotooCompletionProvider";
        type Type = super::Provider;
        type Interfaces = (CompletionProvider,);
    }

    impl ObjectImpl for Provider {}

    impl CompletionProviderImpl for Provider {
        fn title(&self) -> Option<glib::GString> {
            Some(
                tr(
                    self.ui_language.get().unwrap_or(UiLanguage::Portuguese),
                    "Sugestões",
                )
                .into(),
            )
        }

        fn priority(&self, _context: &CompletionContext) -> i32 {
            100
        }

        fn is_trigger(&self, _iter: &gtk::TextIter, character: char) -> bool {
            character == '_' || character.is_alphanumeric() || matches!(character, '"' | '.' | ' ')
        }

        fn populate_future(
            &self,
            context: &CompletionContext,
        ) -> Pin<Box<dyn Future<Output = Result<gio::ListModel, glib::Error>> + 'static>> {
            self.cancel_request();
            let language = self.language.get();
            let Some(language) = language else {
                return Box::pin(async {
                    Ok(gio::ListStore::new::<Proposal>().upcast::<gio::ListModel>())
                });
            };
            let Some(buffer) = context.buffer() else {
                return Box::pin(async {
                    Ok(gio::ListStore::new::<Proposal>().upcast::<gio::ListModel>())
                });
            };
            let manual = context.activation() == CompletionActivation::UserRequested;
            let selected = buffer.selection_bounds().is_some();
            let can_wrap = language
                .profile()
                .completion
                .is_some_and(|adapter| adapter.wrap_selection);
            if selected && !(manual && can_wrap) {
                return Box::pin(async {
                    Ok(gio::ListStore::new::<Proposal>().upcast::<gio::ListModel>())
                });
            }
            let cursor = buffer.cursor_position().max(0);
            if !manual && !automatic_completion_possible(buffer.upcast_ref(), language, cursor) {
                return Box::pin(async {
                    Ok(gio::ListStore::new::<Proposal>().upcast::<gio::ListModel>())
                });
            }
            let state = Arc::new(CompletionRequestState::default());
            self.request.replace(Some(Arc::clone(&state)));
            let workers = Arc::clone(&self.workers);
            let state_on_change = Arc::clone(&state);
            let changed = buffer.connect_changed(move |_| {
                state_on_change.changed();
            });
            let request = CompletionRequest {
                state: Arc::clone(&state),
                buffer: buffer.clone(),
                changed: Some(changed),
            };
            Box::pin(async move {
                let _request = request;
                let proposals = gio::ListStore::new::<Proposal>();
                // Coalesce typing while an earlier analysis is still running.
                if !manual && workers.load(Ordering::Acquire) > 0 {
                    glib::timeout_future(Duration::from_millis(100)).await;
                }
                let (result, selected, cursor) = 'analysis: loop {
                    let flight = loop {
                        if state.cancelled.load(Ordering::Acquire) {
                            return Ok(proposals.upcast::<gio::ListModel>());
                        }
                        if let Some(flight) = CompletionFlight::try_start(&workers) {
                            break flight;
                        }
                        glib::timeout_future(Duration::from_millis(100)).await;
                    };
                    let current_revision = state.revision.load(Ordering::Acquire);
                    let selected = buffer.selection_bounds().is_some();
                    if selected && !(manual && can_wrap) {
                        return Ok(proposals.upcast::<gio::ListModel>());
                    }
                    let cursor = buffer.cursor_position().max(0) as usize;
                    let source = if selected {
                        String::new()
                    } else {
                        buffer
                            .text(&buffer.start_iter(), &buffer.end_iter(), true)
                            .to_string()
                    };
                    let worker_state = Arc::clone(&state);
                    let mut task = Box::pin(gio::spawn_blocking(move || {
                        let _flight = flight;
                        let obsolete = || worker_state.obsolete(current_revision);
                        if selected {
                            suggestions::suggestions_cancellable(language, "", 0, true, &obsolete)
                        } else {
                            suggestions::suggestions_cancellable(
                                language, &source, cursor, manual, &obsolete,
                            )
                        }
                    }));
                    let completed = poll_fn(|cx| {
                        let mut wake = state
                            .wake
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if state.obsolete(current_revision) {
                            wake.take();
                            return Poll::Ready(None);
                        }
                        if let Poll::Ready(result) = task.as_mut().poll(cx) {
                            wake.take();
                            return Poll::Ready(Some(result));
                        }
                        *wake = Some(cx.waker().clone());
                        Poll::Pending
                    })
                    .await;
                    let Some(result) = completed else {
                        if state.cancelled.load(Ordering::Acquire) {
                            return Ok(proposals.upcast::<gio::ListModel>());
                        }
                        continue 'analysis;
                    };
                    let result = result.unwrap_or(None);
                    if state.cancelled.load(Ordering::Acquire) {
                        return Ok(proposals.upcast::<gio::ListModel>());
                    }
                    if state.obsolete(current_revision) {
                        continue;
                    }
                    if buffer.cursor_position().max(0) as usize != cursor {
                        return Ok(proposals.upcast::<gio::ListModel>());
                    }
                    break (result, selected, cursor);
                };
                if let Some(result) = result {
                    for item in result.items {
                        if selected && item.kind != CompletionKind::Snippet {
                            continue;
                        }
                        proposals.append(&Proposal::new(ProposalData {
                            item,
                            replace_start: if selected {
                                cursor
                            } else {
                                result.replace_range.start
                            },
                            append_closing_quote: result.append_closing_quote,
                        }));
                    }
                }
                Ok(proposals.upcast::<gio::ListModel>())
            })
        }

        fn refilter(&self, context: &CompletionContext, model: &gio::ListModel) {
            if context
                .buffer()
                .is_some_and(|buffer| buffer.selection_bounds().is_some())
            {
                return;
            }
            let Some(proposals) = model.downcast_ref::<gio::ListStore>() else {
                return;
            };
            let fold = self
                .language
                .get()
                .and_then(|l| l.profile().completion)
                .map_or(str::to_lowercase as fn(&str) -> String, |adapter| {
                    adapter.fold
                });
            let prefix = fold(&context.word());
            for index in (0..proposals.n_items()).rev() {
                let keep = proposals
                    .item(index)
                    .and_then(|item| item.downcast::<Proposal>().ok())
                    .and_then(|proposal| proposal.data())
                    .is_some_and(|data| fold(&data.item.label).starts_with(&prefix));
                if !keep {
                    proposals.remove(index);
                }
            }
        }

        fn display(
            &self,
            _context: &CompletionContext,
            proposal: &CompletionProposal,
            cell: &CompletionCell,
        ) {
            let Some(data) = proposal.downcast_ref::<Proposal>().and_then(Proposal::data) else {
                return;
            };
            match cell.column() {
                CompletionColumn::TypedText => {
                    let label = gtk::Label::new(Some(&data.item.label));
                    label.set_xalign(0.0);
                    label.add_css_class("potoo-completion-name");
                    cell.set_widget(&label);
                }
                CompletionColumn::Comment => {
                    let language = self.ui_language.get().unwrap_or(UiLanguage::Portuguese);
                    let label =
                        gtk::Label::new(Some(completion_kind_label(data.item.kind, language)));
                    label.add_css_class("potoo-completion-detail");
                    cell.set_widget(&label);
                }
                CompletionColumn::Details => cell.set_text(Some(&data.item.detail)),
                _ => {}
            }
        }

        fn activate(&self, context: &CompletionContext, proposal: &CompletionProposal) {
            let Some(data) = proposal.downcast_ref::<Proposal>().and_then(Proposal::data) else {
                return;
            };
            let Some(buffer) = context.buffer() else {
                return;
            };
            let end_offset = buffer.cursor_position().max(0) as usize;
            if data.replace_start > end_offset {
                return;
            }

            let (replace_end, mut insert_text, cursor_offset) = if let Some(insertion) = self
                .language
                .get()
                .and_then(|l| l.profile().completion)
                .and_then(|adapter| adapter.insertion)
            {
                let source = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
                insertion(&source, data.replace_start, end_offset, &data.item)
            } else {
                (
                    end_offset,
                    data.item.insert_text.clone(),
                    data.item
                        .cursor_offset
                        .unwrap_or_else(|| data.item.insert_text.chars().count()),
                )
            };
            if data.append_closing_quote && buffer_text_at_offset(&buffer, end_offset) != Some('"')
            {
                insert_text.push('"');
            }
            let wrap_selection = data.item.kind == CompletionKind::Snippet
                && self
                    .language
                    .get()
                    .and_then(|language| language.profile().completion)
                    .is_some_and(|adapter| adapter.wrap_selection);
            if wrap_selection && let Some((start, end)) = buffer.selection_bounds() {
                let selected = buffer.text(&start, &end, true);
                let (text, selection) = wrap_selected_text(&insert_text, cursor_offset, &selected);
                replace_buffer_range(
                    buffer.upcast_ref(),
                    start.offset(),
                    end.offset(),
                    &text,
                    selection,
                );
                return;
            }
            replace_buffer_range(
                buffer.upcast_ref(),
                data.replace_start as i32,
                replace_end as i32,
                &insert_text,
                cursor_offset..cursor_offset,
            );
        }
    }
}

fn automatic_completion_possible(
    buffer: &gtk::TextBuffer,
    language: Language,
    cursor: i32,
) -> bool {
    const MAX_PREFLIGHT_LINE_CHARS: i32 = 512;

    let cursor = buffer.iter_at_offset(cursor);
    let mut previous = cursor.clone();
    let identifier_char = language.profile().identifier_char;
    if previous.backward_char()
        && identifier_char(previous.char())
        && previous.backward_char()
        && identifier_char(previous.char())
    {
        return true;
    }
    let mut first = cursor.clone();
    first.set_line_offset(0);
    let mut last = cursor.clone();
    if !last.is_end() && !last.ends_line() {
        last.forward_to_line_end();
    }
    // Bound work on the UI thread and preserve context for other line separators.
    let mut previous = first.clone();
    if last.offset() - first.offset() > MAX_PREFLIGHT_LINE_CHARS
        || (!first.is_start() && (!previous.backward_char() || previous.char() != '\n'))
        || (!last.is_end() && last.char() != '\n')
    {
        return true;
    }
    let line = buffer.text(&first, &last, true);
    let chars: Vec<_> = line.chars().collect();
    let offset = (cursor.offset() - first.offset()).max(0) as usize;
    suggestions::completion_word(language, &chars, offset, false).is_some()
}

glib::wrapper! {
    pub(crate) struct Provider(ObjectSubclass<provider_imp::Provider>) @implements CompletionProvider;
}

fn wrap_selected_text(
    template: &str,
    cursor: usize,
    selected: &str,
) -> (String, std::ops::Range<usize>) {
    let byte = template
        .char_indices()
        .nth(cursor)
        .map_or(template.len(), |(byte, _)| byte);
    let mut text = String::with_capacity(template.len() + selected.len());
    text.push_str(&template[..byte]);
    text.push_str(selected);
    text.push_str(&template[byte..]);
    let start = template[..byte].chars().count();
    (text, start..start + selected.chars().count())
}

fn replace_buffer_range(
    buffer: &gtk::TextBuffer,
    start: i32,
    end: i32,
    text: &str,
    selection: std::ops::Range<usize>,
) {
    let mut start_iter = buffer.iter_at_offset(start);
    let mut end_iter = buffer.iter_at_offset(end);
    buffer.begin_user_action();
    buffer.delete(&mut start_iter, &mut end_iter);
    buffer.insert(&mut start_iter, text);
    let first = buffer.iter_at_offset(start + selection.start as i32);
    let last = buffer.iter_at_offset(start + selection.end as i32);
    buffer.select_range(&last, &first);
    buffer.end_user_action();
}

#[cfg(test)]
mod tests {
    use super::{
        CompletionFlight, CompletionRequestState, MAX_COMPLETION_WORKERS,
        automatic_completion_possible, replace_buffer_range, wrap_selected_text,
    };
    use crate::languages::model::Language;
    use gtk::prelude::*;
    use std::sync::{Arc, atomic::AtomicUsize};

    #[test]
    fn changes_and_cancellation_wake_completion_without_polling() {
        use std::sync::atomic::Ordering;
        use std::task::{Wake, Waker};

        struct Counter(AtomicUsize);
        impl Wake for Counter {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        let state = CompletionRequestState::default();
        let counter = Arc::new(Counter(AtomicUsize::new(0)));
        let wake = Waker::from(Arc::clone(&counter));
        *state.wake.lock().unwrap() = Some(wake.clone());
        state.changed();
        assert!(state.obsolete(0));
        assert_eq!(counter.0.load(Ordering::Relaxed), 1);
        *state.wake.lock().unwrap() = Some(wake);
        state.cancel();
        assert!(state.obsolete(1));
        assert_eq!(counter.0.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn completion_work_is_bounded_and_releases_capacity() {
        let workers = Arc::new(AtomicUsize::new(0));
        let flights: Vec<_> = (0..MAX_COMPLETION_WORKERS)
            .map(|_| CompletionFlight::try_start(&workers).unwrap())
            .collect();
        assert!(CompletionFlight::try_start(&workers).is_none());
        drop(flights);
        assert!(CompletionFlight::try_start(&workers).is_some());
    }

    #[test]
    fn cancelled_completion_does_not_analyze_source() {
        assert!(
            super::suggestions::suggestions_cancellable(
                Language::Potigol,
                "escreva 1",
                9,
                true,
                &|| true,
            )
            .is_none()
        );
    }

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn asynchronous_completion_returns_current_potigol_identifiers() {
        use super::Provider;
        use gtk::{gio::prelude::*, glib, subclass::prelude::ObjectSubclassIsExt};
        use sourceview5::{
            CompletionContext, prelude::*, subclass::prelude::CompletionProviderImpl,
        };

        gtk::init().expect("GTK should initialize under Xvfb");
        let buffer = sourceview5::Buffer::new(None);
        buffer.set_text("val alpha = 1\nalp");
        buffer.place_cursor(&buffer.end_iter());
        let view = sourceview5::View::with_buffer(&buffer);
        let context = CompletionContext::builder()
            .completion(&view.completion())
            .build();
        let provider = Provider::new();
        provider.set_language(Some(Language::Potigol));

        let future = provider.imp().populate_future(&context);
        let model = glib::MainContext::default().block_on(future).unwrap();
        let labels: Vec<_> = (0..model.n_items())
            .filter_map(|index| {
                model
                    .item(index)?
                    .downcast::<super::Proposal>()
                    .ok()?
                    .data()
            })
            .map(|data| data.item.label)
            .collect();
        assert!(labels.iter().any(|label| label == "alpha"), "{labels:?}");

        let obsolete = provider.imp().populate_future(&context);
        provider.set_language(None);
        let model = glib::MainContext::default().block_on(obsolete).unwrap();
        assert_eq!(model.n_items(), 0);
    }

    #[test]
    fn wraps_selected_unicode_at_the_snippet_cursor() {
        let (text, selection) = wrap_selected_text("SI (VRAI)\n  \nFIN_SI", 12, "ação");
        assert_eq!(
            text.chars()
                .skip(selection.start)
                .take(selection.len())
                .collect::<String>(),
            "ação"
        );
        assert!(text.contains("ação"));
    }

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn automatic_completion_preflight_matches_source_context() {
        gtk::init().expect("GTK should initialize under Xvfb");
        let buffer = gtk::TextBuffer::new(None);
        for source in [
            "",
            "a",
            "ab",
            "inclua biblioteca ",
            "m.",
            "use \"",
            "🐦 é\nΓΡΑ\n",
            "inclua biblioteca Mat\noutro",
        ] {
            buffer.set_text(source);
            for cursor in 0..=source.chars().count() {
                let (chars, local, _, _) = super::suggestions::completion_line(source, cursor);
                for language in Language::ALL {
                    let expected =
                        super::suggestions::completion_word(language, &chars, local, false)
                            .is_some();
                    assert_eq!(
                        automatic_completion_possible(&buffer, language, cursor as i32),
                        expected,
                        "{language:?}, {source:?}, {cursor}"
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn structured_insertion_selects_text_and_undoes_as_one_action() {
        gtk::init().expect("GTK should initialize under Xvfb");
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_enable_undo(true);
        buffer.set_text("antes\nação\ndepois");
        buffer.select_range(&buffer.iter_at_offset(10), &buffer.iter_at_offset(6));
        let (start, end) = buffer.selection_bounds().unwrap();
        let selected = buffer.text(&start, &end, true);
        let (text, selection) = wrap_selected_text("SI (VRAI)\n  \nFIN_SI", 12, &selected);
        replace_buffer_range(&buffer, start.offset(), end.offset(), &text, selection);
        let (start, end) = buffer
            .selection_bounds()
            .expect("wrapped text stays selected");
        assert_eq!(buffer.text(&start, &end, true).as_str(), "ação");
        assert!(buffer.can_undo());
        buffer.undo();
        assert_eq!(
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), true)
                .as_str(),
            "antes\nação\ndepois"
        );
    }
}

impl Provider {
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    pub(crate) fn set_language(&self, language: Option<Language>) {
        if self.imp().language.get() != language {
            self.imp().cancel_request();
        }
        self.imp().language.set(language);
    }

    pub(crate) fn set_ui_language(&self, language: UiLanguage) {
        self.imp().ui_language.set(Some(language));
    }
}

fn completion_kind_label(kind: CompletionKind, language: UiLanguage) -> &'static str {
    match kind {
        CompletionKind::Keyword => tr(language, "palavra-chave"),
        CompletionKind::Function => tr(language, "função"),
        CompletionKind::Library => tr(language, "biblioteca"),
        CompletionKind::Member => tr(language, "membro"),
        CompletionKind::Snippet => tr(language, "snippet"),
        CompletionKind::Identifier => tr(language, "símbolo"),
    }
}

fn buffer_text_at_offset(buffer: &sourceview5::Buffer, offset: usize) -> Option<char> {
    let start = buffer.iter_at_offset(offset as i32);
    let mut end = start;
    end.forward_char()
        .then(|| buffer.text(&start, &end, true).chars().next())
        .flatten()
}
