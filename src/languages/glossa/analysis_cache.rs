use crate::languages::source_cache::SourceCache;
use potoo_glossa_interpreter::EditorProgram;
use std::sync::Arc;

static CACHE: SourceCache<(), Option<Arc<EditorProgram>>> = SourceCache::new();

pub(super) fn parse(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Arc<EditorProgram>> {
    CACHE
        .get_or_compute((), source, cancelled, || {
            Some(potoo_glossa_interpreter::parse_for_editor(source).map(Arc::new))
        })
        .flatten()
}

pub(super) fn release() {
    if let Some(Some(program)) = CACHE.take() {
        let _ = std::thread::Builder::new().spawn(move || drop(program));
    }
}
