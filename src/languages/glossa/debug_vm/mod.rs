//! Glossa execution engine for interactive debugging.
//! Based on the GPL-3.0-or-later Glossa interpreter at revision
//! 11dfe5eb05921eb6aa2942ec53dc3eb7dfd3c91f.

use std::{collections::HashMap, fmt, io, sync::Arc};

include!("model.rs");
mod syntax;
use syntax::canonical;
pub use syntax::parse;
mod runtime;
use runtime::is_builtin;
pub use runtime::{Host, RunError, run};
