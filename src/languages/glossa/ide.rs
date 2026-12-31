use crate::languages::integration::{DEFAULT, Integration};
pub(crate) static INTEGRATION: Integration = Integration {
    release_cached_analysis: Some(super::analysis_cache::release),
    normalize_syntax: false,
    suggestion_key: Some(super::diagnostics::suggestion_key),
    ..DEFAULT
};
