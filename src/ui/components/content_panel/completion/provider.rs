use super::*;
use crate::app::{UiLanguage, tr};
use crate::languages::model::Language;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib, prelude::*};
use sourceview5::{CompletionActivation, CompletionCell, CompletionColumn, CompletionContext};
use sourceview5::{subclass::prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::Pin,
};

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
            let source = if selected {
                String::new()
            } else {
                buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), true)
                    .to_string()
            };
            let cursor = cursor as usize;
            Box::pin(async move {
                let result = gio::spawn_blocking(move || {
                    if selected {
                        suggestions(language, "", 0, true)
                    } else {
                        suggestions(language, &source, cursor, manual)
                    }
                })
                .await
                .unwrap_or(None);
                let proposals = gio::ListStore::new::<Proposal>();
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
    use super::{automatic_completion_possible, replace_buffer_range, wrap_selected_text};
    use crate::languages::model::Language;
    use gtk::prelude::*;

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
