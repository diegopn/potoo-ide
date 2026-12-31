use std::ops::Range;

pub(crate) fn source_statement_range(_: &str, _: usize, _: usize) -> Option<Range<usize>> {
    None
}
