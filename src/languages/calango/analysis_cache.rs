use crate::features::source::{RecoveryOutcome, RecoveryStatus, recover_parse};
use potoo_calango_interpreter::{Diagnostic, ast::Program};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

// Keep only one small revision. Recovered programs can be much larger than source.
const MAX_SOURCE_BYTES: usize = 128 * 1024;

type Recovery = RecoveryOutcome<Program, Diagnostic>;

struct Entry {
    source: Box<str>,
    recovery: Mutex<Option<Arc<Recovery>>>,
}

#[derive(Default)]
struct Cache(Mutex<Option<Arc<Entry>>>);

impl Cache {
    fn entry(&self, source: &str) -> Option<Arc<Entry>> {
        if source.len() > MAX_SOURCE_BYTES {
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
            recovery: Mutex::default(),
        });
        let previous = current.replace(Arc::clone(&entry));
        drop(current);
        drop(previous);
        Some(entry)
    }

    fn recover(&self, source: &str, cancelled: &dyn Fn() -> bool) -> Option<Arc<Recovery>> {
        if cancelled() {
            return None;
        }
        let entry = self.entry(source);
        if let Some(entry) = &entry
            && let Some(recovery) = entry
                .recovery
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
        {
            return (!cancelled()).then(|| Arc::clone(recovery));
        }
        // Native parsing can take time. Never hold the cache lock while it runs.
        let recovery = recover_parse(
            source,
            potoo_calango_interpreter::parse,
            |diagnostic| (diagnostic.line, diagnostic.column),
            super::syntax_analysis::views::mask_diagnostic_statement,
            cancelled,
        );
        if recovery.status == RecoveryStatus::Cancelled || cancelled() {
            return None;
        }
        let recovery = Arc::new(recovery);
        if let Some(entry) = entry {
            let mut cached = entry
                .recovery
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(existing) = cached.as_ref() {
                return Some(Arc::clone(existing));
            }
            *cached = Some(Arc::clone(&recovery));
        }
        Some(recovery)
    }
}

pub(super) fn recover(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Arc<Recovery>> {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Cache::default).recover(source, cancelled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn shares_recovery_only_for_the_same_source() {
        let cache = Cache::default();
        let source = "algoritmo teste;\nprincipal\n inteiro x;\nfimPrincipal";
        let first = cache.recover(source, &|| false).unwrap();
        let second = cache.recover(source, &|| false).unwrap();
        assert_eq!(first.status, RecoveryStatus::Complete);
        assert!(Arc::ptr_eq(&first, &second));
        let changed = cache
            .recover("algoritmo outro;\nprincipal\nfimPrincipal", &|| false)
            .unwrap();
        assert!(!Arc::ptr_eq(&first, &changed));
    }

    #[test]
    fn cancelled_recovery_is_not_cached() {
        let cache = Cache::default();
        let source = "algoritmo teste;\nprincipal\n@;\nfimPrincipal";
        let checks = Cell::new(0);
        assert!(
            cache
                .recover(source, &|| {
                    checks.set(checks.get() + 1);
                    checks.get() >= 3
                })
                .is_none()
        );
        let recovered = cache.recover(source, &|| false).unwrap();
        assert_ne!(recovered.status, RecoveryStatus::Cancelled);
        assert!(Arc::ptr_eq(
            &recovered,
            &cache.recover(source, &|| false).unwrap()
        ));
    }

    #[test]
    fn oversized_sources_are_not_retained() {
        let cache = Cache::default();
        assert!(cache.entry(&"x".repeat(MAX_SOURCE_BYTES + 1)).is_none());
        assert!(cache.0.lock().unwrap().is_none());
    }
}
