use std::path::PathBuf;
use std::sync::Arc;

use crate::languages::model::Language;

use crate::features::diagnostics::EditorDiagnostic;

#[derive(Clone, Debug)]
pub(crate) struct SourceDocument {
    pub(crate) id: u64,
    pub(crate) path: Option<PathBuf>,
    pub(crate) name: String,
    pub(crate) language: Language,
    pub(crate) contents: Arc<String>,
    pub(crate) saved_contents: Arc<String>,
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

        Self {
            id,
            path,
            name,
            language,
            contents,
            saved_contents,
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
        if contents == self.saved_contents.as_str() {
            self.contents = Arc::clone(&self.saved_contents);
            self.dirty = false;
        } else {
            self.contents = Arc::new(contents);
            self.dirty = true;
        }
    }

    pub(crate) fn mark_saved(&mut self) {
        self.saved_contents = Arc::clone(&self.contents);
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        document.replace_contents("texto editado".to_owned());
        assert!(document.is_dirty());
        assert_eq!(document.contents.as_str(), "texto editado");
        assert_eq!(document.saved_contents.as_str(), "texto salvo");

        document.replace_contents("texto salvo".to_owned());
        assert!(!document.is_dirty());
        assert!(Arc::ptr_eq(&document.contents, &document.saved_contents));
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
