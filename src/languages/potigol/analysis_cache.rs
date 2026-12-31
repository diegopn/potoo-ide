use crate::languages::editor::{EditorConstantCondition, EditorExpression};
use potoo_potigol_interpreter::{Diagnostic, ast::Program};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

type ParseResult = Result<Arc<Program>, Vec<Diagnostic>>;

// Keep one bounded source revision. Concurrent consumers share its native parse.
const MAX_CACHED_SOURCE_BYTES: usize = 8 * 1024 * 1024;
const CACHED_EXPRESSIONS: usize = 8;

struct Entry {
    source: Box<str>,
    result: OnceLock<ParseResult>,
    identifiers: Mutex<Option<Vec<String>>>,
    expressions: Mutex<VecDeque<((usize, usize), Option<EditorExpression>)>>,
    conditions: OnceLock<Vec<EditorConstantCondition>>,
}

#[derive(Default)]
struct ParseCache(Mutex<Option<Arc<Entry>>>);

impl ParseCache {
    fn take(&self) -> Option<Arc<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    fn entry(&self, source: &str) -> Option<Arc<Entry>> {
        if source.len() > MAX_CACHED_SOURCE_BYTES {
            return None;
        }
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = current.as_ref()
            && entry.source.as_ref() == source
        {
            return Some(Arc::clone(entry));
        }
        let entry = Arc::new(Entry {
            source: source.into(),
            result: OnceLock::new(),
            identifiers: Mutex::new(None),
            expressions: Mutex::default(),
            conditions: OnceLock::new(),
        });
        let previous = current.replace(Arc::clone(&entry));
        drop(current);
        // A large program can be expensive to release.
        drop(previous);
        Some(entry)
    }

    fn get_or_init(&self, source: &str, parse: impl FnOnce(&str) -> ParseResult) -> ParseResult {
        let Some(entry) = self.entry(source) else {
            return parse(source);
        };
        // Parsing never holds the cache lock, so a newer revision can start immediately.
        entry.result.get_or_init(|| parse(&entry.source)).clone()
    }

    fn identifiers(
        &self,
        source: &str,
        compute: impl FnOnce(&str) -> Option<Vec<String>>,
    ) -> Option<Vec<String>> {
        let Some(entry) = self.entry(source) else {
            return compute(source);
        };
        let mut identifiers = entry
            .identifiers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if identifiers.is_none() {
            *identifiers = Some(compute(&entry.source)?);
        }
        identifiers.clone()
    }

    fn expression(
        &self,
        source: &str,
        position: (usize, usize),
        compute: impl FnOnce() -> Option<EditorExpression>,
    ) -> Option<EditorExpression> {
        let Some(entry) = self.entry(source) else {
            return compute();
        };
        let mut expressions = entry
            .expressions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(index) = expressions.iter().position(|(key, _)| *key == position) {
            let value = expressions.remove(index).expect("cached expression exists");
            let result = value.1.clone();
            expressions.push_front(value);
            return result;
        }
        let result = compute();
        if expressions.len() == CACHED_EXPRESSIONS {
            expressions.pop_back();
        }
        expressions.push_front((position, result.clone()));
        result
    }
}

fn cache() -> &'static ParseCache {
    static CACHE: OnceLock<ParseCache> = OnceLock::new();
    CACHE.get_or_init(ParseCache::default)
}

pub(super) fn release() {
    if let Some(previous) = cache().take() {
        // Releasing a large native program can block the interface.
        let _ = std::thread::Builder::new().spawn(move || drop(previous));
    }
}

pub(super) fn parse(source: &str) -> ParseResult {
    cache().get_or_init(source, |source| {
        potoo_potigol_interpreter::parse(source).map(Arc::new)
    })
}

pub(super) fn identifiers(
    source: &str,
    compute: impl FnOnce(&str) -> Option<Vec<String>>,
) -> Option<Vec<String>> {
    cache().identifiers(source, compute)
}

pub(super) fn expression(
    source: &str,
    line: usize,
    column: usize,
    compute: impl FnOnce() -> Option<EditorExpression>,
) -> Option<EditorExpression> {
    cache().expression(source, (line, column), compute)
}

pub(super) fn conditions(
    source: &str,
    compute: impl FnOnce() -> Vec<EditorConstantCondition>,
) -> Vec<EditorConstantCondition> {
    let Some(entry) = cache().entry(source) else {
        return compute();
    };
    entry.conditions.get_or_init(compute).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn release_detaches_the_cached_program_without_invalidating_consumers() {
        let cache = ParseCache::default();
        let program = cache
            .get_or_init("x = 1", |source| {
                potoo_potigol_interpreter::parse(source).map(Arc::new)
            })
            .unwrap();
        let weak = Arc::downgrade(&program);
        let entry = cache.take().unwrap();
        assert!(cache.take().is_none());
        drop(entry);
        assert!(weak.upgrade().is_some());
        drop(program);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn shares_successes_and_failures_only_for_the_same_source() {
        let cache = ParseCache::default();
        let calls = AtomicUsize::new(0);
        let parse = |source: &str| {
            calls.fetch_add(1, Ordering::Relaxed);
            potoo_potigol_interpreter::parse(source).map(Arc::new)
        };
        let first = cache.get_or_init("x = 1", parse).unwrap();
        let second = cache.get_or_init("x = 1", parse).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(cache.get_or_init("@", parse).is_err());
        assert!(cache.get_or_init("@", parse).is_err());
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        cache.get_or_init("x = 1", parse).unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn concurrent_consumers_share_one_parse() {
        let cache = ParseCache::default();
        let calls = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        cache
                            .get_or_init("x = 1", |source| {
                                calls.fetch_add(1, Ordering::Relaxed);
                                potoo_potigol_interpreter::parse(source).map(Arc::new)
                            })
                            .unwrap()
                    })
                })
                .collect();
            let programs: Vec<_> = handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect();
            assert!(
                programs
                    .iter()
                    .all(|program| Arc::ptr_eq(program, &programs[0]))
            );
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn identifiers_share_the_revision_and_do_not_outlive_replacement() {
        let cache = ParseCache::default();
        let calls = AtomicUsize::new(0);
        let compute = |source: &str| {
            calls.fetch_add(1, Ordering::Relaxed);
            Some(vec![source.to_owned()])
        };
        assert_eq!(
            cache.identifiers("first", compute),
            Some(vec!["first".to_owned()])
        );
        assert_eq!(
            cache.identifiers(&String::from("first"), compute),
            Some(vec!["first".to_owned()])
        );
        assert_eq!(
            cache.identifiers("second", compute),
            Some(vec!["second".to_owned()])
        );
        assert_eq!(
            cache.identifiers("first", compute),
            Some(vec!["first".to_owned()])
        );
        assert_eq!(calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn cancelled_identifiers_are_not_cached() {
        let cache = ParseCache::default();
        assert!(cache.identifiers("source", |_| None).is_none());
        assert_eq!(
            cache.identifiers("source", |_| Some(vec!["name".into()])),
            Some(vec!["name".into()])
        );
    }

    #[test]
    fn expressions_cache_missing_results_and_evict_old_positions() {
        let cache = ParseCache::default();
        let calls = AtomicUsize::new(0);
        let compute = || {
            calls.fetch_add(1, Ordering::Relaxed);
            None
        };
        for line in 1..=CACHED_EXPRESSIONS {
            assert!(cache.expression("source", (line, 1), compute).is_none());
        }
        assert!(cache.expression("source", (1, 1), compute).is_none());
        assert_eq!(calls.load(Ordering::Relaxed), CACHED_EXPRESSIONS);
        cache.expression("source", (9, 1), compute);
        cache.expression("source", (2, 1), compute);
        assert_eq!(calls.load(Ordering::Relaxed), CACHED_EXPRESSIONS + 2);
        cache.expression("changed", (1, 1), compute);
        assert_eq!(calls.load(Ordering::Relaxed), CACHED_EXPRESSIONS + 3);
    }

    #[test]
    fn oversized_sources_are_not_retained() {
        let cache = ParseCache::default();
        let source = "x".repeat(MAX_CACHED_SOURCE_BYTES + 1);
        assert!(cache.entry(&source).is_none());
        assert!(cache.0.lock().unwrap().is_none());
    }
}
