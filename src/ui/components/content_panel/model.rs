use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use crate::languages::model::Language;

use crate::features::diagnostics::EditorDiagnostic;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceEdit {
    Range {
        start_char: usize,
        old_end_char: usize,
        inserted_text: String,
    },
    Snapshot(String),
}

impl SourceEdit {
    pub(crate) fn insertion(offset: i32, text: &str) -> Self {
        Self::Range {
            start_char: offset.max(0) as usize,
            old_end_char: offset.max(0) as usize,
            inserted_text: text.to_owned(),
        }
    }

    pub(crate) fn deletion(start: i32, end: i32) -> Self {
        Self::Range {
            start_char: start.max(0) as usize,
            old_end_char: end.max(0) as usize,
            inserted_text: String::new(),
        }
    }

    pub(crate) fn snapshot(contents: String) -> Self {
        Self::Snapshot(contents)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SourceDocument {
    pub(crate) id: u64,
    pub(crate) path: Option<PathBuf>,
    pub(crate) name: String,
    pub(crate) language: Language,
    pub(crate) contents: Arc<String>,
    pub(crate) saved_contents: Arc<String>,
    positions: CharacterPositions,
    dirty: bool,
    pub(crate) revision: u64,
    pub(crate) diagnostics: Option<Arc<[EditorDiagnostic]>>,
    pub(crate) runtime_diagnostics: Arc<[EditorDiagnostic]>,
}

impl SourceDocument {
    pub(crate) fn new(
        id: u64,
        path: Option<PathBuf>,
        name: String,
        language: Language,
        contents: String,
        saved_contents: Option<String>,
    ) -> Self {
        let contents = Arc::new(contents);
        let dirty = saved_contents
            .as_deref()
            .is_some_and(|saved| saved != contents.as_str());
        let saved_contents = if dirty {
            Arc::new(saved_contents.expect("dirty documents have saved contents"))
        } else {
            Arc::clone(&contents)
        };
        let positions = CharacterPositions::new(&contents);

        Self {
            id,
            path,
            name,
            language,
            contents,
            saved_contents,
            positions,
            dirty,
            revision: 0,
            diagnostics: None,
            runtime_diagnostics: Arc::from([]),
        }
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub(crate) fn replace_contents(&mut self, contents: String) {
        self.positions = CharacterPositions::new(&contents);
        if contents == self.saved_contents.as_str() {
            self.contents = Arc::clone(&self.saved_contents);
            self.dirty = false;
        } else {
            self.contents = Arc::new(contents);
            self.dirty = true;
        }
    }

    pub(crate) fn apply_edit(&mut self, edit: SourceEdit) -> bool {
        match edit {
            SourceEdit::Snapshot(contents) => {
                self.replace_contents(contents);
                true
            }
            SourceEdit::Range {
                start_char,
                old_end_char,
                inserted_text,
            } => {
                let Some(range) =
                    self.positions
                        .byte_range(self.contents.as_str(), start_char, old_end_char)
                else {
                    return false;
                };
                let inserted_chars = inserted_text.chars().count();
                self.positions.replace(
                    start_char,
                    old_end_char,
                    range.start,
                    inserted_chars,
                    inserted_text.len(),
                );
                let contents = Arc::make_mut(&mut self.contents);
                contents.replace_range(range, &inserted_text);
                if contents.as_str() == self.saved_contents.as_str() {
                    self.contents = Arc::clone(&self.saved_contents);
                    self.dirty = false;
                } else {
                    self.dirty = true;
                }
                true
            }
        }
    }

    pub(crate) fn mark_saved(&mut self) {
        self.saved_contents = Arc::clone(&self.contents);
        self.dirty = false;
    }
}

#[derive(Clone, Debug)]
struct CharacterPositions {
    length: usize,
    anchor_char: usize,
    anchor_byte: usize,
}

impl CharacterPositions {
    fn new(text: &str) -> Self {
        Self {
            length: text.chars().count(),
            anchor_char: 0,
            anchor_byte: 0,
        }
    }

    fn byte_at(&self, text: &str, target: usize) -> Option<usize> {
        if target > self.length {
            return None;
        }
        let (mut character, mut byte) = (0usize, 0usize);
        if self.length.abs_diff(target) < character.abs_diff(target) {
            (character, byte) = (self.length, text.len());
        }
        if self.anchor_char.abs_diff(target) < character.abs_diff(target) {
            (character, byte) = (self.anchor_char, self.anchor_byte);
        }
        if target == character {
            return Some(byte);
        }
        if target > character {
            Some(
                text[byte..]
                    .char_indices()
                    .nth(target - character)
                    .map_or(text.len(), |(offset, _)| byte + offset),
            )
        } else {
            text[..byte]
                .char_indices()
                .rev()
                .nth(character - target - 1)
                .map(|(offset, _)| offset)
        }
    }

    fn byte_range(&self, text: &str, start: usize, end: usize) -> Option<Range<usize>> {
        if start > end {
            return None;
        }
        Some(self.byte_at(text, start)?..self.byte_at(text, end)?)
    }

    fn replace(&mut self, start: usize, end: usize, byte: usize, inserted: usize, bytes: usize) {
        self.length = self.length - (end - start) + inserted;
        self.anchor_char = start + inserted;
        self.anchor_byte = byte + bytes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::prelude::*;

    #[test]
    fn character_positions_follow_unicode_edits_in_both_directions() {
        let mut document = SourceDocument::new(
            1,
            None,
            "test.por".into(),
            Language::Portugol,
            "ação\n🦉fim".into(),
            None,
        );
        for (start, end, inserted) in [
            (5, 6, "é"),
            (1, 3, "界🙂"),
            (0, 0, "á"),
            (7, 8, ""),
            (2, 5, ""),
            (0, 1, "x"),
            (3, 3, "🦉"),
        ] {
            let chars: Vec<char> = document.contents.chars().collect();
            if end > chars.len() {
                continue;
            }
            let mut expected = chars;
            expected.splice(start..end, inserted.chars());
            assert!(document.apply_edit(SourceEdit::Range {
                start_char: start,
                old_end_char: end,
                inserted_text: inserted.into(),
            }));
            let expected: String = expected.into_iter().collect();
            assert_eq!(document.contents.as_str(), expected);
            for (index, byte) in expected
                .char_indices()
                .map(|(byte, _)| byte)
                .chain(std::iter::once(expected.len()))
                .enumerate()
            {
                assert_eq!(document.positions.byte_at(&expected, index), Some(byte));
            }
            assert_eq!(
                document
                    .positions
                    .byte_at(&expected, expected.chars().count() + 1),
                None
            );
        }
        assert!(!document.apply_edit(SourceEdit::deletion(500, 501)));
        document.replace_contents("é🦉".into());
        assert_eq!(document.positions.byte_at(&document.contents, 1), Some(2));
    }

    #[test]
    fn clean_document_reuses_the_saved_source_allocation() {
        let document = SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "conteúdo de um documento limpo".to_owned(),
            None,
        );

        assert!(Arc::ptr_eq(&document.contents, &document.saved_contents));
        assert!(!document.is_dirty());
    }

    #[test]
    fn recovered_document_keeps_a_separate_saved_snapshot_when_dirty() {
        let document = SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "texto atual".to_owned(),
            Some("texto salvo".to_owned()),
        );

        assert!(document.is_dirty());
        assert!(!Arc::ptr_eq(&document.contents, &document.saved_contents));
        assert_eq!(document.contents.as_str(), "texto atual");
        assert_eq!(document.saved_contents.as_str(), "texto salvo");
    }

    #[test]
    fn replacing_source_tracks_dirty_state_and_reuses_saved_text_when_reverted() {
        let mut document = SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "texto salvo".to_owned(),
            None,
        );

        assert!(document.apply_edit(SourceEdit::Range {
            start_char: 6,
            old_end_char: 11,
            inserted_text: "editado".to_owned(),
        }));
        assert!(document.is_dirty());
        assert_eq!(document.contents.as_str(), "texto editado");
        assert_eq!(document.saved_contents.as_str(), "texto salvo");

        assert!(document.apply_edit(SourceEdit::Range {
            start_char: 6,
            old_end_char: 13,
            inserted_text: "salvo".to_owned(),
        }));
        assert!(!document.is_dirty());
        assert!(Arc::ptr_eq(&document.contents, &document.saved_contents));
    }

    #[test]
    fn source_edits_use_character_offsets_for_unicode_and_support_eof() {
        let mut document = SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "ação\n".to_owned(),
            None,
        );
        let in_flight_snapshot = Arc::clone(&document.contents);

        assert!(document.apply_edit(SourceEdit::insertion(4, " nova")));
        assert_eq!(document.contents.as_str(), "ação nova\n");
        assert_eq!(in_flight_snapshot.as_str(), "ação\n");
        assert!(document.apply_edit(SourceEdit::deletion(0, 4)));
        assert_eq!(document.contents.as_str(), " nova\n");
        assert!(document.apply_edit(SourceEdit::insertion(6, "fim")));
        assert_eq!(document.contents.as_str(), " nova\nfim");
        assert!(!document.apply_edit(SourceEdit::deletion(100, 101)));
    }

    #[test]
    #[ignore = "Requires a GTK display"]
    fn text_buffer_edit_signals_keep_the_document_model_in_sync() {
        gtk::init().expect("GTK should initialize under Xvfb");
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text("ação inicial");
        let document = std::rc::Rc::new(std::cell::RefCell::new(SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "ação inicial".to_owned(),
            None,
        )));
        let pending = std::rc::Rc::new(std::cell::Cell::new(None::<SourceEdit>));

        let pending_insert = pending.clone();
        buffer.connect_insert_text(move |_, iter, text| {
            pending_insert.set(Some(SourceEdit::insertion(iter.offset(), text)));
        });
        let pending_delete = pending.clone();
        buffer.connect_delete_range(move |_, start, end| {
            pending_delete.set(Some(SourceEdit::deletion(start.offset(), end.offset())));
        });
        let pending_change = pending;
        let document_change = document.clone();
        buffer.connect_changed(move |_| {
            let Some(edit) = pending_change.take() else {
                return;
            };
            assert!(document_change.borrow_mut().apply_edit(edit));
        });

        let mut cursor = buffer.iter_at_offset(4);
        buffer.insert(&mut cursor, " nova");
        let mut start = buffer.iter_at_offset(4);
        let mut end = buffer.iter_at_offset(9);
        buffer.delete(&mut start, &mut end);
        let mut cursor = buffer.iter_at_offset(4);
        buffer.insert(&mut cursor, " teste");

        assert_eq!(
            document.borrow().contents.as_str(),
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), true)
                .as_str()
        );
        assert_eq!(document.borrow().contents.as_str(), "ação teste inicial");
    }

    #[test]
    fn marking_source_saved_shares_current_text_without_a_copy() {
        let mut document = SourceDocument::new(
            1,
            None,
            "programa.por".to_owned(),
            Language::Portugol,
            "texto inicial".to_owned(),
            None,
        );
        document.replace_contents("texto atualizado".to_owned());

        document.mark_saved();

        assert!(!document.is_dirty());
        assert!(Arc::ptr_eq(&document.contents, &document.saved_contents));
    }
}
