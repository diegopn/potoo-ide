use super::SourceCall;
use crate::languages::model::Language;

pub(crate) struct LibraryCallKnowledge {
    pub(crate) explanation: &'static str,
    pub(crate) concept: &'static str,
    pub(crate) experiment: &'static str,
}

pub(crate) fn lookup_library_call(
    language: Language,
    call: &SourceCall,
) -> Option<LibraryCallKnowledge> {
    language
        .profile()
        .library_knowledge
        .and_then(|lookup| lookup(call))
}
