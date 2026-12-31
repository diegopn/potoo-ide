use std::sync::{Mutex, PoisonError};

// Editor results may be much larger than their source.
const MAX_SOURCE_BYTES: usize = 128 * 1024;

struct State<K, V> {
    generation: u64,
    entry: Option<(K, Box<str>, V)>,
}

pub(super) struct SourceCache<K, V>(Mutex<State<K, V>>);

impl<K: Copy + Eq, V: Clone> SourceCache<K, V> {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(State {
            generation: 0,
            entry: None,
        }))
    }

    pub(super) fn get_or_compute(
        &self,
        key: K,
        source: &str,
        cancelled: &dyn Fn() -> bool,
        compute: impl FnOnce() -> Option<V>,
    ) -> Option<V> {
        if cancelled() {
            return None;
        }
        let generation = if source.len() <= MAX_SOURCE_BYTES {
            let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let cached = state
                .entry
                .as_ref()
                .filter(|(cached_key, cached_source, _)| {
                    *cached_key == key && cached_source.as_ref() == source
                })
                .map(|(_, _, value)| value.clone());
            let generation = state.generation;
            drop(state);
            if let Some(value) = cached {
                return (!cancelled()).then_some(value);
            }
            Some(generation)
        } else {
            None
        };
        let value = compute()?;
        if cancelled() {
            return None;
        }
        if let Some(generation) = generation {
            let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if state.generation == generation {
                let previous = state.entry.replace((key, source.into(), value.clone()));
                drop(state);
                drop(previous);
            }
        }
        Some(value)
    }

    pub(super) fn take(&self) -> Option<V> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.generation = state.generation.wrapping_add(1);
        state.entry.take().map(|(_, _, value)| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn caches_only_complete_matching_revisions() {
        let cache = SourceCache::new();
        let calls = Cell::new(0);
        let compute = || {
            calls.set(calls.get() + 1);
            Some(calls.get())
        };
        assert_eq!(cache.get_or_compute(1, "α", &|| false, compute), Some(1));
        assert_eq!(cache.get_or_compute(1, "α", &|| false, compute), Some(1));
        assert_eq!(cache.get_or_compute(2, "α", &|| false, compute), Some(2));
        assert_eq!(cache.get_or_compute(2, "β", &|| false, compute), Some(3));
        assert_eq!(cache.get_or_compute(2, "β", &|| true, compute), None);
        assert_eq!(cache.get_or_compute(2, "γ", &|| false, || None), None);
        assert_eq!(cache.take(), Some(3));
        let large = "x".repeat(MAX_SOURCE_BYTES + 1);
        assert_eq!(cache.get_or_compute(1, &large, &|| false, compute), Some(4));
        assert_eq!(cache.take(), None);
    }

    #[test]
    fn cancellation_during_computation_does_not_replace_the_cache() {
        let cache = SourceCache::new();
        assert_eq!(
            cache.get_or_compute((), "old", &|| false, || Some(1)),
            Some(1)
        );
        let cancelled = Cell::new(false);
        assert_eq!(
            cache.get_or_compute((), "new", &|| cancelled.get(), || {
                cancelled.set(true);
                Some(2)
            }),
            None
        );
        assert_eq!(cache.take(), Some(1));
    }

    #[test]
    fn releasing_during_computation_prevents_repopulation() {
        let cache = SourceCache::new();
        assert_eq!(
            cache.get_or_compute((), "source", &|| false, || {
                cache.take();
                Some(1)
            }),
            Some(1)
        );
        assert_eq!(cache.take(), None);
    }
}
