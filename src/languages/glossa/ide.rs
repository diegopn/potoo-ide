use crate::languages::integration::{DEFAULT, Integration};
pub(crate) static INTEGRATION: Integration = Integration {
    normalize_syntax: false,
    suggestion_key: Some(super::diagnostics::suggestion_key),
    ..DEFAULT
};
